# Spec: Style-card reference exemplars and conversational asset refinement

- **Run:** 0008-style-consistency-and-refinement
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Even with custom style cards, style notes, and free-text asset prompts, generating multiple assets under the same style card can drift in proportions, outline weight, or palette usage because the model never sees concrete examples of previously approved assets from that card. Additionally, when a generated preview (or an existing saved asset) is close to what the user wants, users can only regenerate from scratch — there is no way to send a conversational refinement instruction over the previous `CompactSpec`.

## Scope & Behavior
1. **Lossless pixel-to-`CompactSpec` encoding & compact reference exemplars:**
   - Any verified sprite or tileset asset can be encoded back into its exact `CompactSpec` palette-character row representation (`'0'`–`'9'`, `'a'`–`'v'`), round-tripping losslessly when expanded again.
   - A reference exemplar carries an asset's name, pixel dimensions, and compact row strings, bounded to compact assets (`width <= 32` and `height <= 32` per tile) so prompt sizes stay bounded for local models.
2. **Few-shot reference exemplars in model-backed generation:**
   - Model-backed asset generation accepts up to `2` optional reference exemplars from the active style card.
   - When non-empty exemplars are provided, the instructions sent to the model include a reference-exemplars section displaying each exemplar's name, dimensions, and compact row strings so the model matches the card's established silhouette proportions, outline weight, shading, and palette mapping.
   - When `0` exemplars are provided, no reference-exemplars section is injected.
3. **Conversational refinement over a previous `CompactSpec`:**
   - Model-backed generation accepts an optional refinement pairing a previous `CompactSpec` with a non-empty refine instruction (e.g., `"add bright gold trim along the top edge"`).
   - When refinement is present, the model conversation includes the system instructions, the asset request, the previous `CompactSpec` JSON as the prior assistant turn, and a follow-up user turn instructing the model to apply the refine instruction while preserving unrequested details and returning only the updated `CompactSpec` JSON.
   - Refined outputs run through the exact same parse → expand → verification → repair loop (`max_repairs`), streaming ordered progress events (`model call`, `repair turn N`, `spec parsed`, `verify failed`, `passed`).
   - Blank or whitespace-only refine instructions are rejected immediately with an actionable error before any model call.
