# Tests: Style-card reference exemplars and conversational asset refinement

- **Run:** 0008-style-consistency-and-refinement
- **Frozen test commit:** 60e3017
- **Frozen test files:** `crates/conjure-core/tests/compact_exemplars.rs`, `crates/conjure-agent/tests/exemplars_and_refinement.rs`, `crates/conjure-cli/tests/agent_refine_refs.rs`, `crates/conjure-mcp/tests/generate_refine_refs.rs`, `crates/conjure-app/tests/consistency_and_refinement.rs`
- **Budget:** 12 / 12 (7 ACs + 5 `test`-tagged edge cases)
- **Baseline:** existing suite PASS

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_compact_from_assets_round_trips_sprite_and_tileset` | `crates/conjure-core/tests/compact_exemplars.rs` | Lossy pixel-to-`CompactSpec` encoding or missing dimension/index guards | `todo!("stub")` in `compact_from_assets` |
| AC-1 | `ac1_exemplar_from_asset_preserves_rows_and_rejects_oversized` | `crates/conjure-core/tests/compact_exemplars.rs` | Oversized `> 32x32` or blank-named exemplar accepted | `todo!("stub")` in `exemplar_from_asset` |
| AC-2 | `ac2_reference_exemplars_included_in_prompt_and_omitted_when_empty` | `crates/conjure-agent/tests/exemplars_and_refinement.rs` | Exemplar rows omitted from prompt or empty section injected | `todo!("stub")` in `generate_with_context` |
| AC-3 | `ac3_conversational_refinement_over_http_and_opencode_with_repair_loop` | `crates/conjure-agent/tests/exemplars_and_refinement.rs` | Refinement drops previous `CompactSpec`, instruction, or repair loop | `todo!("stub")` in `generate_with_context` |
| E-1 | `e1_blank_refine_instruction_rejected_before_model_call` | `crates/conjure-agent/tests/exemplars_and_refinement.rs` | Blank refine instruction hits model | `todo!("stub")` in `generate_with_context` |
| AC-4 | `ac4_cli_agent_reference_and_refine_flags_sent_to_model` | `crates/conjure-cli/tests/agent_refine_refs.rs` | CLI `--reference` / `--from-assets` / `--refine` rejected or dropped | Exit code 2 (`error: unknown flag "--reference"`) |
| E-1, E-2, E-3 | `e1_e2_e3_cli_agent_rejects_invalid_refine_and_reference_flags_before_model_call` | `crates/conjure-cli/tests/agent_refine_refs.rs` | Invalid CLI refine/reference flags reach model | Negative invariant (passes now; guards against regression) |
| AC-5 | `ac5_mcp_conjure_generate_with_reference_hashes_and_refinement` | `crates/conjure-mcp/tests/generate_refine_refs.rs` | MCP `conjure_generate` ignores `reference_hashes` or `refine_*` | HTTP mock 404 (body missing exemplar/refinement) |
| E-1, E-2, E-3 | `e1_e2_e3_mcp_conjure_generate_rejects_invalid_refine_and_reference_params` | `crates/conjure-mcp/tests/generate_refine_refs.rs` | Invalid MCP `reference_hashes` or `refine_*` params not rejected | `conjure_generate` succeeded instead of returning error |
| AC-6 | `ac6_auto_style_exemplars_toggle_filters_card_and_size_and_respects_off` | `crates/conjure-app/tests/consistency_and_refinement.rs` | `use style examples` toggle missing, includes wrong card/`>32`, or ignores off | `gen-use-exemplars` not rendered (`""`) |
| AC-7, E-4 | `ac7_and_e4_refine_pending_and_saved_assets_and_offline_determinism` | `crates/conjure-app/tests/consistency_and_refinement.rs` | Refine missing on pending/saved preview, overwrites store, or non-deterministic offline | `todo!("stub")` in `set_refine_prompt` |
| E-1, E-5 | `e1_and_e5_blank_refine_guard_cancel_and_project_switch_isolation` | `crates/conjure-app/tests/consistency_and_refinement.rs` | Blank refine not guarded or cancel/open_project leaks refine state | `todo!("stub")` in `set_refine_prompt` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-core/src/compact.rs` | `MAX_EXEMPLAR_DIM`, `MAX_EXEMPLARS`, `ReferenceExemplar`, `asset_to_rows`, `compact_from_assets`, `exemplar_from_asset` |
| `crates/conjure-core/src/lib.rs` | Re-export `MAX_EXEMPLAR_DIM`, `MAX_EXEMPLARS`, `ReferenceExemplar`, `asset_to_rows`, `compact_from_assets`, `exemplar_from_asset` |
| `crates/conjure-agent/src/gen.rs` | `Refinement`, `GenContext`, `generate_with_context` |
| `crates/conjure-agent/src/lib.rs` | Re-export `GenContext`, `Refinement`, `generate_with_context` |
| `crates/conjure-mcp/src/params.rs` | `GenerateParams.{reference_hashes, refine_from, refine_instruction}` |
| `crates/conjure-app/src/state.rs` | `GenPanel.{use_exemplars, refine_prompt, refine_prompt_edit}`, `set_refine_prompt` |
| `crates/conjure-app/src/gen.rs` | `GenCommand::Start.context`, `offline_refine_seed`, `run_offline_refine` |
| `crates/conjure-app/src/store_io.rs` | `eligible_exemplars`, `load_exemplars` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-02 | `ac3_conversational_refinement_over_http_and_opencode_with_repair_loop` | Capture final CLI arg and emit NDJSON text event in OpenCode stub | `OpenCodeCli::chat` passes prompt as final arg and parses NDJSON `type=text` | b88ccb0 |
| 2026-12-02 | `ac4_cli_agent_reference_and_refine_flags_sent_to_model` | Serialize real `Vec<Asset>` JSON in `write_assets_json` and assert `"01"`/`"10"` rows | Helper used invented schema instead of `conjure_core::Asset` | b88ccb0 |
| 2026-12-02 | `ac7_and_e4_...` & `e1_and_e5_...` | Return valid `CompactSpec` JSON in mock helpers and set `Provider::Offline` on offline `Runtime`s | Helpers used invented schema and offline `Runtime`s defaulted to `Provider::Http` | b88ccb0 |
| 2026-12-02 | `ac1_compact_from_assets_round_trips_sprite_and_tileset` | Populate `test_style_card()` with 32 valid palette colors | Test sprites used pixel indices 0..32 while `test_style_card()` had only 2 colors | 51309f8 |
