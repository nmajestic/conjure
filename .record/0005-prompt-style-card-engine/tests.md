# Tests: Prompt-to-style-card generation, optional style notes, and CLI/MCP card tools

- **Run:** 0005-prompt-style-card-engine
- **Frozen test commit:** d19eb55
- **Frozen test files:** `crates/conjure-core/tests/style_card_gen.rs`, `crates/conjure-agent/tests/card_generation.rs`, `crates/conjure-cli/tests/card_commands.rs`, `crates/conjure-mcp/tests/card_tools.rs`
- **Budget:** 15 / 15
- **Baseline:** existing suite PASS

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_style_notes_serde_and_hash_compat` | `crates/conjure-core/tests/style_card_gen.rs` | Serializing `"notes": null` would break existing card hashes | Assertion `!orig_json.contains("\"notes\"")` fails |
| AC-2 | `ac2_style_card_validate_rejects_malformed_fields` | `crates/conjure-core/tests/style_card_gen.rs` | Malformed `id`, `name`, `outline_color`, or zero `grid` dimensions pass `validate()` | `validate()` returns `Ok(())` on blank `id` |
| AC-5, E-7 | `ac5_offline_generate_card_deterministic_and_distinct` | `crates/conjure-core/tests/style_card_gen.rs` | Non-deterministic offline cards, wrong palette/tile size, or panic on punctuation-only prompt | `conjure_core::generate_card` panics `not yet implemented` |
| E-1, E-2 | `e1_e2_card_request_rejects_blank_prompt_and_invalid_bounds` | `crates/conjure-core/tests/style_card_gen.rs` | Blank prompt or out-of-range `palette_size`/`tile_size` accepted | `StyleCardRequest::validate` panics `not yet implemented` |
| AC-1 | `ac1_asset_prompt_includes_style_notes` | `crates/conjure-agent/tests/card_generation.rs` | `style.notes` omitted from asset generation prompt | `httpmock` expects 1 call with `notes` in body, gets 4 repair calls |
| AC-3 | `ac3_card_generation_repairs_and_emits_events` | `crates/conjure-agent/tests/card_generation.rs` | Parse/validation errors not fed into repair turns or events missing | `conjure_agent::generate_card` panics `not yet implemented` |
| AC-4 | `ac4_card_generation_exhausted_repairs_fails_without_fallback` | `crates/conjure-agent/tests/card_generation.rs` | Exhausted repairs return dummy fallback instead of `Err` | `conjure_agent::generate_card` panics `not yet implemented` |
| E-1, E-2, E-4 | `e1_e2_e4_agent_validation_and_code_fences` | `crates/conjure-agent/tests/card_generation.rs` | Invalid request calls model or fenced JSON fails to parse | `conjure_agent::generate_card` panics `not yet implemented` |
| AC-6 | `ac6_cli_card_generate_and_save_card` | `crates/conjure-cli/tests/card_commands.rs` | `card-generate` / `save-card` CLI commands missing or not wired to store | `conjure card-generate` exits 2 (`unknown command`) |
| AC-8 | `ac8_repo_gitignore_ignores_dot_conjure` | `crates/conjure-cli/tests/card_commands.rs` | `.conjure/` remains untracked in repo root | `git check-ignore .conjure/` exits 1 |
| E-1, E-2, E-3 | `e1_e2_e3_cli_card_generate_rejects_bad_inputs` | `crates/conjure-cli/tests/card_commands.rs` | Bad prompt, bounds, or provider/flag combinations accepted | Currently exits 2 as `unknown command` (verified after `T4`) |
| E-5, E-6 | `e5_e6_cli_save_card_rejects_invalid_and_is_idempotent` | `crates/conjure-cli/tests/card_commands.rs` | Invalid card written to store or duplicate save creates 2 rows | `conjure save-card` exits 2 (`unknown command`) |
| AC-7 | `ac7_mcp_generate_card_and_save_card` | `crates/conjure-mcp/tests/card_tools.rs` | `conjure_generate_card` / `conjure_save_card` missing or wrong schema | MCP returns `-32602 tool not found` |
| E-1, E-2, E-3 | `e1_e2_e3_mcp_generate_card_rejects_bad_inputs` | `crates/conjure-mcp/tests/card_tools.rs` | Bad MCP inputs or provider/flag combos not rejected with `is_error: true` | MCP returns `-32602 tool not found` |
| E-5, E-6 | `e5_e6_mcp_save_card_missing_store_and_idempotent` | `crates/conjure-mcp/tests/card_tools.rs` | `conjure_save_card` auto-creates `.conjure/` or duplicates card rows | MCP returns `-32602 tool not found` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-core/src/style.rs` | `Style.notes: Option<String>`, `StyleCardRequest`, `StyleCardRequest::validate(&self) -> Result<(), String>` |
| `crates/conjure-core/src/card_gen.rs` | `pub fn generate_card(request: &StyleCardRequest) -> Result<StyleCard, String>` |
| `crates/conjure-agent/src/card.rs` | `pub struct CardGenResult`, `pub async fn generate_card(...) -> Result<CardGenResult, String>` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-02 | `crates/conjure-agent/tests/card_generation.rs` | Use valid `CompactSpec::Sprite` in `ac1`, valid `Outline::One` in `ac3` invalid-card fixture, and OpenCode `--format json` envelope in stub | Fixture format mismatch with real `CompactSpec`, `StyleCard`, and `OpenCodeCli` | `df3e34f` |
| 2026-12-02 | `crates/conjure-cli/tests/card_commands.rs` | Use valid `Outline::One`/`Shading::TwoTone`/`hex` in `valid_card_json`, OpenCode `--format json` envelope, and full HTTP request drain | Fixture format mismatch with real `StyleCard`, `OpenCodeCli`, and HTTP framing | `df3e34f` |
| 2026-12-02 | `crates/conjure-mcp/tests/card_tools.rs` | Use valid `Outline::One`/`Shading::TwoTone`/`hex` in `sample_valid_card` and `/chat/completions` mock path | Fixture format mismatch with real `StyleCard` and `Client::chat` URL | `df3e34f` |