4. **CLI (`conjure agent`) & MCP (`conjure_generate`) support:**
   - **CLI `conjure agent`:** accepts optional flags:
     - `--reference <assets.json>` (repeatable, up to `2` compact exemplars `<= 32×32`; invalid JSON, empty assets, `> 2` references, or oversized `> 32×32` asset fails immediately with exit code `2` and an actionable error before any model call);
     - `--from-assets <assets.json>` paired with `--refine <instruction>` (encodes the prior assets to `CompactSpec` and runs refinement). Passing only one of `--from-assets` / `--refine`, invalid prior assets, or blank/whitespace-only `--refine` fails immediately with exit code `2` before any model call.
   - **MCP `conjure_generate`:** accepts optional backwards-compatible parameters:
     - `reference_hashes`: optional array of up to `2` asset hashes (or unique prefixes) loaded from `.conjure/` (each must belong to the request's style card and be `<= 32×32`; missing `.conjure/`, unknown/ambiguous hash, `> 2` hashes, wrong style card, or oversized asset returns a tool error before any model call);
     - `refine_from`: optional `CompactSpec` JSON object paired with `refine_instruction` (non-empty string). Passing only one of `refine_from` / `refine_instruction`, malformed `refine_from`, or blank `refine_instruction` returns a tool error before any model call.
5. **Desktop Studio: automatic style exemplars toggle & conversational Refine bar:**
   - **Style exemplars toggle in Generate (`asset` mode):**
     - A **`use style examples`** toggle (default **on**) shows how many compact (`<= 32×32`) saved assets from the active style card will be attached (up to `2`, selected deterministically from the active style card; assets from other cards or `> 32×32` are excluded).
     - When **on** and ≥1 eligible saved asset exists for the active card, clicking **run** attaches up to 2 exemplars to the generation request; when **off** (or when 0 eligible assets exist), 0 exemplars are attached.
   - **Conversational Refine bar in center canvas:**
     - Shown on **both** an unsaved pending asset preview and any selected saved asset preview, providing a labeled **Refine** text input and a **refine** action button (inert/disabled while a run is active or when 0 models are available on `http`/`opencode`; always enabled when idle on `offline`).
     - Submitting a blank or whitespace-only refine prompt displays the global notice `"refine prompt is required"` and makes 0 model calls.
     - Refining an **unsaved pending asset** sends its current `CompactSpec` + refine instruction (and active exemplars if enabled) to the model (or deterministically synthesizes a distinct refined placeholder from previous pixels + refine instruction on `offline`), replacing the pending preview on completion without saving to `.conjure/`. Chaining multiple refinements operates cumulatively on each latest pending result.
     - Refining a **selected saved asset** encodes that saved asset into its `CompactSpec` and opens the refined result as an **unsaved pending preview** (`unsaved preview`, `save`/`discard`) without modifying or overwriting the original saved asset in `.conjure/` until the user clicks **save**.
     - Cancelling an in-flight refinement returns to idle cleanly; switching projects via **open folder** cancels active refinement and clears the refine input and pending preview so cross-project saves cannot occur.
6. **Documentation:**
   - Update `docs/reference/desktop-app.md`, `docs/reference/mcp.md`, and `README.md` to document style-card reference exemplars, conversational refinement in the Studio, CLI `--reference` / `--from-assets` / `--refine` flags, and MCP `reference_hashes` / `refine_from` / `refine_instruction` parameters.

## Non-goals
- Multimodal image/PNG attachment to vision models (exemplars remain token-efficient indexed `CompactSpec` text grids).
- Branching refinement history tree or multi-step undo stack (linear iterative refinement over the latest preview only).
- Automatic downsampling or cropping of assets larger than `32×32` for exemplars (oversized assets are skipped by auto-selection and rejected with an actionable error when explicitly supplied).
- Cloud endpoints, API keys, or authentication headers (forbidden by Conjure's local-first rule).

## Acceptance criteria
- **AC-1:** Given a verified sprite asset and a verified 2-tile tileset asset, when encoded back into `CompactSpec` and expanded again under the same request, then the expanded pixel grids are byte-identical to the original assets; and encoding a compact (`<= 32×32`) asset into a reference exemplar preserves its name, dimensions, and exact palette-character rows while rejecting any asset with width or height `> 32` or mismatched pixel count.
- **AC-2:** Given a local mock HTTP server and an asset request with 2 reference exemplars from the active style card, when model-backed generation runs, then the prompt sent to the model contains a reference-exemplars section with both exemplars' names, dimensions, and compact rows and returns verified pixels; and when 0 exemplars are supplied, no reference-exemplars section appears in the prompt.
- **AC-3:** Given a local mock HTTP server or stub OpenCode binary, a previous `CompactSpec`, and refine instruction `"add bright gold trim along the top edge"`, when model-backed refinement runs, then the request sent to the model contains the previous `CompactSpec` JSON and `"add bright gold trim along the top edge"`, runs the standard verify/repair loop streaming progress events, and returns verified updated pixels.
- **AC-4:** Given a valid request JSON, a compact exemplar assets JSON, and a prior assets JSON against a local mock HTTP server, when running `conjure agent <request.json> --base-url <url> --model <id> --reference <exemplar.json> --from-assets <prev.json> --refine "widen the wings"`, then exit code is `0`, stdout parses as valid JSON assets, and the request received by the mock server includes both the exemplar rows and the prior `CompactSpec` + `"widen the wings"`.
- **AC-5:** Given an initialized `.conjure/` store with a saved compact (`<= 32×32`) asset under the request's style card and a local mock HTTP server, when calling MCP `conjure_generate` with `reference_hashes: [<saved_hash>]`, `refine_from: <compact_spec>`, and `refine_instruction: "brighter outline"`, then generation succeeds (`is_error: false`, `used_fallback: false`), returns verified assets, and the mock server receives both the saved exemplar rows and the refinement turn.
- **AC-6:** Given a project in Desktop Studio with a style card having 2 compact (`16×16`) saved assets and 1 oversized (`64×64`) saved asset (plus 1 saved asset on a different card), when the user selects that card in Generate (`asset` mode) against a local mock HTTP server, then the **use style examples** toggle defaults to **on** showing `2` eligible examples and clicking **run** sends both `16×16` exemplars (excluding the `64×64` asset and the other card's asset); and when toggled **off**, clicking **run** sends 0 exemplars.
- **AC-7:** Given an unsaved pending asset preview in Desktop Studio (on mock HTTP or `offline`), when the user enters `"make the eyes glow gold"` in **Refine** and clicks **refine**, then refinement runs over the current pending `CompactSpec`, replaces the pending preview without writing to `.conjure/`, and a second refine operates over the updated pixels; and given a selected **saved asset** in Library, when the user enters a refine prompt and clicks **refine**, then an unsaved refined preview opens (`unsaved preview`, `save`/`discard`) while the original saved asset in `.conjure/` remains unchanged until **save** is clicked.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Submitting a blank/whitespace-only refine instruction in library, CLI (`--refine "   "`), MCP (`refine_instruction: "   "`), or Desktop Studio | Rejected immediately before any model call (library error / CLI exit `2` / MCP tool error / Studio notice `"refine prompt is required"`) | test |
| E-2 | Passing only one of `--refine` / `--from-assets` in CLI, or only one of `refine_from` / `refine_instruction` in MCP | Rejected immediately with an actionable error before any model call | test |
| E-3 | Passing `> 2` references, an oversized (`> 32×32`) reference, or a wrong-card reference hash in CLI `--reference` or MCP `reference_hashes` | Rejected immediately with an actionable error before any model call | test |
| E-4 | Clicking **refine** in Desktop Studio on `offline` provider with two different refine instructions over the same pending asset | Produces distinct deterministic refined pixel grids with zero network/subprocess calls and displays `placeholder fallback` | test |
| E-5 | Cancelling an in-flight refinement or switching projects via **open folder** while refining or with a refine prompt staged | Aborts active run, clears refine prompt and pending preview, and prevents saving into the newly opened project | test |
| E-6 | Existing workspace test suite across all 7 crates | All existing tests continue to pass unchanged | no test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): pure core (`serde` only, no I/O, no `unwrap`/`expect`/`panic!`), libraries, then thin shells.
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4): never request, store, or transmit API keys or `Authorization` headers.
- All automated tests remain 100% deterministic and offline using headless Rune and in-process mocks (`docs/rules.md` §9).
- Keep non-record production code diff focused (~400 lines) and update affected docs in the same PR (`docs/rules.md` §11).

## Split
Part 4 of 4 (final run) toward the prompt-to-style-card and style-driven image generation vision (this spec covers **Run `0008` only**):
1. **Run `0005` (`0005-prompt-style-card-engine`, merged PR #7):** Optional `Style.notes`, tightened validation, model-backed & offline style card generation, CLI & MCP card tools, `.gitignore`.
2. **Run `0006` (`0006-studio-style-card-creator`, merged PR #8):** Desktop studio UI for prompting to create a style card, live event stream, full Style Card Inspector (pending & saved), and one-click save/discard/regenerate.
3. **Run `0007` (`0007-prompt-asset-gen-and-preview`, merged PR #9):** Backwards-compatible `AssetRequest.prompt`, upgraded style-aware asset prompting, `conjure agent --prompt`, Generate panel prompt box with auto-slugified export-safe asset name, Sprite default synced to card grid size, and live preview-before-save canvas with tile switcher.
4. **Run `0008` (this run, `0008-style-consistency-and-refinement`):** Lossless pixel-to-`CompactSpec` encoding, style-card reference exemplars (up to 2 compact `<= 32×32` assets) with Studio toggle, and conversational refinement over previous `CompactSpec` across engine, CLI, MCP, and Desktop Studio (pending & saved previews).

## Open questions
