---
name: run-pipeline
description: Orchestrate all 7 Specflow stages end-to-end (spec, plan, write-tests, implement, verify, review, open-pr), stopping only for user decisions, routing failures automatically, and resuming cleanly. Use to build, fix, or change anything end-to-end, or to resume/status/cancel a run.
license: MIT
---

# run-pipeline

Thin orchestrator across all 7 Specflow stages. Every stage runs in pipeline mode and returns a one-line receipt.

Read `references/conventions.md` **once** at pipeline start; instruct stages not to re-read it.
Load each stage skill by plain name only when it is its turn (`spec`, `plan`, `write-tests`, `implement`, `verify`, `review`, `open-pr` — vendored in `.agents/skills/` and linked to `.claude/skills/` and `.opencode/skills/`).
For `resume`, `cancel`, or split specs: read `references/lifecycle.md` just-in-time.

## Commands

- `run-pipeline <idea or issue URL>` — start a new run
- `run-pipeline resume` (or no args when active) — resume active run (`references/lifecycle.md`)
- `run-pipeline status` — print compact summary of `status.md`
- `run-pipeline cancel` — clean up worktrees and cancel run (`references/lifecycle.md`)

## Start

1. **Preflight** (stop with clear reason on failure):
   - Git repo with a remote, clean working tree, on latest pulled default branch.
   - No active run in `<git-common-dir>/specflow/active` (if one exists, offer `resume` or `cancel`).
   - If remote is GitHub (and user did not ask to skip PR): `gh auth status` succeeds; else `BLOCKED missing-tool:gh` now rather than at stage 7.
2. **Run `spec`.** Allocates `.record/NNNN-<slug>/` and creates `<type>/<slug>` on approval.
3. **Initialize state:** write `run=NNNN-<slug>`, `branch=<type>/<slug>`, `scale=<S|M|L>` to `<git-common-dir>/specflow/active`; read `templates/status.md` just-in-time and create `status.md`.
4. **Drive the flow:** `spec → plan → write-tests → implement → verify → review → open-pr`.

## Routing table

Update `status.md` after every stage (piggyback on the stage's record commit when convenient; otherwise commit `chore(record): status [NNNN]`).

| Receipt | Next action |
|---|---|
| `spec DONE` | `plan` |
| `plan DONE` | `write-tests` |
| `plan BLOCKED spec-gap` | `spec` (revise) → `plan` (user re-approves both) |
| `write-tests DONE` | `implement` (Build) |
| `implement DONE` | `verify` |
| `implement BLOCKED plan-mismatch` / `needs-file` | `plan` (revision) → user re-approves → `implement` (Redo) |
| `implement BLOCKED spec-gap` | `spec` → `plan` → continue |
| `implement BLOCKED needs-test-change` | Wait for user decision → `implement` |
| `implement BLOCKED stuck` | Wait for user decision with worker hypothesis notes |
| any `BLOCKED missing-tool:<name>` | Wait for user install → retry same stage |
| `verify PASS` | `review` (Round 1 Full, or Fix/Final if returning from fixes/rebase) |
| `verify FAIL` (round < 3 in a row) | `implement` (Fix) → `verify` |
| `verify FAIL` 3 rounds in a row | Wait for user (`WAITING safeguard: verify loop`) |
| `review PASS` | `open-pr` |
| `review FINDINGS` (`[nits-only]`) | `implement` (Fix) → `verify` → `review` (Nits-only verifier fast path if flagged, else Fix round) |
| `review WAITING attention` | Wait for user decisions → route approved fixes as findings |
| `review WAITING safeguard` | Wait for user (3 consecutive rounds with findings) |
| `open-pr FAIL rebased` | `verify` → `review` (Final) → `open-pr` |
| `open-pr BLOCKED merge-conflict` | `implement` (Rebase) → `verify` → `review` (Final) → `open-pr` |
| `open-pr FAIL ci round <n>` (< 3 in a row) | `implement` (Fix) → `verify` → `review` (Fix / Final per rules) → `open-pr` |
| CI fails 3 rounds in a row | Wait for user (`WAITING safeguard: CI loop`) |
| `open-pr DONE <url>` | Finish |

## Context hygiene & rules

- **Never** skip a stage or advance past a failed gate or unapproved spec/plan.
- `write-tests` and `review` subagents MUST run with fresh context.
- Stay razor-thin: orchestrator reads receipts and `status.md` only—never source files, diffs, or full logs.
- On long multi-round runs, remind the user they can start a fresh session and run `run-pipeline resume` anytime to reclaim context (all state lives on disk in `status.md` + `.record/`).

## Finish

1. Do **NOT** push an unwatched commit after CI is green (keeps PR HEAD CI green and working tree clean).
2. Remove `<git-common-dir>/specflow/active`.
3. If the spec was split into parts, follow `references/lifecycle.md → Split ideas`.
4. Report the PR URL and a concise 1-paragraph summary: what changed, scale, task/fix counts, review rounds, and CI result.
