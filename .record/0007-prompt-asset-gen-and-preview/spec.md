# Spec: Prompt-driven asset generation and live preview-before-save canvas

- **Run:** 0007-prompt-asset-gen-and-preview
- **Type:** feat
- **Scale:** L
- **Issue:** none
- **Status:** approved

## Problem
Conjure users can now generate and inspect custom style cards (including optional style notes), but generating an asset still accepts only a single short `name` field: there is no free-text asset prompt describing the subject, pose, materials, or details, and entering descriptive phrases in `name` breaks export filename safety. In addition, the desktop studio defaults new asset generation to an 8×8 3-tile tileset regardless of the selected style card's grid size, and generated assets are not shown in the center preview canvas before saving (only showing a text status banner).

## Scope & Behavior
1. **Backwards-compatible optional `prompt` on asset requests:**
   - Asset generation requests accept an optional `prompt` string describing what to draw (subject, pose, materials, silhouette, details).
   - Existing asset request JSON without `prompt` continues to parse unchanged, serializes with `prompt` omitted, and preserves existing behavior for seeded offline generation, CLI, and MCP callers.
   - Blank or whitespace-only `prompt` values in JSON are treated as absent (omitted when serialized and not injected as empty instructions).
2. **Upgraded style-aware asset prompting:**
   - Model-backed asset generation instructions incorporate:
     - the asset `prompt` (when present) as the primary subject directive alongside the asset `name`, kind (`sprite` or `tileset`), and dimensions/tile count;
     - the active style card's full palette index chart (marking index `0` as transparent background), outline style and color, shading, proportions, era, theme, and optional style `notes`;
     - concrete pixel-art composition guidance tailored to `sprite` (centered subject with transparent index `0` background and readable silhouette at the requested grid size) or `tileset` (cohesive set of distinct tiles adhering to the tile grid and palette).
   - When `prompt` is absent, model-backed generation continues to work using `name` and the style card's theme and style tokens.
3. **CLI & MCP asset prompt support:**
   - `conjure agent`, `conjure generate`, MCP `conjure_generate`, and MCP `conjure_generate_seeded` automatically accept optional `"prompt"` in the asset request JSON.
   - `conjure agent <request.json>` also accepts an optional `--prompt <text>` flag that sets or overrides `prompt` for that run; passing a blank or whitespace-only `--prompt` fails immediately with exit code `2` and an actionable error message before any model call.
4. **Desktop Generate panel prompt box, auto-slugified export-safe asset name, and Sprite default synced to card grid:**
   - In **asset** mode, the Generate panel defaults to **sprite** (instead of **tileset**).
   - Whenever a style card is selected (from the Library sidebar, Generate card chips, starter card insertion, or saving a newly created style card), Sprite `W × H` and Tileset tile `W × H` automatically sync to that card's grid `tile_size` (clamped to `1..=128`); the user can still edit `W`, `H`, or kind afterward before generating.
   - In **asset** mode, a labeled **Prompt** text input appears above the **Name** text input:
     - While **Name** has not been manually edited (or after the user clears **Name** back to empty), editing **Prompt** automatically populates **Name** with an export-safe lowercase kebab-case slug (ASCII letters, digits, and `-`, no leading/trailing `-` or `.`, bounded to at most 40 characters, with `"asset"` fallback for punctuation-only prompts) so exporting saved assets never fails filename-safety validation.
     - Once the user manually edits **Name**, subsequent **Prompt** edits leave **Name** unchanged until **Name** is cleared.
     - Submitting with a non-empty **Prompt** and empty **Name** derives the export-safe slug and generates with that name and prompt; submitting with an empty **Prompt** and non-empty **Name** generates with `prompt` omitted; submitting with both **Prompt** and **Name** blank/whitespace-only shows the global notice `"asset prompt or name is required"` and makes 0 model calls.
   - On the `offline` provider, distinct asset prompts for the same style card and name produce distinct deterministic placeholder pixel grids, while repeating the same request reproduces the exact same pixel grid with zero network or subprocess calls.
