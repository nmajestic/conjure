# Spec: Desktop studio style card creator and inspector

- **Run:** 0006-studio-style-card-creator
- **Type:** feat
- **Scale:** M
- **Issue:** none
- **Status:** approved

## Problem
Run `0005` added prompt-to-style-card generation and optional style notes to the engine, CLI, and MCP server, but the Conjure desktop studio still has no way to create a custom style card from a prompt or inspect a style card's full palette and art-direction details. Users in the app are limited to the 3 starter cards, and clicking a style card in the Library sidebar leaves the center canvas blank (`"select an asset"`), hiding its color names, hex values, grid settings, and style notes.

## Scope & Behavior
1. **Generate panel mode toggle (`Asset` / `Style Card`) & sidebar entry point:**
   - The right panel retains the shared **Provider** (`http`, `opencode`, `offline`), editable HTTP **Server URL**, **refresh models**, **Models** list, and empty-discovery setup guidance at the top.
   - Directly below model selection, a mode toggle switches between **asset** (existing asset generation controls, default) and **style card** (prompt-to-style-card creator) without resetting the configured provider, server URL, or selected model.
   - The Library left sidebar offers a **`+ new card`** button in the Cards section that switches the right panel directly into **style card** mode.
2. **Prompt-to-style-card creator controls & execution:**
   - **Style card** mode displays:
     - a labeled **Style prompt** text input (e.g., `"Victorian steampunk with brass and warm amber glow"`);
     - a **Palette colors** stepper clamped to `2..=32` (default `8`);
     - **Tile size** presets (`8×8`, `16×16`, `32×32`) and independent **W** / **H** steppers clamped to `1..=128` (default `16×16`);
     - a **generate card** action button (inert/disabled when 0 models are available on `http` or `opencode`, always enabled when idle on `offline`, matching asset generation's availability rule).
   - Submitting an empty or whitespace-only prompt displays the global notice `"style prompt is required"` and makes no model call.
   - Only one generation (asset or style card) runs at a time; while running, **cancel** replaces **generate card** and browsing/export stay usable.
   - On `offline`, clicking **generate card** immediately produces a deterministic valid style card with no network/subprocess calls, records completion events, and stages it as an unsaved pending card.
   - On `http` or `opencode`, clicking **generate card** runs the model-backed card repair loop in the background, streaming ordered progress events (`model call`, `repair turn N`, `spec parsed`, `verify failed: N error(s)`, `passed`). On success, the validated card is staged as a pending card; on failure (exhausted repairs, invalid provider config, or server/subprocess error), the run enters `Failed`, displays the actionable error message, and stages no card.
   - Regenerating while an unsaved pending card exists replaces the pending card with the new result without saving the previous one.
3. **Style Card Inspector (pending & saved) in the center canvas:**
   - Whenever an unsaved pending style card is staged, or whenever a saved style card is selected in the Library sidebar with no asset selected, the center canvas renders the **Style Card Inspector** instead of `"select an asset"`.
   - The inspector displays:
     - the card's display **name**, `id`, and status (`unsaved preview` with **save card** and **discard** buttons, or `saved` with its hash);
     - every palette entry with a color swatch, index, color name, and hex code, explicitly marking index `0` as transparent;
     - grid settings (`W×H`, unit scale) and style tokens (outline, outline color, shading, proportions, era, theme), plus `notes` when present and non-empty.
   - Selecting any saved asset in the Library sidebar switches the center canvas back to the existing pixel-exact **Asset Preview & Export** pane; clicking a card in the Library sidebar clears asset selection and shows that card in the **Style Card Inspector**.
4. **One-click Save Card, Discard, Cancel, & Project switch:**
   - Clicking **save card** persists the pending card to `.conjure/`, clears the pending card, refreshes the Library sidebar, selects the saved card (showing it as saved in the inspector), sets it as Generate's active style card, and switches the right panel to **asset** mode ready to generate assets under that card. Saving an identical card already in `.conjure/` is idempotent (no duplicate card row).
   - Clicking **discard** clears the unsaved pending card (returning the center canvas to the selected saved card's inspector or `"select an asset"`).
   - Clicking **cancel** aborts an in-flight card generation and returns the run state to idle.
   - Switching projects via **open folder** cancels any active card generation and clears any pending card, events, and notes so Project A's card can never be saved into Project B.
5. **Documentation:**
   - Update `docs/reference/desktop-app.md` to document prompt-based style card creation, the Style Card Inspector, and update the "Not in v1" list accordingly.

## Non-goals
- Free-text asset prompt field on asset generation requests or preview-before-save canvas for generated pixel assets (Run `0007`).
- Reference exemplars from saved assets or conversational refinement of generated assets (Run `0008`).
- Interactive per-color palette editing, manual form editing of individual style card fields, or JSON file import.
- Multi-select asset export or running asset and style card generation concurrently.
- Cloud endpoints, API keys, or authentication headers (forbidden by Conjure's local-first rule).

## Acceptance criteria
- **AC-1:** Given the desktop studio open on a project with provider `http`, server URL `http://localhost:1234/v1`, and a selected model, when the user clicks **`+ new card`** in the Library sidebar (or the **style card** mode toggle in Generate) and later switches back to **asset** mode, then the right panel switches cleanly between asset controls and style card creator controls while preserving provider, server URL, and selected model.
- **AC-2:** Given the desktop studio on `offline` in style card mode with 0 HTTP and 0 OpenCode models discovered, prompt `"steampunk brass clockwork"`, palette size `6`, and tile size `16×16`, when the user clicks **generate card**, then generation completes immediately with no network or subprocess calls, stages a valid unsaved pending style card, and renders it in the center **Style Card Inspector** showing its display name, `id`, `16×16` grid, all 6 named palette entries (index `0` labeled transparent), style tokens, and `notes` containing `"steampunk brass clockwork"`.
- **AC-3:** Given a local mock HTTP server in style card mode with prompt `"Victorian steampunk"`, when the first mock reply is invalid JSON and the second reply is a valid style card JSON, then live events stream in order (`model call`, `repair turn 1`, `model call`, `spec parsed`, `passed`) and the validated card appears in the center **Style Card Inspector** ready to save; and when the mock server returns invalid JSON on every attempt, the run enters `Failed`, displays the actionable error message, and stages no pending card.
- **AC-4:** Given an unsaved pending style card displayed in the Style Card Inspector, when the user clicks **save card**, then the card is saved into `.conjure/`, appears in the Library sidebar, becomes the selected Library card (displayed as saved in the inspector), becomes Generate's active style card, switches the right panel to **asset** mode, and clears the pending card; saving the identical card again produces no duplicate card row in the store or Library.
- **AC-5:** Given a library containing a saved style card with non-empty `notes` and a saved asset under that card, when the user selects the style card in the Library sidebar, then the center pane renders the **Style Card Inspector** displaying the card's name, full palette names/hexes (marking index `0` transparent), grid, style tokens, and `notes`; and when the user then selects the asset, the center pane switches to the pixel-exact asset preview and export panel.
- **AC-6:** Given a style card generation is running or has an unsaved pending card in Project A, when the user clicks **cancel** (while running), **discard** (while pending), or switches to Project B via **open folder**, then any active card generation is cancelled, the pending card and card-generation events/notes are cleared, and saving cannot write Project A's card into Project B.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Clicking **generate card** with an empty or whitespace-only style prompt | Displays global notice `"style prompt is required"` and makes 0 model calls | test |
| E-2 | 0 HTTP and 0 OpenCode models discovered while in style card mode on `http` or `opencode` | **generate card** is disabled/inert and setup guidance is visible; switching to `offline` enables **generate card** | test |
| E-3 | Stepping palette color count below `2` or above `32`, or tile width/height below `1` or above `128` | Values clamp at `2..=32` and `1..=128` | test |
| E-4 | Clicking **generate card** again with a new prompt while an unsaved pending card is staged | Replaces the pending card in the Style Card Inspector without saving the prior card | test |
| E-5 | Existing desktop studio, starter card, offline asset generation, and nearest-preview tests | All existing `conjure-app` tests continue to pass unchanged | no test |

## Constraints
- Preserve Conjure's crate layering (`docs/rules.md` §1): `conjure-app` is a thin UI shell calling `conjure-core`, `conjure-agent`, and `conjure-store` with no duplicated validation or generation logic.
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4).
- All automated tests remain 100% deterministic and offline using headless Rune + in-process mocks (`docs/rules.md` §9).
- Keep non-record production code diff focused (~400 lines) and update `docs/reference/desktop-app.md` in the same PR (`docs/rules.md` §11).

## Split
Part 2 of 4 toward the prompt-to-style-card and style-driven image generation vision (each its own Specflow run and PR; this spec covers **Run `0006` only**):
1. **Run `0005` (`0005-prompt-style-card-engine`, merged PR #7):** Optional `Style.notes`, tightened validation, model-backed & offline style card generation, CLI & MCP card tools, `.gitignore`.
2. **Run `0006` (this run, `0006-studio-style-card-creator`):** Desktop studio UI for prompting to create a style card, live event stream, full Style Card Inspector (pending & saved), and one-click save/discard/regenerate.
3. **Run `0007` (`0007-prompt-asset-gen-and-preview`):** Backwards-compatible `AssetRequest.prompt`, upgraded style-aware asset prompting, Generate panel prompt box with auto-slugified export-safe asset name, Sprite default matching card grid size, and live preview-before-save canvas.
4. **Run `0008` (`0008-style-consistency-and-refinement`):** Reference exemplars from saved assets under the active style card and conversational refine prompts over the previous `CompactSpec`.

## Open questions
