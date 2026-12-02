# Tests: Desktop studio style card creator and inspector

- **Run:** 0006-studio-style-card-creator
- **Frozen test commit:** a06bf8f
- **Frozen test files:** `crates/conjure-app/tests/style_card_creator.rs`
- **Budget:** 9 / 10
- **Baseline:** existing suite PASS

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_mode_toggle_and_new_card_button_preserve_provider_state` | `crates/conjure-app/tests/style_card_creator.rs` | Mode toggle or `+ new card` missing or resets provider/URL/model | Missing `"library-new-card"` / `"gen-mode-card"` UI elements |
| AC-2 | `ac2_offline_card_generation_renders_in_inspector` | `crates/conjure-app/tests/style_card_creator.rs` | Offline card gen fails or inspector omits palette/transparent/notes | Missing `"gen-mode-card"` / `run_offline_card` unimplemented |
| AC-3 | `ac3_http_card_generation_streams_events_and_handles_failure` | `crates/conjure-app/tests/style_card_creator.rs` | Card repair events not streamed or failure leaves stale pending card | Missing `"gen-mode-card"` / `GenCommand::StartCard` unimplemented |
| AC-4 | `ac4_save_pending_card_syncs_library_generate_and_is_idempotent` | `crates/conjure-app/tests/style_card_creator.rs` | Saving pending card doesn't sync Library/Generate/mode or duplicates rows | `save_pending_card` unimplemented |
| AC-5 | `ac5_saved_card_inspector_and_asset_preview_switching` | `crates/conjure-app/tests/style_card_creator.rs` | Selecting saved card doesn't show inspector or asset click keeps inspector | Missing `"card-inspector"` in `preview_pane` |
| AC-6 | `ac6_cancel_discard_and_project_switch_clear_pending_card` | `crates/conjure-app/tests/style_card_creator.rs` | Cancel, discard, or project switch leaks pending card across projects | `discard_pending_card` / `StartCard` unimplemented |
| E-1 | `e1_blank_style_prompt_shows_notice_without_calling_model` | `crates/conjure-app/tests/style_card_creator.rs` | Blank prompt calls model instead of showing `"style prompt is required"` | Missing `"gen-mode-card"` / `"card-gen-run"` |
| E-2 | `e2_empty_models_disables_generate_card_until_offline` | `crates/conjure-app/tests/style_card_creator.rs` | `generate card` enabled with 0 models on Http/OpenCode or disabled on Offline | Missing `"card-gen-run"` |
| E-3, E-4 | `e3_e4_card_steppers_clamp_and_regenerate_replaces_pending` | `crates/conjure-app/tests/style_card_creator.rs` | Steppers don't clamp `2..=32` / `1..=128` or regenerate saves prior card | Missing card steppers / `run_offline_card` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-app/src/state.rs` | `GenMode`, `CardRow.card`, `GenPanel` card-creator fields, `GenPanel::set_card_prompt` |
| `crates/conjure-app/src/store_io.rs` | `save_pending_card`, `discard_pending_card` |
| `crates/conjure-app/src/gen.rs` | `GenCommand::StartCard`, `run_offline_card` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-02 | `crates/conjure-app/tests/style_card_creator.rs` | Fix `sample_card_json` `tile_size`, wire `r#gen::spawn` in `ac3`, use `browse-card-`/`browse-asset-` keys in `ac5`, and call `rt.invalidate()` before `rt.frame()` after direct state mutations | Fixture format/wiring mismatch with `StyleCard`, `App` runner, and Rune `Runtime` invalidation | `b16f4c9` |
