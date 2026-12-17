# Establish project-owned verification

Find existing test commands, CLI/API/browser controls, fixtures, and journeys. Start with an operation a user can actually perform, including an observable result or side effect. Unit tests remain useful, but product claims also need evidence at the relevant public surface.

Create or repair a local skill such as `project-rules/skills/verify-<project>/SKILL.md`, adapting to the configured rules store or an existing registered `skill_paths` location. Give it a distinct frontmatter name and an applicability description; local names cannot shadow bundled skills. The initialized project's `aep --skill` and `aep --skill <name>` should discover it. Keep references as directly contained Markdown files with simple names for `--ref`; link existing deeper journey files directly when needed.

The procedure should teach the parts another agent cannot infer reliably:

- Preflight and startup: exact cwd, real commands, required env names, readiness observation, test identity/data.
- Operation: public CLI invocation, API calls, browser/desktop driver, or consumer harness appropriate to this project.
- Observation: output, state, persistence, permissions or UI feedback that establishes the expected result.
- Isolation and cleanup: owned worktree/data/process handles, reset method, and retained evidence locations.
- Feature Map: where a user feature is reached, how it is operated, expected observable result, and its canonical acceptance/journey reference.

The map indexes current operation; acceptance stays in its existing canonical source. Reuse hand-written journeys instead of generating parallel requirements. A map entry can be a short row, for example “save profile → settings URL → edit and save using browser driver → reload preserves value → profile acceptance.” Include the real fixture identity and observation method in the linked procedure.

Configure repeatable scripted probes in `.aep/config.toml` using the current `aep config` contract. Register every gate the project's CI or deployment pipeline enforces on a candidate (manifest, admission, policy or secret checks) as a configured check with the same command, so `aep verify run` covers what the pipeline will reject. Secret scanners commonly flag native record digests (`fingerprint`, `binary_sha256`, `guidance_digest`, revision hashes); scope any allowlist by store path and field rather than by value. Interactive observations can remain durable notes/artifacts with revision and environment; describe that evidence boundary accurately. AEP executes configured checks, rather than providing a universal app driver.

Execute at least one representative path from the written procedure. Verify the expected effect, capture the commands/results, then exercise cleanup and confirm retained evidence remains readable. If access or a driver is unavailable, name the missing capability and untested path. A generated procedure is a draft until a real run supports it.

After changed behavior, rerun affected map entries. Correct stale navigation/tool instructions; a regression against acceptance is a defect to repair, not a reason to rewrite expected results.

## Evidence from CI or another external system

A check's `environment` is a label, not proof. `aep verify run` copies it from the check's configuration onto the evidence, and a gate that requires `environment = "ci"` accepts any passing check labelled `ci`, including one that ran on a developer machine. Treat the label as a statement about which configured check produced the evidence, and make the check itself establish where the result came from.

To bring a CI result into AEP, configure a check whose command asks the provider about the exact candidate and passes only when that candidate's CI job succeeded. AEP gives every check command the candidate identity in its environment:

- `AEP_STORY`: the story being verified.
- `AEP_ATTEMPT`: the attempt that owns the candidate.
- `AEP_HEAD`: the full commit ID being verified.
- `AEP_FINGERPRINT`: the verification fingerprint the evidence will carry.
- `AEP_CHECK`: the configured check ID.

A verifier script along these lines works with any provider that can be queried by commit:

1. Read `AEP_HEAD` and query the provider for the required workflow or job at that commit (for GitHub, the check runs or workflow runs for that SHA).
2. Exit 0 only when that job finished successfully for exactly that commit; exit non-zero when it is missing, pending, failed or attached to another commit.
3. Print one structured line, for example `ci=github workflow=test run=<id> head=<sha> conclusion=success`, so the retained evidence names the run it relied on.

Keep the verifier and its configuration outside the story's paths, for example under a protected path such as `.aep/` or `project-rules/`, so a candidate cannot change the script that judges it. Give the check `environment = "ci"` when the gate expects that label. The evidence then records a local observation of the provider's answer, bound to the candidate's head and fingerprint; AEP does not yet verify the provider's signature or run identity itself. Native CI provenance is planned for a later minor release.
