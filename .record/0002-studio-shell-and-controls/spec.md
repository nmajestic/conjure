# Spec: Usable studio shell, project switcher, and fixed desktop controls

- **Run:** 0002-studio-shell-and-controls
- **Type:** feat
- **Scale:** M
- **Issue:** none
- **Status:** approved

## Problem
The Conjure desktop app is currently difficult to use in practice: preview, export, and generation controls are stacked in one unlabeled vertical scroll column; error and status notices are hidden whenever no asset is selected; users cannot open or switch project folders; selecting a style card neither filters the asset list nor syncs the active card for generation; transparent pixels disappear into the dark background; zoom wraps around from `8×` back to `1×`; and a single `-`/`+` control mutates width, height, and tile count all at once.

## Scope & Behavior
1. **Top studio bar, project switcher, and global notice banner:**
   - Both the no-library screen and the main studio screen display the active project directory path and an **Open Folder** button.
   - Opening a folder with an existing `.conjure/` library loads it into the studio screen; opening an existing writable folder without `.conjure/` silently creates `.conjure/` there and lands directly on the studio screen.
   - Switching projects cancels any running generation and clears stale state from the prior project (selected card, selected assets, preview, export message, pending generated assets, generation events/notes). If opening/creating fails, the current project stays untouched and an actionable `error: ...` message appears.
   - A global notice banner renders directly below the top bar whenever a notice is set, visible regardless of whether any asset is selected.
2. **3-pane studio layout & card-filtered sidebar:**
   - The studio screen lays out three distinct side-by-side panes with independent scrolling and bordered card containers: **Library** (left sidebar), **Preview & Export** (center canvas), and **Generate** (right panel).
   - Sidebar style cards show clean display names with mini palette swatches (instead of raw IDs and hashes). Selecting a card filters the asset list to that card's assets and automatically sets that card as Generate's active style card.
   - Identical pixels saved under multiple names render as distinct selectable rows with unique keys.
3. **Pixel-exact viewer with transparency backdrop & clamped zoom:**
   - Transparent pixels (palette index `0`) render over an alternating two-tone checkerboard backdrop so silhouettes are clearly readable, while opaque pixels retain their exact palette colors.
   - Zoom steps (`1×`, `2×`, `4×`, `8×`) clamp at `1×` and `8×` instead of wrapping around.
4. **Labeled controls & independent generation dimensions:**
   - Every input and section has a visible label.
   - Sprite mode has independent **Width** and **Height** steppers (`1..=128`); tileset mode has independent **Width**, **Height** (`1..=128`), and **Count** (`1..=32`) steppers; plus one-click size presets (`8×8`, `16×16`, `32×32`) that update width and height without changing count.
5. **Documentation:** Update desktop app documentation to reflect the studio layout, project switching, card filtering, checkerboard preview, clamped zoom, and independent dimension controls.

## Non-goals
- Built-in starter style cards, typed `Offline` provider, editable HTTP base URL, or custom URL discovery (Run `0003`).
- In-app custom Style Card creation/editing or JSON import (Run `0004`).
- Multi-select asset sheet export, prompt brief field, or preview-before-save canvas (later runs).
- Persisting recent project folders across restarts, or any credential/API-key handling.

## Acceptance criteria
- **AC-1:** Given the app on either the no-library screen or the studio screen, when the user opens a folder containing an existing `.conjure/` library, then the app switches its active project to that folder, displays its path in the header, loads its style cards and assets on the studio screen, and clears any prior selection, preview, and export message.
- **AC-2:** Given the app on either screen, when the user opens an existing writable folder with no `.conjure/` library, then Conjure silently creates `.conjure/` in that folder and lands directly on the studio screen for the new empty library.
- **AC-3:** Given a generation is running or has unsaved pending assets in Project A, when the user switches to Project B, then the active generation is cancelled, Project A's pending assets and event log are cleared, and saving targets Project B only.
- **AC-4:** Given the studio screen with 0 assets selected at `1100×760`, when rendered and when a validation error is triggered (e.g., pressing `run` with no style card or empty name), then the left library sidebar, center inspector pane, and right generate pane render side by side as three distinct columns, and the error appears immediately in the global notice banner without selecting an asset.
- **AC-5:** Given a library containing two style cards (Card A with asset `hero` and Card B with asset `slime`), when the user selects Card A in the sidebar, then the asset list displays only `hero` (excluding `slime`) and the Generate panel's active style card automatically updates to Card A.
- **AC-6:** Given a stored asset with both transparent (palette index `0`) and opaque pixels, when rendered in the preview, then transparent pixels display an alternating two-tone opaque checkerboard pattern while opaque pixels preserve their exact palette RGB values, and pressing zoom-out at `1×` stays at `1×` while pressing zoom-in at `8×` stays at `8×`.
- **AC-7:** Given the Generate panel in sprite mode at `16×16`, when the user increments Width once and decrements Height once, then sprite dimensions become `17×15`; and in tileset mode at `8×8 ×3`, incrementing Count once produces `8×8 ×4` without changing width or height, while pressing the `16×16` preset sets tile size to `16×16` without changing count.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Picking a path where opening or creating `.conjure/` fails (regular file or read-only directory) | Active project, screen, and loaded cards/assets stay unchanged, and the global notice banner shows `error: ...` | test |
| E-2 | Identical pixels saved under two distinct names (`floor_a`, `floor_b`) under one card | Both appear in the filtered asset list with distinct element keys and can be selected independently | test |
| E-3 | Stepping width, height, or count past min (`1`) or max (`128` / `32`) | Values clamp at bounds | no test |
| E-4 | User cancels the native folder dialog | No state changes occur | no test |

## Constraints
- Preserve Conjure's local-first, zero-credentials rule (`docs/rules.md` §4) and crate layering (`docs/rules.md` §1).
- All tests must be deterministic and offline using headless Rune (`docs/rules.md` §9).
- Update `docs/reference/desktop-app.md` in the same PR (`docs/rules.md` §11).
- Keep code diff focused (~400 lines excluding `.record/`).

## Split
Ordered usability runs (each its own Specflow run and PR; this spec covers **Run `0002` only**):
1. **Run `0002` (this run, `0002-studio-shell-and-controls`):** Studio header + Library/Generate tabs, persistent global notice banner, project folder switcher, card-filtered sidebar + Generate card sync, checkerboard preview + clamped zoom, and independent W/H/count controls + size presets.
2. **Run `0003` (`0003-starter-cards-and-offline-gen`):** Pure starter style cards in `conjure-core` + 1-click add in UI, typed `Provider` enum (`Http`/`OpenCode`/`Offline`), editable HTTP base URL probed on async refresh with auto-select, actionable setup guidance, and offline placeholder generation.
3. **Run `0004` (`0004-style-card-editor-and-iteration`):** Custom Style Card creator/JSON import, preview-before-save canvas, prompt brief field, and multi-select sheet export (split further if needed).

## Open questions
None.
