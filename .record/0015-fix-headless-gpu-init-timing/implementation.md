# Implementation: Exclude cold GPU initialization from headless UI test frame-loop timing bound

- **Run:** 0015-fix-headless-gpu-init-timing
- **Plan:** plan.md (approved, r1)

## Tasks
| ID | Commit | Status | Notes |
|---|---|---|---|
| T1 | `91eb63a` | DONE | Added `FrameTimer` + `check_frame_loop_bound` in `tests/support/mod.rs` and wired `app.rs` & `starter_and_offline.rs` |

## Fixes
- None.

## Follow-ups
- None.
