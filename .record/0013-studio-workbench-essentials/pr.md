## Summary
- Add multi-select checkboxes, **select all** / **clear** controls, selected count, and ordered batch spritesheet/manifest export in Studio (`conjure-app`).
- Render nearest-neighbor pixel thumbnails (≤ `32×32`, checkerboard transparency) in Library asset rows with safe fallback for unreadable blobs, reusing existing thumbnails across `refresh`.
- Add case-insensitive Library search, tag filter chips, inline tag add/remove (`untag`) on selected assets, and asset/unreferenced-card deletion.
- Add Asset Preview backdrop switcher (`checker`, `dark`, `light`, `magenta`), 1px pixel grid overlay (at zoom ≥ `4×`), and `3×3` tile repeat (capped within `16,777,216` pixels).
- Persist non-secret per-project preferences to `<project>/.conjure/studio-session.json` (restored on open, isolated across project switches, untouched by `conjure gc`, never storing credentials).
- Add **quality check** and **self-critique** toggles, stream `GenEvent::VerifyDiagnostic` messages and elapsed timing in live events, and persist full generation provenance (`prompt`, `model`, `provider`, `repairs_used`, `parent_hash`, `spec_json`) on **save**.

## Acceptance criteria
- **AC-1:** Multi-select checkboxes, **select all**, **clear**, single-select row click, and ordered batch sheet export (`studio_workbench::ac1_multiselect_select_all_visible_clear_and_batch_sheet_export`).
- **AC-2:** Library pixel thumbnails matching card palette and updating on save (`studio_workbench::ac2_library_pixel_thumbnails_match_card_palette_and_update_on_save`).
- **AC-3:** Case-insensitive search, tag filter, add/remove tags, and asset/card deletion (`studio_workbench::ac3_search_tag_filter_tag_mutations_and_asset_card_deletion`).
- **AC-4:** Preview backdrops, ≥ `4×` pixel grid, and `3×3` tile repeat (`studio_workbench::ac4_preview_backdrops_pixel_grid_threshold_and_3x3_tile_repeat`).
- **AC-5:** Per-project non-secret `studio-session.json` persistence surviving `conjure gc` (`studio_workbench::ac5_session_persistence_restores_preferences_and_survives_gc`).
- **AC-6:** Quality/critique toggles, specific `VerifyDiagnostic` live events, elapsed timing, and provenance saving (`verify_diagnostic_events::ac6_verify_diagnostic_events_emitted_for_asset_and_card_failures`, `studio_workbench::ac6_live_diagnostics_quality_critique_toggles_timing_and_provenance_save`).
- **Edge cases (`E-1`–`E-7`):** All 7 edge cases covered in `crates/conjure-app/tests/studio_workbench.rs`.

## Checks
| Check | Result |
|---|---|
| `cargo test --workspace` | PASS (verify round 6) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS (verify round 6) |
| `cargo fmt --all -- --check` | PASS (verify round 6) |
| `cargo build --workspace` | PASS (verify round 6) |

## Review
- Round 1 (Full, 8 personas): 7 CLEAR, 1 `should-fix` (`F-1` thumbnail cache reuse on `refresh`).
- Round 2 (Fix): `performance` CLEAR, `bug-hunter` `F-2` (`refresh` preserving `state.assets` on error).
- Round 3 (Fix): `bug-hunter` CLEAR, `performance` CLEAR — **Verdict: approved**.

## Follow-ups
- None.

## Record
- [spec.md](.record/0013-studio-workbench-essentials/spec.md)
- [plan.md](.record/0013-studio-workbench-essentials/plan.md)
- [tests.md](.record/0013-studio-workbench-essentials/tests.md)
- [implementation.md](.record/0013-studio-workbench-essentials/implementation.md)
- [verify.md](.record/0013-studio-workbench-essentials/verify.md)
- [review.md](.record/0013-studio-workbench-essentials/review.md)
