# Plan: Upgrade Rune revision and enable crisp pixel-art preview scaling

- **Run:** 0004-upgrade-rune-nearest-preview
- **Spec:** spec.md (approved)
- **Scale:** S
- **Revision:** 1
- **Status:** approved

## Context
- **Key files:**
  - `Cargo.toml` — workspace root; repeats Rune's `[patch.crates-io]` vendored crate overrides (currently 5 crates at `1505f9210322e9bc75bf0f67c4134dde950fa9d2`).
  - `crates/conjure-app/Cargo.toml` — pins `rune` git revision (`features = ["tooling", "native-file-dialog"]`) and `[dev-dependencies]` (currently `httpmock = "0.8"` only).
  - `Cargo.lock` — locked workspace dependency graph (already contains `png 0.18.1` via `crates/conjure-export/Cargo.toml`).
  - `crates/conjure-app/src/ui.rs` — `preview_pane` (lines 471–520) renders `el().key("preview").aspect_fit(p.w as f32 / p.h as f32).max_h(280.0).pixels_fit(&p.pixels, SurfaceFit::Fit)`.
  - `crates/conjure-app/src/pixels.rs` — builds `rune::Pixels` RGBA buffers with `CHECKER_LIGHT` (`[68, 68, 76, 255]`) and `CHECKER_DARK` (`[44, 44, 50, 255]`) for palette index `0`.
  - `crates/conjure-app/tests/{app.rs,studio_shell.rs,starter_and_offline.rs}` — existing headless UI and `--snap` tests.
- **Conventions:**
  - Conventional Commits with `[T1]` / `[0004]` suffix.
  - Frozen Specflow tests live in dedicated integration test files under `crates/<crate>/tests/*.rs`, never inline in production files.
  - `docs/rules.md` compliance: shell-only change (`conjure-app` + manifests), `conjure-core` untouched, zero credentials, indexed pixels preserved, `docs/reference/desktop-app.md` already documents pixel-exact preview and `docs/architecture.md` already states pinned git revision without hardcoding a SHA.
- **Reuse:**
  - `crates/conjure-app/tests/app.rs` pattern: `Command::new(env!("CARGO_BIN_EXE_conjure-app"))` with `--snap`, `--crop preview`, `--size 1100x760`, `--scale 1`, `--script`, and per-file `Mutex<()>` serialization for GPU/headless snapshot runs.
  - `png = "0.18"` already locked in workspace (`Cargo.lock` `0.18.1` via `crates/conjure-export/Cargo.toml`) for decoding snapped preview PNGs in tests.
  - `conjure_app::pixels::{CHECKER_DARK, CHECKER_LIGHT}` for verifying checkerboard RGB values.
- **Landmines:**
  - Upstream `anomalyco/rune` at `49e88231aa09fdd9467d2febd2180b5c396ef8d6` requires **9** `[patch.crates-io]` entries (up from 5): `wgpu-hal`, `naga`, `winit`, `sctk-adwaita`, `parley_engine`, `accesskit_windows`, `accesskit_atspi_common`, `accesskit_unix`, and `accesskit_macos`. All 9 plus `rune` in `crates/conjure-app/Cargo.toml` must share the exact same `rev`.
  - `crates/conjure-app/Cargo.toml` does not yet list `png` in `[dev-dependencies]`; `write-tests` adds `png = "0.18"` under `[dev-dependencies]` (not frozen) so `crates/conjure-app/tests/nearest_preview.rs` compiles and fails before `T1`, and `T1` preserves that dev-dependency when bumping `rune`.
  - Pre-existing `cargo audit` baseline on `main`: 1 vulnerability (`RUSTSEC-2026-0592` on `url 2.5.8`, fixed in `>=2.5.9`) and 4 unmaintained warnings (`RUSTSEC-2026-0543` `chrono 0.4.45`, `RUSTSEC-2026-0370..0372` `zvariant`/`zbus_names`). `verify` should confirm no *new* vulnerabilities are introduced.
  - Verified upstream API compatibility at `49e88231`: `App`, `AppSpec`, `AppHandle`, `Runtime`, `Env`, `Tx`, `El`, `Pixels`, `SurfaceFit`, `ImageFilter`, `ScrollSpec` (still single `stick_bottom: bool` field), `TextEdit`, `FileDialogKind`, `FileDialogOptions` (used with `..Default::default()`), `tok`, `color`, and `tooling::{Args, headless}` are all present.

## Commands
| Check | Command | Notes |
|---|---|---|
| test | `cargo test --workspace` | headless UI tests use Vulkan / Mesa software driver (`mesa-vulkan-drivers`, `libvulkan1`, `libxkbcommon-dev`) |
| lint | `cargo clippy --workspace --all-targets -- -D warnings` | warnings as errors; verified `clippy 0.1.100` |
| format | `cargo fmt --all -- --check` | check mode only; verified `rustfmt 1.11.0` |
| type-check | `N/A: covered by lint and build` | |
| build | `cargo build --workspace` | verified `cargo` + `rustc` installed |
| audit | `cargo audit` | verified `cargo-audit 0.23.0`; baseline has pre-existing `RUSTSEC-2026-0592` (`url 2.5.8`) + 4 unmaintained warnings |
| skills | `N/A: .agents/, scripts/, and AGENTS.md unchanged` | `bash scripts/check-skills.sh` still passes in CI |
| ci | `.github/workflows/ci.yml` | runs `skills`, `fmt`, `clippy`, `test` on `ubuntu-latest` |

