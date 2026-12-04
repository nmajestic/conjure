# Frozen Tests: Studio workbench essentials

- **Run:** 0013-studio-workbench-essentials
- **Frozen test commit:** `ee8df38`
- **Budget:** 13 / 13 (6 ACs + 7 `test`-tagged edge cases)
- **Frozen test files:**
  - `crates/conjure-agent/tests/verify_diagnostic_events.rs`
  - `crates/conjure-app/tests/studio_workbench.rs`

## Tests
| Test | File | Serves | Bug it catches | Red receipt |
|---|---|---|---|---|
| `ac6_verify_diagnostic_events_emitted_for_asset_and_card_failures` | `crates/conjure-agent/tests/verify_diagnostic_events.rs` | AC-6 | Verification failures emitting only error counts without diagnostic messages | FAIL: missing `VerifyDiagnostic` |
| `ac1_multiselect_select_all_visible_clear_and_batch_sheet_export` | `crates/conjure-app/tests/studio_workbench.rs` | AC-1 | Multi-select checkboxes, select-all, clear, or batch export failing | FAIL: `todo!()` stub |
| `ac2_library_pixel_thumbnails_match_card_palette_and_update_on_save` | `crates/conjure-app/tests/studio_workbench.rs` | AC-2 | Library thumbnails missing, wrong palette, or stale after save | FAIL: `todo!()` stub |
| `ac3_search_tag_filter_tag_mutations_and_asset_card_deletion` | `crates/conjure-app/tests/studio_workbench.rs` | AC-3 | Search/tag filter, tag add/remove, or asset/card delete broken | FAIL: `todo!()` stub |
| `ac4_preview_backdrops_pixel_grid_threshold_and_3x3_tile_repeat` | `crates/conjure-app/tests/studio_workbench.rs` | AC-4 | Backdrops, ≥4× grid threshold, or 3×3 tile repeat broken | FAIL: `todo!()` stub |
| `ac5_session_persistence_restores_preferences_and_survives_gc` | `crates/conjure-app/tests/studio_workbench.rs` | AC-5 | Session preferences not saved/restored or deleted by `gc` | FAIL: `todo!()` stub |
| `ac6_live_diagnostics_quality_critique_toggles_timing_and_provenance_save` | `crates/conjure-app/tests/studio_workbench.rs` | AC-6 | Quality/critique toggles, timed events, or provenance save broken | FAIL: `todo!()` stub |
| `e1_mixed_style_cards_batch_export_refused_preserving_selection` | `crates/conjure-app/tests/studio_workbench.rs` | E-1 | Mixed-card batch export writing files or clearing selection | FAIL: `todo!()` stub |
| `e2_missing_corrupt_out_of_range_and_deleted_card_session_fallback` | `crates/conjure-app/tests/studio_workbench.rs` | E-2 | Corrupt/invalid `studio-session.json` crashing or failing to default | FAIL: `todo!()` stub |
| `e3_project_switch_isolates_and_loads_target_session` | `crates/conjure-app/tests/studio_workbench.rs` | E-3 | Project A preferences leaking into Project B on switch | FAIL: `todo!()` stub |
| `e4_delete_shared_blob_asset_and_refuse_referenced_card_deletion` | `crates/conjure-app/tests/studio_workbench.rs` | E-4 | Deleting shared-blob asset breaking sibling or deleting referenced card | FAIL: `todo!()` stub |
| `e5_3x3_tile_repeat_large_asset_clamps_within_cap_and_grid_zoom_guard` | `crates/conjure-app/tests/studio_workbench.rs` | E-5 | 3×3 tile repeat at high zoom exceeding 16,777,216-px cap | FAIL: `todo!()` stub |
| `e6_e7_unreadable_thumbnail_empty_tag_and_refine_fallback_provenance` | `crates/conjure-app/tests/studio_workbench.rs` | E-6, E-7 | Unreadable blob crashing list, blank tag accepted, or `parent_hash`/fallback provenance wrong | FAIL: `todo!()` stub |

## Approved test changes
- `crates/conjure-agent/tests/verify_diagnostic_events.rs` (user-approved): fixed `wrong_palette_card` and `valid_card` JSON fixtures to match the real `conjure_core::StyleCard` schema (`palette: [{name, hex}]`, `grid: {tile_size: {w, h}, unit_scale: 1}`, `style: {...}`).
- `crates/conjure-app/tests/studio_workbench.rs` (user-approved): added initial `rt.frame(0.0)` and `(1280.0, 1100.0)` in `runtime_for`, deterministic per-name seed in `seed_asset`, fixed `ac1` cleared-selection check (`selection.is_empty()`), unpacked `compose_rgba_with_opts` 4-tuple and covered pending preview in `ac4` & `e5`, fixed `ac6` harness (valid `CompactSpec` JSON, turn-counted `httpmock`, Rune JSON script array, `gen::spawn` + `gen_tx` wiring, `card_hash`, `poll: Some(record)`, real assertions on diagnostic/critique/timing events), fixed `e1` (`toggle_select(&mut state, &hash, name)` + `state.export.message`), added credentialed URL check in `e2`, added Project C session restore check in `e3`, ensured distinct pixel blobs for `parent` vs `broken` and valid 8×8 `CompactSpec` rows in `e6_e7`, and removed unused variable/deprecation warnings.
