# feat(app): add starter style cards, editable HTTP URL, auto-discovery, and offline mode

## Summary
Adds a pure built-in catalog of 3 validated starter style cards (`dungeon-16bit`, `gameboy-4color`, `cozy-pastel`) in `conjure-core` and one-click starter card buttons in `conjure-app`'s Library sidebar (`store_io::add_starter_card`, idempotent and auto-selecting). Replaces `GenPanel.provider` with a typed `Provider` enum (`Http`, `OpenCode`, `Offline`) that preserves the HTTP server URL across provider switches, makes `gen-baseurl` an editable `rune::TextEdit` probed on **refresh models**, auto-selects the first discovered model when none is selected without hijacking `Offline`, shows actionable setup guidance (`gen-setup-help`) when 0 models exist on HTTP/OpenCode, and runs `Offline` synchronously via deterministic FNV-1a seeding into `conjure_core::generate` + `verify_request`.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | Built-in starter card catalog returns 3 distinct valid cards (`dungeon-16bit`, `gameboy-4color`, `cozy-pastel`) | `ac1_starter_cards_catalog_returns_three_valid_distinct_cards` | pass |
| AC-2 | Clicking a starter card button saves to `.conjure/`, lists it with swatches, selects it, and syncs Generate | `ac2_starter_card_button_saves_selects_and_syncs_generate` | pass |
| AC-3 | Switching between HTTP, OpenCode, and Offline preserves the HTTP server URL | `ac3_provider_switching_preserves_http_base_url` | pass |
| AC-4 | Editable HTTP server URL is probed on **refresh models** and rejects credentialed URLs | `ac4_editable_http_url_probed_on_refresh_models` | pass |
| AC-5 | Discovery auto-selects the first discovered model (preferring configured HTTP URL) without hijacking Offline | `ac5_discovery_auto_selects_model_without_hijacking_offline` | pass |
| AC-6 | Empty discovery shows setup guidance (Ollama/LM Studio, OpenCode, Offline) and disables **run** on HTTP/OpenCode | `ac6_empty_discovery_shows_setup_guidance_and_disables_run` | pass |
| AC-7 | Offline **run** succeeds immediately with deterministic verified placeholder assets and **save** persists them | `ac7_offline_provider_generates_deterministic_verified_assets_and_saves` | pass |
| E-1 | Re-adding an existing starter card is idempotent and keeps it selected | `e1_readding_existing_starter_card_is_idempotent` | pass |
| E-2 | Refreshing with an empty, whitespace, or unreachable custom URL is safe and falls back to local URLs | `e2_refresh_with_empty_or_unreachable_custom_url_is_safe` | pass |

## Checks
All automated checks passed on `d5087ca`: tests, lint (warnings as errors), format, build, audit (pre-existing baseline advisories only; `deps PASS`), and Specflow rule checks. `type-check` is covered by clippy and build.

## Review
1 round across all 8 personas: all 8 returned `CLEAR` (0 blocking, 0 should-fix, 0 nits).

## Follow-ups
- Run `0004+`: custom style card creator / JSON import UI, preview-before-save canvas, prompt brief field on `AssetRequest`, multi-select sheet export.

## Record
`.record/0003-starter-cards-and-offline-gen/`
