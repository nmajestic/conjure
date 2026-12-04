# Implementation: Engine-specific exports (Godot, Aseprite, Unity), 1px tile extrusion & padding, and per-asset pivots

- **Run:** 0017-engine-exports-extrusion-and-pivots
- **Plan revision:** 1

## Tasks
| ID | Wave | Status | Commit | Deviations |
|---|---|---|---|---|
| T1 | 1 | DONE | `b9e6b01` | — |
| T2 | 2 | DONE | `0104a35` | — |
| T3 | 2 | DONE | `73ae2da` | — |
| T4 | 3 | DONE | `2d4c43f` | — |
| T5 | 3 | DONE | `83ee919` | — |
| T6 | 3 | DONE | `b272c67` | — |
| T7 | 4 | DONE | `c587318` | — |

## Fixes
| ID | Source | Status | Commit | Summary |
|---|---|---|---|---|
| F1 | implement: T6 | DONE | `64978bc` | Mark `AppState.ui_dirty = true` on programmatic `store_io` state mutations so Rune `poll()` triggers view rebuilds |
| F2 | implement: fmt | DONE | `2c52a4a` | Run `cargo fmt --all` on `store_io.rs`, `formats.rs`, and `lib.rs` |
| F3 | review R1-F2 | DONE | `f975577` | Add `"extrude"` and `"padding"` labels next to Export panel steppers in `ui.rs` |
| F4 | review R1-F1, R1-F3 | DONE | `6519eff` | Align `conjure_set_pivot` params in `mcp.md` and `conjure pivot` output in `store.md` |

## Reverted (plan revisions)
| Task | Reverted by | Rebuilt as |
|---|---|---|

## Follow-ups
- None.
