# Review: Starter style cards, editable HTTP endpoint, auto-discovery, and offline placeholder generation

- **Run:** 0003-starter-cards-and-offline-gen
- **Verdict:** approved

## Round 1 — Full — 038eda6..e15b5f8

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

### AC check (Full / Final rounds)
| AC | Met? | Evidence |
|---|---|---|
| AC-1 | Yes | `crates/conjure-core/src/starter.rs:93-99`, `crates/conjure-core/src/lib.rs:6-15`; `crates/conjure-core/tests/starter_cards.rs::ac1_starter_cards_catalog_returns_three_valid_distinct_cards` |
| AC-2 | Yes | `crates/conjure-app/src/ui.rs:362-395`, `crates/conjure-app/src/store_io.rs:73-95`; `crates/conjure-app/tests/starter_and_offline.rs::ac2_starter_card_button_saves_selects_and_syncs_generate` |
| AC-3 | Yes | `crates/conjure-app/src/state.rs:38-54`, `crates/conjure-app/src/ui.rs:664-706`; `crates/conjure-app/tests/starter_and_offline.rs::ac3_provider_switching_preserves_http_base_url` |
| AC-4 | Yes | `crates/conjure-app/src/ui.rs:707-720`, `crates/conjure-app/src/gen.rs:31-52`; `crates/conjure-app/tests/starter_and_offline.rs::ac4_editable_http_url_probed_on_refresh_models` |
| AC-5 | Yes | `crates/conjure-app/src/gen.rs:54-85`; `crates/conjure-app/tests/starter_and_offline.rs::ac5_discovery_auto_selects_model_without_hijacking_offline` |
| AC-6 | Yes | `crates/conjure-app/src/ui.rs:767-782,957-970`; `crates/conjure-app/tests/starter_and_offline.rs::ac6_empty_discovery_shows_setup_guidance_and_disables_run` |
| AC-7 | Yes | `crates/conjure-app/src/gen.rs:87-143`, `crates/conjure-app/src/ui.rs:957-965,1094-1100`; `crates/conjure-app/tests/starter_and_offline.rs::ac7_offline_provider_generates_deterministic_verified_assets_and_saves` |
| E-1 | Yes | `crates/conjure-app/src/store_io.rs:73-95`; `crates/conjure-app/tests/starter_and_offline.rs::e1_readding_existing_starter_card_is_idempotent` |
| E-2 | Yes | `crates/conjure-app/src/gen.rs:31-52,185-204`; `crates/conjure-app/tests/starter_and_offline.rs::e2_refresh_with_empty_or_unreachable_custom_url_is_safe` |

### Findings
| ID | Severity | Where | Problem | Fails when | Fix | From |
|---|---|---|---|---|---|---|
| — | — | — | — | — | — | — |

### Dropped
| Persona finding | Why disproved |
|---|---|
| — | — |

### Attention (user decision)
| ID | Question | Options | Decision |
|---|---|---|---|
| — | — | — | — |

**Result:** CLEAR
