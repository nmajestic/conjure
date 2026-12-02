# Spec Auditor — Run 0006 Round 1

CLEAR

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | yes | `crates/conjure-app/src/ui.rs` (`library-new-card`, `gen-mode-asset`, `gen-mode-card` switch `GenMode` without resetting provider/URL/model); `ac1_mode_toggle_and_new_card_button_preserve_provider_state` |
| AC-2 | yes | `crates/conjure-app/src/gen.rs` (`run_offline_card`), `crates/conjure-app/src/ui.rs` (`card_inspector` renders name, `id`, grid, palette with index `0` marked `transparent`, style tokens, `notes`); `ac2_offline_card_generation_renders_in_inspector` |
| AC-3 | yes | `crates/conjure-app/src/gen.rs` (`GenCommand::StartCard` streams `GenEvent`s via `observer` and stages `style_card` on `Ok` or sets `RunState::Failed` + `note` + `pending_card = None` on `Err`); `ac3_http_card_generation_streams_events_and_handles_failure` |
| AC-4 | yes | `crates/conjure-app/src/store_io.rs` (`save_pending_card` persists via `store.save_card`, refreshes, selects card, sets `GenMode::Asset`, clears `pending_card`); `ac4_save_pending_card_syncs_library_generate_and_is_idempotent` |
| AC-5 | yes | `crates/conjure-app/src/ui.rs` (`preview_pane` renders `card_inspector` when `preview` is `None` and `pending_card` or `selected_card` is `Some`, and asset preview when `preview` is `Some`); `ac5_saved_card_inspector_and_asset_preview_switching` |
| AC-6 | yes | `crates/conjure-app/src/ui.rs` (`gen-cancel`), `crates/conjure-app/src/store_io.rs` (`discard_pending_card`, `open_project` clearing `pending_card`); `ac6_cancel_discard_and_project_switch_clear_pending_card` |
| E-1 | yes | `crates/conjure-app/src/ui.rs` (`run_generate_card` sets `notice = Some("style prompt is required")` on empty/whitespace prompt); `e1_blank_style_prompt_shows_notice_without_calling_model` |
| E-2 | yes | `crates/conjure-app/src/ui.rs` (`no_model` disables `card-gen-run` with `.inert()` on `Http`/`OpenCode` and enables on `Offline`); `e2_empty_models_disables_generate_card_until_offline` |
| E-3 | yes | `crates/conjure-app/src/ui.rs` (`step_u32_range` clamps palette `2..=32` and W/H `1..=128`); `e3_e4_card_steppers_clamp_and_regenerate_replaces_pending` |
| E-4 | yes | `crates/conjure-app/src/gen.rs` (`run_offline_card` / `StartCard` replace `pending_card` without saving prior card); `e3_e4_card_steppers_clamp_and_regenerate_replaces_pending` |
| E-5 | yes | Existing `conjure-app` test suite unchanged |
