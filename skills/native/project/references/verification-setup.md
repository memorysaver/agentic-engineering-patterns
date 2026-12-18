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

A check's `environment` is a label, not proof. On its own it only says which configured check produced the evidence; a gate that requires `environment = "ci"` accepts any passing check labelled `ci`, including one that ran on a developer machine. To make AEP confirm the result itself, give the check a `provenance` policy instead of a command:

```toml
[[checks]]
id = "ci"
environment = "ci"

[checks.provenance]
provider = "github"                     # or "gitlab"
repository = "example-org/example-app"
workflow = ".github/workflows/ci.yml"   # GitLab: config = ".gitlab-ci.yml" (the default)
job = "test"
events = ["push"]                       # GitLab: pipeline sources such as "push" or "merge_request_event"
# host = "gitlab.example.com"           # a self-managed GitLab or GitHub Enterprise host
# protect = ["scripts/ci/"]             # more paths the candidate must not change
```

`aep verify run` then asks the service through the user's own `gh api` or `glab api`, so their existing sign-in is used and AEP holds no token. A check passes only when the latest run (GitHub) or pipeline (GitLab) of that workflow for exactly the candidate commit has the named job succeeding, in its latest attempt or retry. Pending or missing results block; failed, cancelled or skipped jobs fail; GitLab's `allow_failure` never turns the job's failure into a pass. A run for another commit with the same files does not count.

The policy lives in the integration base's `.aep/config.toml` and is part of the verification fingerprint, so changing it requires fresh evidence. The candidate may not change the CI configuration that judges it: on GitHub `.github/workflows/`, `.github/actions/` and the named workflow; on GitLab the configuration file and every `include: local` file it names at the base, followed through included files, with globs matched against new files too; plus any `protect` paths. Remote, template, project and component includes are outside the repository and are not checked.

The evidence records the identity of the result under `provenance`: provider, host, repository, workflow, the workflow file's blob, event, run (pipeline) ID, attempt, job ID, conclusion, completion time, URL and a digest of the service's answer. `aep evidence verify <id>` asks the service again and reports `changed` when a later run superseded it, a retry failed, or the record was edited. `aep release promote` asks again for every member's provenance evidence and refuses to promote when CI no longer confirms it; the rest of gate evaluation stays offline.

Set `require_provenance_for = ["ci"]` under `[policy]` to stop counting evidence for that environment unless it carries provenance. `aep check` warns when no check could produce it.

GitLab merged results pipelines (which test a different commit), child and downstream pipelines are not supported; a job in them is not found.

For any other service, use `provider = "command"` with `verifier = ["sh", "scripts/ci/verify.sh"]`. AEP runs the verifier from the integration checkout, never the candidate's worktree, with `AEP_STORY`, `AEP_ATTEMPT`, `AEP_HEAD`, `AEP_FINGERPRINT` and `AEP_CHECK` in its environment. It must print exactly one JSON object with `provider`, `repository`, `run_id`, `head_sha` and `conclusion`, and may add `run_attempt`, `job`, `job_id`, `url`, `completed_at` and `event`; other keys are refused. `head_sha` must equal `AEP_HEAD`, and only `conclusion = "success"` passes. Such evidence is marked `assurance = "project-verifier"`, because AEP trusts the script's answer rather than asking the service itself.

Ordinary check commands receive the same `AEP_*` variables, which remains useful for checks that confirm other external results, such as a deployment.

Provenance makes a false record detectable, not impossible: anyone who can write to the repository can still write a passing record by hand, and `aep evidence verify` is how a reviewer finds out.
