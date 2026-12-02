# Tests: Starter style cards, editable HTTP endpoint, auto-discovery, and offline placeholder generation

- **Run:** 0003-starter-cards-and-offline-gen
- **Frozen test commit:** 6107eae
- **Frozen test files:** crates/conjure-core/tests/starter_cards.rs, crates/conjure-app/tests/starter_and_offline.rs
- **Budget:** 9 / 9
- **Baseline:** existing suite PASS (42 `conjure-core` + 28 `conjure-app` unit + 9 `app.rs` + 9 `studio_shell.rs`)

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_starter_cards_catalog_returns_three_valid_distinct_cards` | `crates/conjure-core/tests/starter_cards.rs` | Starter card catalog missing, invalid, or duplicate IDs/colors | `not yet implemented: starter_cards not yet implemented` |
| AC-2 | `ac2_starter_card_button_saves_selects_and_syncs_generate` | `crates/conjure-app/tests/starter_and_offline.rs` | Starter card button fails to save, select, or sync Generate | `no element keyed "starter-card-dungeon-16bit"` |
| AC-3 | `ac3_provider_switching_preserves_http_base_url` | `crates/conjure-app/tests/starter_and_offline.rs` | Switching to OpenCode/Offline erases HTTP server URL | `no element keyed "gen-provider-opencode"` |
| AC-4 | `ac4_editable_http_url_probed_on_refresh_models` | `crates/conjure-app/tests/starter_and_offline.rs` | HTTP URL not editable or not probed on refresh | `no element keyed "gen-baseurl"` |
| AC-5 | `ac5_discovery_auto_selects_model_without_hijacking_offline` | `crates/conjure-app/tests/starter_and_offline.rs` | Discovery fails to auto-select or hijacks Offline provider | `not yet implemented: apply_discovery not yet implemented` |
| AC-6 | `ac6_empty_discovery_shows_setup_guidance_and_disables_run` | `crates/conjure-app/tests/starter_and_offline.rs` | Empty discovery hides setup guidance or leaves run enabled | `assertion failed: rt.find("gen-setup-help").is_some()` |
| AC-7 | `ac7_offline_provider_generates_deterministic_verified_assets_and_saves` | `crates/conjure-app/tests/starter_and_offline.rs` | Offline mode fails, is non-deterministic, or fails to save | `not yet implemented: add_starter_card not yet implemented` |
| E-1 | `e1_readding_existing_starter_card_is_idempotent` | `crates/conjure-app/tests/starter_and_offline.rs` | Re-adding a starter card duplicates it in store or Library | `no element keyed "starter-card-gameboy-4color"` |
| E-2 | `e2_refresh_with_empty_or_unreachable_custom_url_is_safe` | `crates/conjure-app/tests/starter_and_offline.rs` | Empty/unreachable custom URL crashes or drops local URLs | `not yet implemented: discovery_urls not yet implemented` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-core/src/starter.rs` | `starter_cards`, `starter_card` |
| `crates/conjure-core/src/lib.rs` | `pub mod starter`, `pub use starter::{starter_card, starter_cards}` |
| `crates/conjure-app/src/state.rs` | `GenPanel::provider_name`, `GenPanel::set_base_url` |
| `crates/conjure-app/src/store_io.rs` | `add_starter_card` |
| `crates/conjure-app/src/gen.rs` | `discovery_urls`, `apply_discovery`, `offline_seed`, `run_offline` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-02 | `starter_and_offline` (`crates/conjure-app/tests/starter_and_offline.rs`) | Initialize `Store::create(&dir)` in `temp_root`, wire `gen_tx` + JSON headless script in `ac4`/`e2`, and seed `"no local model servers and no opencode models found"` in `ac5` | Fixture setup bugs prevented `Screen::Browse` and headless `GenCommand::Discover`; approved by user | `337e530` |
