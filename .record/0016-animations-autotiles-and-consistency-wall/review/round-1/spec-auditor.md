# spec-auditor — Round 1

CLEAR

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-core/src/spec.rs:31` (`AssetKind::Animation`), `crates/conjure-core/src/compact.rs:27` (`CompactSpec::Animation`), `crates/conjure-store/src/store.rs:61,302` (`AnimationMeta`, `asset_animations`), `crates/conjure-export/src/manifest.rs:4` (`ManifestAnimation`), `crates/conjure-export/src/lib.rs:288` (`export_manifest_with_options`); test `cli_animation_expand_validate_save_and_export_manifest_parity` in `crates/conjure-cli/tests/pack_and_animation.rs:153` |
| AC-2 | Yes | `crates/conjure-agent/src/gen.rs:157,163` (`generate_animation_frames` with frame-0 anchor, repair loop, and per-frame deterministic fallback); test `animation_generation_anchors_frame_zero_repairs_and_falls_back` in `crates/conjure-agent/tests/animation_and_pack.rs:40` |
| AC-3 | Yes | `crates/conjure-core/src/spec.rs:10` (`AutotileLayout`), `crates/conjure-core/src/verify.rs:20,165,203` (`DiagnosticCode::SeamMismatch` on `Seamless` and `Grid3x3`, skipped for plain tilesets); test `autotile_seamless_and_grid3x3_verify_seams_and_skip_plain_tilesets` in `crates/conjure-core/tests/animation_and_autotile.rs:78` |
| AC-4 | Yes | `crates/conjure-agent/src/pack.rs:67` (`run_pack` sequential generation, up to 2 exemplar chaining, set grouping, JSON summary), `crates/conjure-cli/src/main.rs` (`pack` subcommand); test `cli_pack_generates_chains_exemplars_saves_to_set_and_prints_summary` in `crates/conjure-cli/tests/pack_and_animation.rs:324` |
| AC-5 | Yes | `crates/conjure-app/src/state.rs:81` (`AnimPlayer` with `dt` playback, FPS, loop/ping-pong, onion-skin), `crates/conjure-app/src/pixels.rs`, `crates/conjure-app/src/store_io.rs`; test `studio_animation_player_controls_dt_playback_onion_skin_and_swap` in `crates/conjure-app/tests/animation_player_and_wall.rs:167` |
| AC-6 | Yes | `crates/conjure-app/src/store_io.rs:119,192` (`toggle_wall_mode`, `select_from_wall`), `crates/conjure-app/src/ui.rs`; test `studio_consistency_wall_renders_shared_settings_and_selects_tile` in `crates/conjure-app/tests/animation_player_and_wall.rs:257` |
| AC-7 | Yes | `crates/conjure-app/src/gen.rs` (`GenAssetKind::Animation` preview in player before saving), `crates/conjure-mcp/src/server.rs` (`validate`, `expand`, `save`, `export` animation parity); test `mcp_validate_expand_save_and_export_support_animations_with_manifest_parity` in `crates/conjure-mcp/tests/animation_parity.rs:66` |
