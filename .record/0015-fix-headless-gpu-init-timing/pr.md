# fix(app): exclude cold gpu init from headless frame-loop timing bound

https://github.com/nmajestic/conjure/actions/runs/47315999412

## Summary
Fixes spurious CI failures in `conjure-app` headless tests (`cancel_aborts_a_slow_model`) caused by cold software-Vulkan (`llvmpipe`) initialization exceeding the 10-second wall-clock timer before frame 0. Introduces a test-only `FrameTimer` and `check_frame_loop_bound` helper in `crates/conjure-app/tests/support/mod.rs` and updates both `app.rs` and `starter_and_offline.rs` to measure the 10-second bound from the first polled frame instead of before GPU initialization.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | 10 s bound excludes cold GPU init before frame 0 and passes when frame loop < 10 s | `frame_timer_excludes_gpu_init_and_rejects_stalled_loop`, `cancel_aborts_a_slow_model` | pass |
| AC-2 | Frame loop stalling ≥ 10 s after frame 0 still fails with actionable duration error | `frame_timer_excludes_gpu_init_and_rejects_stalled_loop` | pass |
| AC-3 | Full workspace test suite passes unchanged | `cargo test --workspace` | pass |

## Checks
All automated checks passed on `b5aa67d`: tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), build (`cargo build --workspace`), skills (`bash scripts/check-skills.sh`), and Specflow rule checks. `type-check` is covered by clippy/build; `audit` skipped locally (`cargo-audit` not installed; zero new dependencies).

## Review
1 round across 7 applicable personas (`consumer` skipped for test-only change). Fixed before PR: 0 blocking, 0 should-fix, 0 nits.

## Follow-ups
- None.

## Record
`.record/0015-fix-headless-gpu-init-timing/`
