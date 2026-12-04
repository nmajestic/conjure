# Tests: Exclude cold GPU initialization from headless UI test frame-loop timing bound

- **Run:** 0015-fix-headless-gpu-init-timing
- **Frozen test commit:** 3e3aa01
- **Frozen test files:** crates/conjure-app/tests/headless_timing.rs
- **Budget:** 2 / 4
- **Baseline:** existing suite PASS

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1, AC-2 | `frame_timer_excludes_gpu_init_and_rejects_stalled_loop` | `crates/conjure-app/tests/headless_timing.rs` | Timer starts before GPU init or fails to reject stalled ≥10 s frame loop | `todo!()` in `FrameTimer::mark_frame_at` |
| E-2 | `frame_timer_resets_between_consecutive_runs` | `crates/conjure-app/tests/headless_timing.rs` | Earlier run's first-frame timestamp pollutes subsequent `run_headless` calls | `todo!()` in `FrameTimer::reset` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-app/tests/support/mod.rs` | `FrameTimer::{new, reset, mark_frame_at, mark_frame, elapsed_since_first_frame}`, `check_frame_loop_bound` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
