# Spec: Exclude cold GPU initialization from headless UI test frame-loop timing bound

- **Run:** 0015-fix-headless-gpu-init-timing
- **Type:** fix
- **Scale:** S
- **Issue:** https://github.com/nmajestic/conjure/actions/runs/47315999412
- **Status:** approved

## Problem
GitHub Actions CI run `47315999412` on `main` failed in `conjure-app` (`cancel_aborts_a_slow_model`) with `the headless run took 15.463636819s, over the 10 s bound`. Rune's diagnostic output shows the 75-frame animation/cancel run itself completed in `3.94 s`, while cold software Vulkan (`llvmpipe`) initialization before frame 0 took `11.51 s` (`gpu init 11514.7 ms`). Both headless test harnesses in `conjure-app` (`app.rs` and `starter_and_offline.rs`) currently start their 10-second wall-clock timer before headless GPU initialization begins, causing spurious CI failures whenever software Vulkan shader compilation is slow on a loaded runner.

## Reproduction
1. Run `cargo test --workspace` on a CPU-only Linux runner using Mesa `llvmpipe` (as in GitHub Actions `ci/test`, run `47315999412`).
2. Observe `cancel_aborts_a_slow_model` initialize software Vulkan in `11.51 s` and complete its 75 frames in `3.94 s`.
- **Expected:** Test passes because the 75-frame cancel sequence finishes in `3.94 s` (`< 10 s`), well under the 30 s slow-model stub sleep.
- **Actual:** Test panics with `the headless run took 15.463636819s, over the 10 s bound`.

## Scope & Behavior
1. Measure the 10-second headless execution bound starting from the first rendered/polled frame (after GPU initialization completes) rather than before GPU initialization, in both headless test harnesses that enforce the 10-second bound (`app.rs` and `starter_and_offline.rs`).
2. Preserve all existing behavioral assertions (the slow 30-second model stub must still be aborted promptly within 10 seconds of frame 0, discovery must still remain non-blocking within 10 seconds of frame 0, and every frame trace assertion remains intact).

## Non-goals
- Removing the 10-second frame-loop bound or weakening cancel/non-blocking assertions.
- Changing production `conjure-app` code or CI workflow configuration.
- Part 7 roadmap features (`animations-autotiles-and-consistency-wall`, which will proceed as Run `0016` once CI on `main` is green).

## Acceptance criteria
- **AC-1:** Given a headless `conjure-app` test run (including `cancel_aborts_a_slow_model` and `starter_and_offline` discovery runs) where cold software-Vulkan GPU initialization takes >10 s before frame 0 while the frame loop completes in <10 s, when the headless test runs, then the 10-second timing bound measures only elapsed time from the first polled frame to completion and passes.
- **AC-2:** Given a headless frame loop that actually stalls or blocks for ≥10 s after frame 0 (e.g. a regression where cancel fails to abort a 30 s stub), when the headless test runs, then the 10-second frame-loop timing assertion still fails with an actionable duration message.
- **AC-3:** Given the full workspace test suite, when `cargo test --workspace` runs, then all existing tests pass unchanged.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Headless run exits with zero polled frames | Assertion `"the poll recorder saw no frames"` still fails cleanly without panicking on missing start timestamp | no test |
| E-2 | Consecutive `run_headless` invocations in the same process | The first-frame timestamp resets before every run so earlier runs never pollute later runs' elapsed time | test |

## Constraints
- Test-only change; zero production code changes and zero new dependencies.
- Preserve all existing assertions in `crates/conjure-app/tests/app.rs` and `crates/conjure-app/tests/starter_and_offline.rs`.

## Split
Not split (Scale `S` hotfix before Part 7 / Run `0016`).

## Open questions
None.
