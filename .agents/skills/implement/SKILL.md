---
name: implement
description: Specflow stage 4. Execute an approved plan wave by wave (direct for 1-task waves, parallel worktrees for multi-task waves, 1 commit per task) until frozen failing tests pass, or apply fixes from verify/review/CI. Use after write-tests.
license: MIT
---

# implement

Execute the approved plan until all frozen tests pass without making design decisions. The orchestrator schedules workers and reads receipts—never source code or diffs.

Standalone: read `references/conventions.md` first. Pipeline: skip if already loaded.
**Redo** or **Rebase** mode: read `references/recovery-modes.md` just-in-time.

## Modes & inputs

- **Build:** execute `plan.md` waves using `tests.md` (frozen files) and `spec.md`.
- **Fix:** apply specific failing checks/findings (`ID` + file/log paths) from `verify`, `review`, or CI. Fix ONLY what was reported.
- **Redo / Rebase:** see `references/recovery-modes.md`.

## Preflight

1. Confirm on the run branch (never the default branch).
2. Clean leftover worktrees from any interrupted run: `bash .agents/skills/implement/scripts/worktree.sh cleanup <NNNN>`.
3. Tasks already `DONE` in `implementation.md` stay done.

## Build mode

For each wave in `plan.md`:

1. **Choose workspace strategy:**
   - **1-task wave:** run the single worker **directly on the run branch** (no worktree overhead, warm build/dep cache, no cherry-pick).
   - **Multi-task wave (2–8 tasks):** orchestrator pre-creates all worktrees sequentially BEFORE dispatching workers (avoids `.git/index.lock` races):
     `bash .agents/skills/implement/scripts/worktree.sh create <NNNN> <task-id>` (add `--no-link-deps` if the task modifies dependencies; always pass `CARGO_TARGET_DIR="<repo-root>/target"` so workers share compiled Rust/Rune artifacts instead of cold-rebuilding).
2. **Dispatch workers** (up to 8 in one message; queue overflow). Give each worker ONLY: its task block from `plan.md`, `Interfaces`, `Context` (conventions/reuse/landmines), served ACs, commands, frozen test file list, and its working directory.
3. **Worker contract:**
   - Edit ONLY files its task owns; needing another file → `BLOCKED needs-file:<path>`.
   - NEVER edit frozen test files in `tests.md`; needing to → `BLOCKED needs-test-change`.
   - Implement, then compile/type-check and run related tests (AC tests must pass once all tasks serving that AC are complete; otherwise must compile and keep existing tests green).
   - **Anti-thrashing:** log hypotheses in `<git-common-dir>/specflow/notes/NNNN/<task>.md`; never repeat a failed attempt. If **3 distinct hypotheses** fail without progress, stop with `BLOCKED plan-mismatch: <why>`, `spec-gap`, or `stuck: <why>` rather than looping.
   - If the plan doesn't fit (wrong signature, missing dep), stop immediately with `BLOCKED plan-mismatch: <why>`—never improvise.
   - Commit once with the plan's commit message and return ONLY: `<ID> DONE <sha>` or `<ID> BLOCKED <reason>: <detail>`.
4. **Integrate wave:**
   - **1-task wave:** already committed on run branch; skip quick-check if worker verified build + tests cleanly.
   - **Multi-task wave:** cherry-pick `DONE` commits onto the run branch in task-ID order. On conflict: `git cherry-pick --abort`, record `<ID> CONFLICT`, and rerun that task from new HEAD. Run `bash .agents/skills/implement/scripts/worktree.sh cleanup <NNNN>`. Run 1 quick build/type-check subagent (`build PASS` / `build FAIL <n> errors`); any failure becomes a Fix task before the next wave.
5. Update `implementation.md` (read `templates/implementation.md` on first write).

After the final wave: if not already run on the final commit, run the full test suite via 1 subagent. Trace any failing new test through `plan.md → Coverage` to fix tasks and repeat until all tests pass.

## Fix mode

1. Group reported items by file so no two fix tasks share a file; assign next monotonic IDs `F1`, `F2`, … (never reused in a run).
2. Dispatch workers using the same 1-task-direct / multi-task-worktree strategy. Pass ONLY the assigned items, target file paths, relevant log/finding excerpt, and repo conventions.
3. Commit with matching Conventional Commit type ending `[Fn]` (e.g. `fix(cart): handle empty list [F3]`).
4. Integrate and verify tests pass. If a fix needs a plan or frozen-test change, return `BLOCKED`.

## Blocked handling

Let remaining in-flight workers finish, merge `DONE` tasks, clean up worktrees, then hand back:

| Reason | Route |
|---|---|
| `plan-mismatch` / `needs-file:<path>` | `plan` (revision mode) → user re-approves → `implement` Redo |
| `spec-gap` | `spec` |
| `needs-test-change` | Wait for user approval (`write-tests` policy), then continue |
| `missing-tool:<name>` | Wait for user to install tool |
| `stuck` | Wait for user decision with worker hypothesis notes |

## Worker code rules

- Zero scope creep: no unplanned refactors or drive-by fixes (log out-of-scope ideas in notes for `implementation.md → Follow-ups`).
- Zero dependencies beyond `plan.md → Risks`. Small mechanical adjustments inside owned files (private helper, import) are fine—note in receipt/notes.
- Follow `plan.md → Context` conventions and `docs/rules.md` (in `conjure-core`: no I/O, no `unwrap`/`expect`/`panic!` outside tests, no hidden randomness; across all crates: zero credentials/API keys, no LLM frameworks, no business logic in shells). Comments explain *why*, never *what*. No debug prints, commented-out code, or stray `TODO`/`FIXME`.

## Done & pipeline receipt

**Done:** all tasks/fixes `DONE` and merged, full test suite green, `implementation.md` committed (`chore(record): implementation log [NNNN]`).

`implement DONE <n> commits` · `implement BLOCKED <task> <reason>`
