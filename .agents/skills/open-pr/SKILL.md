---
name: open-pr
description: Specflow stage 7. Once verify passes and review is approved, rebase onto the default branch, push, open or update a ready-for-review pull request from the run record, and watch CI. Use at the end of a Specflow run.
license: MIT
---

# open-pr

Publish verified, approved work as a self-contained pull request and see it through CI. No approval pause—if all gates hold, publish.

Standalone: read `references/conventions.md` first. Pipeline: skip if already loaded.

## Preconditions (all required, else stop)

- `verify.md`: latest round is `PASS`.
- `review.md`: `Verdict: approved`.
- Zero code changes since verified/reviewed commit: `git diff <reviewed-sha> HEAD -- . ':!.record'` is empty.
- Zero undecided `ATTENTION` items.
- `gh auth status` succeeds (otherwise `open-pr BLOCKED missing-tool:gh`).

## Steps

1. **Check preconditions.**
2. **Rebase onto default branch:** `git fetch origin` and `git rebase origin/<default>`.
   - Up to date → continue.
   - Rebased cleanly with new upstream commits → hand back `open-pr FAIL rebased` (`verify` + Final `review` run on rebased code, then `open-pr` retries).
   - Conflicts → `git rebase --abort` and return `open-pr BLOCKED merge-conflict` (`implement` Rebase mode handles it).
3. **Write PR description.** Read `templates/pr.md` just-in-time and write `.record/NNNN-<slug>/pr.md` (clean, factual PR body ONLY—no placeholder metadata footer) using `spec.md`, `tests.md`, `verify.md`, `review.md`, and `implementation.md → Follow-ups`. Commit:
   `chore(record): pull request description [NNNN]`
   *(In pipeline mode, also update `status.md` in the same commit to avoid extra commits.)*
4. **Push:** `git push -u origin <branch>` (use `--force-with-lease` ONLY if previously pushed and rebased on the run's own branch).
5. **Open or update PR (never draft):**
   - Check if a PR already exists for this branch: `gh pr view --json number,url 2>/dev/null`.
   - **No PR yet:** `gh pr create --base <default> --title "<type>(<scope>): <summary>" --body-file .record/NNNN-<slug>/pr.md`. Include `Closes #<n>` for GitHub issues or tracker URL otherwise.
   - **PR already exists (CI retry round):** `gh pr edit <number> --body-file .record/NNNN-<slug>/pr.md`.
   - Store PR URL in `<git-common-dir>/specflow/active` (do NOT push a post-PR commit that would re-trigger CI).
6. **Watch CI** (1 subagent or command): `gh pr checks <number> --watch`.
   - `ci PASS` or `ci SKIPPED no checks` → return `open-pr DONE <url>`. **Never push another commit after CI passes** (would invalidate green CI on PR HEAD).
   - `ci FAIL <jobs>` → save `gh run view <run-id> --log-failed` to `<git-common-dir>/specflow/logs/NNNN/ci-r<round>-<job>.log`, return `open-pr FAIL ci round <n>: <jobs>` with short excerpts.
   - **Safeguard:** 3 consecutive failing CI rounds → stop and wait for user.

## Rules & pipeline receipt

- Never merge the PR. Never force-push shared branches. Facts only—no hype.
- Standalone: open/update PR, watch CI once, report, stop.

`open-pr DONE <url>` · `open-pr FAIL rebased` · `open-pr FAIL ci round <n>: <jobs>` · `open-pr BLOCKED <reason>`
