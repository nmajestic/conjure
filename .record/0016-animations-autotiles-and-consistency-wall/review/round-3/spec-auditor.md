# Spec Audit — Run 0016 (Round 3 Final Full)

Status: **CLEAR**

| AC / Edge | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-core/src/spec.rs:14-43`, `crates/conjure-store/src/store.rs:155,302-306,411,453-462`, `crates/conjure-export/src/lib.rs:377-395`; test `cli_animation_expand_validate_save_and_export_manifest_parity` (`crates/conjure-cli/tests/pack_and_animation.rs`) |
| AC-2 | Yes | `crates/conjure-agent/src/gen.rs` (`generate_animation`, frame-0 anchor + repair + fallback); test `animation_generation_anchors_frame_zero_repairs_and_falls_back` (`crates/conjure-agent/tests/animation_and_pack.rs`) |
| AC-3 | Yes | `crates/conjure-core/src/spec.rs:7-12`, `crates/conjure-core/src/verify.rs:20,120-231` (`verify_autotile_seams`, `SeamMismatch`); test `autotile_seamless_and_grid3x3_verify_seams_and_skip_plain_tilesets` (`crates/conjure-core/tests/animation_and_autotile.rs`) |
| AC-4 | Yes | `crates/conjure-agent/src/pack.rs:1-140` (`PackSpec`, `run_pack`), `crates/conjure-cli/src/main.rs` (`conjure pack`); test `cli_pack_generates_chains_exemplars_saves_to_set_and_prints_summary` (`crates/conjure-cli/tests/pack_and_animation.rs`) |
| AC-5 | Yes | `crates/conjure-app/src/state.rs` (`AnimPlayer`, `PlaybackMode`), `crates/conjure-app/src/pixels.rs` (`compose_with_onion_skin`), `crates/conjure-app/src/store_io.rs` (`tick_animation`, player controls); test `studio_animation_player_controls_dt_playback_onion_skin_and_swap` (`crates/conjure-app/tests/animation_player_and_wall.rs`) |
| AC-6 | Yes | `crates/conjure-app/src/store_io.rs:116-195` (`toggle_wall_mode`, `rebuild_wall_tiles`, `select_from_wall`); test `studio_consistency_wall_renders_shared_settings_and_selects_tile` (`crates/conjure-app/tests/animation_player_and_wall.rs`) |
| AC-7 | Yes | `crates/conjure-app/src/gen.rs` (`GenAssetKind::Animation`), `crates/conjure-mcp/src/{params,server}.rs`; test `mcp_validate_expand_save_and_export_support_animations_with_manifest_parity` (`crates/conjure-mcp/tests/animation_parity.rs`) |
| E-1 | Yes | `crates/conjure-core/src/spec.rs:45-85`, `crates/conjure-store/src/store.rs:330`; test `invalid_animation_request_and_frame_mismatch_rejected_with_zero_writes` (`crates/conjure-store/tests/animation_store.rs`) |
| E-2 | Yes | `crates/conjure-core/src/spec.rs:64-66`; test `grid3x3_autotile_with_non_nine_count_rejected` (`crates/conjure-core/tests/animation_and_autotile.rs`) |
| E-3 | Yes | `crates/conjure-core/src/verify.rs:120-231`; test `seam_mismatch_flags_seamless_wrap_and_grid3x3_inner_pairs` (`crates/conjure-core/tests/animation_and_autotile.rs`) |
| E-4 | Yes | `crates/conjure-agent/src/pack.rs:19-31`, `crates/conjure-cli/src/main.rs`; test `cli_pack_empty_invalid_and_mid_pack_failure_stop_vs_keep_going` (`crates/conjure-cli/tests/pack_and_animation.rs`) |
| E-5 | Yes | `crates/conjure-app/src/store_io.rs:351-352,531-532`; test `studio_player_guards_single_frame_mismatched_select_gen_preview_and_open_folder_reset` (`crates/conjure-app/tests/animation_player_and_wall.rs`) |
| E-6 | Yes | `crates/conjure-app/src/store_io.rs` (`rebuild_wall_tiles`); test `studio_consistency_wall_respects_search_tag_filter_empty_state_and_swap` (`crates/conjure-app/tests/animation_player_and_wall.rs`) |
| E-7 | Yes | `crates/conjure-store/src/store.rs:302-306`; test `pre_0016_store_migrates_idempotently_preserving_records_and_hashes` (`crates/conjure-store/tests/animation_store.rs`) |

All `plan.md` interfaces match, all 5 reference docs (`docs/reference/{store,export,mcp,desktop-app}.md` and `README.md`) are updated, and no non-goals or untraced scope crept in.
