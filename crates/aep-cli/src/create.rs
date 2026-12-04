//! Creating records from input files: one record, a multi-document YAML file
//! or a JSON array, written together in one transaction (all or nothing).
//! Records without an `id` get the next free ID for their kind.
use aep_core::{Error, Kind, Record, Result, now};
use aep_store::Snapshot;
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

const LIMIT: usize = 16 * 1024 * 1024;

/// Read one or more record inputs: a JSON array, or YAML/JSON documents
/// separated by `---`. Empty documents are ignored.
pub fn read_inputs(path: &Path) -> Result<Vec<Value>> {
    let text = if path == Path::new("-") {
        let mut text = String::new();
        std::io::stdin()
            .take(LIMIT as u64 + 1)
            .read_to_string(&mut text)?;
        text
    } else {
        std::fs::read_to_string(path)?
    };
    if text.len() > LIMIT {
        return Err(Error::input("Input exceeds 16 MiB"));
    }
    if text.trim_start().starts_with('[') {
        let values: Vec<Value> =
            serde_json::from_str(&text).map_err(|e| Error::input(e.to_string()))?;
        return Ok(values);
    }
    let mut values = vec![];
    for document in serde_yaml_ng::Deserializer::from_str(&text) {
        // Through the YAML value first: its mapping visitor refuses duplicate keys.
        let yaml = <serde_yaml_ng::Value as serde::Deserialize>::deserialize(document)
            .map_err(|e| Error::input(e.to_string()))?;
        if yaml.is_null() {
            continue;
        }
        values.push(serde_yaml_ng::from_value(yaml).map_err(|e| Error::input(e.to_string()))?);
    }
    Ok(values)
}

/// The ID prefix used when no record of the kind exists yet.
fn default_prefix(kind: Kind) -> &'static str {
    match kind {
        Kind::Story => "S-",
        Kind::Layer => "L-",
        Kind::Wave => "W-",
        Kind::Release => "R-",
        Kind::Gate => "G-",
        Kind::Change => "C-",
        Kind::Decision => "D-",
        Kind::Roadmap => "RM-",
        Kind::Lesson => "LL-",
        Kind::Rule => "RULE-",
        _ => "X-",
    }
}
/// Split `RM-042` into (`RM-`, `042`).
fn numbered(id: &str) -> Option<(&str, &str)> {
    let digits = id.len() - id.bytes().rev().take_while(u8::is_ascii_digit).count();
    (digits < id.len()).then(|| id.split_at(digits))
}
/// The next free ID for `kind`: the most common `<prefix><number>` among its
/// records (or the default prefix), one past the largest number, keeping
/// zero-padding, and skipping IDs taken anywhere in the store or the batch.
pub fn next_id(kind: Kind, records: &[Record], taken: &BTreeSet<String>) -> String {
    let mut prefixes: BTreeMap<&str, (usize, u64, usize)> = BTreeMap::new();
    for r in records.iter().filter(|r| r.kind == kind) {
        if let Some((prefix, digits)) = numbered(&r.id)
            && let Ok(n) = digits.parse::<u64>()
        {
            let entry = prefixes.entry(prefix).or_default();
            entry.0 += 1;
            if n >= entry.1 {
                entry.1 = n;
                entry.2 = if digits.starts_with('0') {
                    digits.len()
                } else {
                    0
                };
            }
        }
    }
    let (prefix, (_, max, width)) = prefixes
        .iter()
        .max_by(|a, b| {
            a.1.0
                .cmp(&b.1.0)
                .then((*a.0 == default_prefix(kind)).cmp(&(*b.0 == default_prefix(kind))))
                .then(b.0.cmp(a.0))
        })
        .map(|(p, v)| (p.to_string(), *v))
        .unwrap_or_else(|| (default_prefix(kind).to_string(), (0, 0, 0)));
    let mut n = max + 1;
    loop {
        let id = format!("{prefix}{n:0width$}");
        if !taken.contains(&id) {
            return id;
        }
        n += 1;
    }
}

/// Turn input documents into new records, applying every creation rule before
/// anything is written. `kind` is the command's kind; `None` (for `aep new`)
/// requires each document to name its kind.
pub fn new_records(snap: &Snapshot, kind: Option<Kind>, inputs: Vec<Value>) -> Result<Vec<Record>> {
    if inputs.is_empty() {
        return Err(Error::input("The input contains no record"));
    }
    let batch = inputs.len() > 1;
    let mut taken: BTreeSet<String> = snap.records.iter().map(|r| r.id.clone()).collect();
    let mut explicit = BTreeSet::new();
    for value in &inputs {
        if let Some(id) = value.get("id").and_then(Value::as_str)
            && !explicit.insert(id.to_string())
        {
            return Err(Error::input(format!("{id} appears twice in this input")));
        }
    }
    taken.extend(explicit.iter().cloned());
    let mut out = vec![];
    for (index, value) in inputs.into_iter().enumerate() {
        let at = |message: String| {
            if batch {
                Error::input(format!("Document {}: {message}", index + 1))
            } else {
                Error::input(message)
            }
        };
        let Value::Object(mut map) = value else {
            return Err(at("a record must be a mapping of fields".into()));
        };
        let record_kind = match (map.get("kind").and_then(Value::as_str), kind) {
            (Some(name), _) => Kind::parse(name).map_err(|_| at(format!("unknown kind {name}")))?,
            (None, Some(kind)) => kind,
            (None, None) => {
                return Err(at(
                    "name the record's kind; aep new accepts several kinds".into()
                ));
            }
        };
        if let Some(expected) = kind
            && record_kind != expected
        {
            return Err(at(format!(
                "a {} record cannot be created with aep {} new; use aep new --file for several kinds",
                record_kind.name(),
                expected.name()
            )));
        }
        if record_kind.protected() {
            return Err(at(format!(
                "{} records are written by their own commands",
                record_kind.name()
            )));
        }
        insert(&mut map, "kind", Value::String(record_kind.name().into()));
        if !map.contains_key("id") {
            let id = next_id(
                record_kind,
                &snap.records.iter().chain(&out).cloned().collect::<Vec<_>>(),
                &taken,
            );
            taken.insert(id.clone());
            map.insert("id".into(), Value::String(id));
        }
        let mut r: Record =
            serde_json::from_value(Value::Object(map)).map_err(|e| at(e.to_string()))?;
        if snap.records.iter().any(|old| old.id == r.id) {
            return Err(Error::conflict(format!("Record {} already exists", r.id)));
        }
        if !["pending", "draft"].contains(&r.status.as_str()) {
            return Err(Error::blocked(format!(
                "{}: create a pending or draft record; use an explicit operation to accept or complete it",
                r.id
            )));
        }
        r.created_at = Some(now());
        r.updated_at = r.created_at.clone();
        out.push(r);
    }
    Ok(out)
}
fn insert(map: &mut Map<String, Value>, key: &str, value: Value) {
    map.entry(key).or_insert(value);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allocation_follows_the_kinds_own_numbering() {
        let mut records = vec![];
        for id in ["RM-007", "RM-012", "OLD-3"] {
            records.push(Record::new(Kind::Roadmap, id, "r"));
        }
        let taken: BTreeSet<String> = ["RM-013".to_string()].into();
        assert_eq!(next_id(Kind::Roadmap, &records, &taken), "RM-014");
        assert_eq!(next_id(Kind::Story, &records, &taken), "S-1");
        records.push(Record::new(Kind::Story, "S-9", "s"));
        assert_eq!(next_id(Kind::Story, &records, &BTreeSet::new()), "S-10");
        assert_eq!(numbered("D-skill"), None);
    }
}
