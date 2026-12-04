# Reference: desktop app

`conjure-app` is a Rune desktop app for everything the CLI does with a
library: browse it, create and inspect style cards, preview assets pixel-exact,
export sheets, and run generation while watching the repair turns live. It uses
the Conjure crates in-process. It does not talk to the MCP server.

```sh
cargo run -p conjure-app
```

Run it from inside a project. It finds `.conjure/` the same way the CLI does.
v1 targets Linux and needs a GPU session to start.

## Screens

Both screens show the active project path and an **open folder** button in the
header. Opening a folder with an existing `.conjure/` library loads it;
opening an existing writable folder without `.conjure/` silently initializes
`.conjure/` there and opens the studio. Switching projects cancels any active
generation and clears the prior project's selection, preview, export message,
and pending generation state (including any unsaved pending style card, events,
and notes).

**No library.** Shown when no `.conjure/` is found. It explains why and offers
**initialize library** (which does the same as `conjure init`) alongside **open
folder** to switch to another directory.

**Studio.** A 3-pane layout with a global notice banner directly below the
header (always visible, whether or not an asset is selected):

- **Library (left sidebar):** style cards (display name, mini palette swatch,
  and **delete card** action) and assets (nearest-neighbor pixel thumbnail with
  a safe fallback for unreadable blobs, name, kind, size, short hash, tags).
  Selecting a style card clears any asset selection, shows that card in the
  center **Style Card Inspector**, filters the asset list to that card, and sets
  it as Generate's active style card. A **`+ new card`** button in the Cards
  section switches Generate directly into **style card** mode. When no style
  cards exist yet, one-click buttons add built-in starter style cards
  (`dungeon-16bit`, `gameboy-4color`, `cozy-pastel`).
  - **Search, filtering, and tagging:** a search input and tag filter chips
    narrow the asset list; selected assets support adding and removing
    (`untag`) tags, as well as **delete asset** actions.
  - **Multi-select & batch export:** per-asset checkboxes with **select all** /
    **clear** controls track the selected count and feed **Export selected**
    for batch export.
- **Center canvas (Preview, Style Card Inspector & Export):**
  - **Asset Preview:** shown when a saved asset is selected or when a
    generated asset is staged in the live **preview-before-save** canvas.
    Renders a pixel-exact, nearest-neighbor zoomable (`1×`–`8×`, clamped at both
    ends) view of the indices in the card's palette, with a backdrop switcher
    (`checker`, `dark`, `light`, `magenta`), a 1px pixel grid overlay (at zoom
    ≥ `4×`), and a 3×3 tile repeat toggle (within the 16,777,216-pixel cap),
    plus the palette strip, dimensions, and hash (or **`unsaved preview`** /
    **`placeholder fallback`** when generated offline or via deterministic
    fallback), and a **Palette swap** selector to preview any named swap on
    the card (and apply it to **Export**). For multi-tile tilesets, a
    `#1`/`#2`/… tile switcher selects which tile to inspect; for `animation`
    assets, an inline **Animation Player** provides **Play/Pause**, **Step**,
    **FPS** (`4`, `8`, `12`, `16`, `24`), **Loop / Ping-Pong**, and
    **Onion-skin** controls. **save** / **discard** controls persist the staged
    assets to `.conjure/` or clear the preview.
    - **Consistency Wall (`Wall` toggle):** switches the center canvas to a
      side-by-side grid of all assets in the active style card to inspect
      palette, scale, and style consistency at a glance.
    - **Refine bar:** shown below the preview for both unsaved pending previews
      and selected saved assets, letting you enter a follow-up instruction to
      iteratively refine the current asset and stage the updated result in the
      preview.
    - **Pivot controls:** shown for saved assets (hidden on unsaved previews),
      with **`Top-Left`**, **`Center`**, and **`Bottom-Center`** preset buttons
      plus **`X`** and **`Y`** steppers persisted to `asset_pivots`.
  - **Style Card Inspector:** shown when no asset is selected and either an
    unsaved pending style card is staged or a saved style card is selected in
    the Library. Displays the card's display name, `id`, and status
    (**`unsaved preview`** with **save card** and **discard** buttons, or
    **`saved`** with its short hash), every palette entry (swatch, index, color
    name, and hex code, with index `0` explicitly marked `transparent`), grid
    dimensions and unit scale, style tokens (`outline`, `outline_color`,
    `shading`, `proportions`, `era`, `theme`), and `notes` when present and
    non-empty.
    - **Inline Style Card editor (`edit card` / `fork card`):** edit a saved
      card in-place (creating a new content-addressed card on save) or fork it
      under a new `id`/name, import `.hex`/`.gpl`/`.pal` palettes or named
      swaps, and reorder, add, or remove palette slots.
    - **save card** persists the pending card to `.conjure/`, clears the pending
      card, refreshes the Library, selects the saved card in the inspector, sets
      it as Generate's active style card, and switches Generate back to
      **asset** mode (saving an identical card already in `.conjure/` is
      idempotent).
    - **discard** clears the unsaved pending card, returning the center canvas
      to the selected saved card's inspector (or the empty-selection prompt).
  - **Export:** format (`conjure`, `godot`, `aseprite`, `unity`), horizontal
    strip or grid (with a column count), scale 1–16, extrude 0–4, padding 0–16,
    and a folder picker. It writes the same PNG and sidecar files as
    `conjure export` for the same inputs, and shows the CLI's exact error text
    when export is refused. See [export.md](export.md).
