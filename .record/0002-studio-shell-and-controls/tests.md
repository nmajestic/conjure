# Tests: Usable studio shell, project switcher, and fixed desktop controls

- **Run:** 0002-studio-shell-and-controls
- **Frozen test commit:** 9ef7f09
- **Frozen test files:** crates/conjure-app/tests/studio_shell.rs
- **Budget:** 9 / 9
- **Baseline:** existing suite PASS (36 existing tests in `conjure-app`)

## Tests
| AC / Edge | Test | File | Bug caught | Fails now because |
|---|---|---|---|---|
| AC-1 | `ac1_open_existing_project_switches_root_loads_data_and_clears_stale_state` | `crates/conjure-app/tests/studio_shell.rs` | Opening existing project fails to switch root or clear stale state | `no element keyed "open-project"` |
| AC-2 | `ac2_open_empty_writable_folder_silently_creates_store_and_opens_studio` | `crates/conjure-app/tests/studio_shell.rs` | Opening empty writable folder fails to create store or land on Browse | `no element keyed "open-project"` |
| AC-3 | `ac3_switch_project_cancels_running_generation_and_clears_pending` | `crates/conjure-app/tests/studio_shell.rs` | Switching project fails to cancel active generation or clear pending/events | `not yet implemented` |
| AC-4 | `ac4_three_pane_studio_layout_and_always_visible_global_notice` | `crates/conjure-app/tests/studio_shell.rs` | Workbench and gen not laid out side-by-side or global notice hidden when 0 assets selected | `workbench (320+780) should be left of gen (332)` |
| AC-5 | `ac5_selecting_card_filters_assets_and_syncs_generate_card` | `crates/conjure-app/tests/studio_shell.rs` | Selecting card fails to filter assets or sync generate card | `slime should be hidden when Card A is selected` |
| AC-6 | `ac6_checkerboard_transparency_and_clamped_zoom` | `crates/conjure-app/tests/studio_shell.rs` | Transparent pixels lack checkerboard or zoom wraps instead of clamping | `not yet implemented` |
| AC-7 | `ac7_independent_dimension_steppers_and_size_presets` | `crates/conjure-app/tests/studio_shell.rs` | Dimension steppers or size presets missing or coupled | `no element keyed "gen-w-plus"` |
| E-1 | `e1_failed_project_open_preserves_current_project_and_shows_error_notice` | `crates/conjure-app/tests/studio_shell.rs` | Failed project open mutates state or omits error notice | `no element keyed "browse-asset-ec0c1b8c"` |
| E-2 | `e2_identical_pixels_under_two_names_render_distinct_selectable_rows` | `crates/conjure-app/tests/studio_shell.rs` | Identical pixels under two names collide in sidebar keys or selection | `first row should render` |

## Stubs
| File | Signatures stubbed |
|---|---|
| `crates/conjure-app/src/state.rs` | `CardRow.palette`, `GenPanel.run_id` |
| `crates/conjure-app/src/store_io.rs` | `open_project`, `palette: Vec::new()` in `refresh` |
| `crates/conjure-app/src/pixels.rs` | `CHECKER_LIGHT`, `CHECKER_DARK`, `pub fn palette_rgba`, `compose_rgba` |

## No new tests (refactor / chore / docs only)
n/a

## Approved test changes
| Date | Test | Change | Why | Commit |
|---|---|---|---|---|
| 2026-12-02 | `ac6_checkerboard_transparency_and_clamped_zoom` (`crates/conjure-app/tests/studio_shell.rs`) | Use `vec![0, 0, 1, 0]` and assert `(0,0)=CHECKER_LIGHT`, `(1,0)=CHECKER_DARK`, `(0,1)=fg`, `(1,1)=CHECKER_LIGHT` | `(1,1)` has `(x+y)%2 == 0` (`CHECKER_LIGHT`), not `CHECKER_DARK`; approved by user | `af490f2` |
| 2026-12-02 | `ac3_switch_project_cancels_running_generation_and_clears_pending` (`crates/conjure-app/tests/studio_shell.rs`) | Assert `matches!(rx.try_recv(), Ok(conjure_app::r#gen::GenCommand::Cancel))` | Strengthen assertion so non-`Cancel` commands fail (`R1-F2`); approved by user | `fdf5faa` |
