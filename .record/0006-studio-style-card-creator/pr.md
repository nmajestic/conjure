## Summary

Add the Studio style card creator and center-pane Style Card Inspector to `conjure-app`:
- Add `+ new card` (`library-new-card`) in the Library sidebar and an `asset` / `style card` mode toggle (`gen-mode-asset`, `gen-mode-card`) in the Generate panel, preserving provider, server URL, and model.
- Add style card creator controls (`card-prompt`, palette stepper `2..=32`, tile presets `8×8`/`16×16`/`32×32`, `W`/`H` steppers `1..=128`, `card-gen-run`, shared `gen-cancel`, `gen-note`, `gen-events`) wired to `generate_style_card` via `conjure-gen`.
- Add the center-pane Style Card Inspector (`card-inspector`) for unsaved pending cards (`unsaved preview`, `Save to library`, `Discard`) and saved cards (`saved · <hash8>`), displaying the full named palette swatches (index `0` marked `transparent`), grid, style tokens, and `notes`.
- Isolate pending/selected/running state cleanly on save, discard, cancel, and `open_project`, and document the UI in `docs/reference/desktop-app.md`.

## Acceptance criteria

- [x] AC-1: `+ new card` and `asset` / `style card` mode toggle switch to style card creator mode while preserving provider/server URL/model (`style_card_creator.rs`).
- [x] AC-2: Style card generation creates an unsaved pending card with `unsaved preview` and `Save to library` / `Discard` actions, without mutating the store (`style_card_creator.rs`).
- [x] AC-3: `Save to library` persists the card to `.conjure/cards/`, refreshes the library, and transitions the inspector to `saved · <hash8>` (`style_card_creator.rs`).
- [x] AC-4: `Discard` clears the pending card without writing to disk and restores the previous selection (`style_card_creator.rs`).
- [x] AC-5: Selecting any saved style card opens `card-inspector` with full named palette swatches, grid, style tokens, and `notes` (`style_card_creator.rs`).
- [x] AC-6: Cancel during style card generation leaves the store unchanged and keeps no partial card; `open_project` clears pending/running card state (`style_card_creator.rs`).

## Checks

- `tests`: `cargo test --workspace` — PASS (including 9 tests in `conjure-app/tests/style_card_creator.rs`)
- `lint`: `cargo clippy --workspace --all-targets -- -D warnings` — PASS
- `format`: `cargo fmt --all -- --check` — PASS
- `build`: `cargo build --workspace` — PASS
- `audit`: `cargo audit` — pre-existing `RUSTSEC-2026-0592` (`url 2.5.8`) only; zero manifest changes

## Review

Round 1 Full review across all 8 personas: 8/8 `CLEAR`, `Verdict: approved` (`.record/0006-studio-style-card-creator/review.md`).

## Follow-ups

- Part 2 of 4: Run `0007-prompt-asset-gen-and-preview` will add style-card-driven prompt asset generation and preview.

## Record

- [spec](.record/0006-studio-style-card-creator/spec.md)
- [plan](.record/0006-studio-style-card-creator/plan.md)
- [tests](.record/0006-studio-style-card-creator/tests.md)
- [implementation](.record/0006-studio-style-card-creator/implementation.md)
- [verify](.record/0006-studio-style-card-creator/verify.md)
- [review](.record/0006-studio-style-card-creator/review.md)
