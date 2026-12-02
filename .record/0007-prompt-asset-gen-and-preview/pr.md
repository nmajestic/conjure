## Summary

Add prompt-driven asset generation and a live preview-before-save canvas across Conjure:
- Add a backwards-compatible optional `prompt: Option<String>` field on `AssetRequest` (omitted on serialize when absent/blank; trimmed on deserialize) plus pure `normalize_prompt` and export-safe `slugify_asset_name` helpers in `conjure-core`.
- Upgrade `conjure-agent` `system_prompt` and `user_prompt` to include `AssetRequest.prompt` (when present) and sprite/tileset composition guidance alongside the palette chart, style tokens, and optional style `notes`.
- Add optional `--prompt <text>` to `conjure agent` CLI (rejecting blank `--prompt` with exit code `2` before any model call); MCP `conjure_generate` / `conjure_generate_seeded` automatically accept optional `prompt` in `AssetRequest` JSON.
- Update `conjure-app` Generate panel to default to **sprite**, sync Sprite & Tileset `W × H` to the selected style card's `grid.tile_size`, add the **Asset prompt** box with auto-slugified export-safe **Asset name** (preserving manual edits), make `offline` prompt-sensitive and deterministic, and render generated assets directly in a center **live preview-before-save canvas** (nearest-neighbor zoom `1×`–`8×`, `#1`/`#2`/… multi-tile switcher, `unsaved preview` / `placeholder fallback` status, `save` / `discard`, and clean project-switch isolation).
- Update `docs/reference/desktop-app.md`, `docs/reference/mcp.md`, and `README.md`.

## Acceptance criteria

- [x] AC-1: Backwards-compatible `AssetRequest.prompt` serialization and upgraded style-aware model prompts (`crates/conjure-core/tests/asset_prompt.rs`, `crates/conjure-agent/tests/asset_prompting.rs`).
- [x] AC-2: `conjure agent --prompt` CLI override and MCP `conjure_generate` JSON `prompt` support (`crates/conjure-cli/tests/agent_prompt.rs`, `crates/conjure-mcp/tests/asset_prompt_tool.rs`).
- [x] AC-3: Desktop studio defaults to Sprite and syncs `W × H` to the selected style card's `grid.tile_size` (`crates/conjure-app/tests/prompt_asset_preview.rs`).
- [x] AC-4: Prompt input auto-slugifies export-safe Name, respects custom Name edits, and preserves name-only generation (`crates/conjure-app/tests/prompt_asset_preview.rs`).
- [x] AC-5: Live nearest-neighbor preview-before-save canvas with zoom and multi-tile switcher (`crates/conjure-app/tests/prompt_asset_preview.rs`).
- [x] AC-6: Save, Discard, Regenerate, and project-switch isolation (`crates/conjure-app/tests/prompt_asset_preview.rs`).
- [x] AC-7: Deterministic prompt-sensitive `offline` placeholder previews and blank input guard (`crates/conjure-app/tests/prompt_asset_preview.rs`).

## Checks

- `tests`: `cargo test --workspace` — PASS (including 12 new frozen tests across 5 crates)
- `lint`: `cargo clippy --workspace --all-targets -- -D warnings` — PASS
- `format`: `cargo fmt --all -- --check` — PASS
- `build`: `cargo build --workspace` — PASS
- `audit`: `cargo audit` — PASS (pre-existing `RUSTSEC-2026-0592` on `url 2.5.8` only; zero manifest changes)

## Review

Round 1 Full review across all 8 personas: 8/8 `CLEAR`, `Verdict: approved` (`.record/0007-prompt-asset-gen-and-preview/review.md`).

## Follow-ups

- Part 3 of 4: Run `0008-style-consistency-and-refinement` will add reference exemplars from saved assets and conversational refinement over the previous `CompactSpec`.

## Record

- [spec](.record/0007-prompt-asset-gen-and-preview/spec.md)
- [plan](.record/0007-prompt-asset-gen-and-preview/plan.md)
- [tests](.record/0007-prompt-asset-gen-and-preview/tests.md)
- [implementation](.record/0007-prompt-asset-gen-and-preview/implementation.md)
- [verify](.record/0007-prompt-asset-gen-and-preview/verify.md)
- [review](.record/0007-prompt-asset-gen-and-preview/review.md)