5. **Live preview-before-save canvas for generated assets:**
   - On asset generation completion (`Passed`) — across `http`, `opencode`, and `offline` — the center canvas immediately renders the unsaved pending asset preview with crisp nearest-neighbor scaling, interactive zoom controls (`1×`, `2×`, `4×`, `8×`), and the active card's palette swatches, without writing to `.conjure/`.
   - The preview header displays the asset name, pixel dimensions, an **`unsaved preview`** status label (plus a **`placeholder fallback`** indicator when offline/fallback generation was used), and **`save`** and **`discard`** buttons.
   - For multi-tile tilesets (`2+` pending tiles), the preview header shows a **tile switcher** (`#1`, `#2`, …) that lets the user inspect each pending tile at the chosen zoom level before saving or discarding.
   - Clicking **`save`** persists the pending asset(s) to `.conjure/`, refreshes the Library sidebar, automatically selects the first newly saved asset so the center canvas transitions from `unsaved preview` to the saved asset preview (enabling Export controls), and clears the pending generation state.
   - Clicking **`discard`** clears the unsaved pending asset preview without writing to `.conjure/` and restores the center canvas to the active saved style card inspector (or `"select an asset"` if none is selected).
   - Regenerating while an unsaved pending asset preview is staged replaces the pending preview on completion without saving the previous result; switching projects via **open folder** cancels any running generation and clears any pending asset preview so Project A's pending asset cannot be saved into Project B.
6. **Documentation:**
   - Update affected docs (`docs/reference/desktop-app.md`, `docs/reference/mcp.md`, and `README.md`) to document optional `prompt` on asset requests, `conjure agent --prompt`, the Generate prompt box with auto-slugified names, Sprite grid syncing, and the live preview-before-save canvas.

