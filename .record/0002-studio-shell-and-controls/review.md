# Review: Usable studio shell, project switcher, and fixed desktop controls

- **Run:** 0002-studio-shell-and-controls
- **Verdict:** approved

## Round 1 — Full — 9a83c22..cde740d

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | FINDINGS 1 |
| maintainer | CLEAR |
| test-skeptic | FINDINGS 1 |
| consumer | CLEAR |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | Yes | `store_io::open_project` opens `.conjure/`, updates `state.root`, `cards`, `assets`, `screen = Screen::Browse`, and clears `selected_card`, `selection`, `preview`, `export.message`, and `r#gen` state; `project-path` and `open-project` render in both `no_library` and `browse` (`studio-header`). |
| AC-2 | Yes | `store_io::open_project` calls `Store::create(dir)` when `!dir.join(".conjure").exists()`, loads library, and sets `Screen::Browse`. |
| AC-3 | Yes | `store_io::open_project` increments `r#gen.run_id`, sends `GenCommand::Cancel` when `RunState::Running`, clears `pending` and `events`, and updates `state.root`; `gen.rs` guards all `handle.update` closures with `s.r#gen.run_id != run_id`. |
| AC-4 | Yes | `ui::browse` lays out `library_panel`, `workbench`, and `gen_cockpit` in a horizontal `row()` (`body`), and renders `app-notice` directly below `studio-header` whenever `s.notice` is `Some(...)`, independent of `s.selection`. |
| AC-5 | Yes | `ui::library_panel` renders card names with `card.palette` swatches, filters `s.assets` by `s.selected_card`, and `store_io::select_card` updates both `state.selected_card` and `state.r#gen.card_hash`. |
| AC-6 | Yes | `pixels::compose_rgba` renders `color[3] == 0` with `CHECKER_LIGHT`/`CHECKER_DARK` on `(px + py) % 2 == 0` and preserves opaque palette RGB; `store_io::zoom` clamps to `0..ZOOM_STEPS.len() - 1` (`1..=8`). |
| AC-7 | Yes | `ui::gen_cockpit` provides independent `step_w`, `step_h`, `step_count` (tileset mode), and `preset_button` (`8×8`, `16×16`, `32×32`) updating `w` and `h` without changing `tile_count`. |
| E-1 | Yes | `store_io::open_project` sets `state.notice = Some(format!("error: {e}"))` and returns early on `Store::open`/`Store::create` or `load_library` failure before mutating `root`, `screen`, `cards`, or `assets`. |
| E-2 | Yes | `ui::library_panel` tracks `seen_hashes` per `hash8` to assign `browse-asset-{hash8}` / `browse-asset-{hash8}-{count}` keys and matches selection by `(hash, name)`. |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F1 | should-fix | `crates/conjure-app/src/pixels.rs:22-24` | `compose` multiplies `asset.width * zoom` and `asset.height * zoom` as `u32` before calling `compose_rgba`, bypassing its `u64` `MAX_PREVIEW_PIXELS` guard. | `asset.width * zoom` or `asset.height * zoom` overflows `u32` (panics in debug, wraps in release) instead of returning `None`. | Compute `w` and `h` via `checked_mul` or after `compose_rgba` succeeds. | reliability |
| F2 | should-fix | `crates/conjure-app/tests/studio_shell.rs:223` | `ac3_switch_project_cancels_running_generation_and_clears_pending` only asserts `rx.try_recv().is_ok()`, not that `GenCommand::Cancel` was sent. | `open_project` sends a non-`Cancel` command (e.g. `Discover`) without cancelling the active generation; the test still passes. | Assert `matches!(rx.try_recv(), Ok(conjure_app::gen::GenCommand::Cancel))`. | test-skeptic |

### Dropped
| Persona finding | Why disproved |
|---|---|
| — | — |

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|
| — | — | — | — |

**Result:** FINDINGS 2

## Round 2 — Fix — cde740d..ceebd23

| Persona | Result |
|---|---|
| spec-auditor | SKIPPED (Fix round: no prior findings) |
| bug-hunter | CLEAR |
| attacker | SKIPPED (Fix round: no prior findings) |
| performance | SKIPPED (Fix round: no prior findings) |
| reliability | CLEAR |
| maintainer | SKIPPED (Fix round: no prior findings) |
| test-skeptic | CLEAR |
| consumer | SKIPPED (Fix round: no prior findings) |

### Previous findings
| ID | Status | Evidence |
|---|---|---|
| R1-F1 (`F1`) | Fixed | `crates/conjure-app/src/pixels.rs` (`b86130a`) uses `checked_mul` in `compose` and `compose_rgba` before `MAX_PREVIEW_PIXELS`, with `overflowing_dimensions_return_none_without_panicking` unit test |
| R1-F2 (`F2`) | Fixed | `crates/conjure-app/tests/studio_shell.rs:223` (`fdf5faa`) asserts `matches!(rx.try_recv(), Ok(conjure_app::r#gen::GenCommand::Cancel))` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| — | — | — | — | — | — | — |

### Dropped
| Persona finding | Why disproved |
|---|---|
| — | — |

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|
| — | — | — | — |

**Result:** CLEAR