## Approach
Keep the change minimal and single-purpose: bump the pinned `anomalyco/rune` revision to `49e88231aa09fdd9467d2febd2180b5c396ef8d6` in `crates/conjure-app/Cargo.toml` (keeping its existing `features = ["tooling", "native-file-dialog"]`), expand root `Cargo.toml`'s `[patch.crates-io]` to the 9 crates vendored by Rune at that revision, regenerate `Cargo.lock`, and attach `.image_filter(ImageFilter::Nearest)` to the `"preview"` element in `crates/conjure-app/src/ui.rs`. Verify crisp nearest-neighbor rendering end-to-end via black-box `--snap --crop preview` PNG inspection in a dedicated integration test file `crates/conjure-app/tests/nearest_preview.rs` (using the workspace's existing `png = "0.18"` crate in `conjure-app` `[dev-dependencies]`).

### Decisions
| Fork | Chosen | Rejected | Why (user decision) |
|---|---|---|---|
| Preview PNG decoding in tests | Reuse workspace `png = "0.18"` in `conjure-app` `[dev-dependencies]` | Hand-rolled PNG decoder or adding `image` crate | Reuses already-locked `png 0.18.1` (`docs/rules.md` §6) with zero new transitive crates |
| Rune feature flags | Keep existing `features = ["tooling", "native-file-dialog"]` | Custom `default-features = false` feature pruning | Keeps behavior identical and avoids risking regressions in font fallback, portal dialogs, or X11/Wayland support (spec Non-goals) |

## Interfaces
`Cargo.toml` (`[patch.crates-io]`):
```toml
[patch.crates-io]
wgpu-hal = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
naga = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
winit = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
sctk-adwaita = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
parley_engine = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
accesskit_windows = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
accesskit_atspi_common = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
accesskit_unix = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
accesskit_macos = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6" }
```

`crates/conjure-app/Cargo.toml`:
```toml
rune = { git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6", features = ["tooling", "native-file-dialog"] }

[dev-dependencies]
httpmock = "0.8"
png = "0.18"
```

`crates/conjure-app/src/ui.rs` (`preview_pane`):
```rust
use rune::{
    Color, Cx, El, FileDialogOptions, ImageFilter, ScrollSpec, SurfaceFit, col, el, row, spacer,
    text, text_input,
};

// inside preview_pane():
el().key("preview")
    .aspect_fit(p.w as f32 / p.h as f32)
    .max_h(280.0)
    .pixels_fit(&p.pixels, SurfaceFit::Fit)
    .image_filter(ImageFilter::Nearest)
```

## Tasks

### T1: Upgrade Rune pin to `49e88231` and enable nearest-neighbor preview filtering
- **Commit:** `fix(app): upgrade rune and use nearest-neighbor preview filtering [T1]`
- **Files:** `MODIFY Cargo.toml`, `MODIFY crates/conjure-app/Cargo.toml`, `MODIFY Cargo.lock`, `MODIFY crates/conjure-app/src/ui.rs`
- **Depends on:** —
- **Serves:** AC-1, AC-2, AC-3, E-1
- **Change:**
  1. In `Cargo.toml`, update `[patch.crates-io]` to the 9 crates (`wgpu-hal`, `naga`, `winit`, `sctk-adwaita`, `parley_engine`, `accesskit_windows`, `accesskit_atspi_common`, `accesskit_unix`, `accesskit_macos`), all pinned to `git = "https://github.com/anomalyco/rune", rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6"`.
  2. In `crates/conjure-app/Cargo.toml`, update `rune` to `rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6"` (keeping `features = ["tooling", "native-file-dialog"]` and preserving `png = "0.18"` under `[dev-dependencies]`).
  3. Update `Cargo.lock` via Cargo resolution for the new Rune revision.
  4. In `crates/conjure-app/src/ui.rs`, import `ImageFilter` from `rune` and chain `.image_filter(ImageFilter::Nearest)` onto `el().key("preview")` in `preview_pane`.
  5. Do not modify any frozen test file (`crates/conjure-app/tests/nearest_preview.rs`). If any pre-existing test fails due to an upstream Rune behavior change, stop and report `BLOCKED plan-mismatch` rather than editing tests silently.
- **Done check:** `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all -- --check` all exit 0 with 0 failures and 0 warnings.

## Waves
| Wave | Tasks |
|---|---|
| 1 | T1 |

## Coverage
| AC / Edge | Tasks | Dedicated test file |
|---|---|---|
| AC-1 | T1 | `crates/conjure-app/tests/nearest_preview.rs` |
| AC-2 | T1 | `crates/conjure-app/tests/nearest_preview.rs` (+ existing `crates/conjure-app/tests/app.rs` `snap_cli_smoke` & workspace suite) |
| AC-3 | T1 | `crates/conjure-app/tests/nearest_preview.rs` (+ existing `crates/conjure-app/tests/studio_shell.rs`) |
| E-1 | T1 | `crates/conjure-app/tests/nearest_preview.rs` |

## Risks
- **Expanded `[patch.crates-io]` overrides:** Adds 4 additional vendored crate patches from `anomalyco/rune` (`naga`, `sctk-adwaita`, `accesskit_atspi_common`, `accesskit_unix`), increasing future Rune bump touch points from 5 to 9 entries in root `Cargo.toml`.
- **Dev-dependency addition:** Adds `png = "0.18"` to `crates/conjure-app` `[dev-dependencies]` (reuses `png 0.18.1` already locked via `conjure-export`; zero new transitive crates).
- **1,649 upstream Rune commits:** Although public API exports and struct shapes used by `conjure-app` were verified compatible at `49e88231`, subtle headless animation/timing/input differences could surface in existing `conjure-app` integration tests during `T1` or `verify`.
- **`cargo audit` baseline:** Pre-existing `RUSTSEC-2026-0592` (`url 2.5.8`) and 4 unmaintained warnings exist on `main`; `verify` must verify the Rune bump introduces no new security advisories.

## Changelog
- r1: initial plan
