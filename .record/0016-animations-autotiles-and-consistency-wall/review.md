# Review: Animations, autotiles, and consistency wall

- **Run:** 0016-animations-autotiles-and-consistency-wall
- **Verdict:** approved

## Round 1 — Full — HEAD

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | FINDINGS 2 |
| attacker | skipped |
| performance | skipped |
| reliability | skipped |
| maintainer | skipped |
| test-skeptic | skipped |
| consumer | FINDINGS 1 |

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | yes | `crates/conjure-core/src/spec.rs:31`, `crates/conjure-core/src/compact.rs:27`, `crates/conjure-store/src/store.rs:61,302`, `crates/conjure-export/src/manifest.rs:4`, `crates/conjure-export/src/lib.rs:288`, `cli_animation_expand_validate_save_and_export_manifest_parity` |
| AC-2 | yes | `crates/conjure-agent/src/gen.rs:157,163`, `animation_generation_anchors_frame_zero_repairs_and_falls_back` |
| AC-3 | yes | `crates/conjure-core/src/spec.rs:10`, `crates/conjure-core/src/verify.rs:20,165,203`, `autotile_seamless_and_grid3x3_verify_seams_and_skip_plain_tilesets` |
| AC-4 | yes | `crates/conjure-agent/src/pack.rs:67`, `crates/conjure-cli/src/main.rs`, `cli_pack_generates_chains_exemplars_saves_to_set_and_prints_summary` |
| AC-5 | yes | `crates/conjure-app/src/state.rs:81`, `crates/conjure-app/src/pixels.rs`, `crates/conjure-app/src/store_io.rs`, `studio_animation_player_controls_dt_playback_onion_skin_and_swap` |
| AC-6 | yes | `crates/conjure-app/src/store_io.rs:119,192`, `crates/conjure-app/src/ui.rs`, `studio_consistency_wall_renders_shared_settings_and_selects_tile` |
| AC-7 | yes | `crates/conjure-app/src/gen.rs`, `crates/conjure-mcp/src/server.rs`, `mcp_validate_expand_save_and_export_support_animations_with_manifest_parity` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| F1 | blocking | `crates/conjure-app/src/ui.rs:2785` | `run_generate` branches on `s.r#gen.is_sprite` and never checks `s.r#gen.effective_asset_kind()` for `GenAssetKind::Animation`. | User selects `animation` mode in Studio's Generate cockpit (`is_sprite = false`) and triggers generation -> `run_generate` constructs `AssetKind::Tileset` instead of `AssetKind::Animation`. | Match on `s.r#gen.effective_asset_kind()` in `run_generate` and construct `AssetKind::Animation` for `GenAssetKind::Animation`. | bug-hunter-1 |
| F2 | should-fix | `crates/conjure-app/src/ui.rs:22` | `let prev = s.player.last_clock.unwrap_or(0.0);` computes `dt = (now - 0.0).clamp(0.0, 0.5)` on the first poll tick after playback starts. | User clicks Play when `last_clock` is `None` and `now >= 0.5` -> `tick_animation` advances by 0.5s on the first tick instead of starting cleanly at the current frame. | Use `s.player.last_clock.unwrap_or(now)` so the first tick has `dt == 0.0` and initializes `last_clock = Some(now)`. | bug-hunter-2 |
| F3 | should-fix | `README.md:73` | `conjure pack` usage line lists non-existent flags (`--provider offline`, `--save`, `--out <dir>`), marks required flags as optional, and omits `--set <name>` and `--keep-going`. | User follows `README.md` to run `conjure pack` with `--provider offline`, `--save`, or `--out`, and the CLI exits 2. | Replace line 73 in `README.md` with the actual `PACK_USAGE` lines from `crates/conjure-cli/src/main.rs`. | consumer-1 |

### Dropped
| Persona finding | Why disproved |
|---|---|

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|

**Result:** FINDINGS 3

## Round 2 — Fix — HEAD

| Persona | Result |
|---|---|
| spec-auditor | CLEAR |
| bug-hunter | CLEAR |
| consumer | CLEAR |

**Result:** CLEAR (all Round 1 findings `F1`, `F2`, `F3` verified fixed; proceeding to Final Full round because `F1` was `blocking`)

## Round 3 — Final Full — HEAD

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

**Result:** CLEAR (all 8 personas CLEAR; `Verdict: approved`)
