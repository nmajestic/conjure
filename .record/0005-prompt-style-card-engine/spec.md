# Spec: Prompt-to-style-card generation, optional style notes, and CLI/MCP card tools

- **Run:** 0005-prompt-style-card-engine
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Conjure users cannot yet create a custom style card from a text prompt: cards must either be picked from the 3 built-in starters or hand-authored as raw JSON, and style cards lack an optional free-form notes field for richer art direction (materials, lighting, motifs). In addition, style card validation currently misses several malformed fields a language model might emit (blank ids/names, invalid outline hex, zero grid sizes), neither the CLI nor the MCP server exposes prompt-based card generation or standalone card saving, and local `.conjure/` libraries created inside the Conjure source repository show up as untracked files.

## Scope & Behavior
1. **Optional style notes (backwards-compatible):**
   - A style card's `style` object supports an optional `notes` string for richer visual guidance (e.g., materials, lighting, motifs, silhouette conventions).
   - Existing style card JSON without `notes` continues to parse unchanged, serializes without a `notes` key, and keeps its exact existing content hash.
   - When `notes` is present and non-empty on a style card, asset generation includes those notes in the instructions sent to the model.
2. **Tightened style card validation:**
   - Validating a style card enforces, in addition to 2–32 unique valid hex palette colors:
     - non-empty (not whitespace-only) `id`, `name`, and every palette color `name`;
     - valid hex color (`#RRGGBB` or `#RRGGBBAA`) on `style.outline_color`;
     - positive `grid.tile_size` width and height (`> 0`) and positive `grid.unit_scale` (`> 0`).
   - Every validation failure returns an actionable error message naming the specific violation.
3. **Model-backed prompt-to-style-card generation (`http` and `opencode`):**
   - Accepts a non-empty style prompt plus optional `palette_size` (`2..=32`) and optional `tile_size` (`w > 0, h > 0`).
   - Instructs the model to return a single `StyleCard` JSON object with palette index `0` as the transparent background, cohesive named colors, valid outline/shading values, slug-safe `id`, and descriptive `notes`.
   - Extracts JSON leniently (tolerating code fences and surrounding prose), parses and validates the card, and on any parse or validation failure feeds the exact error back to the model for up to `max_repairs` (default `3`) repair turns while emitting progress events.
   - If all repair turns fail, returns an actionable error describing the final parse or validation failure and never returns a dummy fallback card.
4. **Deterministic offline style card generation (`offline`):**
   - Accepts the same non-empty prompt and optional `palette_size` / `tile_size` and deterministically synthesizes a valid `StyleCard` with zero network or subprocess calls.
   - Repeated calls with the same inputs produce the identical card; different prompts produce distinct cards (slug-safe `id`, readable `name`, requested or default palette count with unique valid hex colors and transparent index `0`, requested or default positive `tile_size`, and `notes` preserving the prompt).
5. **CLI commands (`conjure`):**
   - `conjure card-generate <prompt> --base-url <url> --model <id> [--palette-size <n>] [--tile-size <WxH>]`
   - `conjure card-generate <prompt> --provider opencode --model <id> [--palette-size <n>] [--tile-size <WxH>]`
   - `conjure card-generate <prompt> --provider offline [--palette-size <n>] [--tile-size <WxH>]`
   - Prints the generated `StyleCard` JSON to stdout (repair/note lines to stderr) and exits `0` on success or `2` with `error: ...` on failure.
   - `conjure save-card <card.json>`: reads and validates a `StyleCard` JSON file, saves it into `.conjure/` (initializing `.conjure/` in the current directory if none is found, matching `conjure save`), prints `{"card_hash": "<64-char hex>"}` to stdout, and exits `0` (or `2` with `error: ...` on failure).
6. **MCP tools (`conjure-mcp`):**
   - `conjure_generate_card`: accepts `prompt`, `provider` (`"http"`, `"opencode"`, or `"offline"`), `model` (required for `http`/`opencode`, refused for `offline`), `base_url` (required for `http`, refused for `opencode`/`offline`), optional `palette_size`, optional `tile_size`, and optional `max_repairs`; returns `{"style_card": ..., "repairs_used": <n>}` on success or a tool error on invalid input or exhausted repairs.
   - `conjure_save_card`: accepts `style_card` JSON, validates it, and saves it into the existing `.conjure/` store (never auto-creating `.conjure/`, matching `conjure_save`). Returns `{"card_hash": "<64-char hex>"}` on success, a normal contract result `{"ok": false, "error": "..."}` when validation fails, or a tool error when the JSON is malformed or `.conjure/` is missing.
7. **Repository `.gitignore` and documentation:**
   - Add `.conjure/` to the Conjure repository's `.gitignore` so local test libraries created inside this repository are ignored by git.
   - Update affected docs (`README.md`, `docs/architecture.md`, `docs/reference/mcp.md`, `docs/reference/store.md`) in the same PR.

