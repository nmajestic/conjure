//! The app's view: the NoLibrary screen, the Browse screen (library list, preview,
//! export panel) and the gen cockpit, all driven from [`crate::state::AppState`].

use std::collections::HashMap;

use conjure_core::style::Dimensions;
use conjure_core::{AssetKind, AssetRequest};
use rune::tok::{self, Theme, radius, type_};
use rune::{
    Color, Cx, El, FileDialogOptions, ImageFilter, ScrollSpec, SurfaceFit, col, el, row, spacer,
    text, text_input,
};

use crate::r#gen::GenCommand;
use crate::state::{AppState, RunState, Screen};

pub fn poll(s: &mut AppState, now: f64, tx: &mut rune::Tx) -> bool {
    let mut changed = std::mem::take(&mut s.ui_dirty);
    let prev = s.player.last_clock.unwrap_or(now);
    s.player.last_clock = Some(now);
    if !s.player.playing || !s.player.can_play() {
        return changed;
    }
    let dt = (now - prev).clamp(0.0, 0.5);
    changed |= crate::store_io::tick_animation(s, dt);
    tx.wake_after(std::time::Duration::from_millis(16));
    changed
}

/// The dark theme every screen draws on.
fn theme() -> Theme {
    tok::theme(true)
}

/// A press control: keyed, named for assistive technology, focusable.
fn button(
    key: String,
    label: String,
    active: bool,
    checked: bool,
    t: Theme,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    text(label.clone())
        .font(type_::LABEL)
        .color(if active { t.bg } else { t.text })
        .key(key)
        .role("button")
        .label(label)
        .checked(checked)
        .focusable(true)
        .px(10.0)
        .py(5.0)
        .radius(radius::SM)
        .fill(if active {
            tok::accent(0, true)
        } else {
            t.control_track
        })
        .on_press(on_press)
}

/// The first eight hex digits of a hash, the form every list key uses.
fn hash8(hash: &str) -> &str {
    &hash[..hash.len().min(8)]
}

/// Exact sRGB bytes to a linear [`Color`], through rune's documented hex form.
fn srgb(rgba: [u8; 4]) -> Color {
    let [r, g, b, a] = rgba;
    rune::color::hex(&format!("#{r:02x}{g:02x}{b:02x}{a:02x}")).unwrap_or(Color::TRANSPARENT)
}

/// Step a dimension within `1..=max`.
fn step_u32(value: u32, delta: i32, max: u32) -> u32 {
    step_u32_range(value, delta, 1, max)
}

/// Step a value within `min..=max`.
fn step_u32_range(value: u32, delta: i32, min: u32, max: u32) -> u32 {
    (value as i32 + delta).clamp(min as i32, max as i32) as u32
}

fn no_model(g: &crate::state::GenPanel) -> bool {
    match g.provider {
        crate::state::Provider::Offline => false,
        crate::state::Provider::Http => {
            (g.base_url.trim().is_empty()
                || g.note.as_deref() == Some("no local model servers and no opencode models found"))
                && g.models.is_empty()
                && g.opencode_models.is_empty()
        }
        crate::state::Provider::OpenCode => g.model.is_empty() && g.opencode_models.is_empty(),
    }
}

fn card_preset_button(key: &str, label: &str, size: u32, t: Theme) -> El {
    button(
        key.to_string(),
        label.to_string(),
        false,
        false,
        t,
        move |s: &mut AppState| {
            s.r#gen.card_tile_w = size;
            s.r#gen.card_tile_h = size;
        },
    )
}

fn preset_button(key: &str, label: &str, size: u32, t: Theme) -> El {
    button(
        key.to_string(),
        label.to_string(),
        false,
        false,
        t,
        move |s: &mut AppState| {
            let g = &mut s.r#gen;
            if g.is_sprite {
                g.sprite_w = size;
                g.sprite_h = size;
            } else {
                g.tile_w = size;
                g.tile_h = size;
            }
        },
    )
}

fn step_w(delta: i32) -> impl Fn(&mut AppState) {
    move |s: &mut AppState| {
        let g = &mut s.r#gen;
        if g.is_sprite {
            g.sprite_w = step_u32(g.sprite_w, delta, 128);
        } else {
            g.tile_w = step_u32(g.tile_w, delta, 128);
        }
    }
}

fn step_h(delta: i32) -> impl Fn(&mut AppState) {
    move |s: &mut AppState| {
        let g = &mut s.r#gen;
        if g.is_sprite {
            g.sprite_h = step_u32(g.sprite_h, delta, 128);
        } else {
            g.tile_h = step_u32(g.tile_h, delta, 128);
        }
    }
}

fn step_count(delta: i32) -> impl Fn(&mut AppState) {
    move |s: &mut AppState| {
        s.r#gen.tile_count = step_u32(s.r#gen.tile_count, delta, 32);
    }
}

pub fn view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let t = theme();
    match s.screen {
        Screen::NoLibrary => no_library(s, t),
        Screen::Browse => browse(s, t),
    }
}

/// No store in the working directory: explain, and offer to create one.
fn open_project_button(t: Theme) -> El {
    text("open folder")
        .font(type_::LABEL)
        .color(t.text)
        .key("open-project")
        .role("button")
        .label("open folder")
        .focusable(true)
        .px(10.0)
        .py(5.0)
        .radius(radius::SM)
        .fill(t.control_track)
        .on_press_tx(|_s: &mut AppState, tx: &mut rune::Tx| {
            let options = FileDialogOptions {
                title: "Open Conjure project folder".to_string(),
                ..Default::default()
            };
            tx.open_folder(options, |s: &mut AppState, result, _| match result {
                Ok(Some(dir)) => crate::store_io::open_project(s, &dir),
                Ok(None) => {}
                Err(e) => s.notice = Some(format!("error: {e}")),
            });
        })
}