## Non-goals
- Reference exemplars from saved assets under the active style card or conversational refinement prompts over a previous `CompactSpec` (Run `0008`).
- Interactive pixel drawing/editing tools on the preview canvas.
- Exporting an unsaved pending asset directly before saving it to `.conjure/`.
- Changing the deterministic pixel output of seeded offline generation (`conjure generate <request.json> <seed>`) for existing requests without `prompt`.
- Cloud endpoints, API keys, or authentication headers (forbidden by Conjure's local-first rule).

## Acceptance criteria
- **AC-1:** Given an existing asset request JSON without `prompt`, when parsed and re-serialized, then it succeeds with `prompt` omitted from the JSON; and given an asset request with `prompt: "brass mechanical owl with glowing amber eyes"` and a style card with `notes: "tarnished brass, copper rivets"`, when model-backed asset generation runs against a local mock HTTP server or stub OpenCode binary, then the prompt sent to the model includes the asset prompt, the style card's palette chart, style tokens, style `notes`, and sprite/tileset composition guidance, and produces verified pixels.
- **AC-2:** Given a valid asset request JSON file and a local mock HTTP server, when running `conjure agent <request.json> --base-url <url> --model <id> --prompt "mossy stone chest"`, then exit code is `0` and the prompt received by the mock server includes `"mossy stone chest"` (overriding any prior request prompt); and when calling MCP `conjure_generate` with `"prompt": "crystal lantern"` inside the request JSON against a local mock HTTP server, then generation succeeds and sends `"crystal lantern"` to the model.
- **AC-3:** Given the desktop studio open on a project, when the app starts in **asset** mode, then the default asset kind is **sprite**; and when the user selects a style card with `8×8` grid tile size and then selects a style card with `16×16` (or custom `24×32`) grid tile size, then Sprite `W × H` and Tileset tile `W × H` sync to `8×8` and then `16×16` (or `24×32`), while remaining editable via the dimension controls before generating.
- **AC-4:** Given the desktop studio in **asset** mode with an active style card, when the user enters `"Brass Mechanical Owl! (v2)"` into **Prompt** without editing **Name**, then **Name** auto-fills with `"brass-mechanical-owl-v2"` and generating, saving, and exporting succeeds with zero filename-safety errors; when the user manually edits **Name** to `"clockwork_owl"` and then edits **Prompt**, then **Name** remains `"clockwork_owl"`; and when **Prompt** is empty and **Name** is `"slime"`, then generation succeeds with `prompt` omitted.
- **AC-5:** Given the desktop studio in **asset** mode with an active style card, when generating a **sprite** (via mock HTTP or `offline`), then on completion 0 new assets are written to `.conjure/` and the center canvas immediately displays the nearest-neighbor preview with `unsaved preview` status, interactive zoom (`1×`/`2×`/`4×`/`8×`), palette swatches, and **save** / **discard** buttons; and when generating a 3-tile **tileset**, then the center canvas displays a tile switcher (`#1`, `#2`, `#3`) that switches the rendered preview across all 3 pending tiles.
- **AC-6:** Given an unsaved pending asset preview in the center canvas, when the user clicks **save**, then the pending asset(s) are persisted to `.conjure/`, appear in the Library sidebar, the first saved asset is selected and displayed as a saved asset in the center canvas (with Export enabled), and the pending preview is cleared; when the user instead clicks **discard**, then 0 new assets are written to `.conjure/` and the center canvas returns to the active saved style card inspector (or `"select an asset"`); and when switching projects via **open folder**, any running generation is cancelled and the pending preview is cleared so it cannot be saved into the newly opened project.
- **AC-7:** Given the desktop studio on the `offline` provider with the same active style card and asset name, when generating once with prompt `"iron sword"` and once with prompt `"wooden shield"`, then both complete offline with zero network/subprocess calls, display the `placeholder fallback` indicator in the unsaved preview, produce distinct pixel grids from each other, and repeating `"iron sword"` reproduces the exact same pixel grid.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Submitting asset generation in the desktop studio with both **Prompt** and **Name** blank or whitespace-only | Displays global notice `"asset prompt or name is required"` and makes 0 model calls | test |
| E-2 | Entering a punctuation-only prompt (e.g. `"!!!"`) or a >60-character prompt with auto-slugified **Name** | Auto-derives a valid, non-empty, export-safe slug (`"asset"` for punctuation-only; capped at ≤40 chars with no trailing hyphen) | test |
| E-3 | Running `conjure agent` with blank/whitespace-only `--prompt "   "` | Exits with code `2` and an actionable error message before any model call | test |
| E-4 | Asset request JSON containing blank/whitespace-only `"prompt": "   "` | Treated as absent (omitted on re-serialization and not injected as blank instructions) | test |
| E-5 | Clicking **generate** again while an unsaved pending asset preview is staged | Replaces the pending preview with the new result on completion without saving the prior asset | test |
| E-6 | Selecting a style card whose grid `tile_size` exceeds the UI stepper maximum `128` | UI dimension controls clamp to `1..=128` without panicking | no test |
| E-7 | Existing workspace test suite after changing Generate's default kind from tileset to sprite | Existing tests continue to pass (updating the existing headless tileset test in `conjure-app` that previously assumed tileset was the default) | no test |

## Constraints
- Preserve Conjure crate layering (`docs/rules.md` §1): pure core (`serde` only, no I/O, no `unwrap`/`expect`/`panic!`), libraries, then thin shells.
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4): never request, store, or transmit API keys or `Authorization` headers.
- All automated tests remain 100% deterministic and offline using headless Rune and in-process mocks (`docs/rules.md` §9).
- Keep non-record production code diff focused (~400 lines) and update affected docs in the same PR (`docs/rules.md` §11).

## Split
Part 3 of 4 toward the prompt-to-style-card and style-driven image generation vision (each its own Specflow run and PR; this spec covers **Run `0007` only**):
1. **Run `0005` (`0005-prompt-style-card-engine`, merged PR #7):** Optional `Style.notes`, tightened validation, model-backed & offline style card generation, CLI & MCP card tools, `.gitignore`.
2. **Run `0006` (`0006-studio-style-card-creator`, merged PR #8):** Desktop studio UI for prompting to create a style card, live event stream, full Style Card Inspector (pending & saved), and one-click save/discard/regenerate.
3. **Run `0007` (this run, `0007-prompt-asset-gen-and-preview`):** Backwards-compatible `AssetRequest.prompt`, upgraded style-aware asset prompting, `conjure agent --prompt`, Generate panel prompt box with auto-slugified export-safe asset name, Sprite default synced to card grid size, and live preview-before-save canvas with tile switcher.
4. **Run `0008` (`0008-style-consistency-and-refinement`):** Reference exemplars from saved assets under the active style card and conversational refine prompts over the previous `CompactSpec`.

## Open questions
