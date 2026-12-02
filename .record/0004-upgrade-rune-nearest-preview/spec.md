# Spec: Upgrade Rune revision and enable crisp pixel-art preview scaling

- **Run:** 0004-upgrade-rune-nearest-preview
- **Type:** fix
- **Scale:** S
- **Issue:** none
- **Status:** approved

## Problem
The desktop app is pinned to an older `anomalyco/rune` revision (`1505f9210322e9bc75bf0f67c4134dde950fa9d2`, 2026-11-18) that only supports bilinear texture filtering when scaling pixel buffers. When small sprites or tiles (such as `8×8` or `16×16`) are scaled up to fit the desktop preview viewport, bilinear interpolation blurs pixel boundaries into soft gradients instead of rendering the crisp, pixel-exact edges expected of a pixel-art studio. The older revision also lacks 1,649 upstream commits containing Linux/Wayland/Niri resize-band, clipboard, IME, and NVIDIA Vulkan memory fixes.

## Scope & Behavior
1. **Upgrade pinned Rune revision:** Advance the pinned `anomalyco/rune` dependency revision (and its required workspace crate overrides) from `1505f9210322e9bc75bf0f67c4134dde950fa9d2` to `49e88231aa09fdd9467d2febd2180b5c396ef8d6` so the workspace builds, runs, and passes all checks on the newer revision.
2. **Crisp nearest-neighbor preview scaling:** Render the desktop app's asset preview with nearest-neighbor sampling so upscaled pixel art displays sharp texel edges and exact palette/checkerboard colors instead of bilinearly blended edges.
3. **Preserved behavior:** Keep all existing desktop screens, layout, controls, zoom behavior (`1×`–`8×` clamped), starter style cards, generation providers (HTTP, OpenCode, Offline), export output, and CLI/MCP/core behavior unchanged.

## Non-goals
- Adopting upstream UI widget kits or redesigning existing Studio controls or layout.
- Adding a user-facing toggle between blurry (linear) and crisp (nearest-neighbor) preview filtering.
- Refactoring preview pixel-buffer ownership or adding unrelated new UI features from the newer framework revision (such as native modal dialogs or custom grid layouts).
- Custom style card editing, JSON import, or multi-select sheet export (separate runs).
- Unpinning Rune from an explicit git commit revision (upstream has no versioned releases).

## Reproduction (fix only)
1. Open a Conjure library containing a small pixel-art asset (e.g., `2×2` or `8×8`) with adjacent contrasting palette colors in the desktop app.
2. Select the asset so it renders upscaled in the center preview viewport.
- **Expected:** Every pixel of the asset renders as a sharp-edged block using only the asset's exact palette colors (and checkerboard backdrop colors for transparent index `0`), with no blended intermediate colors along texel boundaries.
- **Actual:** Upscaling applies bilinear filtering, producing soft, blurred intermediate RGB gradients along every texel boundary.

## Acceptance criteria
- **AC-1:** Given a stored `2×2` sprite with four distinct opaque palette colors (`#ff0000`, `#00ff00`, `#0000ff`, `#ffffff`), when the asset is selected and rendered upscaled in the desktop app preview at `1×` zoom, then every interior pixel of the rendered sprite preview is within ±2 per RGB channel of one of those four palette colors, with 0 blurred boundary pixels differing from all four palette colors by more than 10 in any RGB channel.
- **AC-2:** Given the workspace pinned to `anomalyco/rune` commit `49e88231aa09fdd9467d2febd2180b5c396ef8d6`, when the full workspace test suite, linter (warnings as errors), formatter check, and workspace build are executed, then every check passes with 0 failures and 0 warnings, and the desktop app headless snapshot smoke command exits 0 with a non-empty PNG.
- **AC-3:** Given a stored asset containing both transparent (palette index `0`) and opaque pixels, when viewed in the desktop app preview across zoom levels `1×`, `2×`, `4×`, and `8×`, then transparent regions display the two-tone checkerboard backdrop, opaque regions preserve exact palette colors without blurring across texel boundaries, and zoom controls clamp at `1×` and `8×`.

## Edge cases
| # | Case | Expected | Test? |
|---|---|---|---|
| E-1 | Non-square sprite (e.g., `2×4`) scaled up in the preview viewport | Preserves `1:2` aspect ratio without distortion and renders sharp nearest-neighbor texel edges with 0 blurred boundary pixels | test |
| E-2 | Asset larger than the preview viewport bounds (downscaled to fit) | Fits within the preview container without panic or overflow | no test |
| E-3 | No asset selected on the Studio screen | Placeholder text (`select an asset`) renders unchanged without errors | no test |

## Constraints
- Pin the Rune UI framework dependency (and its required workspace crate overrides) to `anomalyco/rune` commit `49e88231aa09fdd9467d2febd2180b5c396ef8d6` (explicitly requested by user).
- Preserve Conjure's local-first, zero-credentials invariant (`docs/rules.md`) and crate layering.
- All automated tests must run deterministically and offline without a display server or network access.
- Keep code diff focused and well under 400 lines (excluding `.record/` and lockfile churn).

## Split
Not split.

## Open questions
None.