fn no_library(s: &AppState, t: Theme) -> El {
    let mut card = col()
        .gap(12.0)
        .padding(24.0)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border)
        .child(
            text("No Conjure library found")
                .font(type_::TITLE)
                .color(t.text),
        )
        .child(
            text(s.root.display().to_string())
                .key("project-path")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(
            text("no .conjure/ found (run conjure init)")
                .font(type_::BODY)
                .color(t.text_secondary),
        )
        .child(
            row()
                .gap(8.0)
                .child(button(
                    "initialize".to_string(),
                    "initialize library".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::initialize(s),
                ))
                .child(open_project_button(t)),
        );
    if let Some(notice) = &s.notice {
        card = card.child(
            text(notice.clone())
                .key("app-notice")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
    }
    col()
        .key("no-library")
        .w_full()
        .h_full()
        .center()
        .fill(t.bg)
        .child(card)
}

/// The main window: header, optional global notice banner, and 3-pane studio body.
fn browse(s: &AppState, t: Theme) -> El {
    let header = row()
        .key("studio-header")
        .w_full()
        .px(14.0)
        .py(10.0)
        .gap(12.0)
        .items_center()
        .fill(t.card)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
        .child(text("Conjure").font(type_::TITLE).color(t.text))
        .child(
            text(s.root.display().to_string())
                .key("project-path")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(spacer())
        .child(
            text(format!(
                "{} cards · {} assets",
                s.cards.len(),
                s.assets.len()
            ))
            .font(type_::MONO_CAPTION)
            .color(t.text_secondary),
        )
        .child(button(
            "wall-toggle".to_string(),
            if s.wall_mode {
                "Exit Wall".to_string()
            } else {
                "Wall".to_string()
            },
            s.wall_mode,
            s.wall_mode,
            t,
            |s: &mut AppState| crate::store_io::toggle_wall_mode(s),
        ))
        .child(open_project_button(t));

    let mut workbench = col()
        .key("workbench")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .px(14.0)
        .py(12.0)
        .gap(12.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .padding(12.0)
                .radius(radius::MD)
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(if s.wall_mode {
                    consistency_wall_pane(s, t)
                } else {
                    preview_pane(s, t)
                }),
        );
    if !s.wall_mode && !s.selection.is_empty() {
        workbench = workbench.child(
            col()
                .padding(12.0)
                .radius(radius::MD)
                .fill(t.card)
                .border(1.0, t.card_border)
                .child(export_panel(s, t)),
        );
    }

    let body = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(library_panel(s, t))
        .child(workbench)
        .child(gen_cockpit(s, t));

    let mut root = col()
        .key("browse")
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(header);

    if let Some(notice) = &s.notice {
        root = root.child(
            row()
                .w_full()
                .px(14.0)
                .py(8.0)
                .gap(8.0)
                .items_center()
                .fill(t.card)
                .border_sides([0.0, 0.0, 1.0, 0.0], t.separator)
                .child(
                    text(notice.clone())
                        .key("app-notice")
                        .font(type_::MONO_CAPTION)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(button(
                    "app-notice-dismiss".to_string(),
                    "dismiss".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| s.notice = None,
                )),
        );
    }

    root.child(body)
}

/// Cards, then (once one is chosen) the assets, in a scrolling column.
fn library_panel(s: &AppState, t: Theme) -> El {
    let mut panel = col()
        .key("library")
        .w(250.0)
        .h_full()
        .px(10.0)
        .py(10.0)
        .gap(6.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .border_sides([0.0, 1.0, 0.0, 0.0], t.separator)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text("Cards")
                        .font(type_::SECTION)
                        .color(t.text_secondary)
                        .grow(1.0),
                )
                .child(button(
                    "library-new-card".to_string(),
                    "+ new card".to_string(),
                    s.r#gen.mode == crate::state::GenMode::StyleCard,
                    s.r#gen.mode == crate::state::GenMode::StyleCard,
                    t,
                    |s: &mut AppState| s.r#gen.mode = crate::state::GenMode::StyleCard,
                )),
        );
    for card in &s.cards {
        let hash8 = hash8(&card.hash).to_string();
        let card_hash = card.hash.clone();
        let active = s.selected_card.as_deref() == Some(card.hash.as_str());
        let mut dots = row().gap(3.0).items_center();
        for rgba in card.palette.iter().take(6) {
            dots = dots.child(
                el().size(10.0, 10.0)
                    .radius(2.0)
                    .fill(srgb(*rgba))
                    .border(1.0, t.separator),
            );
        }
        panel = panel.child(
            row()
                .key(format!("browse-card-{hash8}"))
                .role("button")
                .label(card.name.clone())
                .checked(active)
                .focusable(true)
                .gap(6.0)
                .px(8.0)
                .py(5.0)
                .items_center()
                .radius(radius::SM)
                .fill(if active {
                    tok::accent(0, true)
                } else {
                    t.control_track
                })
                .on_press(move |s: &mut AppState| crate::store_io::select_card(s, &card_hash))
                .child(
                    text(card.name.clone())
                        .font(type_::LABEL)
                        .color(if active { t.bg } else { t.text })
                        .grow(1.0),
                )
                .child(dots),
        );
    }
    panel = panel.child(
        text("Starter cards")
            .font(type_::SECTION)
            .color(t.text_secondary),
    );
    for starter in conjure_core::starter_cards() {
        let id = starter.id.clone();
        let label = format!("+ {}", starter.name);
        let mut dots = row().gap(3.0).items_center();
        for rgba in crate::pixels::palette_rgba(&starter).into_iter().take(6) {
            dots = dots.child(
                el().size(10.0, 10.0)
                    .radius(2.0)
                    .fill(srgb(rgba))
                    .border(1.0, t.separator),
            );
        }
        panel = panel.child(
            row()
                .key(format!("starter-card-{}", starter.id))
                .role("button")
                .label(label.clone())
                .focusable(true)
                .gap(6.0)
                .px(8.0)
                .py(5.0)
                .items_center()
                .radius(radius::SM)
                .fill(t.control_track)
                .on_press(move |s: &mut AppState| crate::store_io::add_starter_card(s, &id))
                .child(text(label).font(type_::LABEL).color(t.text).grow(1.0))
                .child(dots),
        );
    }
    if !s.assets.is_empty() {
        let visible = s.visible_assets();
        panel = panel.child(
            text(format!("Assets ({})", visible.len()))
                .font(type_::SECTION)
                .color(t.text_secondary),
        );
        panel = panel.child(
            text_input(&s.search_edit, type_::BODY)
                .key("library-search")
                .label("Search assets")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.search_edit)
                .on_input_change(|s: &mut AppState, _| {
                    s.search_query = s.search_edit.text.clone();
                    if s.wall_mode {
                        crate::store_io::rebuild_wall_tiles(s);
                    }
                }),
        );
        let all_tags = s.all_tags();
        if !all_tags.is_empty() || s.tag_filter.is_some() {
            let mut tag_row = row().key("library-tag-filters").gap(4.0).items_center();
            tag_row = tag_row.child(button(
                "library-tag-filter-all".to_string(),
                "all".to_string(),
                s.tag_filter.is_none(),
                s.tag_filter.is_none(),
                t,
                |s: &mut AppState| crate::store_io::set_tag_filter(s, None),
            ));
            for tag in all_tags {
                let active = s.tag_filter.as_deref() == Some(tag.as_str());
                let tag_clone = tag.clone();
                tag_row = tag_row.child(button(
                    format!("library-tag-filter-{tag}"),
                    tag,
                    active,
                    active,
                    t,
                    move |s: &mut AppState| {
                        crate::store_io::set_tag_filter(s, Some(tag_clone.clone()))
                    },
                ));
            }
            panel = panel.child(tag_row);
        }
        panel = panel.child(
            row()
                .key("library-select-bar")
                .gap(4.0)
                .items_center()
                .child(button(
                    "library-select-all".to_string(),
                    "select all".to_string(),
                    false,
                    false,
                    t,
                    crate::store_io::select_all_visible,
                ))
                .child(button(
                    "library-clear-selection".to_string(),
                    "clear".to_string(),
                    false,
                    false,
                    t,
                    crate::store_io::clear_selection,
                )),
        );
        let mut seen_hashes: HashMap<String, usize> = HashMap::new();
        for asset in visible {
            let hash8 = hash8(&asset.hash).to_string();
            let count = seen_hashes
                .entry(hash8.clone())
                .and_modify(|c| *c += 1)
                .or_insert(0);
            let suffix = if *count == 0 {
                hash8
            } else {
                format!("{hash8}-{count}")
            };
            let asset_hash = asset.hash.clone();
            let asset_name = asset.name.clone();
            let check_hash = asset.hash.clone();
            let check_name = asset.name.clone();
            let selected = s
                .selection
                .iter()
                .any(|(h, n)| h == &asset.hash && n == &asset.name);
            let mut row_el = row()
                .key(format!("browse-asset-{suffix}"))
                .role("row")
                .label(format!(
                    "{} {} {}x{}",
                    asset.name, asset.kind, asset.w, asset.h
                ))
                .checked(selected)
                .focusable(true)
                .grow(1.0)
                .gap(8.0)
                .px(6.0)
                .py(4.0)
                .radius(radius::SM)
                .fill(if selected {
                    tok::accent(0, true)
                } else {
                    t.card
                })
                .on_press(move |s: &mut AppState| {
                    crate::store_io::select(s, &asset_hash, &asset_name)
                });
            if let Some(thumb) = &asset.thumbnail {
                row_el = row_el.child(
                    el().key(format!("browse-asset-thumb-{suffix}"))
                        .size(24.0, 24.0)
                        .pixels_fit(&thumb.pixels, SurfaceFit::Fit)
                        .image_filter(ImageFilter::Nearest),
                );
            }
            row_el = row_el.child(
                text(format!(
                    "{} {} {}x{}",
                    asset.name, asset.kind, asset.w, asset.h
                ))
                .font(type_::LABEL)
                .color(if selected { t.bg } else { t.text }),
            );
            if !asset.tags.is_empty() {
                row_el = row_el.child(
                    text(asset.tags.join(" "))
                        .font(type_::MONO_CAPTION)
                        .color(if selected { t.bg } else { t.text_secondary }),
                );
            }
            panel = panel.child(
                row()
                    .gap(4.0)
                    .items_center()
                    .child(button(
                        format!("browse-asset-check-{suffix}"),
                        if selected { "[x]" } else { "[ ]" }.to_string(),
                        selected,
                        selected,
                        t,
                        move |s: &mut AppState| {
                            crate::store_io::toggle_select(s, &check_hash, &check_name)
                        },
                    ))
                    .child(row_el),
            );
        }
    }
    panel
}

fn anim_player_toolbar(s: &AppState, t: Theme) -> El {
    let play_label = if s.player.playing { "pause" } else { "play" };
    let mode_label = match s.player.mode {
        crate::state::PlaybackMode::Loop => "loop",
        crate::state::PlaybackMode::PingPong => "ping-pong",
    };
    let frame_label = format!(
        "frame {}/{}",
        s.player.frame_index + 1,
        s.player.frames.len()
    );
    let mut r = row()
        .key("anim-player")
        .gap(4.0)
        .items_center()
        .child(button(
            "anim-play-toggle".to_string(),
            play_label.to_string(),
            s.player.playing,
            s.player.playing,
            t,
            crate::store_io::toggle_anim_play,
        ))
        .child(button(
            "anim-step-prev".to_string(),
            "<".to_string(),
            false,
            false,
            t,
            crate::store_io::step_anim_prev,
        ))
        .child(button(
            "anim-step-next".to_string(),
            ">".to_string(),
            false,
            false,
            t,
            crate::store_io::step_anim_next,
        ))
        .child(
            text(frame_label)
                .key("anim-frame-label")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
    for fps in [4u32, 8, 12, 16, 24] {
        r = r.child(button(
            format!("anim-fps-{fps}"),
            format!("{fps}fps"),
            s.player.fps == fps,
            s.player.fps == fps,
            t,
            move |s: &mut AppState| crate::store_io::set_anim_fps(s, fps),
        ));
    }
    r.child(button(
        "anim-mode-toggle".to_string(),
        mode_label.to_string(),
        s.player.mode == crate::state::PlaybackMode::PingPong,
        s.player.mode == crate::state::PlaybackMode::PingPong,
        t,
        crate::store_io::toggle_anim_mode,
    ))
    .child(button(
        "anim-onion-toggle".to_string(),
        "onion".to_string(),
        s.player.onion_skin,
        s.player.onion_skin,
        t,
        crate::store_io::toggle_anim_onion_skin,
    ))
}

fn preview_toolbar(s: &AppState, t: Theme) -> El {
    use crate::pixels::PreviewBackdrop;
    let mut c = col()
        .key("preview-toolbar")
        .gap(4.0)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(button(
                    "zoom-out".to_string(),
                    "zoom out".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::zoom(s, -1),
                ))
                .child(button(
                    "zoom-in".to_string(),
                    "zoom in".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::zoom(s, 1),
                ))
                .child(button(
                    "preview-grid-toggle".to_string(),
                    "grid".to_string(),
                    s.pixel_grid,
                    s.pixel_grid,
                    t,
                    crate::store_io::toggle_pixel_grid,
                ))
                .child(button(
                    "preview-tile-3x3".to_string(),
                    "tile 3x3".to_string(),
                    s.tile_3x3,
                    s.tile_3x3,
                    t,
                    crate::store_io::toggle_tile_3x3,
                )),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(button(
                    "preview-backdrop-checker".to_string(),
                    "checker".to_string(),
                    s.backdrop == PreviewBackdrop::Checker,
                    s.backdrop == PreviewBackdrop::Checker,
                    t,
                    |s: &mut AppState| crate::store_io::set_backdrop(s, PreviewBackdrop::Checker),
                ))
                .child(button(
                    "preview-backdrop-dark".to_string(),
                    "dark".to_string(),
                    s.backdrop == PreviewBackdrop::Dark,
                    s.backdrop == PreviewBackdrop::Dark,
                    t,
                    |s: &mut AppState| crate::store_io::set_backdrop(s, PreviewBackdrop::Dark),
                ))
                .child(button(
                    "preview-backdrop-light".to_string(),
                    "light".to_string(),
                    s.backdrop == PreviewBackdrop::Light,
                    s.backdrop == PreviewBackdrop::Light,
                    t,
                    |s: &mut AppState| crate::store_io::set_backdrop(s, PreviewBackdrop::Light),
                ))
                .child(button(
                    "preview-backdrop-magenta".to_string(),
                    "magenta".to_string(),
                    s.backdrop == PreviewBackdrop::Magenta,
                    s.backdrop == PreviewBackdrop::Magenta,
                    t,
                    |s: &mut AppState| crate::store_io::set_backdrop(s, PreviewBackdrop::Magenta),
                )),
        );
    if s.player.can_play() {
        c = c.child(anim_player_toolbar(s, t));
    }
    c
}

/// The selected asset's pixels, metadata, palette and zoom controls, or the Style Card Inspector.
fn preview_pane(s: &AppState, t: Theme) -> El {
    let mut pane = col().key("viewer").gap(8.0);
    let Some(p) = &s.preview else {
        if let (Some(pending), Some(p)) = (&s.r#gen.pending, &s.r#gen.pending_preview) {
            let mut header = row()
                .gap(8.0)
                .items_center()
                .child(
                    text(pending.request.name.clone())
                        .key("pending-asset-name")
                        .font(type_::BODY)
                        .color(t.text),
                )
                .child(
                    text("unsaved preview")
                        .key("pending-asset-status")
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                );
            if pending.used_fallback {
                header = header.child(
                    text("placeholder fallback")
                        .key("pending-asset-fallback")
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                );
            }
            header = header
                .child(button(
                    "pending-asset-save".to_string(),
                    "save".to_string(),
                    true,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::save_generated(s),
                ))
                .child(button(
                    "pending-asset-discard".to_string(),
                    "discard".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::discard_generated(s),
                ));
            let mut pending_col = col().key("pending-asset-preview").gap(8.0).child(header);
            if pending.assets.len() > 1 {
                let mut tiles = row().key("pending-tiles").gap(6.0);
                for i in 0..pending.assets.len() {
                    let active = s.r#gen.pending_tile == i;
                    tiles = tiles.child(button(
                        format!("pending-tile-{i}"),
                        format!("#{}", i + 1),
                        active,
                        active,
                        t,
                        move |s: &mut AppState| crate::store_io::select_pending_tile(s, i),
                    ));
                }
                pending_col = pending_col.child(tiles);
            }
            pending_col = pending_col
                .child(
                    el().key("preview")
                        .aspect_fit(p.w as f32 / p.h as f32)
                        .max_h(280.0)
                        .pixels_fit(&p.pixels, SurfaceFit::Fit)
                        .image_filter(ImageFilter::Nearest),
                )
                .child(
                    text(format!("{}x{} at zoom ×{}", p.w, p.h, p.zoom))
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                );
            let mut strip = row().key("swatches").gap(6.0);
            for (i, rgba) in p.palette.iter().enumerate() {
                strip = strip.child(
                    el().key(format!("palette-{i}"))
                        .size(18.0, 18.0)
                        .radius(4.0)
                        .fill(srgb(*rgba))
                        .border(1.0, t.separator),
                );
            }
            pending_col = pending_col
                .child(strip)
                .child(preview_toolbar(s, t))
                .child(refine_bar(s, false, t));
            return pane.child(pending_col);
        }
        if let Some(card) = &s.r#gen.pending_card {
            return card_inspector(pane, s, card, None, t);
        }
        if let Some(selected_hash) = s.selected_card.as_ref().or(s.r#gen.card_hash.as_ref())
            && let Some(row) = s.cards.iter().find(|c| &c.hash == selected_hash)
        {
            return card_inspector(pane, s, &row.card, Some(&row.hash), t);
        }
        return pane.child(
            text("select an asset")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    };
    let active_hash = s
        .selection
        .last()
        .map(|(h, _)| h.clone())
        .unwrap_or_default();
    let active_tags = s
        .selection
        .last()
        .and_then(|(h, n)| s.assets.iter().find(|a| &a.hash == h && &a.name == n))
        .map(|a| a.tags.clone())
        .unwrap_or_default();
    if s.r#gen.pending_preview.is_none() && s.selection.last().is_some() {
        let pivot = s.selected_pivot.unwrap_or(conjure_core::Pivot::ZERO);
        let pivot_bar = col()
            .key("pivot-bar")
            .gap(4.0)
            .child(
                text(format!("pivot {},{}", pivot.x, pivot.y))
                    .key("pivot-value")
                    .font(type_::MONO_CAPTION)
                    .color(t.text_secondary),
            )
            .child(
                row()
                    .gap(6.0)
                    .items_center()
                    .child(button(
                        "pivot-top-left".to_string(),
                        "top-left".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            crate::store_io::set_selected_pivot_preset(
                                s,
                                conjure_core::PivotPreset::TopLeft,
                            );
                        },
                    ))
                    .child(button(
                        "pivot-center".to_string(),
                        "center".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            crate::store_io::set_selected_pivot_preset(
                                s,
                                conjure_core::PivotPreset::Center,
                            );
                        },
                    ))
                    .child(button(
                        "pivot-bottom-center".to_string(),
                        "bottom-center".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            crate::store_io::set_selected_pivot_preset(
                                s,
                                conjure_core::PivotPreset::BottomCenter,
                            );
                        },
                    )),
            )
            .child(
                row()
                    .gap(6.0)
                    .items_center()
                    .child(button(
                        "pivot-x-down".to_string(),
                        "x-".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| crate::store_io::adjust_selected_pivot(s, -1, 0),
                    ))
                    .child(
                        text(pivot.x.to_string())
                            .key("pivot-x-value")
                            .font(type_::MONO_CAPTION)
                            .color(t.text),
                    )
                    .child(button(
                        "pivot-x-up".to_string(),
                        "x+".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| crate::store_io::adjust_selected_pivot(s, 1, 0),
                    ))
                    .child(button(
                        "pivot-y-down".to_string(),
                        "y-".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| crate::store_io::adjust_selected_pivot(s, 0, -1),
                    ))
                    .child(
                        text(pivot.y.to_string())
                            .key("pivot-y-value")
                            .font(type_::MONO_CAPTION)
                            .color(t.text),
                    )
                    .child(button(
                        "pivot-y-up".to_string(),
                        "y+".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| crate::store_io::adjust_selected_pivot(s, 0, 1),
                    )),
            );
        pane = pane.child(pivot_bar);
    }
    pane = pane
        .child(
            el().key("preview")
                .aspect_fit(p.w as f32 / p.h as f32)
                .max_h(280.0)
                .pixels_fit(&p.pixels, SurfaceFit::Fit)
                .image_filter(ImageFilter::Nearest),
        )
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    text(format!("{}x{} at zoom ×{}", p.w, p.h, p.zoom))
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                )
                .child(
                    text(active_hash.clone())
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary)
                        .grow(1.0),
                )
                .child(button(
                    "asset-delete".to_string(),
                    "delete".to_string(),
                    false,
                    false,
                    t,
                    move |s: &mut AppState| {
                        if let Some((h, _)) = s.selection.last().cloned() {
                            crate::store_io::delete_asset(s, &h);
                        }
                    },
                )),
        );
    let mut strip = row().key("swatches").gap(6.0);
    for (i, rgba) in p.palette.iter().enumerate() {
        strip = strip.child(
            el().key(format!("palette-{i}"))
                .size(18.0, 18.0)
                .radius(4.0)
                .fill(srgb(*rgba))
                .border(1.0, t.separator),
        );
    }
    let mut tags_bar = row().key("asset-tags-bar").gap(4.0).items_center();
    for tag in active_tags {
        let tag_clone = tag.clone();
        tags_bar = tags_bar.child(button(
            format!("asset-tag-remove-{tag}"),
            format!("{tag} ×"),
            false,
            false,
            t,
            move |s: &mut AppState| crate::store_io::remove_tag_from_selected(s, &tag_clone),
        ));
    }
    tags_bar = tags_bar
        .child(
            text_input(&s.new_tag_edit, type_::MONO_CAPTION)
                .key("asset-tag-input")
                .label("Add tag")
                .single_line()
                .grow(1.0)
                .on_edit(|s: &mut AppState| &mut s.new_tag_edit)
                .on_input_change(|s: &mut AppState, _| {
                    s.new_tag = s.new_tag_edit.text.clone();
                }),
        )
        .child(button(
            "asset-tag-add".to_string(),
            "+ tag".to_string(),
            false,
            false,
            t,
            |s: &mut AppState| {
                let tag = s.new_tag.clone();
                crate::store_io::add_tag_to_selected(s, &tag);
            },
        ));
    pane = pane
        .child(strip)
        .child(preview_toolbar(s, t))
        .child(preview_swap_bar(s, t))
        .child(tags_bar)
        .child(refine_bar(s, true, t));
    pane
}

