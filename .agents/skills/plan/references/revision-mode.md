# Plan revision mode

Use when `implement` returns `BLOCKED plan-mismatch` or `BLOCKED needs-file:<path>`.

## Steps

1. Read ONLY the blocked receipt, the files it names, and `.record/NNNN-<slug>/plan.md`.
2. If the root cause is a missing/wrong requirement in `spec.md`, stop and return `plan BLOCKED spec-gap: <why>`.
3. Otherwise update `plan.md`:
   - Increment `Revision` (`rN`).
   - Add a concise `Changelog` line explaining what changed and why.
   - Update `Interfaces`, `Tasks`, `Waves`, or file ownership cleanly.
   - Mark every already-committed task invalidated by the revision as `REDO`.
4. Run the `plan` Self-check on the updated sections.
5. Present the revision diff to the user and wait for re-approval.
6. On approval, commit: `chore(record): revise plan rN [NNNN]`.
7. Return: `plan DONE rN revised <k> redo`. (`implement` runs Redo mode next.)
