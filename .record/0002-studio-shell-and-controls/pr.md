# feat(app): redesign 3-pane studio layout, project switcher, and controls

## Summary
Redesigns `conjure-app` into a 3-pane desktop studio (`library` | `workbench` | `gen`) with an always-visible `studio-header` (`project-path`, `open-project`) and global `app-notice` banner. Adds non-walking `open_project` project switching that silently creates `.conjure/` on empty writable folders, cancels active generations via `run_id` guards, and preserves the current project on failure. Adds card-filtered asset browsing synced with Generate, aliased-asset key deduplication, checkerboard transparency preview with clamped zoom (`1×`–`8×`), and independent W/H/Count steppers with `8×8`/`16×16`/`32×32` presets.

## Acceptance criteria
| AC | Behavior | Test | Result |
|---|---|---|---|
| AC-1 | Opening an existing project switches root, loads library, and clears stale selection/preview/notice/gen state | `ac1_open_existing_project_switches_root_loads_data_and_clears_stale_state` | pass |
| AC-2 | Opening an empty writable folder silently creates `.conjure/` and lands on Browse | `ac2_open_empty_writable_folder_silently_creates_store_and_opens_studio` | pass |
| AC-3 | Switching projects while generating cancels the run, bumps `run_id`, and clears pending/events | `ac3_switch_project_cancels_running_generation_and_clears_pending` | pass |
| AC-4 | Studio renders `library`, `workbench`, and `gen` side-by-side with `app-notice` visible even when 0 assets are selected | `ac4_three_pane_studio_layout_and_always_visible_global_notice` | pass |
| AC-5 | Selecting a style card filters the asset list and syncs `r#gen.card_hash` | `ac5_selecting_card_filters_assets_and_syncs_generate_card` | pass |
| AC-6 | Transparent pixels render checkerboard in preview (`palette_rgba[0]` stays transparent) and zoom clamps to `1..=8` | `ac6_checkerboard_transparency_and_clamped_zoom` | pass |
| AC-7 | Generate exposes independent W/H/Count steppers and `8×8`/`16×16`/`32×32` presets without altering `tile_count` | `ac7_independent_dimension_steppers_and_size_presets` | pass |
| E-1 | Failed `open_project` preserves the current project and sets an error notice | `e1_failed_project_open_preserves_current_project_and_shows_error_notice` | pass |
| E-2 | Identical-pixel assets under two names render distinct selectable rows | `e2_identical_pixels_under_two_names_render_distinct_selectable_rows` | pass |

## Checks
All automated checks passed on `1570a3e`: tests, lint (warnings as errors), format, build, audit (pre-existing baseline advisories only; `deps PASS`), and Specflow rule checks. `type-check` is covered by clippy and build.

## Review
2 rounds across applicable personas. Fixed before PR: 0 blocking, 2 should-fix, 0 nits.

## Follow-ups
- Run `0003-starter-cards-and-offline-gen`: built-in starter style cards, typed `Provider` enum (`Http`/`OpenCode`/`Offline`), editable HTTP base URL, setup guidance, and offline placeholder generation.

## Record
`.record/0002-studio-shell-and-controls/`
