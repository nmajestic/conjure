# Spec Auditor — Round 1

**Status:** CLEAR

| AC / Edge | Met? | Evidence |
|---|---|---|
| AC-1 | Yes | `store_io::open_project` opens `.conjure/`, updates `state.root`, `cards`, `assets`, `screen = Screen::Browse`, and clears `selected_card`, `selection`, `preview`, `export.message`, and `r#gen` state; `project-path` and `open-project` render in both `no_library` and `browse` (`studio-header`). |
| AC-2 | Yes | `store_io::open_project` calls `Store::create(dir)` when `!dir.join(".conjure").exists()`, loads library, and sets `Screen::Browse`. |
| AC-3 | Yes | `store_io::open_project` increments `r#gen.run_id`, sends `GenCommand::Cancel` when `RunState::Running`, clears `pending` and `events`, and updates `state.root`; `gen.rs` guards all `handle.update` closures with `s.r#gen.run_id != run_id`. |
| AC-4 | Yes | `ui::browse` lays out `library_panel`, `workbench`, and `gen_cockpit` in a horizontal `row()` (`body`), and renders `app-notice` directly below `studio-header` whenever `s.notice` is `Some(...)`, independent of `s.selection`. |
| AC-5 | Yes | `ui::library_panel` renders card names with `card.palette` swatches, filters `s.assets` by `s.selected_card`, and `store_io::select_card` updates both `state.selected_card` and `state.r#gen.card_hash`. |
| AC-6 | Yes | `pixels::compose_rgba` renders `color[3] == 0` with `CHECKER_LIGHT`/`CHECKER_DARK` on `(px + py) % 2 == 0` and preserves opaque palette RGB; `store_io::zoom` clamps to `0..ZOOM_STEPS.len() - 1` (`1..=8`). |
| AC-7 | Yes | `ui::gen_cockpit` provides independent `step_w`, `step_h`, `step_count` (tileset mode), and `preset_button` (`8×8`, `16×16`, `32×32`) updating `w` and `h` without changing `tile_count`. |
| E-1 | Yes | `store_io::open_project` sets `state.notice = Some(format!("error: {e}"))` and returns early on `Store::open`/`Store::create` or `load_library` failure before mutating `root`, `screen`, `cards`, or `assets`. |
| E-2 | Yes | `ui::library_panel` tracks `seen_hashes` per `hash8` to assign `browse-asset-{hash8}` / `browse-asset-{hash8}-{count}` keys and matches selection by `(hash, name)`. |
