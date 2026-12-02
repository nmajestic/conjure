# Reference: desktop app

`conjure-app` is a Rune desktop app for everything the CLI does with a
library: browse it, preview assets pixel-exact, export sheets, and run
generation while watching the repair turns live. It uses the Conjure crates
in-process. It does not talk to the MCP server.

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
and pending generation state.

**No library.** Shown when no `.conjure/` is found. It explains why and offers
**initialize library** (which does the same as `conjure init`) alongside **open
folder** to switch to another directory.

**Studio.** A 3-pane layout with a global notice banner directly below the
header (always visible, whether or not an asset is selected):

- **Library (left sidebar):** style cards (display name and mini palette
  swatch) and assets (name, kind, size, short hash, tags). Selecting a style
  card filters the asset list to that card and sets it as Generate's active
  style card. When no style cards exist yet, one-click buttons add built-in
  starter style cards (`dungeon-16bit`, `gameboy-4color`, `cozy-pastel`).
- **Preview & Export (center canvas):**
  - **Preview:** a zoomable (`1×`–`8×`, clamped at both ends), pixel-exact
    render of the indices in the card's palette, with index `0` rendered over a
    two-tone checkerboard transparency backdrop, plus the palette strip,
    dimensions, and hash.
  - **Export:** horizontal strip or grid (with a column count), scale 1–16, and
    a folder picker. It writes the same PNG and manifest as `conjure export` for
    the same inputs, and shows the CLI's exact error text when export is
    refused. See [export.md](export.md).
- **Generate (right panel):** described below.

## Generating

1. Pick a provider: `http` (a local OpenAI-compatible HTTP server), `opencode`,
   or `offline` (deterministic offline placeholder generation, no model or
   server required). For `http`, an editable server URL is preserved across
   provider switches and probed on **refresh models**, automatically selecting
   the first discovered model when none is selected. When 0 models are
   discovered, the panel shows actionable setup guidance (Ollama/LM Studio,
   OpenCode, or Offline) and disables generation until a model is available
   (or `offline` is chosen). Everything else still works.
2. Pick an existing style card (automatically synced when selecting a card in
   the Library, or added via the built-in starter cards), a name, and either
   sprite dimensions (independent **Width** and **Height** steppers) or
   tileset dimensions (independent **Width**, **Height**, and **Count**
   steppers), with `8×8`, `16×16`, and `32×32` size presets. Custom style
   cards can't be authored or edited in the app.
3. Run. Events appear in order as they happen: model call, spec parsed, verify
   failed (with the error count), repair turn N, fallback engaged, passed.
4. When it passes, save the assets with one click. Saving works exactly like
   `conjure save`.

The run state is idle, running, passed or failed. One generation runs at a
time; browsing and export stay usable meanwhile. Cancel stops the run and
discards it. A failed run shows the agent's error text as is, and a run where
the deterministic fallback produced the assets says so.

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

Custom style card authoring or editing, pixel editing, image import, animation timing,
several generations at once, remote models, macOS and Windows builds,
packaging.