fn consistency_wall_pane(s: &AppState, t: Theme) -> El {
    let mut pane = col().key("consistency-wall").gap(10.0).w_full();
    pane = pane
        .child(preview_toolbar(s, t))
        .child(preview_swap_bar(s, t));
    if s.wall_tiles.is_empty() {
        pane = pane.child(
            text("No matching assets for the consistency wall.")
                .key("wall-empty")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
        return pane;
    }
    let mut grid = row().gap(10.0).wrap();
    for tile in &s.wall_tiles {
        let suffix = &tile.hash[..tile.hash.len().min(8)];
        let hash = tile.hash.clone();
        let name = tile.name.clone();
        let tile_el = col()
            .key(format!("wall-tile-{suffix}"))
            .padding(6.0)
            .radius(radius::SM)
            .border(1.0, t.card_border)
            .gap(4.0)
            .items_center()
            .on_press(move |s: &mut AppState| {
                crate::store_io::select_from_wall(s, &hash, &name);
            })
            .child(
                el().size(tile.w as f32, tile.h as f32)
                    .pixels_fit(&tile.pixels, SurfaceFit::Fit)
                    .image_filter(ImageFilter::Nearest),
            )
            .child(
                text(tile.name.clone())
                    .font(type_::MONO_CAPTION)
                    .color(t.text_secondary),
            );
        grid = grid.child(tile_el);
    }
    pane.child(grid)
}

fn preview_swap_bar(s: &AppState, t: Theme) -> El {
    let mut bar = row()
        .key("preview-palette-swap")
        .gap(6.0)
        .items_center()
        .child(button(
            "preview-swap-base".to_string(),
            "base".to_string(),
            s.active_swap.is_none(),
            s.active_swap.is_none(),
            t,
            |s: &mut AppState| crate::store_io::set_active_swap(s, None),
        ));
    let active_card_hash = s
        .selection
        .last()
        .and_then(|(h, n)| s.assets.iter().find(|a| &a.hash == h && &a.name == n))
        .and_then(|a| (!a.card_hash.is_empty()).then_some(a.card_hash.as_str()))
        .or(s.selected_card.as_deref());
    if let Some(card_hash) = active_card_hash {
        if let Some(card_row) = s.cards.iter().find(|c| c.hash == card_hash) {
            for swap_name in card_row.card.swaps.keys() {
                let active = matches!(
                    &s.active_swap,
                    Some(crate::state::ActivePaletteSwap::CardSwap {
                        card_hash: ch,
                        swap_name: sn,
                    }) if ch == card_hash && sn == swap_name
                );
                let ch = card_hash.to_string();
                let sn = swap_name.clone();
                bar = bar.child(button(
                    format!("preview-swap-named-{swap_name}"),
                    swap_name.clone(),
                    active,
                    active,
                    t,
                    move |s: &mut AppState| {
                        crate::store_io::set_active_swap(
                            s,
                            Some(crate::state::ActivePaletteSwap::CardSwap {
                                card_hash: ch.clone(),
                                swap_name: sn.clone(),
                            }),
                        );
                    },
                ));
            }
        }
        for other in crate::store_io::compatible_swap_cards(s, card_hash, s.preview_max_index) {
            let active = matches!(
                &s.active_swap,
                Some(crate::state::ActivePaletteSwap::OtherCard { card_hash: ch, .. })
                    if ch == &other.hash
            );
            let ch = other.hash.clone();
            let cn = other.card.name.clone();
            bar = bar.child(button(
                format!("preview-swap-card-{}", hash8(&other.hash)),
                other.card.name.clone(),
                active,
                active,
                t,
                move |s: &mut AppState| {
                    crate::store_io::set_active_swap(
                        s,
                        Some(crate::state::ActivePaletteSwap::OtherCard {
                            card_hash: ch.clone(),
                            card_name: cn.clone(),
                        }),
                    );
                },
            ));
        }
    }
    bar
}

fn refine_bar(s: &AppState, from_saved: bool, t: Theme) -> El {
    let g = &s.r#gen;
    let inert = g.state == RunState::Running || no_model(g);
    let run_btn = if inert {
        text("refine")
            .font(type_::LABEL)
            .color(t.text_secondary)
            .key("refine-run")
            .role("button")
            .label("refine")
            .px(10.0)
            .py(5.0)
            .radius(radius::SM)
            .fill(t.control_off)
            .inert()
    } else {
        button(
            "refine-run".to_string(),
            "refine".to_string(),
            false,
            false,
            t,
            move |s: &mut AppState| run_refine(s, from_saved),
        )
    };
    row()
        .key("refine-bar")
        .gap(8.0)
        .items_center()
        .child(
            text_input(&g.refine_prompt_edit, type_::BODY)
                .key("refine-prompt")
                .label("Refine prompt")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.r#gen.refine_prompt_edit)
                .on_input_change(|s: &mut AppState, _| {
                    s.r#gen.refine_prompt = s.r#gen.refine_prompt_edit.text.clone();
                }),
        )
        .child(run_btn)
}

/// Sheet layout, scale and the destination folder, once an asset is selected.
fn export_panel(s: &AppState, t: Theme) -> El {
    let mut controls = row()
        .gap(8.0)
        .child(button(
            "export-strip".to_string(),
            "strip".to_string(),
            !s.export.grid,
            !s.export.grid,
            t,
            |s: &mut AppState| {
                s.export.grid = false;
                crate::store_io::persist_session(s);
            },
        ))
        .child(button(
            "export-grid".to_string(),
            "grid".to_string(),
            s.export.grid,
            s.export.grid,
            t,
            |s: &mut AppState| {
                s.export.grid = true;
                crate::store_io::persist_session(s);
            },
        ));
    if let Some(swap) = &s.active_swap {
        let label = match swap {
            crate::state::ActivePaletteSwap::CardSwap { swap_name, .. } => swap_name.clone(),
            crate::state::ActivePaletteSwap::OtherCard { card_name, .. } => card_name.clone(),
        };
        controls = controls.child(
            text(format!("swap: {label}"))
                .key("export-swap-badge")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
    }
    if s.export.grid {
        controls = controls.child(
            row()
                .key("export-columns")
                .gap(4.0)
                .child(button(
                    "export-cols-down".to_string(),
                    "-".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| {
                        s.export.columns = s.export.columns.saturating_sub(1).max(1);
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(
                    text(s.export.columns.to_string())
                        .font(type_::LABEL)
                        .color(t.text),
                )
                .child(button(
                    "export-cols-up".to_string(),
                    "+".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| {
                        s.export.columns = s.export.columns.saturating_add(1);
                        crate::store_io::persist_session(s);
                    },
                )),
        );
    }
    controls = controls
        .child(button(
            "export-scale".to_string(),
            format!("scale ×{}", s.export.scale),
            false,
            false,
            t,
            |s: &mut AppState| {
                s.export.scale = match s.export.scale {
                    1 => 2,
                    2 => 4,
                    4 => 8,
                    8 => 16,
                    _ => 1,
                };
                crate::store_io::persist_session(s);
            },
        ))
        .child(
            text("export")
                .font(type_::LABEL)
                .color(t.bg)
                .key("export-run")
                .role("button")
                .label("export to a folder")
                .focusable(true)
                .px(10.0)
                .py(5.0)
                .radius(radius::SM)
                .fill(tok::accent(0, true))
                .on_press_tx(|_s: &mut AppState, tx: &mut rune::Tx| {
                    let options = FileDialogOptions {
                        title: "Choose an export folder".to_string(),
                        ..Default::default()
                    };
                    tx.open_folder(options, |s: &mut AppState, result, _| match result {
                        Ok(Some(dir)) => crate::store_io::export(s, &dir),
                        Ok(None) => {}
                        Err(e) => s.notice = Some(format!("error: {e}")),
                    });
                }),
        );
    let extra_controls = row()
        .gap(8.0)
        .items_center()
        .child(
            row()
                .key("export-format")
                .gap(4.0)
                .items_center()
                .child(button(
                    "export-format-conjure".to_string(),
                    "conjure".to_string(),
                    s.export.format == conjure_export::ExportFormat::Conjure,
                    s.export.format == conjure_export::ExportFormat::Conjure,
                    t,
                    |s: &mut AppState| {
                        s.export.format = conjure_export::ExportFormat::Conjure;
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(button(
                    "export-format-godot".to_string(),
                    "godot".to_string(),
                    s.export.format == conjure_export::ExportFormat::Godot,
                    s.export.format == conjure_export::ExportFormat::Godot,
                    t,
                    |s: &mut AppState| {
                        s.export.format = conjure_export::ExportFormat::Godot;
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(button(
                    "export-format-aseprite".to_string(),
                    "aseprite".to_string(),
                    s.export.format == conjure_export::ExportFormat::Aseprite,
                    s.export.format == conjure_export::ExportFormat::Aseprite,
                    t,
                    |s: &mut AppState| {
                        s.export.format = conjure_export::ExportFormat::Aseprite;
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(button(
                    "export-format-unity".to_string(),
                    "unity".to_string(),
                    s.export.format == conjure_export::ExportFormat::Unity,
                    s.export.format == conjure_export::ExportFormat::Unity,
                    t,
                    |s: &mut AppState| {
                        s.export.format = conjure_export::ExportFormat::Unity;
                        crate::store_io::persist_session(s);
                    },
                )),
        )
        .child(
            row()
                .key("export-extrude")
                .gap(4.0)
                .items_center()
                .child(
                    text("extrude")
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                )
                .child(button(
                    "export-extrude-down".to_string(),
                    "-".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| {
                        s.export.extrude = s.export.extrude.saturating_sub(1);
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(
                    text(s.export.extrude.to_string())
                        .key("export-extrude-value")
                        .font(type_::LABEL)
                        .color(t.text),
                )
                .child(button(
                    "export-extrude-up".to_string(),
                    "+".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| {
                        s.export.extrude = (s.export.extrude + 1).min(4);
                        crate::store_io::persist_session(s);
                    },
                )),
        )
        .child(
            row()
                .key("export-padding")
                .gap(4.0)
                .items_center()
                .child(
                    text("padding")
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                )
                .child(button(
                    "export-padding-down".to_string(),
                    "-".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| {
                        s.export.padding = s.export.padding.saturating_sub(1);
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(
                    text(s.export.padding.to_string())
                        .key("export-padding-value")
                        .font(type_::LABEL)
                        .color(t.text),
                )
                .child(button(
                    "export-padding-up".to_string(),
                    "+".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| {
                        s.export.padding = (s.export.padding + 1).min(16);
                        crate::store_io::persist_session(s);
                    },
                )),
        );
    col()
        .key("export")
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(text("Export").font(type_::SECTION).color(t.text_secondary))
                .child(
                    text(format!("{} selected", s.selection.len()))
                        .key("export-count")
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                ),
        )
        .child(controls)
        .child(extra_controls)
        .child(
            text(s.export.message.clone().unwrap_or_default())
                .key("export-result")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
}

/// Render the center-pane Style Card Inspector for a pending or saved card.
fn card_inspector(
    pane: El,
    s: &AppState,
    card: &conjure_core::StyleCard,
    saved_hash: Option<&str>,
    t: Theme,
) -> El {
    if let Some(editor) = &s.card_editor {
        return pane.child(card_editor_panel(editor, t));
    }
    let status = match saved_hash {
        Some(h) => format!("saved · {}", hash8(h)),
        None => "unsaved preview".to_string(),
    };
    let mut inspector = col()
        .key("card-inspector")
        .gap(10.0)
        .child(
            text(card.name.clone())
                .key("card-inspector-name")
                .font(type_::SECTION)
                .color(t.text),
        )
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    text(card.id.clone())
                        .key("card-inspector-id")
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                )
                .child(
                    text(status)
                        .key("card-inspector-status")
                        .font(type_::MONO_CAPTION)
                        .color(t.text_secondary),
                ),
        );
    if let Some(hash) = saved_hash {
        let card_hash = hash.to_string();
        inspector = inspector.child(
            row()
                .gap(8.0)
                .child(button(
                    "card-inspector-edit".to_string(),
                    "edit card".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::start_edit_card(s),
                ))
                .child(button(
                    "card-inspector-fork".to_string(),
                    "fork card".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::start_fork_card(s),
                ))
                .child(button(
                    "card-inspector-delete".to_string(),
                    "delete card".to_string(),
                    false,
                    false,
                    t,
                    move |s: &mut AppState| crate::store_io::delete_card(s, &card_hash),
                )),
        );
    } else {
        inspector = inspector.child(
            row()
                .gap(8.0)
                .child(button(
                    "card-inspector-edit".to_string(),
                    "edit card".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::start_edit_card(s),
                ))
                .child(button(
                    "card-inspector-fork".to_string(),
                    "fork card".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::start_fork_card(s),
                ))
                .child(button(
                    "card-inspector-save".to_string(),
                    "save card".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::save_pending_card(s),
                ))
                .child(button(
                    "card-inspector-discard".to_string(),
                    "discard".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::discard_pending_card(s),
                )),
        );
    }
    let palette_rgba = crate::pixels::palette_rgba(card);
    let mut palette_col = col().key("card-inspector-palette").gap(4.0);
    for (i, entry) in card.palette.iter().enumerate() {
        let rgba = palette_rgba.get(i).copied().unwrap_or([0, 0, 0, 0]);
        let label = if i == 0 {
            format!("{i}: {} ({}, transparent)", entry.name, entry.hex)
        } else {
            format!("{i}: {} ({})", entry.name, entry.hex)
        };
        palette_col = palette_col.child(
            row()
                .gap(8.0)
                .items_center()
                .child(
                    el().size(16.0, 16.0)
                        .radius(3.0)
                        .fill(srgb(rgba))
                        .border(1.0, t.separator),
                )
                .child(
                    text(label)
                        .key(format!("card-inspector-color-{i}"))
                        .font(type_::MONO_CAPTION)
                        .color(t.text),
                ),
        );
    }
    inspector = inspector
        .child(palette_col)
        .child(
            text(format!(
                "{}×{} · scale {}",
                card.grid.tile_size.w, card.grid.tile_size.h, card.grid.unit_scale
            ))
            .key("card-inspector-grid")
            .font(type_::MONO_CAPTION)
            .color(t.text_secondary),
        )
        .child(
            text(format!(
                "outline: {:?} ({}) · shading: {:?} · proportions: {} · era: {} · theme: {}",
                card.style.outline,
                card.style.outline_color,
                card.style.shading,
                card.style.proportions,
                card.style.era,
                card.style.theme
            ))
            .key("card-inspector-style")
            .font(type_::MONO_CAPTION)
            .color(t.text_secondary),
        );
    if let Some(notes) = card
        .style
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        inspector = inspector.child(
            text(notes.to_string())
                .key("card-inspector-notes")
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    }
    if !card.swaps.is_empty() {
        let names = card.swaps.keys().cloned().collect::<Vec<_>>().join(", ");
        inspector = inspector.child(
            text(format!("swaps: {names}"))
                .key("card-inspector-swaps")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
    }
    pane.child(inspector)
}

fn card_editor_panel(editor: &crate::card_editor::CardEditorState, t: Theme) -> El {
    let mut panel = col()
        .key("card-editor")
        .gap(8.0)
        .px(10.0)
        .py(10.0)
        .radius(radius::SM)
        .child(
            row()
                .gap(8.0)
                .child(button(
                    "card-edit-save".to_string(),
                    "save card".to_string(),
                    true,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::save_edited_card(s),
                ))
                .child(button(
                    "card-edit-cancel".to_string(),
                    "cancel".to_string(),
                    false,
                    false,
                    t,
                    |s: &mut AppState| crate::store_io::cancel_edit_card(s),
                )),
        )
        .child(
            text_input(&editor.name_edit, type_::MONO_CAPTION)
                .key("card-edit-name")
                .label("Name")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.card_editor.as_mut().unwrap().name_edit)
                .on_input_change(|s: &mut AppState, _| {
                    if let Some(ed) = &mut s.card_editor {
                        ed.name = ed.name_edit.text.clone();
                    }
                }),
        )
        .child(
            text_input(&editor.id_edit, type_::MONO_CAPTION)
                .key("card-edit-id")
                .label("ID")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.card_editor.as_mut().unwrap().id_edit)
                .on_input_change(|s: &mut AppState, _| {
                    if let Some(ed) = &mut s.card_editor {
                        ed.id = ed.id_edit.text.clone();
                    }
                }),
        )
        .child(
            row()
                .gap(6.0)
                .child(
                    text_input(&editor.tile_w_edit, type_::MONO_CAPTION)
                        .key("card-edit-tile-w")
                        .label("Tile W")
                        .single_line()
                        .on_edit(|s: &mut AppState| {
                            &mut s.card_editor.as_mut().unwrap().tile_w_edit
                        })
                        .on_input_change(|s: &mut AppState, _| {
                            if let Some(ed) = &mut s.card_editor {
                                ed.tile_w = ed.tile_w_edit.text.clone();
                            }
                        }),
                )
                .child(
                    text_input(&editor.tile_h_edit, type_::MONO_CAPTION)
                        .key("card-edit-tile-h")
                        .label("Tile H")
                        .single_line()
                        .on_edit(|s: &mut AppState| {
                            &mut s.card_editor.as_mut().unwrap().tile_h_edit
                        })
                        .on_input_change(|s: &mut AppState, _| {
                            if let Some(ed) = &mut s.card_editor {
                                ed.tile_h = ed.tile_h_edit.text.clone();
                            }
                        }),
                )
                .child(
                    text_input(&editor.unit_scale_edit, type_::MONO_CAPTION)
                        .key("card-edit-unit-scale")
                        .label("Unit scale")
                        .single_line()
                        .on_edit(|s: &mut AppState| {
                            &mut s.card_editor.as_mut().unwrap().unit_scale_edit
                        })
                        .on_input_change(|s: &mut AppState, _| {
                            if let Some(ed) = &mut s.card_editor {
                                ed.unit_scale = ed.unit_scale_edit.text.clone();
                            }
                        }),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .child(button(
                    "card-edit-outline-none".to_string(),
                    "none".to_string(),
                    editor.outline == conjure_core::Outline::None,
                    editor.outline == conjure_core::Outline::None,
                    t,
                    |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.outline = conjure_core::Outline::None;
                        }
                    },
                ))
                .child(button(
                    "card-edit-outline-one".to_string(),
                    "1px".to_string(),
                    editor.outline == conjure_core::Outline::One,
                    editor.outline == conjure_core::Outline::One,
                    t,
                    |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.outline = conjure_core::Outline::One;
                        }
                    },
                ))
                .child(button(
                    "card-edit-outline-two".to_string(),
                    "2px".to_string(),
                    editor.outline == conjure_core::Outline::Two,
                    editor.outline == conjure_core::Outline::Two,
                    t,
                    |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.outline = conjure_core::Outline::Two;
                        }
                    },
                ))
                .child(button(
                    "card-edit-outline-heavy".to_string(),
                    "heavy".to_string(),
                    editor.outline == conjure_core::Outline::Heavy,
                    editor.outline == conjure_core::Outline::Heavy,
                    t,
                    |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.outline = conjure_core::Outline::Heavy;
                        }
                    },
                )),
        )
        .child(
            text_input(&editor.outline_color_edit, type_::MONO_CAPTION)
                .key("card-edit-outline-color")
                .label("Outline color")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.card_editor.as_mut().unwrap().outline_color_edit)
                .on_input_change(|s: &mut AppState, _| {
                    if let Some(ed) = &mut s.card_editor {
                        ed.outline_color = ed.outline_color_edit.text.clone();
                    }
                }),
        )
        .child(
            row()
                .gap(6.0)
                .child(button(
                    "card-edit-shading-flat".to_string(),
                    "flat".to_string(),
                    editor.shading == conjure_core::Shading::Flat,
                    editor.shading == conjure_core::Shading::Flat,
                    t,
                    |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.shading = conjure_core::Shading::Flat;
                        }
                    },
                ))
                .child(button(
                    "card-edit-shading-twotone".to_string(),
                    "two-tone".to_string(),
                    editor.shading == conjure_core::Shading::TwoTone,
                    editor.shading == conjure_core::Shading::TwoTone,
                    t,
                    |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.shading = conjure_core::Shading::TwoTone;
                        }
                    },
                ))
                .child(button(
                    "card-edit-shading-dithered".to_string(),
                    "dithered".to_string(),
                    editor.shading == conjure_core::Shading::Dither,
                    editor.shading == conjure_core::Shading::Dither,
                    t,
                    |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.shading = conjure_core::Shading::Dither;
                        }
                    },
                )),
        )
        .child(
            text_input(&editor.proportions_edit, type_::MONO_CAPTION)
                .key("card-edit-proportions")
                .label("Proportions")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.card_editor.as_mut().unwrap().proportions_edit)
                .on_input_change(|s: &mut AppState, _| {
                    if let Some(ed) = &mut s.card_editor {
                        ed.proportions = ed.proportions_edit.text.clone();
                    }
                }),
        )
        .child(
            text_input(&editor.era_edit, type_::MONO_CAPTION)
                .key("card-edit-era")
                .label("Era")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.card_editor.as_mut().unwrap().era_edit)
                .on_input_change(|s: &mut AppState, _| {
                    if let Some(ed) = &mut s.card_editor {
                        ed.era = ed.era_edit.text.clone();
                    }
                }),
        )
        .child(
            text_input(&editor.theme_edit, type_::MONO_CAPTION)
                .key("card-edit-theme")
                .label("Theme")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.card_editor.as_mut().unwrap().theme_edit)
                .on_input_change(|s: &mut AppState, _| {
                    if let Some(ed) = &mut s.card_editor {
                        ed.theme = ed.theme_edit.text.clone();
                    }
                }),
        )
        .child(
            text_input(&editor.notes_edit, type_::MONO_CAPTION)
                .key("card-edit-notes")
                .label("Notes")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.card_editor.as_mut().unwrap().notes_edit)
                .on_input_change(|s: &mut AppState, _| {
                    if let Some(ed) = &mut s.card_editor {
                        ed.notes = ed.notes_edit.text.clone();
                    }
                }),
        );

    for (i, slot) in editor.palette.iter().enumerate() {
        let mut slot_row = row()
            .gap(4.0)
            .items_center()
            .child(
                text_input(&slot.name_edit, type_::MONO_CAPTION)
                    .key(format!("card-edit-slot-{i}-name"))
                    .label("Slot")
                    .single_line()
                    .on_edit(move |s: &mut AppState| {
                        &mut s.card_editor.as_mut().unwrap().palette[i].name_edit
                    })
                    .on_input_change(move |s: &mut AppState, _| {
                        if let Some(ed) = &mut s.card_editor
                            && let Some(sl) = ed.palette.get_mut(i)
                        {
                            sl.name = sl.name_edit.text.clone();
                        }
                    }),
            )
            .child(
                text_input(&slot.hex_edit, type_::MONO_CAPTION)
                    .key(format!("card-edit-slot-{i}-hex"))
                    .label("Hex")
                    .single_line()
                    .on_edit(move |s: &mut AppState| {
                        &mut s.card_editor.as_mut().unwrap().palette[i].hex_edit
                    })
                    .on_input_change(move |s: &mut AppState, _| {
                        if let Some(ed) = &mut s.card_editor
                            && let Some(sl) = ed.palette.get_mut(i)
                        {
                            sl.hex = sl.hex_edit.text.clone();
                        }
                    }),
            );
        if i > 0 {
            slot_row = slot_row
                .child(button(
                    format!("card-edit-slot-{i}-up"),
                    "^".to_string(),
                    false,
                    false,
                    t,
                    move |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor
                            && let Err(e) = ed.move_color_up(i)
                        {
                            s.notice = Some(e);
                        }
                    },
                ))
                .child(button(
                    format!("card-edit-slot-{i}-down"),
                    "v".to_string(),
                    false,
                    false,
                    t,
                    move |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor
                            && let Err(e) = ed.move_color_down(i)
                        {
                            s.notice = Some(e);
                        }
                    },
                ))
                .child(button(
                    format!("card-edit-slot-{i}-remove"),
                    "x".to_string(),
                    false,
                    false,
                    t,
                    move |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor
                            && let Err(e) = ed.remove_color(i)
                        {
                            s.notice = Some(e);
                        }
                    },
                ));
        }
        panel = panel.child(slot_row);
    }

    panel = panel.child(
        row()
            .gap(6.0)
            .child(button(
                "card-edit-add-color".to_string(),
                "+ color".to_string(),
                false,
                false,
                t,
                |s: &mut AppState| {
                    if let Some(ed) = &mut s.card_editor
                        && let Err(e) = ed.add_color()
                    {
                        s.notice = Some(e);
                    }
                },
            ))
            .child(button(
                "card-edit-import-palette".to_string(),
                "import palette".to_string(),
                false,
                false,
                t,
                |_s: &mut AppState| {},
            )),
    );

    panel = panel.child(
        row()
            .gap(6.0)
            .child(
                text_input(&editor.new_swap_name_edit, type_::MONO_CAPTION)
                    .key("card-edit-swap-new-name")
                    .label("New swap")
                    .single_line()
                    .on_edit(|s: &mut AppState| {
                        &mut s.card_editor.as_mut().unwrap().new_swap_name_edit
                    })
                    .on_input_change(|s: &mut AppState, _| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.new_swap_name = ed.new_swap_name_edit.text.clone();
                        }
                    }),
            )
            .child(button(
                "card-edit-swap-add".to_string(),
                "+ swap".to_string(),
                false,
                false,
                t,
                |s: &mut AppState| {
                    if let Some(ed) = &mut s.card_editor
                        && let Err(e) = ed.add_swap()
                    {
                        s.notice = Some(e);
                    }
                },
            ))
            .child(button(
                "card-edit-swap-import".to_string(),
                "import swap".to_string(),
                false,
                false,
                t,
                |_s: &mut AppState| {},
            )),
    );

    for (sw_idx, swap) in editor.swaps.iter().enumerate() {
        let sw_name = swap.name.clone();
        let sw_name_rm = swap.name.clone();
        let mut sw_col = col().gap(4.0).child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    text(swap.name.clone())
                        .font(type_::MONO_CAPTION)
                        .color(t.text),
                )
                .child(button(
                    format!("card-edit-swap-{sw_name}-remove"),
                    "remove swap".to_string(),
                    false,
                    false,
                    t,
                    move |s: &mut AppState| {
                        if let Some(ed) = &mut s.card_editor {
                            ed.remove_swap(&sw_name_rm);
                        }
                    },
                )),
        );
        for (i, slot) in swap.palette.iter().enumerate() {
            sw_col = sw_col.child(
                text_input(&slot.hex_edit, type_::MONO_CAPTION)
                    .key(format!("card-edit-swap-{sw_name}-slot-{i}-hex"))
                    .label(&slot.name)
                    .single_line()
                    .on_edit(move |s: &mut AppState| {
                        &mut s.card_editor.as_mut().unwrap().swaps[sw_idx].palette[i].hex_edit
                    })
                    .on_input_change(move |s: &mut AppState, _| {
                        if let Some(ed) = &mut s.card_editor
                            && let Some(sw) = ed.swaps.get_mut(sw_idx)
                            && let Some(sl) = sw.palette.get_mut(i)
                        {
                            sl.hex = sl.hex_edit.text.clone();
                        }
                    }),
            );
        }
        panel = panel.child(sw_col);
    }

    panel
}

