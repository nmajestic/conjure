# feat(core,agent,cli,mcp): add prompt-to-style-card generation and card tools

## Summary
Adds prompt-to-style-card generation across Conjure's core, agent, CLI, and MCP layers so users can create validated style cards from natural-language prompts using `http`, `opencode`, or deterministic `offline` providers and save standalone cards into `.conjure/`. Extends `Style` with an optional, backwards-compatible `notes` field (omitted when `None` so existing card hashes stay unchanged) forwarded into asset-generation prompts, tightens `StyleCard::validate()` against malformed model outputs, adds `/.conjure/` to the repository's `.gitignore`, and updates affected docs.

**Dependency notes (`docs/rules.md` §6):**
- Added `serde_json = "1"` to `crates/conjure-core` `[dev-dependencies]` (reusing `serde_json 1.0.154` already locked in the workspace; zero new external or transitive crates) to test JSON round-trip and backwards-compatible `notes` omission in `crates/conjure-core/tests/style_card_gen.rs`.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | Optional `Style.notes` preserves legacy JSON/hash when omitted and is forwarded into asset prompts when present | `ac1_style_notes_serde_and_hash_compat`, `ac1_asset_prompt_includes_style_notes` | pass |
| AC-2 | `StyleCard::validate()` rejects blank `id`/`name`/color names, invalid `outline_color` hex, and zero grid dims/scale while existing cards pass | `ac2_style_card_validate_rejects_malformed_fields` | pass |
| AC-3 | Model-backed `generate_card` (`http` and `opencode`) repairs invalid JSON/card replies, feeds errors back, and emits ordered `GenEvent`s | `ac3_card_generation_repairs_and_emits_events` | pass |
| AC-4 | Exhausting `max_repairs` fails with an actionable error and emits no fallback card | `ac4_card_generation_exhausted_repairs_fails_without_fallback` | pass |
| AC-5 | Deterministic `offline` `generate_card` produces valid repeatable cards (distinct per prompt, handles symbol-only prompts) with zero network/subprocess calls | `ac5_offline_generate_card_deterministic_and_distinct` | pass |
| AC-6 | CLI `conjure card-generate` (`offline`/`http`/`opencode`) outputs valid `StyleCard` JSON and `conjure save-card` saves and lists it in `.conjure/` | `ac6_cli_card_generate_and_save_card` | pass |
| AC-7 | MCP `conjure_generate_card` and `conjure_save_card` generate, save, list, and return non-error contract rejections for invalid cards | `ac7_mcp_generate_card_and_save_card` | pass |
| AC-8 | Repository `.gitignore` ignores root `.conjure/` | `ac8_repo_gitignore_ignores_dot_conjure` | pass |

## Checks
All automated checks passed on `4789275` (verified at `16abf7b`): tests (`cargo test --workspace`), lint (`cargo clippy --workspace --all-targets -- -D warnings`), format (`cargo fmt --all -- --check`), build (`cargo build --workspace`), audit (`cargo audit` — pre-existing `RUSTSEC-2026-0592` baseline on `url 2.5.8` only, 0 new vulnerabilities), and Specflow rule checks (15/15 frozen tests with approved fixture fixes at `df3e34f`). `type-check` is N/A (covered by `clippy` and `build`); `skills` is N/A (`.agents/`, `scripts/`, and `AGENTS.md` unchanged).

## Review
1 round (Full) across all 8 personas: 8/8 `CLEAR`. Fixed before PR: 0 blocking, 0 should-fix, 0 nits.

## Follow-ups
- Run `0006` (`0006-studio-style-card-creator`): desktop studio UI for prompting, previewing, inspecting, and saving style cards.
- Run `0007` (`0007-prompt-asset-gen-and-preview`): `AssetRequest.prompt`, style-aware asset prompting, and live preview-before-save canvas.
- Run `0008` (`0008-style-consistency-and-refinement`): reference exemplars and conversational refinement over `CompactSpec`.

## Record
`.record/0005-prompt-style-card-engine/`
