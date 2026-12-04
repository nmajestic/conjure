# Review: Exclude cold GPU initialization from headless UI test frame-loop timing bound

- **Run:** 0015-fix-headless-gpu-init-timing
- **Verdict:** approved

## Round 1 — Full — main..HEAD

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| test-skeptic | CLEAR |
| bug-hunter | CLEAR |
| reliability | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| maintainer | CLEAR |
| consumer | SKIPPED (test-only change with no public API/CLI/UI/config/doc change) |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-app/tests/support/mod.rs` (`FrameTimer::mark_frame_at`, `elapsed_since_first_frame`), `crates/conjure-app/tests/app.rs` (`run_headless`), `crates/conjure-app/tests/starter_and_offline.rs` (`run_headless`), `crates/conjure-app/tests/headless_timing.rs` (`frame_timer_excludes_gpu_init_and_rejects_stalled_loop`) |
| AC-2 | yes | `crates/conjure-app/tests/support/mod.rs` (`check_frame_loop_bound`), `crates/conjure-app/tests/headless_timing.rs` (`frame_timer_excludes_gpu_init_and_rejects_stalled_loop`) |
| AC-3 | yes | `cargo test --workspace` PASS (`verify.md` Round 1) |

**Result:** CLEAR (approved)
