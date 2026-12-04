# Review: Studio Workbench Essentials

- **Run:** 0013-studio-workbench-essentials
- **Verdict:** approved

## Round 1 — Full — HEAD

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | FINDINGS 1 |
| reliability | CLEAR |
| maintainer | CLEAR |
| test-skeptic | CLEAR |
| consumer | CLEAR |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-app/src/store_io.rs` (`toggle_select`, `select_all_visible`, `clear_selection`), `crates/conjure-app/src/ui.rs:492,582,1037`, `crates/conjure-app/tests/studio_workbench.rs` (`ac1_multiselect_select_all_visible_clear_and_batch_sheet_export`) |
| AC-2 | yes | `crates/conjure-app/src/pixels.rs` (`compose_thumbnail_rgba`, `compose_thumbnail`), `crates/conjure-app/src/store_io.rs` (`load_library`), `crates/conjure-app/src/ui.rs:556`, `crates/conjure-app/tests/studio_workbench.rs` (`ac2_library_pixel_thumbnails_match_card_palette_and_update_on_save`) |
| AC-3 | yes | `crates/conjure-app/src/state.rs` (`visible_assets`, `all_tags`), `crates/conjure-app/src/store_io.rs` (`set_tag_filter`, `add_tag_to_selected`, `remove_tag_from_selected`, `delete_asset`, `delete_card`), `crates/conjure-app/src/ui.rs:455,465,818,840,1091`, `crates/conjure-app/tests/studio_workbench.rs` (`ac3_search_tag_filter_tag_mutations_and_asset_card_deletion`) |
| AC-4 | yes | `crates/conjure-app/src/pixels.rs` (`PreviewBackdrop`, `PreviewOpts`, `compose_rgba_with_opts`, `compose_with_opts`), `crates/conjure-app/src/store_io.rs` (`recompose_preview`, `set_backdrop`, `toggle_pixel_grid`, `toggle_tile_3x3`), `crates/conjure-app/src/ui.rs:624-669`, `crates/conjure-app/tests/studio_workbench.rs` (`ac4_preview_backdrops_pixel_grid_threshold_and_3x3_tile_repeat`) |
| AC-5 | yes | `crates/conjure-app/src/session.rs` (`StudioSession`, `load_session`, `save_session`, `is_safe_base_url`), `crates/conjure-app/src/state.rs` (`to_session`, `apply_loaded_session`), `crates/conjure-app/src/store_io.rs` (`persist_session`, `apply_session`), `crates/conjure-app/tests/studio_workbench.rs` (`ac5_session_persistence_restores_preferences_and_survives_gc`) |
| AC-6 | yes | `crates/conjure-agent/src/gen.rs:39,261-268` (`GenEvent::VerifyDiagnostic`), `crates/conjure-agent/src/card.rs:58-64`, `crates/conjure-app/src/gen.rs` (`StartWithOpts`, `format_elapsed_ms`, `format_event_with_timing`, `pending_provenance`), `crates/conjure-app/src/store_io.rs` (`save_generated`), `crates/conjure-app/src/ui.rs:1563,1776,1787,1899`, `crates/conjure-agent/tests/verify_diagnostic_events.rs` (`ac6_verify_diagnostic_events_emitted_for_asset_and_card_failures`), `crates/conjure-app/tests/studio_workbench.rs` (`ac6_live_diagnostics_quality_critique_toggles_timing_and_provenance_save`) |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F-1 | should-fix | `crates/conjure-app/src/store_io.rs:38` | `load_library` calls `store.load_asset(&asset.hash)` and `pixels::compose_thumbnail` for every asset in `assets` inside `refresh(state)` and `open_project(state)`. Each `refresh` (triggered on save, tag/untag, delete asset, delete card) performs N+1 SQLite/blob reads and N thumbnail rasterizations synchronously on the Rune UI thread. | A project library grows to hundreds of assets; every tag edit, asset deletion, or save stalls the UI thread while re-reading all asset blobs and recomposing all thumbnails. | Reuse existing `AssetRow.thumbnail` entries keyed by `asset.hash` across `refresh(state)` so only newly added or changed assets are loaded and rasterized, or move thumbnail loading/composition to a background worker. | performance-1 |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 1


## Round 2 — Fix — HEAD

| Persona | Result |
|---|---|
| bug-hunter | FINDINGS 1 |
| performance | CLEAR |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F-2 | should-fix | `crates/conjure-app/src/store_io.rs:69-83` | `refresh` calls `std::mem::take(&mut state.assets)` to build `cached_thumbnails` before calling `load_library(&store, &mut cached_thumbnails)`. | `load_library` returns `Err(e)` (e.g., store read/decode error), causing `refresh` to set `state.notice` and return early with `state.assets` cleared instead of preserving the previous asset list. | Borrow or clone thumbnails from `state.assets` (or only replace `state.assets` after `load_library` succeeds). | bug-hunter-1 |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

### Previous findings (Fix rounds)
| ID | Fixed? |
|---|---|
| F-1 | yes |

**Result:** FINDINGS 1

## Round 3 — Fix — `1a835a7`

| Persona | Result |
|---|---|
| bug-hunter | CLEAR |
| performance | CLEAR |

### Previous findings
- `F-2`: fixed in `34d289b` (`load_library` now performs all fallible store queries/card loads before taking thumbnails from `existing_assets`, preserving `state.assets` on error).

**Result:** CLEAR
