# Pipeline lifecycle: Resume, Cancel, and Split ideas

Read only when handling `resume`, `cancel`, or a multi-part split spec.

## Resume

1. Read `<git-common-dir>/specflow/active` to locate the run folder and branch. If missing, check if currently on a run branch with `.record/NNNN-*/status.md`.
2. Switch to the run branch (`git checkout <branch>`) and read `status.md`.
3. Clean any interrupted worktrees: `git worktree list` / remove `specflow-wt/NNNN/*` and `git worktree prune`. (`implement` rebuilds unfinished tasks cleanly; tasks already `DONE` stay done.)
4. If `State` is `WAITING`, re-present the exact pending question/decision and wait.
5. Otherwise resume from the current stage in the routing table.

## Cancel

1. Remove any run worktrees and delete temporary `specflow-wt/NNNN/*` branches, then run `git worktree prune`.
2. Set `status.md` `State: CANCELLED` and commit on the run branch: `chore(record): cancel run [NNNN]`.
3. Delete `<git-common-dir>/specflow/active` and switch back to the default branch.
4. Keep the run branch and `.record/` history intact (never delete the user's branch).

## Split ideas (multi-part specs)

When `spec.md → Split` defines ordered parts, each part runs as its own independent run and PR:

1. Run part 1 all the way to `open-pr DONE <url>`.
2. Set `status.md` to `WAITING`: `"Merge part 1 (<url>), then reply 'continue' for part 2."`
3. When the user replies `"continue"`, verify part 1 merged: `gh pr view <n> --json state`. If not `MERGED`, keep waiting and say why.
4. Pull latest default branch, delete previous `active` marker, and start part `k+1` as a fresh run with `spec` seeded from the split outline.
