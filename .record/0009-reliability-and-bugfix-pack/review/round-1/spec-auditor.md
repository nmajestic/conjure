CLEAR

## AC check

| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | yes | `crates/conjure-agent/src/prompt.rs:147`, `crates/conjure-agent/tests/reliability_pack.rs::ac1_card_prompt_lists_valid_outline_enums_and_succeeds_attempt_zero` |
| AC-2 | yes | `.opencode/opencode.json:7`, `crates/conjure-inference/tests/reliability_pack.rs::ac2_opencode_config_is_schema_agnostic_and_denies_all_tools` |
| AC-3 | yes | `crates/conjure-core/src/starter.rs:45`, `crates/conjure-core/tests/reliability_pack.rs::ac3_gameboy_4color_has_transparent_slot_and_four_opaque_shades`, `crates/conjure-app/tests/reliability_pack.rs::ac3_gameboy_preview_and_png_export_keep_four_shades_opaque` |
| AC-4 | yes | `crates/conjure-core/src/compact.rs:134-265`, `crates/conjure-core/tests/reliability_pack.rs::ac4_e1_e2_expand_collects_all_defects_and_caps_at_twenty`, `crates/conjure-agent/tests/reliability_pack.rs::ac4_agent_repair_turn_includes_all_expand_defects` |
| AC-5 | yes | `crates/conjure-core/src/repair.rs:6-64`, `crates/conjure-core/tests/reliability_pack.rs::ac5_e4_repair_preserves_2d_coordinates_and_clamps_palette` |
| AC-6 | yes | `crates/conjure-inference/src/discover.rs:44-76`, `crates/conjure-app/src/gen.rs:258-323`, `crates/conjure-inference/tests/reliability_pack.rs::ac6_discover_probes_endpoints_concurrently_in_input_order`, `crates/conjure-app/tests/reliability_pack.rs::ac6_studio_discovery_does_not_block_generation` |
| E-1 | yes | `crates/conjure-core/src/compact.rs:134-166`, `crates/conjure-core/tests/reliability_pack.rs::ac4_e1_e2_expand_collects_all_defects_and_caps_at_twenty` |
| E-2 | yes | `crates/conjure-core/src/compact.rs:176-195`, `crates/conjure-core/tests/reliability_pack.rs::ac4_e1_e2_expand_collects_all_defects_and_caps_at_twenty` |
| E-3 | yes | `crates/conjure-core/src/repair.rs:20-52`, `crates/conjure-core/tests/reliability_pack.rs::e3_repair_handles_malformed_buffer_zero_width_and_empty_palette` |
| E-4 | yes | `crates/conjure-core/src/repair.rs:25-39`, `crates/conjure-core/tests/reliability_pack.rs::ac5_e4_repair_preserves_2d_coordinates_and_clamps_palette` |
| E-5 | yes | `crates/conjure-inference/src/discover.rs:44-76` (`no test` in spec) |
| E-6 | yes | `crates/conjure-inference/src/client.rs:6-20,78`, `crates/conjure-inference/tests/reliability_pack.rs::e6_pooled_http_client_reuses_connection_without_auth_header` |