- **Generate (right panel):** described below.

Each project persists non-secret UI state in `<project>/.conjure/studio-session.json`
(including active selection, preview/export format, extrude, padding, and
generation settings; restored on open, isolated across project switches,
untouched by `conjure gc`, and never storing credentials).

## Generating

1. **Provider & model (shared):** Pick a provider: `http` (a local
   OpenAI-compatible HTTP server), `opencode`, or `offline` (deterministic
   offline generation, no model or server required). For `http`, an editable
   server URL is preserved across provider switches and probed on **refresh
   models**, automatically selecting the first discovered model when none is
   selected. When 0 models are discovered, the panel shows actionable setup
   guidance (Ollama/LM Studio, OpenCode, or Offline) and disables generation
   until a model is available (or `offline` is chosen). Everything else still
   works.
2. **Mode (`asset` / `style card`):** Directly below model selection, a mode
   toggle switches between **`asset`** (default) and **`style card`** without
   resetting the configured provider, server URL, or selected model.
   - **In `asset` mode:** Pick an existing style card (automatically synced when
     selecting or saving a card, or added via the built-in starter cards), enter
     an **Asset prompt** (which auto-slugifies into an export-safe **Asset
     name** until manually edited or cleared), and choose either **Sprite**
     dimensions (independent **Width** and **Height** steppers, synced by
     default to the selected style card's `grid.tile_size`), **Tileset**
     dimensions (independent **Width**, **Height**, and **Count** steppers),
     or **Animation** dimensions (independent **Width**, **Height**,
     **Frames**, **FPS**, and **Looping** controls), with `8×8`, `16×16`, and
     `32×32` size presets, an optional **`use style examples`** toggle (includes up to 2 compact `<= 32×32` saved assets from
     the active style card as reference exemplars), and **`quality check`** /
     **`self-critique`** toggles. Run to stream events (`model call`, `spec
     parsed`, `verify failed: N error(s)` with detailed verification failure
     diagnostics, `repair turn N`, `fallback engaged`, `passed`) with elapsed
     timing, which stages the result in the center **Asset Preview**
     (**preview-before-save**) with **save** (`conjure save`, persisting full
     provenance visible via `conjure show --meta`) and **discard** controls.
   - **In `style card` mode:** Enter a **Style prompt** (an empty or
     whitespace-only prompt displays the global notice `"style prompt is
     required"` and makes no model call), choose **Palette colors** (`2`–`32`,
     default `8`), and set **Tile size** via `8×8`, `16×16`, `32×32` presets or
     independent **W** / **H** steppers (`1`–`128`, default `16×16`), then click
     **generate card**:
     - On **`offline`**, generation completes immediately with no network or
       subprocess calls, producing a deterministic valid style card and staging
       it in the center **Style Card Inspector**.
     - On **`http`** or **`opencode`**, the background repair loop streams
       ordered events (`model call`, `spec parsed`, `verify failed: N error(s)`,
       `repair turn N`, `passed`). On success, the validated card is staged in
       the **Style Card Inspector**; on failure (exhausted repairs, invalid
       provider config, or server/subprocess error), the run fails with an
       actionable error message and stages no card (no fallback placeholder).
     - Regenerating while an unsaved pending card is staged replaces it without
       saving the previous one. When ready, click **save card** or **discard**
       in the Style Card Inspector.

The run state is idle, running, passed or failed. One generation (asset or style
card) runs at a time; browsing and export stay usable meanwhile. **Cancel**
stops an active run, discards it, and returns the state to idle. A failed run
shows the error text as is, and an asset run where the deterministic fallback
produced the assets says so.

## How it's built

Rune owns the UI thread. A background thread runs a tokio runtime for
generation. The UI sends commands over a channel, and the generation task
sends events back as state updates.

## Testing

Every screen and state is tested headlessly in-process with Rune's offscreen
renderer. Tests tap elements by key and assert on app state; the generation
tests run Rune's headless host so events stream as they would in the real app.
A smoke test also runs the `conjure-app` binary with `--snap`. Generation tests
use a stub model, so nothing touches the network. On machines without a GPU, the tests
need a software Vulkan driver (see [AGENTS.md](../../AGENTS.md#commands)).

## Not in v1

Manual per-color/field style card editing, pixel editing, image import,
several generations at once, remote models, macOS and Windows builds,
packaging.
