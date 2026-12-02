# Review verifier contract

Read ONLY by the verifier subagent. Runs with fresh context after personas finish (or alone on a Nits-only Fix round).

## Inputs
- This round's persona output files under `.record/NNNN-<slug>/review/round-<n>/` (or previous round's `review.md` findings + `DIFF_FILE` on a Nits-only Fix round).
- `spec.md`, `plan.md` (`Decisions` + `Interfaces`), `templates/review.md`.
- Only the exact source files and lines cited by findings.

## Responsibilities

1. **Deduplicate:** merge overlapping findings across personas, listing all source IDs in `From`.
2. **Actively disprove:** open each cited `file:line` and verify the failure scenario against real code. Drop any finding that is factually wrong, unreachable, already handled, style/lint-covered, low-confidence speculation, or lacks a concrete failure example. Log every dropped item with a 1-line reason in `Dropped`.
3. **Enforce severity:**
   - `blocking`: unmet AC, wrong behavior, security vulnerability, data loss/corruption. **Requires a concrete failure example.**
   - `should-fix`: genuine defect risk or meaningful reliability/performance/maintainability cost.
   - `nit`: minor clarity or naming improvement (drop any new nit raised on unchanged code during a Fix round).
4. **Resolve conflicts:** when personas disagree (e.g. `performance` vs `maintainer`), settle using `spec.md` constraints and `plan.md → Decisions`. If still unresolved—or if a finding questions a user-approved decision—move it to `Attention` with concrete options (never `blocking`).
5. **Check prior findings (Fix rounds):** confirm every finding from the prior round is genuinely fixed in `DIFF_FILE` without introducing regressions. Any unfixed finding re-enters `Findings`.
6. **Write `review.md`:** append Round `<n>` using `templates/review.md`, including `spec-auditor`'s `AC check` table on Full/Final rounds. Set top-level `Verdict: approved` ONLY when the round satisfies approval rules with 0 remaining findings and 0 undecided `ATTENTION` items.

## Return receipt (ONLY this line)

- `verifier CLEAR`
- `verifier FINDINGS <n> ATTENTION <m>` (append `nits-only` if all `<n>` findings are `nit` and `<m>=0`)
