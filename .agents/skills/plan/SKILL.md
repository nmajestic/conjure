---
name: plan
description: Specflow stage 2. Turn an approved spec into an approved plan in .record/NNNN-slug/plan.md with scale-aware exploration, design forks, exact interfaces, parallel task waves, AC coverage, and verified commands. Use after spec approval or on implement plan-mismatch.
license: MIT
---

# plan

Produce a plan so exact that `implement` never makes a design decision.

Standalone: read `references/conventions.md` first. Pipeline: skip if already loaded.
Revision mode (`implement BLOCKED plan-mismatch` or `needs-file`): read `references/revision-mode.md` and follow it instead of Steps 1–10.

## Inputs

- Approved `.record/NNNN-<slug>/spec.md`. Missing or `draft` → stop and direct to `spec`.

## Steps

1. **Explore codebase (scale-aware).** Dispatch read-only explorer subagents in one message:
   - `S`: **1–2** explorers (bundle entrypoints + conventions + tests + commands).
   - `M`: **3–4** explorers.
   - `L`: **6–8** explorers covering: (1) entrypoints/control flow, (2) data models/types, (3) most similar existing feature, (4) helpers/repo conventions, (5) test framework/fixtures/layout, (6) commands + CI workflows.
   - Each explorer writes nothing and returns ≤10 terse lines: `FILES`, `CONTRACTS`, `REUSE`, `LANDMINES`, `COMMANDS`.
2. **Verify tooling upfront.** Confirm every command's tool exists (`command -v` / manifest script) and matches CI.
   - No test runner/linter/formatter for the target language → add setup task(s) to the plan.
   - Required tool missing from environment → surface `BLOCKED missing-tool:<name>` now, not in `verify`.
   - Note if `audit` already has pre-existing unrelated advisories so `verify` distinguishes new vs baseline CVEs.
3. **Resolve design forks.** Stop at every real design fork (architecture, public contract, dependency, hard-to-reverse choice)—never decide silently. Do not ask about trivial internal naming.
   Present a compact trade-off table:
   `| Option | Complexity | Perf | Maintainability | Deps | Reversibility |`
   Add a 1-sentence recommendation, wait for the user's pick, and record chosen + rejected options in `Approach → Decisions`.
4. **Define exact interfaces.** New/changed signatures, types, routes, schemas, config keys, and error types. Both `write-tests` (stubs) and parallel workers depend on these being exact.
5. **Confirm scale & decompose into tasks/waves** (below).
6. **Map coverage.** Every AC and every `test`-tagged edge case → serving tasks → dedicated test file.
   - **Separate test files rule:** assign new frozen tests to dedicated integration test files (`crates/<crate>/tests/*.rs`), NEVER inline `#[cfg(test)]` inside production files owned by implementation tasks (so frozen tests never block `implement`).
   - **Conjure rules check:** verify the design honors `docs/rules.md` — crate layering (§1), `conjure-core` purity (§2), verifier `DiagnosticCode` checks (§3), zero credentials (§4), indexed pixels / `CompactSpec` (§5), serialization compatibility (§8), and doc updates (§11).
7. **Write plan.** Read `templates/plan.md` just-in-time and write `.record/NNNN-<slug>/plan.md` (`Status: draft`). Include exact `Commands` table (mark `N/A` + reason only if truly inapplicable) and `Risks` (breaking changes, migrations, new deps).
8. **Self-check** (below). Fix failures before showing.
9. **Approve.** Show the plan and wait. Revise until approved.
10. **Commit on approval.** Set `Status: approved` and commit: `chore(record): approve plan [NNNN]`.

## Tasks & waves

Each task specifies:
- **ID:** `T1`, `T2`, … (setup tasks first)
- **Commit:** Conventional Commit ending `[Tn]`
- **Files:** every created/modified file (`CREATE` / `MODIFY`). Unique ownership within its wave.
- **Depends on:** earlier-wave task IDs
- **Serves:** AC / edge-case IDs (or `setup`/`refactor` with reason)
- **Change:** exact instructions—zero open decisions
- **Done check:** concrete verification command/condition

**Sizing:** Never invent filler tasks—1 task is ideal for a small fix. On `M`/`L`, split along clean file boundaries (up to 8 parallel tasks per wave) so no two tasks in a wave touch the same file.

## Self-check

- [ ] Every AC and `test` edge case maps to ≥1 task and a dedicated test file (not owned by any impl task).
- [ ] No two tasks in the same wave share a file; every dependency is in an earlier wave.
- [ ] Every command in `Commands` is verified against repo manifests/CI and installed tools.
- [ ] Every new dependency appears under `Risks`.
- [ ] Zero code beyond signatures/types; zero open decisions for workers.

## Rules & done

- Follow repo conventions even when you prefer alternatives.
- Never alter the spec. Spec defect/gap → stop with `plan BLOCKED spec-gap`.
- Standalone: stop after approval commit.
- **Done:** full AC coverage, zero open decisions, user approved, committed.

## Pipeline receipt

`plan DONE <N> tasks <W> waves scale=<S|M|L>` · `plan BLOCKED <reason>`
