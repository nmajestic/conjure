# Plan: Exclude cold GPU initialization from headless UI test frame-loop timing bound

- **Run:** 0015-fix-headless-gpu-init-timing
- **Spec:** spec.md (approved)
- **Scale:** S
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `crates/conjure-app/tests/support/mod.rs` (`CREATE`) — shared test-only `FrameTimer` and `check_frame_loop_bound` helper (zero production code changes).
  - `crates/conjure-app/tests/app.rs` (`MODIFY`) — `record` & `run_headless` (currently times from before `headless(app, args)` GPU init, lines 255–321).
  - `crates/conjure-app/tests/starter_and_offline.rs` (`MODIFY`) — `record` & `run_headless` (currently times from before `headless(app, args)` GPU init, lines 164–194).
- **Conventions:** Test-only change; Cargo does not treat `tests/support/mod.rs` as a standalone test binary, so integration tests share it via `mod support;`.
- **Reuse:** Existing `TRACE` mutex pattern and `record` poll hook in `app.rs` and `starter_and_offline.rs`.
- **Landmines:**
  - Check `!trace.is_empty()` BEFORE calling `check_frame_loop_bound` so a zero-frame exit still fails with `"the poll recorder saw no frames"` (`E-1`).
  - Poisoned mutexes must be recovered via `.unwrap_or_else(|p| p.into_inner())` matching existing `TRACE` handling.
  - Mark helper items used only in `headless_timing.rs` cleanly (`#[allow(dead_code)]` where needed) so `cargo clippy --workspace --all-targets -- -D warnings` has zero warnings.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests need Vulkan / Mesa software driver |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors |
| format | `cargo fmt --all -- --check` | check mode only |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | |
| audit | `cargo audit` | tool not installed in local env; skip in verify with justification since zero dependencies are added |
| skills | `bash scripts/check-skills.sh` | |
| ci | `.github/workflows/ci.yml` | parity reference |

## Approach
Introduce a tiny test-only `FrameTimer` + `check_frame_loop_bound` helper in `crates/conjure-app/tests/support/mod.rs` that records the `Instant` of the first polled frame (after Mesa `llvmpipe` GPU init completes) and resets before each `run_headless` call, then wire both `crates/conjure-app/tests/app.rs` and `crates/conjure-app/tests/starter_and_offline.rs` to assert `check_frame_loop_bound` over frame-loop elapsed time instead of total GPU-init + frame-loop time.

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| — | — | — | Single unambiguous test-harness fix |

## Interfaces
```rust
// crates/conjure-app/tests/support/mod.rs
pub struct FrameTimer {
    first_frame_at: std::sync::Mutex<Option<std::time::Instant>>,
}

impl FrameTimer {
    pub const fn new() -> Self;
    pub fn reset(&self);
    pub fn mark_frame_at(&self, now: std::time::Instant);
    pub fn mark_frame(&self);
    pub fn elapsed_since_first_frame(
        &self,
        now: std::time::Instant,
    ) -> Option<std::time::Duration>;
}

pub fn check_frame_loop_bound(
    elapsed: Option<std::time::Duration>,
    bound: std::time::Duration,
) -> Result<(), String>;
```

## Tasks

### T1: Exclude cold GPU init from headless frame-loop timing bound
- **Commit:** `fix(app): exclude cold gpu init from headless frame-loop timing bound [T1]`
- **Files:** `CREATE crates/conjure-app/tests/support/mod.rs`, `MODIFY crates/conjure-app/tests/app.rs`, `MODIFY crates/conjure-app/tests/starter_and_offline.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, E-2
- **Change:** Implement `FrameTimer` and `check_frame_loop_bound` in `crates/conjure-app/tests/support/mod.rs`; wire `FRAME_TIMER.reset()`, `FRAME_TIMER.mark_frame()` in `record`, and `check_frame_loop_bound(FRAME_TIMER.elapsed_since_first_frame(Instant::now()), Duration::from_secs(10))` after `!trace.is_empty()` in `app.rs` and `starter_and_offline.rs`.
- **Done check:** `cargo test -p conjure-app --test headless_timing --test app --test starter_and_offline && cargo clippy -p conjure-app --all-targets -- -D warnings`

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1, AC-2, E-2 | T1 | `crates/conjure-app/tests/headless_timing.rs` |
| AC-3 | T1 | existing workspace suite (`cargo test --workspace`) |

## Risks
- None (test-only change, zero production changes, zero new dependencies).

## Changelog
- r1: initial plan
