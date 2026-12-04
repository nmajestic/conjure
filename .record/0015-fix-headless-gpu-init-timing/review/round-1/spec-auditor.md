CLEAR

## AC check

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-app/tests/support/mod.rs:175-197`, `crates/conjure-app/tests/app.rs:267,312,318-323`, `crates/conjure-app/tests/starter_and_offline.rs:138,185,191-196`; `crates/conjure-app/tests/headless_timing.rs:58-70` (`frame_timer_excludes_gpu_init_and_rejects_stalled_loop`) |
| AC-2 | Yes | `crates/conjure-app/tests/support/mod.rs:201-213`, `crates/conjure-app/tests/app.rs:318-323`, `crates/conjure-app/tests/starter_and_offline.rs:191-196`; `crates/conjure-app/tests/headless_timing.rs:71-80` (`frame_timer_excludes_gpu_init_and_rejects_stalled_loop`) |
| AC-3 | Yes | Test-only diff in `crates/conjure-app/tests/`; existing assertions in `app.rs` and `starter_and_offline.rs` preserved |
| E-2 | Yes | `crates/conjure-app/tests/app.rs:312`, `crates/conjure-app/tests/starter_and_offline.rs:185`; `crates/conjure-app/tests/headless_timing.rs:83-105` (`frame_timer_resets_between_consecutive_runs`) |