/// Provider, model, style card, name and shape: everything a generation needs.
fn gen_cockpit(s: &AppState, t: Theme) -> El {
    let g = &s.r#gen;
    let mut cockpit = col()
        .key("gen")
        .w(340.0)
        .h_full()
        .px(12.0)
        .py(8.0)
        .gap(6.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .border_sides([1.0, 0.0, 0.0, 0.0], t.separator)
        .child(
            text("Generate")
                .font(type_::SECTION)
                .color(t.text_secondary),
        )
        .child(
            text("Provider")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(
            row()
                .gap(8.0)
                .child(button(
                    "gen-provider-http".to_string(),
                    "http".to_string(),
                    g.provider == crate::state::Provider::Http,
                    g.provider == crate::state::Provider::Http,
                    t,
                    |s: &mut AppState| {
                        s.r#gen.provider = crate::state::Provider::Http;
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(button(
                    "gen-provider-opencode".to_string(),
                    "opencode".to_string(),
                    g.provider == crate::state::Provider::OpenCode,
                    g.provider == crate::state::Provider::OpenCode,
                    t,
                    |s: &mut AppState| {
                        s.r#gen.provider = crate::state::Provider::OpenCode;
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(button(
                    "gen-provider-offline".to_string(),
                    "offline".to_string(),
                    g.provider == crate::state::Provider::Offline,
                    g.provider == crate::state::Provider::Offline,
                    t,
                    |s: &mut AppState| {
                        s.r#gen.provider = crate::state::Provider::Offline;
                        crate::store_io::persist_session(s);
                    },
                )),
        )
        .child(row().gap(8.0).child(button(
            "gen-refresh-models".to_string(),
            "refresh models".to_string(),
            false,
            false,
            t,
            |s: &mut AppState| {
                if let Some(tx) = &s.gen_tx {
                    let _ = tx.send(GenCommand::Discover {
                        custom_base_url: Some(s.r#gen.base_url.clone()),
                    });
                }
            },
        )));
    if g.provider == crate::state::Provider::Http {
        cockpit = cockpit.child(
            text_input(&g.base_url_edit, type_::MONO_CAPTION)
                .key("gen-baseurl")
                .label("Server URL")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.r#gen.base_url_edit)
                .on_input_change(|s: &mut AppState, _| {
                    s.r#gen.base_url = s.r#gen.base_url_edit.text.clone();
                    crate::store_io::persist_session(s);
                }),
        );
    }

    // One numbered model list: discovered http pairs first, then opencode rows.
    let mut models = col().key("gen-models").gap(4.0);
    for (i, (base_url, model)) in g.models.iter().enumerate() {
        let base_url = base_url.clone();
        let model = model.clone();
        let active = g.provider == crate::state::Provider::Http
            && g.model == *model
            && g.base_url == *base_url;
        models = models.child(button(
            format!("gen-model-{i}"),
            format!("{model} — {base_url}"),
            active,
            active,
            t,
            move |s: &mut AppState| {
                s.r#gen.provider = crate::state::Provider::Http;
                s.r#gen.set_base_url(base_url.clone());
                s.r#gen.model = model.clone();
                crate::store_io::persist_session(s);
            },
        ));
    }
    for (i, model) in g.opencode_models.iter().enumerate() {
        let model = model.clone();
        let index = g.models.len() + i;
        let active = g.provider == crate::state::Provider::OpenCode && g.model == *model;
        models = models.child(button(
            format!("gen-model-{index}"),
            format!("{model} — opencode"),
            active,
            active,
            t,
            move |s: &mut AppState| {
                s.r#gen.provider = crate::state::Provider::OpenCode;
                s.r#gen.model = model.clone();
                crate::store_io::persist_session(s);
            },
        ));
    }
    cockpit = cockpit
        .child(
            text("Models")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(
            models
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .max_h(100.0),
        );
    if g.models.is_empty()
        && g.opencode_models.is_empty()
        && g.provider != crate::state::Provider::Offline
    {
        cockpit = cockpit.child(
            text(
                "No models found. Start Ollama (http://localhost:11434/v1) or LM Studio (http://localhost:1234/v1) and click refresh models, switch to OpenCode, or use Offline mode for deterministic placeholders.",
            )
            .key("gen-setup-help")
            .font(type_::MONO_CAPTION)
            .color(t.text_secondary),
        );
    }

    cockpit = cockpit.child(
        row()
            .gap(6.0)
            .child(button(
                "gen-mode-asset".to_string(),
                "asset".to_string(),
                g.mode == crate::state::GenMode::Asset,
                g.mode == crate::state::GenMode::Asset,
                t,
                |s: &mut AppState| s.r#gen.mode = crate::state::GenMode::Asset,
            ))
            .child(button(
                "gen-mode-card".to_string(),
                "style card".to_string(),
                g.mode == crate::state::GenMode::StyleCard,
                g.mode == crate::state::GenMode::StyleCard,
                t,
                |s: &mut AppState| s.r#gen.mode = crate::state::GenMode::StyleCard,
            )),
    );

    if g.mode == crate::state::GenMode::StyleCard {
        cockpit = cockpit
            .child(
                text("Style prompt")
                    .font(type_::MONO_CAPTION)
                    .color(t.text_secondary),
            )
            .child(
                text_input(&g.card_prompt_edit, type_::BODY)
                    .key("card-prompt")
                    .label("Style prompt")
                    .focusable(true)
                    .on_edit(|s: &mut AppState| &mut s.r#gen.card_prompt_edit)
                    .on_input_change(|s: &mut AppState, _| {
                        s.r#gen.card_prompt = s.r#gen.card_prompt_edit.text.clone()
                    }),
            )
            .child(
                row()
                    .key("card-palette-controls")
                    .gap(6.0)
                    .items_center()
                    .child(
                        text("Palette")
                            .font(type_::MONO_CAPTION)
                            .color(t.text_secondary),
                    )
                    .child(button(
                        "card-palette-minus".to_string(),
                        "-".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.card_palette_size =
                                step_u32_range(s.r#gen.card_palette_size, -1, 2, 32);
                        },
                    ))
                    .child(
                        text(g.card_palette_size.to_string())
                            .key("card-palette-value")
                            .font(type_::MONO_CAPTION)
                            .color(t.text),
                    )
                    .child(button(
                        "card-palette-plus".to_string(),
                        "+".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.card_palette_size =
                                step_u32_range(s.r#gen.card_palette_size, 1, 2, 32);
                        },
                    )),
            )
            .child(
                row()
                    .gap(6.0)
                    .child(card_preset_button("card-preset-8", "8×8", 8, t))
                    .child(card_preset_button("card-preset-16", "16×16", 16, t))
                    .child(card_preset_button("card-preset-32", "32×32", 32, t)),
            )
            .child(
                row()
                    .key("card-dims")
                    .gap(6.0)
                    .items_center()
                    .child(text("W").font(type_::MONO_CAPTION).color(t.text_secondary))
                    .child(button(
                        "card-w-minus".to_string(),
                        "-".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.card_tile_w = step_u32_range(s.r#gen.card_tile_w, -1, 1, 128);
                        },
                    ))
                    .child(
                        text(g.card_tile_w.to_string())
                            .key("card-w-value")
                            .font(type_::MONO_CAPTION)
                            .color(t.text),
                    )
                    .child(button(
                        "card-w-plus".to_string(),
                        "+".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.card_tile_w = step_u32_range(s.r#gen.card_tile_w, 1, 1, 128);
                        },
                    ))
                    .child(text("H").font(type_::MONO_CAPTION).color(t.text_secondary))
                    .child(button(
                        "card-h-minus".to_string(),
                        "-".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.card_tile_h = step_u32_range(s.r#gen.card_tile_h, -1, 1, 128);
                        },
                    ))
                    .child(
                        text(g.card_tile_h.to_string())
                            .key("card-h-value")
                            .font(type_::MONO_CAPTION)
                            .color(t.text),
                    )
                    .child(button(
                        "card-h-plus".to_string(),
                        "+".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.card_tile_h = step_u32_range(s.r#gen.card_tile_h, 1, 1, 128);
                        },
                    )),
            );

        if g.state == RunState::Running {
            cockpit = cockpit.child(button(
                "gen-cancel".to_string(),
                "cancel".to_string(),
                false,
                false,
                t,
                |s: &mut AppState| {
                    s.r#gen.run_id = s.r#gen.run_id.wrapping_add(1);
                    s.r#gen.state = RunState::Idle;
                    s.r#gen.note = Some("cancelled".to_string());
                    if let Some(tx) = &s.gen_tx {
                        let _ = tx.send(GenCommand::Cancel);
                    }
                },
            ));
        } else {
            let no_model = no_model(g);
            if no_model {
                cockpit = cockpit.child(
                    text("generate card")
                        .font(type_::LABEL)
                        .color(t.text_secondary)
                        .key("card-gen-run")
                        .role("button")
                        .label("generate card")
                        .px(10.0)
                        .py(5.0)
                        .radius(radius::SM)
                        .fill(t.control_off)
                        .inert(),
                );
            } else {
                cockpit = cockpit.child(button(
                    "card-gen-run".to_string(),
                    "generate card".to_string(),
                    false,
                    false,
                    t,
                    run_generate_card,
                ));
            }
            let note = g
                .note
                .clone()
                .or_else(|| no_model.then(|| "no model available".to_string()))
                .unwrap_or_default();
            cockpit = cockpit.child(
                text(note)
                    .key("gen-note")
                    .font(type_::MONO_CAPTION)
                    .color(t.text_secondary),
            );
        }

        let mut log = col().key("gen-events").gap(2.0);
        for (i, event) in g.events.iter().enumerate() {
            let line =
                crate::r#gen::format_event_with_timing(event, g.event_timings_ms.get(i).copied());
            log = log.child(
                text(line)
                    .key(format!("gen-event-{i}"))
                    .font(type_::MONO_CAPTION)
                    .color(t.text_secondary),
            );
        }
        let mut events_header = row().gap(6.0).items_center().child(
            text("Events")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
        if let Some(ms) = g.last_elapsed_ms {
            events_header = events_header.child(
                text(crate::r#gen::format_elapsed_ms(ms))
                    .key("gen-events-elapsed")
                    .font(type_::MONO_CAPTION)
                    .color(t.text_secondary),
            );
        }
        return cockpit
            .child(events_header)
            .child(log.scroll(ScrollSpec { stick_bottom: true }).max_h(140.0));
    }

    let mut cards = col().key("gen-cards").gap(4.0);
    for card in &s.cards {
        let hash8 = hash8(&card.hash).to_string();
        let card_hash = card.hash.clone();
        let active = g.card_hash.as_deref() == Some(card.hash.as_str());
        cards = cards.child(button(
            format!("gen-card-{hash8}"),
            format!("{} {hash8}", card.name),
            active,
            active,
            t,
            move |s: &mut AppState| crate::store_io::select_gen_card(s, &card_hash),
        ));
    }
    cockpit = cockpit
        .child(
            text("Style card")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(cards);

    let (w_val, h_val) = if g.is_sprite {
        (g.sprite_w, g.sprite_h)
    } else {
        (g.tile_w, g.tile_h)
    };
    let mut dims_row = row()
        .key("gen-dims")
        .gap(6.0)
        .items_center()
        .child(text("W").font(type_::MONO_CAPTION).color(t.text_secondary))
        .child(button(
            "gen-w-minus".to_string(),
            "-".to_string(),
            false,
            false,
            t,
            step_w(-1),
        ))
        .child(
            text(w_val.to_string())
                .key("gen-w-value")
                .font(type_::LABEL)
                .color(t.text),
        )
        .child(button(
            "gen-w-plus".to_string(),
            "+".to_string(),
            false,
            false,
            t,
            step_w(1),
        ))
        .child(text("H").font(type_::MONO_CAPTION).color(t.text_secondary))
        .child(button(
            "gen-h-minus".to_string(),
            "-".to_string(),
            false,
            false,
            t,
            step_h(-1),
        ))
        .child(
            text(h_val.to_string())
                .key("gen-h-value")
                .font(type_::LABEL)
                .color(t.text),
        )
        .child(button(
            "gen-h-plus".to_string(),
            "+".to_string(),
            false,
            false,
            t,
            step_h(1),
        ));
    if !g.is_sprite {
        dims_row = dims_row
            .child(
                text("Count")
                    .font(type_::MONO_CAPTION)
                    .color(t.text_secondary),
            )
            .child(button(
                "gen-count-minus".to_string(),
                "-".to_string(),
                false,
                false,
                t,
                step_count(-1),
            ))
            .child(
                text(g.tile_count.to_string())
                    .key("gen-count-value")
                    .font(type_::LABEL)
                    .color(t.text),
            )
            .child(button(
                "gen-count-plus".to_string(),
                "+".to_string(),
                false,
                false,
                t,
                step_count(1),
            ));
    }

    cockpit = cockpit
        .child(
            text("Asset prompt")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(
            text_input(&g.prompt_edit, type_::BODY)
                .key("gen-prompt")
                .label("Asset prompt")
                .on_edit(|s: &mut AppState| &mut s.r#gen.prompt_edit)
                .on_input_change(|s: &mut AppState, _| {
                    let text = s.r#gen.prompt_edit.text.clone();
                    s.r#gen.prompt = text.clone();
                    if !s.r#gen.name_custom {
                        let slug = if text.trim().is_empty() {
                            String::new()
                        } else {
                            conjure_core::slugify_asset_name(&text)
                        };
                        s.r#gen.name = slug;
                        s.r#gen.name_edit = rune::TextEdit::new(&s.r#gen.name);
                    }
                }),
        )
        .child(
            text("Asset name")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(
            text_input(&g.name_edit, type_::BODY)
                .key("gen-name")
                .label("Asset name")
                .single_line()
                .on_edit(|s: &mut AppState| &mut s.r#gen.name_edit)
                .on_input_change(|s: &mut AppState, _| {
                    s.r#gen.name = s.r#gen.name_edit.text.clone();
                    s.r#gen.name_custom = !s.r#gen.name.trim().is_empty();
                }),
        )
        .child(
            text("Kind")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(
            row()
                .gap(6.0)
                .child(button(
                    "gen-kind".to_string(),
                    if g.is_sprite {
                        "sprite".to_string()
                    } else {
                        "tileset".to_string()
                    },
                    false,
                    g.is_sprite
                        && g.effective_asset_kind() != crate::state::GenAssetKind::Animation,
                    t,
                    |s: &mut AppState| {
                        let next = if s.r#gen.is_sprite {
                            crate::state::GenAssetKind::Tileset
                        } else {
                            crate::state::GenAssetKind::Sprite
                        };
                        s.r#gen.set_asset_kind(next);
                    },
                ))
                .child(button(
                    "gen-kind-animation".to_string(),
                    "animation".to_string(),
                    g.effective_asset_kind() == crate::state::GenAssetKind::Animation,
                    g.effective_asset_kind() == crate::state::GenAssetKind::Animation,
                    t,
                    |s: &mut AppState| {
                        s.r#gen
                            .set_asset_kind(crate::state::GenAssetKind::Animation);
                    },
                )),
        )
        .child(
            if g.effective_asset_kind() == crate::state::GenAssetKind::Animation {
                row()
                    .gap(6.0)
                    .items_center()
                    .child(
                        text(format!("{}f", g.anim_frames))
                            .font(type_::MONO_CAPTION)
                            .color(t.text_secondary),
                    )
                    .child(button(
                        "gen-anim-frames-dec".to_string(),
                        "-".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.anim_frames = s.r#gen.anim_frames.saturating_sub(1).max(2);
                        },
                    ))
                    .child(button(
                        "gen-anim-frames-inc".to_string(),
                        "+".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.anim_frames = (s.r#gen.anim_frames + 1).min(32);
                        },
                    ))
                    .child(
                        text(format!("{}fps", g.anim_fps))
                            .font(type_::MONO_CAPTION)
                            .color(t.text_secondary),
                    )
                    .child(button(
                        "gen-anim-fps-dec".to_string(),
                        "-".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.anim_fps = s.r#gen.anim_fps.saturating_sub(1).max(1);
                        },
                    ))
                    .child(button(
                        "gen-anim-fps-inc".to_string(),
                        "+".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| {
                            s.r#gen.anim_fps = (s.r#gen.anim_fps + 1).min(60);
                        },
                    ))
                    .child(button(
                        "gen-anim-looping".to_string(),
                        if g.anim_looping { "loop" } else { "once" }.to_string(),
                        g.anim_looping,
                        g.anim_looping,
                        t,
                        |s: &mut AppState| s.r#gen.anim_looping = !s.r#gen.anim_looping,
                    ))
            } else {
                row()
            },
        )
        .child(
            text("Size presets")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(
            row()
                .gap(6.0)
                .child(preset_button("gen-preset-8", "8×8", 8, t))
                .child(preset_button("gen-preset-16", "16×16", 16, t))
                .child(preset_button("gen-preset-32", "32×32", 32, t)),
        )
        .child(
            text("Dimensions")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        )
        .child(dims_row)
        .child({
            let eligible = g
                .card_hash
                .as_deref()
                .map_or(0, |h| crate::store_io::eligible_exemplars(s, h).len());
            button(
                "gen-use-exemplars".to_string(),
                format!("use style examples ({eligible})"),
                g.use_exemplars,
                g.use_exemplars,
                t,
                |s: &mut AppState| s.r#gen.use_exemplars = !s.r#gen.use_exemplars,
            )
        })
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(button(
                    "gen-check-quality".to_string(),
                    "quality check".to_string(),
                    g.check_quality,
                    g.check_quality,
                    t,
                    |s: &mut AppState| {
                        s.r#gen.check_quality = !s.r#gen.check_quality;
                        crate::store_io::persist_session(s);
                    },
                ))
                .child(button(
                    "gen-critique".to_string(),
                    "self-critique".to_string(),
                    g.critique,
                    g.critique,
                    t,
                    |s: &mut AppState| {
                        s.r#gen.critique = !s.r#gen.critique;
                        crate::store_io::persist_session(s);
                    },
                )),
        );

    // While a run is active only the cancel control shows; there is no run button.
    if g.state == RunState::Running {
        cockpit = cockpit.child(button(
            "gen-cancel".to_string(),
            "cancel".to_string(),
            false,
            false,
            t,
            |s: &mut AppState| {
                s.r#gen.run_id = s.r#gen.run_id.wrapping_add(1);
                if let Some(tx) = &s.gen_tx {
                    let _ = tx.send(GenCommand::Cancel);
                }
                s.r#gen.state = RunState::Idle;
                s.r#gen.pending = None;
                s.r#gen.pending_preview = None;
                s.r#gen.pending_tile = 0;
                s.r#gen.set_refine_prompt("");
            },
        ));
    } else {
        let no_model = no_model(g);
        if no_model {
            // Inert: drawn and named, but pressing it does nothing.
            cockpit = cockpit.child(
                text("run")
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .key("gen-run")
                    .role("button")
                    .label("run")
                    .px(10.0)
                    .py(5.0)
                    .radius(radius::SM)
                    .fill(t.control_off)
                    .inert(),
            );
        } else {
            cockpit = cockpit.child(button(
                "gen-run".to_string(),
                "run".to_string(),
                false,
                false,
                t,
                run_generate,
            ));
        }
        let note = g
            .note
            .clone()
            .or_else(|| no_model.then(|| "no model available".to_string()))
            .unwrap_or_default();
        cockpit = cockpit.child(
            text(note)
                .key("gen-note")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
        if g.state == RunState::Passed && g.pending.is_some() {
            let ready = g.pending.as_ref().map_or(0, |pending| pending.assets.len());
            cockpit = cockpit.child(
                row()
                    .key("gen-result")
                    .gap(8.0)
                    .child(
                        text(format!("passed — {ready} assets ready"))
                            .font(type_::LABEL)
                            .color(t.text),
                    )
                    .child(button(
                        "gen-save".to_string(),
                        "save".to_string(),
                        false,
                        false,
                        t,
                        |s: &mut AppState| crate::store_io::save_generated(s),
                    )),
            );
        }
    }

    let mut log = col().key("gen-events").gap(2.0);
    for (i, event) in g.events.iter().enumerate() {
        let line =
            crate::r#gen::format_event_with_timing(event, g.event_timings_ms.get(i).copied());
        log = log.child(
            text(line)
                .key(format!("gen-event-{i}"))
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
    }
    let mut events_header = row().gap(6.0).items_center().child(
        text("Events")
            .font(type_::MONO_CAPTION)
            .color(t.text_secondary),
    );
    if let Some(ms) = g.last_elapsed_ms {
        events_header = events_header.child(
            text(crate::r#gen::format_elapsed_ms(ms))
                .key("gen-events-elapsed")
                .font(type_::MONO_CAPTION)
                .color(t.text_secondary),
        );
    }
    cockpit
        .child(events_header)
        .child(log.scroll(ScrollSpec { stick_bottom: true }).max_h(140.0))
}

/// Validate the panel, build the [`AssetRequest`] and dispatch the Start command.
fn run_generate(s: &mut AppState) {
    let Some(card_hash) = s.r#gen.card_hash.clone() else {
        s.notice = Some("select a style card first".to_string());
        return;
    };
    let prompt = conjure_core::normalize_prompt(Some(s.r#gen.prompt.clone()));
    let trimmed_name = s.r#gen.name.trim().to_string();
    if prompt.is_none() && trimmed_name.is_empty() {
        s.notice = Some("asset prompt or name is required".to_string());
        return;
    }
    let name = if trimmed_name.is_empty() {
        let derived = conjure_core::slugify_asset_name(prompt.as_deref().unwrap_or_default());
        s.r#gen.name = derived.clone();
        s.r#gen.name_edit = rune::TextEdit::new(&s.r#gen.name);
        derived
    } else {
        trimmed_name
    };
    let root = match conjure_store::locate(&s.root) {
        Ok(root) => root,
        Err(e) => {
            s.notice = Some(format!("error: {e}"));
            return;
        }
    };
    let store = match conjure_store::Store::open(&root) {
        Ok(store) => store,
        Err(e) => {
            s.notice = Some(format!("error: {e}"));
            return;
        }
    };
    let card = match store.load_card(&card_hash) {
        Ok(card) => card,
        Err(e) => {
            s.notice = Some(format!("error: {e}"));
            return;
        }
    };
    let kind = match s.r#gen.effective_asset_kind() {
        crate::state::GenAssetKind::Sprite => AssetKind::Sprite {
            size: Dimensions {
                w: s.r#gen.sprite_w,
                h: s.r#gen.sprite_h,
            },
        },
        crate::state::GenAssetKind::Tileset => AssetKind::Tileset {
            tile_size: Dimensions {
                w: s.r#gen.tile_w,
                h: s.r#gen.tile_h,
            },
            count: s.r#gen.tile_count as usize,
            autotile: None,
        },
        crate::state::GenAssetKind::Animation => AssetKind::Animation {
            size: Dimensions {
                w: s.r#gen.anim_w,
                h: s.r#gen.anim_h,
            },
            frames: s.r#gen.anim_frames as usize,
            fps: s.r#gen.anim_fps,
            looping: s.r#gen.anim_looping,
        },
    };
    let request = AssetRequest {
        name,
        prompt,
        kind,
        style_card: card,
    };
    if s.r#gen.provider == crate::state::Provider::Offline {
        crate::r#gen::run_offline(s, request);
        return;
    }
    if let Some(tx) = &s.gen_tx {
        s.r#gen.run_id = s.r#gen.run_id.wrapping_add(1);
        let base_url = if s.r#gen.provider == crate::state::Provider::Http {
            s.r#gen.base_url.trim().to_string()
        } else {
            String::new()
        };
        let context = conjure_agent::GenContext {
            exemplars: crate::store_io::load_exemplars(s, &card_hash),
            refinement: None,
        };
        let _ = tx.send(GenCommand::StartWithOpts {
            run_id: s.r#gen.run_id,
            provider: s.r#gen.provider,
            model: s.r#gen.model.clone(),
            base_url,
            request,
            context,
            check_quality: s.r#gen.check_quality,
            critique: s.r#gen.critique,
            parent_hash: None,
        });
    }
}

fn run_refine(s: &mut AppState, from_saved: bool) {
    let instruction = s.r#gen.refine_prompt.trim().to_string();
    if instruction.is_empty() {
        s.notice = Some("refine prompt is required".to_string());
        return;
    }
    let parent_hash = if from_saved {
        s.selection.last().map(|(h, _)| h.clone())
    } else {
        s.r#gen
            .pending_provenance
            .as_ref()
            .and_then(|p| p.parent_hash.clone())
    };
    let (request, previous, card_hash) =
        if from_saved && let Some((asset_hash, asset_name)) = s.selection.last().cloned() {
            let Some(row) = s
                .assets
                .iter()
                .find(|r| r.hash == asset_hash && r.name == asset_name)
            else {
                s.notice = Some(format!("no asset {asset_hash}"));
                return;
            };
            let card_hash = row.card_hash.clone();
            let root = match conjure_store::locate(&s.root) {
                Ok(root) => root,
                Err(e) => {
                    s.notice = Some(format!("error: {e}"));
                    return;
                }
            };
            let store = match conjure_store::Store::open(&root) {
                Ok(store) => store,
                Err(e) => {
                    s.notice = Some(format!("error: {e}"));
                    return;
                }
            };
            let asset = match store.load_asset(&asset_hash) {
                Ok(asset) => asset,
                Err(e) => {
                    s.notice = Some(format!("error: {e}"));
                    return;
                }
            };
            let card = match store.load_card(&card_hash) {
                Ok(card) => card,
                Err(e) => {
                    s.notice = Some(format!("error: {e}"));
                    return;
                }
            };
            let request = AssetRequest {
                name: asset_name,
                kind: AssetKind::Sprite {
                    size: asset.dimensions(),
                },
                style_card: card,
                prompt: None,
            };
            let previous = match conjure_core::compact_from_assets(request.kind, &[asset]) {
                Ok(p) => p,
                Err(e) => {
                    s.notice = Some(e);
                    return;
                }
            };
            (request, previous, Some(card_hash))
        } else if !from_saved && let Some(pending) = s.r#gen.pending.as_ref() {
            let request = pending.request.clone();
            let previous = match conjure_core::compact_from_assets(request.kind, &pending.assets) {
                Ok(p) => p,
                Err(e) => {
                    s.notice = Some(e);
                    return;
                }
            };
            let card_hash = s
                .r#gen
                .card_hash
                .clone()
                .or_else(|| s.selected_card.clone());
            (request, previous, card_hash)
        } else {
            return;
        };

    let exemplars = card_hash
        .as_deref()
        .map_or_else(Vec::new, |h| crate::store_io::load_exemplars(s, h));

    if s.r#gen.provider == crate::state::Provider::Offline {
        crate::r#gen::run_offline_refine_with_parent(
            s,
            request,
            previous,
            &instruction,
            parent_hash,
        );
        return;
    }

    if let Some(tx) = &s.gen_tx {
        s.r#gen.run_id = s.r#gen.run_id.wrapping_add(1);
        let base_url = if s.r#gen.provider == crate::state::Provider::Http {
            s.r#gen.base_url.trim().to_string()
        } else {
            String::new()
        };
        let _ = tx.send(GenCommand::StartWithOpts {
            run_id: s.r#gen.run_id,
            provider: s.r#gen.provider,
            model: s.r#gen.model.clone(),
            base_url,
            request,
            context: conjure_agent::GenContext {
                exemplars,
                refinement: Some(conjure_agent::Refinement {
                    previous,
                    instruction,
                }),
            },
            check_quality: s.r#gen.check_quality,
            critique: s.r#gen.critique,
            parent_hash,
        });
    }
}

/// Validate the style card creator form and dispatch `StartCard` or offline generation.
fn run_generate_card(s: &mut AppState) {
    let prompt = s.r#gen.card_prompt.trim().to_string();
    if prompt.is_empty() {
        s.notice = Some("style prompt is required".to_string());
        return;
    }
    let request = conjure_core::StyleCardRequest {
        prompt,
        palette_size: Some(s.r#gen.card_palette_size as usize),
        tile_size: Some(Dimensions {
            w: s.r#gen.card_tile_w,
            h: s.r#gen.card_tile_h,
        }),
    };
    if s.r#gen.provider == crate::state::Provider::Offline {
        crate::r#gen::run_offline_card(s, request);
        return;
    }
    if let Some(tx) = &s.gen_tx {
        s.r#gen.run_id = s.r#gen.run_id.wrapping_add(1);
        let base_url = if s.r#gen.provider == crate::state::Provider::Http {
            s.r#gen.base_url.trim().to_string()
        } else {
            String::new()
        };
        let _ = tx.send(GenCommand::StartCard {
            run_id: s.r#gen.run_id,
            provider: s.r#gen.provider,
            model: s.r#gen.model.clone(),
            base_url,
            request,
        });
    }
}
