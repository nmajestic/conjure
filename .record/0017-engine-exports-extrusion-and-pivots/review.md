# Review: Engine exports, extrusion, and pivots

- **Run:** 0017-engine-exports-extrusion-and-pivots
- **Verdict:** approved

## Round 1 — Full — 0017

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | CLEAR |
| maintainer | CLEAR |
| test-skeptic | CLEAR |
| consumer | FINDINGS 3 |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-core/src/pivot.rs:1-95`, `crates/conjure-store/src/store.rs:540-615`, `crates/conjure-cli/src/main.rs:77` (`run_pivot`); `ac1_pivot_presets_and_explicit_coords_resolve_and_validate`, `ac1_store_set_get_clear_pivot_preserves_hash_and_populates_asset_meta`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-2 | yes | `crates/conjure-export/src/lib.rs` (`export_bundle`, `MAX_EXTRUDE`, `MAX_PADDING`), `crates/conjure-export/src/manifest.rs:45-48`; `ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-3 | yes | `crates/conjure-export/src/formats.rs:1-533` (`format_godot`, `.png.import`, `SpriteFrames`, `AtlasTexture`, `TileSet`); `ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-4 | yes | `crates/conjure-export/src/formats.rs` (`format_aseprite`); `ac4_aseprite_exports_ordered_frames_durations_tags_and_pivot_slices`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-5 | yes | `crates/conjure-export/src/formats.rs` (`format_unity`, `unity_hex32`); `ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots`, `ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end` |
| AC-6 | yes | `crates/conjure-mcp/src/params.rs:147-218`, `crates/conjure-mcp/src/results.rs:96-107`, `crates/conjure-mcp/src/server.rs` (`conjure_set_pivot`, `conjure_export`); `ac6_mcp_set_pivot_and_engine_exports_return_inline_files_with_backcompat` |
| AC-7 | yes | `crates/conjure-app/src/state.rs`, `crates/conjure-app/src/store_io.rs`, `crates/conjure-app/src/ui.rs`, `crates/conjure-app/src/session.rs`; `ac7_studio_pivot_controls_persist_and_export_formats_match_cli` |
| E-1 | yes | `crates/conjure-core/src/pivot.rs:17-31,66-95`, `crates/conjure-store/src/store.rs:542-567`, `crates/conjure-mcp/src/params.rs:189-218`; `e1_pivot_spec_rejects_out_of_bounds_negative_and_unknown_presets`, `e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems` |
| E-2 | yes | `crates/conjure-export/src/lib.rs`, `crates/conjure-cli/src/main.rs:1456-1505`; `ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical`, `e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems` |
| E-3 | yes | `crates/conjure-export/src/formats.rs:136-168` (`escape_godot_string`, `escape_yaml_scalar`), `crates/conjure-cli/src/main.rs`; `ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots`, `e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems` |
| E-4 | yes | `crates/conjure-export/src/formats.rs` (`format_godot` mixed-width `SpriteFrames` branch); `ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically` |
| E-5 | yes | `crates/conjure-mcp/src/results.rs:109`, `crates/conjure-mcp/src/server.rs` (`png_size_check`); `e5_mcp_export_refuses_extruded_scaled_png_over_8_mib_cap` |
| E-6 | yes | `crates/conjure-app/src/ui.rs`, `crates/conjure-app/src/store_io.rs`; `e6_studio_hides_pivots_on_unsaved_preview_and_resets_cleanly_on_project_switch` |
| E-7 | yes | `crates/conjure-store/src/store.rs:309-313` (`CREATE TABLE IF NOT EXISTS asset_pivots`); `e7_pre_0017_store_migrates_idempotently_with_default_pivots` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F-1 | should-fix | `docs/reference/mcp.md:62` | Documents nonexistent `conjure_set_pivot` parameters (`x`, `y`, `preset`, `clear`), whereas `SetPivotParams` (`crates/conjure-mcp/src/params.rs:159-167`) takes `hash` and `pivot` (preset string, `{ x, y }` object, or `null`/omitted to clear). | A user or MCP client passes `x`, `y`, `preset`, or `clear` per the docs; `pivot` is omitted, so the pivot is cleared instead of set. | Update the `conjure_set_pivot` row in `docs/reference/mcp.md` to document `hash` and `pivot` (preset string, `{"x", "y"}` object, or `null`/omitted to clear). | consumer-1 |
| F-2 | should-fix | `crates/conjure-app/src/ui.rs:1430-1495` | `export-extrude` and `export-padding` steppers render `- <value> +` without any text label indicating which control is extrude and which is padding. | A user opens the Export panel in Studio and sees two identical `- 0 +` steppers side-by-side with no way to tell them apart. | Add `"extrude"` and `"padding"` labels next to their respective stepper controls. | consumer-2 |
| F-3 | nit | `docs/reference/store.md:176` | CLI table says `conjure pivot` outputs `nothing`, whereas `run_pivot` (`crates/conjure-cli/src/main.rs:1700`) prints the resolved full asset hash. | A user or script relies on `docs/reference/store.md` expecting empty stdout from `conjure pivot`. | Update the output column for `conjure pivot` in `docs/reference/store.md` to `the resolved asset hash`. | consumer-3 |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 3

## Round 2 — Fix — 0017

| Persona | Result |
|---|---|
| consumer | CLEAR |
| bug-hunter | CLEAR |

### Previous findings
- `F-1` (`docs/reference/mcp.md`): fixed (`6519eff`)
- `F-2` (`crates/conjure-app/src/ui.rs`): fixed (`f975577`)
- `F-3` (`docs/reference/store.md`): fixed (`6519eff`)

**Result:** CLEAR (proceeding to Round 3 Final Full review)

## Round 3 — Final — 0017

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| attacker | CLEAR |
| performance | CLEAR |
| reliability | CLEAR |
| maintainer | CLEAR |
| test-skeptic | CLEAR |
| consumer | CLEAR |

**Result:** CLEAR — approved
