# Tests: Phase 0 reliability and bugfix pack

- **Run:** 0009-reliability-and-bugfix-pack
- **Frozen test commit:** `8857f11`
- **Budget:** 11 tests / 11 max (6 ACs + 5 `test`-tagged edge cases)

## Frozen test files
- `crates/conjure-core/tests/reliability_pack.rs`
- `crates/conjure-agent/tests/reliability_pack.rs`
- `crates/conjure-inference/tests/reliability_pack.rs`
- `crates/conjure-app/tests/reliability_pack.rs`

## Tests
| Test | File | Serves | Bug caught | Red result |
|---|---|---|---|---|
| `ac3_gameboy_4color_has_transparent_slot_and_four_opaque_shades` | `conjure-core/tests/reliability_pack.rs` | AC-3 | `gameboy-4color` missing index-0 transparent slot | `FAIL` (`palette.len() == 4`, expected `5`) |
| `ac4_e1_e2_expand_collects_all_defects_and_caps_at_twenty` | `conjure-core/tests/reliability_pack.rs` | AC-4, E-1, E-2 | Fail-fast `expand` hides later row/tile defects | `FAIL` (`expected row 2 in: row 0 has 3 chars, expected 4`) |
| `ac5_e4_repair_preserves_2d_coordinates_and_clamps_palette` | `conjure-core/tests/reliability_pack.rs` | AC-5, E-4 | `repair` shears 2D rows & wraps OOB indices to `0` | `FAIL` (`left: [1, 2, 3, 2, 1, 1, 0, 0]`, `right: [1, 2, 3, 0, 2, 1, 3, 0]`) |
| `e3_repair_handles_malformed_buffer_zero_width_and_empty_palette` | `conjure-core/tests/reliability_pack.rs` | E-3 | Malformed/zero-width `repair` wraps OOB index to `0` | `FAIL` (`left: [1, 0, 2, 0]`, `right: [1, 3, 2, 0]`) |
| `ac1_card_prompt_lists_valid_outline_enums_and_succeeds_attempt_zero` | `conjure-agent/tests/reliability_pack.rs` | AC-1 | `card_system_prompt` lists invalid `"dark"`/`"colored"` | `FAIL` (`prompt should list 'one' outline`) |
| `ac4_agent_repair_turn_includes_all_expand_defects` | `conjure-agent/tests/reliability_pack.rs` | AC-4 | Repair prompt omits later row defects | `FAIL` (`repair prompt should mention row 2`) |
| `ac2_opencode_config_is_schema_agnostic_and_denies_all_tools` | `conjure-inference/tests/reliability_pack.rs` | AC-2 | OpenCode `conjure` prompt hardcodes pixel-grid rows | `FAIL` (`system prompt must be schema-agnostic`) |
| `ac6_discover_probes_endpoints_concurrently_in_input_order` | `conjure-inference/tests/reliability_pack.rs` | AC-6 | Sequential `discover()` takes >=1.2s for 4x300ms | `FAIL` (`took 1.203s`, expected `< 800ms`) |
| `e6_pooled_http_client_reuses_connection_without_auth_header` | `conjure-inference/tests/reliability_pack.rs` | E-6 | `Client::chat` builds new `reqwest::Client` per call | `FAIL` (`accept_count == 2`, expected `1`) |
| `ac3_gameboy_preview_and_png_export_keep_four_shades_opaque` | `conjure-app/tests/reliability_pack.rs` | AC-3 | Lightest Game Boy shade rendered/exported transparent | `FAIL` (`pixel 1 mismatch`) |
| `ac6_studio_discovery_does_not_block_generation` | `conjure-app/tests/reliability_pack.rs` | AC-6 | `GenCommand::Discover` blocks `GenCommand::Start` | `FAIL` (`generation did not reach RunState::Passed`) |

## Approved test changes
None.
