# Tests: First-class animations, autotile seam verification, cohesive pack generation, and Studio animation player & Consistency Wall

- **Run:** 0016-animations-autotiles-and-consistency-wall
- **Frozen test commit:** 4f7dc28
- **Frozen test files:** crates/conjure-core/tests/animation_and_autotile.rs, crates/conjure-store/tests/animation_store.rs, crates/conjure-agent/tests/animation_and_pack.rs, crates/conjure-cli/tests/pack_and_animation.rs, crates/conjure-mcp/tests/animation_parity.rs, crates/conjure-app/tests/animation_player_and_wall.rs
- **Budget:** 14 / 14
- **Baseline:** existing suite PASS (all pre-existing unit & integration tests pass with stubs)

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `cli_animation_expand_validate_save_and_export_manifest_parity` | `crates/conjure-cli/tests/pack_and_animation.rs` | Animation expand/save/export or `manifest.animation` parity broken | `conjure expand` not implemented |
| AC-2 | `animation_generation_anchors_frame_zero_repairs_and_falls_back` | `crates/conjure-agent/tests/animation_and_pack.rs` | Frame-0 anchor missing, repair skipped, or fallback corrupts frames | `AssetKind::Animation` generation stubbed |
| AC-3 | `autotile_seamless_and_grid3x3_verify_seams_and_skip_plain_tilesets` | `crates/conjure-core/tests/animation_and_autotile.rs` | Valid autotiles flagged or plain tilesets checked for seams | `AssetKind::validate` / seam check stubbed |
| AC-4 | `cli_pack_generates_chains_exemplars_saves_to_set_and_prints_summary` | `crates/conjure-cli/tests/pack_and_animation.rs` | `conjure pack` fails to chain exemplars or save set | `conjure pack` not implemented |
| AC-5 | `studio_animation_player_controls_dt_playback_onion_skin_and_swap` | `crates/conjure-app/tests/animation_player_and_wall.rs` | Player `dt` playback, onion-skin, or swap broken | `AnimPlayer` / `store_io` player fns stubbed |
| AC-6 | `studio_consistency_wall_renders_shared_settings_and_selects_tile` | `crates/conjure-app/tests/animation_player_and_wall.rs` | Consistency Wall zoom/shared settings or click-to-select broken | `toggle_wall_mode` / `select_from_wall` stubbed |
| AC-7 | `mcp_validate_expand_save_and_export_support_animations_with_manifest_parity` | `crates/conjure-mcp/tests/animation_parity.rs` | MCP animation expand/validate/save/export parity broken | `conjure_core::expand` animation stubbed |
| E-1 | `invalid_animation_request_and_frame_mismatch_rejected_with_zero_writes` | `crates/conjure-store/tests/animation_store.rs` | Invalid animation bounds accepted or partial store writes | `AssetKind::validate` stubbed |
| E-2 | `grid3x3_autotile_with_non_nine_count_rejected` | `crates/conjure-core/tests/animation_and_autotile.rs` | `Grid3x3` with `count != 9` accepted | `AssetKind::validate` stubbed |
| E-3 | `seam_mismatch_flags_seamless_wrap_and_grid3x3_inner_pairs` | `crates/conjure-core/tests/animation_and_autotile.rs` | `SeamMismatch` not emitted or missing tile/edge names | `SeamMismatch` check not implemented |
| E-4 | `cli_pack_empty_invalid_and_mid_pack_failure_stop_vs_keep_going` | `crates/conjure-cli/tests/pack_and_animation.rs` | Empty pack writes `.conjure/` or `--keep-going` ignored | `conjure pack` not implemented |
| E-5 | `studio_player_guards_single_frame_mismatched_select_gen_preview_and_open_folder_reset` | `crates/conjure-app/tests/animation_player_and_wall.rs` | 1-frame/mismatched select panics or `open_project` leaks state | `store_io` player/wall fns stubbed |
| E-6 | `studio_consistency_wall_respects_search_tag_filter_empty_state_and_swap` | `crates/conjure-app/tests/animation_player_and_wall.rs` | Wall ignores search/tag filter or active swap | `rebuild_wall_tiles` stubbed |
| E-7 | `pre_0016_store_migrates_idempotently_preserving_records_and_hashes` | `crates/conjure-store/tests/animation_store.rs` | Pre-0016 store migration drops data or fails | `Store::animation_meta` stubbed |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-core/src/{spec,compact,verify,generate,repair,lib}.rs` | `AutotileLayout`, `AssetKind::Animation`, `AssetKind::validate`, `AssetRequest::validate`, `CompactSpec::Animation{,Draw}`, `DiagnosticCode::SeamMismatch`, `verify_animation` |
| `crates/conjure-store/src/{store,lib}.rs` | `AnimationMeta`, `AssetMeta.animation`, `Store::animation_meta` |
| `crates/conjure-export/src/{manifest,lib}.rs` | `ManifestAnimation`, `Manifest.animation`, `export_manifest_with_options` |
| `crates/conjure-agent/src/{pack,gen,prompt,bench,lib}.rs` | `PackSpec`, `PackItem`, `PackOpts`, `PackResult`, `run_pack` |
| `crates/conjure-app/src/{state,pixels,store_io,ui}.rs` | `AnimPlayer`, `WallTile`, `GenAssetKind`, `compose_*_with_onion_skin`, `store_io` player/wall fns, `ui::poll` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-04 | `animation_and_autotile.rs` | `(1 * w + 1)` -> `(w + 1)` | `clippy::identity_op` | `def568e` |
| 2026-12-04 | `animation_store.rs` | `std::slice::from_ref(...)` | `clippy::cloned_ref_to_slice_refs` | `def568e` |
| 2026-12-04 | `animation_player_and_wall.rs` | `seed_animation` takes `Dimensions` | `clippy::too_many_arguments` | `def568e` |
| 2026-12-04 | `pack_and_animation.rs` | Distinct 2x2 grids + 3-item `--keep-going` mock | Content-addressed dedup & HTTP 500 no-retry | `def568e` |
| 2026-12-04 | `animation_parity.rs` | Distinct `hero-static` pixels | Avoid hash collision with `hero-idle#0` | `def568e` |
