---
name: spec
description: Specflow stage 1. Turn an idea, bug report, or issue into an approved, testable spec with Given/When/Then acceptance criteria in .record/NNNN-slug/spec.md. Use to start any change or spec a feature/fix.
license: MIT
---

# spec

Define **what** changes and **why**—never **how** to build it. Every downstream stage checks against this spec.

Standalone: read `references/conventions.md` first. Pipeline: skip if already loaded.

## Inputs

- User idea, bug report, or request.
- Existing `docs/` pages (`docs/product.md`, `docs/architecture.md`, `docs/rules.md`, `docs/reference/`) as context inputs — never as a substitute for a spec.
- Optional: tracker issue (GitHub, Linear, etc.)—read it and record its URL.
- Optional (pipeline): split outline from an earlier run (part 2+).

## Steps

1. **Preflight.** Verify clean working tree on the latest default branch (already done in pipeline mode).
2. **Classify & size.** Pick change type (`feat`, `fix`, `refactor`, `chore`, `docs`), tentative **Run Scale** (`S`, `M`, `L`), kebab-case `<slug>`, and next `NNNN` across all local/remote refs.
3. **Gather facts (minimal).** Read only facts that avoid asking unnecessary questions (app type, current behavior, bug repro). On `S` scope or clear context, do 1–2 targeted reads inline; otherwise dispatch 1 read-only subagent returning ≤8 fact lines. No design work.
4. **Clarify.** Ask up to **5** behavioral questions together in one message, only where the answer changes observable behavior. Include a concrete recommended default for each so the user can reply `"defaults"`. Skip if unambiguous.
5. **Draft spec.** Read `templates/spec.md` just-in-time and write the draft to `<git-common-dir>/specflow/drafts/NNNN-<slug>-spec.md` with `Status: draft` (keeps the default branch working tree completely clean if cancelled).
6. **Size check.** If >10 ACs, unrelated features, or likely >400 lines of code diff (excluding `.record/`), propose ordered parts (each its own run/PR; part N+1 starts after part N merges). Record parts in `Split` and keep only part 1's criteria here.
7. **Self-check** (below). Fix any failure before presenting.
8. **Approve.** Show the spec and wait (Waiting rules). Revise until approved.
9. **Commit on approval.** Create `<type>/<slug>` from latest default branch, move the approved spec (with `Status: approved`) to `.record/NNNN-<slug>/spec.md`, remove the draft file, and commit: `chore(record): approve spec [NNNN]`.

## Acceptance criteria & edge cases

- Number `AC-1`, `AC-2`, … as concrete **Given / When / Then** observable behaviors (e.g. `Given empty cart, when user checks out, then UI shows "Your cart is empty" and 0 orders are created`). Negative invariants ("must NOT …") are encouraged where risk exists.
- `fix`: record exact reproduction steps + 1 AC stating the fixed behavior for that repro (becomes the regression test).
- `refactor` / `chore` / `docs`: state preserved-behavior ACs (`Given existing suite, when run, then all tests pass unchanged`) plus specific at-risk behaviors.
- **Edge cases:** list empty/invalid inputs, failures, limits. Tag each `test` or `no test`—use `test` only where a realistic bug could hide. `write-tests` covers only `test`-tagged cases.

## Self-check

- [ ] Every AC is Given/When/Then with concrete, observable values—zero vague terms ("gracefully", "fast", "clean").
- [ ] Zero implementation details (files, functions, libraries) unless explicitly mandated by the user as a constraint.
- [ ] `Non-goals` names ≥1 plausible thing intentionally excluded.
- [ ] `Open questions` is empty.

## Rules & done

- Never advance while `Status: draft`. Never design implementation.
- Standalone: stop after approval commit.
- **Done:** user approved, `Open questions` empty, `Status: approved`, committed on `<type>/<slug>`.

## Pipeline receipt

`spec DONE <type>/<slug> scale=<S|M|L>` · `spec BLOCKED <reason>`
