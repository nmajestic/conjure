---
name: write-tests
description: Specflow stage 3. Write a minimal, intentional set of failing tests directly from an approved spec's acceptance criteria before implementation, and commit them as frozen tests. Use after plan approval.
license: MIT
---

# write-tests

Turn acceptance criteria into failing tests independent of the plan's implementation strategy, so a flawed plan cannot produce tests that agree with it.

Standalone: read `references/conventions.md` first. Pipeline: skip if already loaded.

## Strict input firewall

Pass test-writer subagents ONLY:
- `spec.md` (approved): ACs and `test`-tagged edge cases.
- From `plan.md` (approved), **ONLY**: `Context` test conventions, `Interfaces`, `Coverage` test file paths, and `Commands` test command.
- **NEVER** pass `plan.md`'s `Approach`, `Tasks`, or `Waves`.

## Test quality rules

- **1 test per AC** by default (2 only if AC contains two distinct behaviors). Edge cases ONLY if tagged `test` in `spec.md`.
- **Budget:** `new tests ≤ count(ACs) + count(test edge cases)`. Exceeding requires user approval.
- **Bug-first:** every test names the realistic bug it catches in `tests.md`; if none comes to mind, cut it.
- **Behavior over internals:** assert through public interfaces; never test compiler/type guarantees or trivial getters/setters.
- **No tautologies:** fake ONLY external boundaries (in-process `httpmock` server, stub `opencode` binary, temp project dirs)—never mock the code under test, never hit a real model or network, and never assert only "no error".
- **Deterministic:** no real network, no sleeps, fixed seeds/clocks. Every new `DiagnosticCode` must have a failing test that triggers it; `conjure-app` UI tests run headlessly through Rune.
- **Separate files:** place frozen tests in dedicated files (`crates/<crate>/tests/*.rs`) and verify no frozen test file appears in any `plan.md` task's `Files` list (if it does, return `BLOCKED plan-mismatch: test file overlaps impl task`).

By change type:
- `feat`: full rules above.
- `fix`: regression test matching `spec.md` reproduction steps and failing for that exact reason.
- `refactor` / `chore` / `docs`: 0 new tests allowed if ACs only preserve existing behavior; run existing suite to record passing baseline. Add tests only for explicitly named uncovered at-risk ACs.

## Steps

1. **Dispatch (scale-aware, fresh context):**
   - **`S` (1 test file):** dispatch **1** isolated subagent to create any needed bare stubs (matching `Interfaces`, body = `todo!()` / `NotImplementedError` / `throw new Error("not implemented")`), write the test file, run the test command, and return `<file> DONE <n> tests` + per-test failure receipts (`<test> FAIL <reason>` / `<test> PASS`) + `existing PASS|FAIL <n>`.
   - **`M`/`L` (multiple test files):**
     a. If tests won't compile/import without new symbols, dispatch 1 stub subagent (`stubs DONE <n> files` or `stubs SKIPPED`).
     b. Dispatch 1 writer subagent per test file in parallel (up to 8 in one message). Each writes only its file and returns `<file> DONE <n> tests`.
     c. Dispatch 1 runner subagent to run the test command and return per-test receipts + `existing PASS|FAIL <n>`.
2. **Validate failure quality:**
   - **Good red:** assertion failure or unimplemented stub error on the target behavior.
   - **Bad red:** syntax error, wrong import, missing fixture → fix test and rerun.
   - **Already passing:** test is too weak (strengthen it) or behavior already exists (`BLOCKED spec-gap`).
   - **Existing suite broken:** fix stubs until existing tests pass.
3. **Commit & record.**
   a. Commit tests and stubs first, before any implementation:
      `test(<scope>): add failing tests for <slug> [NNNN]`
   b. Capture that commit's SHA (`git rev-parse --short HEAD`).
   c. Read `templates/tests.md` just-in-time, write `.record/NNNN-<slug>/tests.md` with that exact `Frozen test commit` SHA and frozen test file list, and commit:
      `chore(record): record frozen tests [NNNN]`
   Stubs are **not** frozen; `implement` fills them in.

## Frozen test policy

Once committed, modifying any frozen test file requires explicit user approval (show test, proposed change, reason) and an entry in `tests.md → Approved test changes`. `verify` fails unapproved edits. No approval pause otherwise—summarize briefly and continue.

## Pipeline receipt

`write-tests DONE <n> tests <hash>` · `write-tests BLOCKED <reason>`
