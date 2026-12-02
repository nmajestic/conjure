# Spec Auditor — Run 0005 Round 1

CLEAR

## AC check
| AC | Met? | Evidence (file:line, test) |
|---|---|---|
| AC-1 | Yes | `crates/conjure-core/src/style.rs:46-47` (`Style.notes` with `#[serde(default, skip_serializing_if = "Option::is_none")]`), `crates/conjure-agent/src/prompt.rs:216-223` (`system_prompt` includes `style notes:`); `ac1_style_notes_serde_and_hash_compat`, `ac1_asset_prompt_includes_style_notes` |
| AC-2 | Yes | `crates/conjure-core/src/style.rs:128-167` (`StyleCard::validate` checks `id`, `name`, `grid.tile_size`, `grid.unit_scale`, `style.outline_color`, and palette color `name`); `ac2_style_card_validate_rejects_malformed_fields` |
| AC-3 | Yes | `crates/conjure-agent/src/card.rs:69-126` (`generate_card` repair loop, error feedback, and ordered `GenEvent` emissions); `ac3_card_generation_repairs_and_emits_events` |
| AC-4 | Yes | `crates/conjure-agent/src/card.rs:122-125` (returns `Err` on exhausted repairs with no fallback); `ac4_card_generation_exhausted_repairs_fails_without_fallback` |
| AC-5 | Yes | `crates/conjure-core/src/card_gen.rs:1439-1488` (`conjure_core::generate_card` deterministic offline synthesis); `ac5_offline_generate_card_deterministic_and_distinct` |
| AC-6 | Yes | `crates/conjure-cli/src/main.rs:848-1017` (`run_card_generate`, `run_save_card`); `ac6_cli_card_generate_and_save_card` |
| AC-7 | Yes | `crates/conjure-mcp/src/server.rs:2170-2243,2253-2275` (`conjure_generate_card`, `conjure_save_card` returning `OkCard { ok: false, error }` on validation failure); `ac7_mcp_generate_card_and_save_card` |
| AC-8 | Yes | `.gitignore` includes `.conjure/`; `ac8_repo_gitignore_ignores_dot_conjure` |
