---
name: verify
description: Specflow stage 5. Run all automated checks in parallel via a single deterministic runner (tests with flaky retry, lint with warnings-as-errors, format, type-check, build, audit, and pipeline rule checks) and write verify.md without modifying code. Use after implement or to verify a branch.
license: MIT
---

# verify

Deterministic pass/fail gate. Zero opinions, zero edits—never fix, auto-format, or modify repo files (writes only `.record/NNNN-<slug>/verify.md`).

Standalone: read `references/conventions.md` first. Pipeline: skip if already loaded.

## Inputs

- `plan.md`: `Commands` table (plus `Risks` for allowed new deps, and any CI checks missing from the table—run those too and note them).
- `tests.md`: `Frozen test commit`, `Frozen test files`, `Budget`, and `Approved test changes`.
- `spec.md`: ACs and `test` edge cases (for `ac-tests`).

## Steps

1. **Run all checks in 1 parallel shell execution** using `.agents/skills/verify/scripts/run-checks.sh` (do NOT spawn separate LLM subagents per check):
   ```bash
   bash .agents/skills/verify/scripts/run-checks.sh \
     --run <NNNN> --round <n> \
     --frozen-commit <hash> \
     --frozen-files "<csv from tests.md>" \
     --approved-files "<csv from tests.md Approved test changes>" \
     --check tests="cargo test --workspace" \
     --check lint="cargo clippy --workspace --all-targets -- -D warnings" \
     --check format="cargo fmt --all -- --check" \
     --skip type-check="covered by clippy and build" \
     --check build="cargo build --workspace" \
     --check audit="cargo audit" \
     [--check skills="bash scripts/check-skills.sh"]
   ```
   Include `--check skills="bash scripts/check-skills.sh"` whenever `.agents/`, `.claude/`, `.opencode/`, `scripts/`, or `AGENTS.md` changed (use exact commands from `plan.md → Commands` if different). The script runs all code checks concurrently in OS background processes, retries `tests` once on failure to detect `FLAKY`, executes deterministic rule checks (`clean-tree`, `frozen-tests`, `deps`, `hygiene`, `secrets`), writes full logs to `<git-common-dir>/specflow/logs/NNNN/verify-r<n>-<check>.log`, and prints one-line receipts.
   *(Fallback if script cannot run: dispatch 1 subagent running the same commands in parallel via `&` + `wait`.)*

2. **Finish rule checks (fast, inline from receipts + `tests.md`):**
   - `ac-tests`: confirm every AC and `test` edge case in `spec.md` has a passing test in `tests.md` (for `refactor`/`chore`/`docs` with 0 new tests, `tests PASS` satisfies this).
   - `test-budget`: confirm `tests.md` count ≤ budget unless approved.
   - `deps`: if script emitted `deps CHECK`, inspect the `deps` log and verify every added dependency is listed in `plan.md → Risks`; unlisted dep → `deps FAIL`.
   - `hygiene`: if script emitted `hygiene FAIL`, inspect the `hygiene` log—ignore clear false positives inside test-fixture strings, fail any real debug print / commented-out code / new `TODO`/`FIXME`.
   - `audit`: if `audit FAIL` AND `deps PASS` AND `plan.md` recorded the exact same pre-existing advisories, note `audit PASS (pre-existing advisories only, no dep changes)` instead of looping infinitely.

3. **Record & commit.** Read `templates/verify.md` just-in-time, append Round `<n>` to `.record/NNNN-<slug>/verify.md` (every check, command, status, excerpt), and commit:
   `chore(record): verify round <n> [NNNN]`

4. **Hand back:**
   - Any `BLOCKED missing-tool:<name>` → `verify BLOCKED missing-tool:<name>`.
   - All `PASS` (or `SKIPPED` per `plan.md`) → `verify PASS round <n>`.
   - Otherwise → `verify FAIL round <n>: <failing checks>` with log paths for `implement` Fix mode.

## Rules

- Report real error excerpts, never guessed causes. Never mark an unrun check `PASS`.
- Same commands, same order every round. Lint always fails on warnings.
- Standalone: report and stop.

## Pipeline receipt

`verify PASS round <n>` · `verify FAIL round <n>: <check>, <check>` · `verify BLOCKED missing-tool:<name>`
