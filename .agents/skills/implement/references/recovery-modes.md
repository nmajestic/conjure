# Implement recovery modes

Read only when running **Redo** or **Rebase** mode.

## Redo mode (after approved plan revision)

1. Read the revised `plan.md` and identify all tasks marked `REDO`.
2. In **reverse task order**, revert each `REDO` task's commit on the run branch (never rewrite history):
   `git revert --no-edit <sha>` with summary `revert: <original summary> [Tn]`.
3. Record each reverted task in `implementation.md → Reverted`.
4. Rebuild the `REDO` tasks through standard Build mode against the revised `plan.md`.

## Rebase mode (after `open-pr BLOCKED merge-conflict`)

Run in **1 worker** directly on the run branch (rebases cannot be parallelized):

1. Fetch and rebase onto the latest default branch: `git fetch origin && git rebase origin/<default>`.
2. Resolve conflicts preserving **both** the default branch's changes and this run's planned behavior—never drop either side blindly.
3. Any conflict inside a frozen test file (`tests.md`) requires user approval before resolving (`BLOCKED needs-test-change`).
4. If the default branch broke assumptions the plan relies on, run `git rebase --abort` and return `BLOCKED plan-mismatch: <why>`.
5. Run quick build/test check after rebase completes.
6. Return `rebase DONE <new HEAD>`. (`verify` and a Final `review` round follow before `open-pr` retries.)

## Worktree fallback (if `scripts/worktree.sh` unavailable)

- Location: `../<repo>.specflow-wt/<NNNN>/<task>` (fallback: `${TMPDIR:-/tmp}/specflow-wt/<repo>/<NNNN>/<task>`), branch `specflow-wt/<NNNN>/<task>`.
- Always create worktrees sequentially in the orchestrator before dispatching parallel workers.
- Symlink `node_modules` / `.venv` / `venv` from repo root when the task does not modify dependencies; export `CARGO_TARGET_DIR` to share Rust build artifacts.
- Cleanup: `git worktree remove --force <path>`, `git branch -D specflow-wt/<NNNN>/<task>`, then `git worktree prune`.