## Non-goals
- Desktop studio UI for prompting, previewing, and inspecting style cards (Run `0006`).
- Free-text asset prompt field on asset generation requests and preview-before-save canvas in the desktop app (Run `0007`).
- Reference exemplars and conversational refinement of generated assets (Run `0008`).
- Interactive editing of individual palette colors or style fields in the desktop app.
- Cloud endpoints, API keys, or authentication headers (forbidden by Conjure's local-first rule).

## Acceptance criteria
- **AC-1:** Given an existing style card JSON without `notes`, when parsed, validated, and re-serialized, then it succeeds with `notes` omitted from the JSON and an unchanged card hash; and given a style card with `"notes": "tarnished brass, copper rivets, warm amber glow"`, when serialized and used to generate an asset, then `notes` is preserved in JSON and appears in the asset-generation instructions sent to the model.
- **AC-2:** Given a style card with any of: blank `id`, blank `name`, blank palette color `name`, invalid `outline_color` hex, `tile_size` width `0`, `tile_size` height `0`, or `unit_scale` `0`, when validated, then validation fails with an actionable error message naming the invalid field; and all existing starter and demo style cards continue to pass validation.
- **AC-3:** Given a local mock HTTP server or stub OpenCode binary and the prompt `"Victorian steampunk with brass and warm amber glow"`, when generating a style card where the first reply is invalid JSON or fails card validation and the second reply is a valid style card JSON, then generation succeeds on repair turn 1 with `repairs_used: 1`, sends the first error back in the repair prompt, emits ordered progress events for model call, repair turn, second model call, and pass, and returns the validated card.
- **AC-4:** Given a local mock HTTP server or stub OpenCode binary that returns invalid JSON or invalid style cards on every attempt through `max_repairs`, when generating a style card, then generation returns an error describing the last parse or validation failure and produces no fallback card.
- **AC-5:** Given the `offline` provider and prompt `"steampunk clockwork"` with `palette_size: 8` and `tile_size: 16×16`, when generating a style card with no model servers or OpenCode binary available, then generation succeeds with zero network/subprocess calls, produces a valid style card with 8 unique palette colors, `16×16` tile size, non-empty `notes` containing the prompt, and identical output across repeated runs, while a different prompt produces a distinct card.
- **AC-6:** Given a project directory, when running `conjure card-generate "steampunk brass" --provider offline --palette-size 6 --tile-size 16x16`, then exit code is `0` and stdout parses as a valid `StyleCard` with 6 palette colors and `16×16` tile size (and `--base-url`/`--model` and `--provider opencode`/`--model` work against mocks); and when running `conjure save-card <card.json>`, then exit code is `0`, stdout prints `{"card_hash": "<64-char hex>"}`, and `conjure ls` lists the saved card.
- **AC-7:** Given an MCP server over an initialized `.conjure/` store, when a client calls `conjure_generate_card` (with `http`, `opencode`, or `offline`) and passes the returned card to `conjure_save_card`, then `conjure_generate_card` returns `{"style_card": ..., "repairs_used": ...}`, `conjure_save_card` returns `{"card_hash": "<64-char hex>"}`, and `conjure_list` includes that card; and calling `conjure_save_card` with a card failing validation returns `{"ok": false, "error": "..."}` as a normal (non-error) contract result.
- **AC-8:** Given the Conjure repository root with an untracked `.conjure/` directory, when `.gitignore` is checked via `git check-ignore .conjure/`, then `.conjure/` is ignored by git.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Blank or whitespace-only `prompt` in library, CLI `card-generate`, or MCP `conjure_generate_card` | Rejected immediately with an actionable error before any model call | test |
| E-2 | `palette_size` outside `2..=32` or `tile_size` with `0` width/height (or unparseable `--tile-size`) | Rejected immediately with an actionable error before any model call | test |
| E-3 | Invalid provider/flag combinations (`http` without `base_url` or `model`, `opencode` with `base_url` or without `model`, `offline` with `base_url` or `model`, unknown provider) | Rejected with an actionable error | test |
| E-4 | Model wraps valid style card JSON in markdown code fences with surrounding prose | Extracted leniently, validated, and returned with `repairs_used: 0` | test |
| E-5 | `conjure save-card` given an invalid style card, or `conjure_save_card` called when no `.conjure/` exists | CLI exits `2` with `error: ...` without writing; MCP returns tool error `no .conjure/ found (run conjure init)` without creating `.conjure/` | test |
| E-6 | Saving the same style card twice via `conjure save-card` or `conjure_save_card` | Idempotent: returns the same `card_hash` with a single card row in the store | test |
| E-7 | Prompt consisting solely of punctuation/symbols (e.g. `"!!!"`) in `offline` mode | Produces a valid non-empty slug `id` and `name` passing validation | test |
| E-8 | Existing asset generation, verification, store, export, CLI, MCP, and desktop tests after adding optional `notes` and stricter validation | All existing tests continue to pass unchanged | no test |

## Constraints
- Follow Conjure crate layering (`docs/rules.md` §1): pure core (`serde` only, no I/O, no `unwrap`/`expect`/`panic!`), libraries, then thin shells.
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4): never request, store, or transmit API keys or `Authorization` headers.
- All automated tests remain 100% deterministic and offline using in-process mocks/stubs (`docs/rules.md` §9).
- Keep non-record production code diff focused (~400 lines) and update affected docs in the same PR (`docs/rules.md` §11).

## Split
Ordered runs toward the full prompt-to-style-card and style-driven image generation vision (each its own Specflow run and PR; this spec covers **Run `0005` only**):
1. **Run `0005` (this run, `0005-prompt-style-card-engine`):** Optional style `notes`, tightened `StyleCard` validation, model-backed & offline prompt-to-style-card generation, CLI & MCP card commands/tools, and repo `.gitignore` entry for `.conjure/`.
2. **Run `0006` (`0006-studio-style-card-creator`):** Desktop studio UI for prompting to create a style card, live event stream, full Style Card Inspector (pending & saved), and one-click save/regenerate.
3. **Run `0007` (`0007-prompt-asset-gen-and-preview`):** Backwards-compatible `AssetRequest.prompt`, upgraded style-aware asset prompting, Generate panel prompt box with auto-slugified export-safe asset name, Sprite default matching card grid size, and live preview-before-save canvas.
4. **Run `0008` (`0008-style-consistency-and-refinement`):** Reference exemplars from saved assets under the active style card and conversational refine prompts over the previous `CompactSpec`.

## Open questions
