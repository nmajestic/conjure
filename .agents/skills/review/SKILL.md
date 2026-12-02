---
name: review
description: Specflow stage 6. Independent code review by up to 8 fresh-context reviewer personas (smart-routed by diff profile and round type) plus an adversarial verifier that deduplicates, disproves false positives, and grades severity. Use after verify passes.
license: MIT
---

# review

The only judgment stage. Runs only after `verify PASS`. Never modifies code.

Standalone: read `references/conventions.md` first. Pipeline: skip if already loaded.
Load `references/personas.md` when dispatching reviewers. Load `references/verifier.md` ONLY inside the verifier subagent.

## Step 0: Prepare diff once

Run once per round so reviewers share one diff file instead of running `git diff` repeatedly:
```bash
bash .agents/skills/review/scripts/prepare-diff.sh --run <NNNN> --round <n> [--from <last-reviewed-sha>]
```
Omit `--from` for **Full** / **Final** rounds; pass `--from <last-reviewed-sha>` for **Fix** rounds.
*(Fallback if script unavailable: write `git diff <range> -- . ':!.record'` to `<git-common-dir>/specflow/tmp/NNNN/review-r<n>.diff`.)*

## Persona routing (zero wasted reviewers)

Skip inapplicable personas and record `SKIPPED <reason>` in `review.md`:
- `DOCS_ONLY=1` → run ONLY `spec-auditor`, `consumer`, `maintainer` (skip the other 5).
- `HAS_TESTS=0` (e.g. zero-test `refactor`/`chore`/`docs`) → skip `test-skeptic`.
- Pure internal refactor with no public API/CLI/UI/config/doc change → skip `consumer`.

**Fan-out by round & diff size:**
- **Full / Final round:**
  - If `Scale=S` and `DIFF_LINES < 80`: pair applicable personas into up to **4** fresh-context subagents (`[spec-auditor + test-skeptic]`, `[bug-hunter + reliability]`, `[attacker + performance]`, `[maintainer + consumer]`). Each still writes per-persona results and keeps strict lens separation.
  - Otherwise (`M`/`L` or `DIFF_LINES >= 80`): dispatch 1 fresh-context subagent per applicable persona in parallel (up to 8 in one message).
- **Nits-only Fix round** (previous round had 0 `blocking`, 0 `should-fix`, ≥1 `nit`): skip persona dispatch; run **only the verifier** (1 subagent) on the fix diff to confirm all nits are fixed without regressions → `approved` if clear.
- **Standard Fix round:** dispatch ONLY personas that raised findings in the prior round + `bug-hunter` (regression check) + `spec-auditor` (if AC behavior or interfaces changed). **Fix-round rule:** never raise new nits on unchanged code—report only unfixed prior findings or regressions introduced by the fix diff.

## Round sequence

1. **Round 1 = Full.** Clear → `approved`.
2. Findings fixed + `verify PASS` → **Fix** round (or **Nits-only** fast path).
3. Clean Fix round:
   - If the fix resolved `blocking` findings, changed public interfaces, or touched >2 files → run 1 **Final** (Full) round.
   - Otherwise (localized `should-fix` / `nit` fixes verified clean) → `approved`.
4. After a rebase onto the default branch → run 1 **Final** (Full) round directly.
5. **Safeguard:** 3 consecutive rounds with findings → stop and wait (`review WAITING safeguard`). Nothing is dropped; user decides.

## Steps (each round)

1. **Prepare diff** (Step 0).
2. **Dispatch reviewers** in one message. Pass each ONLY: its persona card from `references/personas.md`, the exact file/section paths listed in its card, the pre-computed `DIFF_FILE` path, and output path `.record/NNNN-<slug>/review/round-<n>/<persona>.md`.
   - **Never** pass `implementation.md` or another persona's findings.
   - Return ONLY: `<persona> CLEAR` or `<persona> FINDINGS <count>`.
3. **Verify & record:**
   - **All applicable reviewers `CLEAR`:** read `templates/review.md` just-in-time, copy `spec-auditor`'s `AC check` table into `review.md` (Full/Final rounds) or mark `Previous findings` as fixed (Fix rounds), set Verdict `approved` (or advance to Final if required), and skip verifier.
   - **Any `FINDINGS` (or Nits-only Fix round):** dispatch 1 fresh-context **verifier** subagent instructing it to read `references/verifier.md`, `templates/review.md`, this round's persona files, and only the cited code lines. It deduplicates, attempts to disprove each finding, enforces evidence/severity rules, checks prior findings (Fix rounds), writes Round `<n>` to `review.md`, and returns `verifier FINDINGS <n> ATTENTION <m> [nits-only]` or `verifier CLEAR`.
4. **Commit:** `chore(record): review round <n> [NNNN]`.
5. **Hand back:**
   - `ATTENTION` items → wait for user decision on each (approved change becomes a finding or plan/spec update).
   - Weak-test findings (`test-skeptic`) → require user approval before modifying frozen tests; declined ones are closed as user decisions.
   - Remaining findings → `implement` Fix mode → `verify` → next round.
   - Clear approved round → `review PASS round <n>`.

## Pipeline receipt

`review PASS round <n>` · `review FINDINGS round <n>: <count> [nits-only]` · `review WAITING attention <m>` · `review WAITING safeguard`
