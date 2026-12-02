## Summary
- Add lossless `asset_to_rows`, `compact_from_assets`, and `exemplar_from_asset` (`<= 32×32`, `MAX_EXEMPLAR_DIM = 32`, `MAX_EXEMPLARS = 2`) in `conjure-core`
- Add backwards-compatible `Refinement`, `GenContext`, and `generate_with_context` in `conjure-agent`
- Add `--reference`, `--from-assets`, and `--refine` flags to `conjure agent` CLI and `reference_hashes`, `refine_from`, and `refine_instruction` parameters to `conjure_generate` MCP tool
- Add `use style examples` toggle and center-pane **Refine** bar (on both unsaved pending previews and selected saved assets) in `conjure-app`
- Update `docs/reference/desktop-app.md`, `docs/reference/mcp.md`, and `README.md` (completing Part 4 of 4 of the prompt-to-style-card and style-driven image generation roadmap)

## Acceptance criteria
- `conjure-core`: `asset_to_rows` round-trips PNG assets losslessly; `compact_from_assets` derives a `CompactSpec`; `exemplar_from_asset` skips oversized (`> 32×32`) assets and caps at 2 exemplars
- `conjure-agent`: `generate_with_context` passes exemplars and refinement context to the provider while keeping `generate` backwards-compatible
- `conjure-cli`: `conjure agent` accepts `--reference`, `--from-assets`, and `--refine`
- `conjure-mcp`: `conjure_generate` accepts `reference_hashes`, `refine_from`, and `refine_instruction`
- `conjure-app`: `use style examples` toggle (default on, up to 2 compact `<= 32×32` saved assets) and **Refine** bar on pending previews and selected saved assets
- Docs: `docs/reference/desktop-app.md`, `docs/reference/mcp.md`, and `README.md` updated

## Checks
- `cargo test --workspace` — PASS (verify round 2)
- `cargo clippy --workspace --all-targets -- -D warnings` — PASS
- `cargo fmt --all -- --check` — PASS
- `cargo build --workspace` — PASS
- `cargo audit` — PASS (pre-existing `RUSTSEC-2026-0592` on `url 2.5.8` only; zero manifest changes)

## Review
- Round 1: 6 CLEAR, 2 `should-fix` (`F-1`, `F-2` fixed in `d9233fd` and `7389fe6`)
- Round 2: `bug-hunter` CLEAR, `consumer` CLEAR — **Verdict: approved**

## Follow-ups
- None

## Record
- `.record/0008-style-consistency-and-refinement/`
