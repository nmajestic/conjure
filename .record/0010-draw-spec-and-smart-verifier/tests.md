# Tests: DrawSpec layered pixel DSL, smart verifier, and procedural offline fallback

- **Run:** 0010-draw-spec-and-smart-verifier
- **Frozen test commit:** `8e9ead6`
- **Budget:** 10 tests / 12 max (6 ACs + 6 `test`-tagged edge cases)

## Frozen test files
- `crates/conjure-core/tests/draw_spec_and_verifier.rs`
- `crates/conjure-agent/tests/draw_spec_and_quality.rs`

## Tests
| Test | File | Serves | Bug caught | Red result |
|---|---|---|---|---|
| `ac1_sprite_draw_all_ops_mirror_shade_outline_and_overlay` | `conjure-core/tests/draw_spec_and_verifier.rs` | AC-1 | `sprite_draw` ops/mirror/shade/outline/overlay unimplemented | `FAIL` (`"draw spec not implemented"`) |
| `ac2_tileset_draw_and_legacy_raw_rows_compatibility` | `conjure-core/tests/draw_spec_and_verifier.rs` | AC-2 | `tileset_draw` unimplemented | `FAIL` (`"draw spec not implemented"`) |
| `ac3_draw_spec_collects_multiple_validation_defects` | `conjure-core/tests/draw_spec_and_verifier.rs` | AC-3 | `DrawSpec` validation & cap unimplemented | `FAIL` (`"draw spec not implemented"`) |
| `e1_e2_e5_e6_draw_clipping_outline_fallback_mismatch_and_patch_skip` | `conjure-core/tests/draw_spec_and_verifier.rs` | E-1, E-2, E-5, E-6 | Clipping, outline fallback, kind mismatch, patch `'.'` | `FAIL` (`"draw spec not implemented"`) |
| `ac4_verify_quality_emits_all_four_pixel_art_diagnostics` | `conjure-core/tests/draw_spec_and_verifier.rs` | AC-4 | `verify_quality` unimplemented | `FAIL` (`not yet implemented`) |
| `e3_verify_quality_skips_monochrome_for_two_color_or_tiny_assets` | `conjure-core/tests/draw_spec_and_verifier.rs` | E-3 | `verify_quality` monochrome false positives | `FAIL` (`not yet implemented`) |
| `ac5_procedural_offline_generate_is_deterministic_structured_and_passes_quality` | `conjure-core/tests/draw_spec_and_verifier.rs` | AC-5 | Offline `generate()` outputs random noise, not symmetric/distinct art | `FAIL` (`generated sprite should be horizontally symmetric`) |
| `e4_procedural_offline_generate_handles_tiny_dims_small_palettes_and_extreme_seeds` | `conjure-core/tests/draw_spec_and_verifier.rs` | E-4 | Tiny dims / extreme seeds / small palettes | `FAIL` (`not yet implemented`) |
| `ac6_agent_prompts_draw_spec_and_accepts_sprite_draw_attempt_zero` | `conjure-agent/tests/draw_spec_and_quality.rs` | AC-6 | Agent prompt/loop doesn't support `sprite_draw` | `FAIL` (`expected 1 request, got 4`) |
| `ac6_agent_check_quality_repairs_empty_and_monochrome_specs` | `conjure-agent/tests/draw_spec_and_quality.rs` | AC-6 | `GenOpts.check_quality` doesn't trigger quality repair | `FAIL` (`0 of 1 expected requests matched`) |

## Approved test changes
- `0c1bfc6`: User-approved fixture & clippy fixes:
  - `crates/conjure-agent/tests/draw_spec_and_quality.rs`: added `"op": "pixel"` to the two `overlay` JSON fixtures (required by `DrawOp`'s `#[serde(tag = "op", rename_all = "snake_case")]`).
  - `crates/conjure-core/tests/draw_spec_and_verifier.rs`: fixed 5 clippy lints (`1 * 8` -> `8`, `&[x.clone()]` -> `std::slice::from_ref(&x)`).
