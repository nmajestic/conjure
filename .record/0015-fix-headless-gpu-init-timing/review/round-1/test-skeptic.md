# Review: test-skeptic (Round 1)

- **Run:** 0015-fix-headless-gpu-init-timing
- **Result:** CLEAR

## Summary
- `crates/conjure-app/tests/headless_timing.rs` adds 2 deterministic unit tests (`frame_timer_excludes_gpu_init_and_rejects_stalled_loop` and `frame_timer_resets_between_consecutive_runs`), within the 2 / 4 budget.
- Both tests use deterministic `Instant` arithmetic (no wall-clock sleep or non-determinism) and make exact assertions on `elapsed_since_first_frame` and `check_frame_loop_bound` (including error message contents `"11"` and `"10 s"`).
- `crates/conjure-app/tests/app.rs` and `crates/conjure-app/tests/starter_and_offline.rs` are updated to reset `FRAME_TIMER` before `headless(...)`, mark frames in `record(...)`, and assert `check_frame_loop_bound(...)` after the run.
- No findings.
