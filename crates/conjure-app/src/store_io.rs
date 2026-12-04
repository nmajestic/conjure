use std::collections::HashMap;
use std::path::Path;

use conjure_store::{ListFilter, Store, StoreError, Verification};

use crate::r#gen::GenCommand;
use crate::pixels;
use crate::state::{AppState, AssetRow, CardRow, RunState, Screen};

const ZOOM_STEPS: [u32; 4] = [1, 2, 4, 8];

fn refresh_anim_frame_preview(state: &mut AppState) {
    let Some(frame) = state.player.frames.get(state.player.frame_index).cloned() else {
        return;
    };
    let prev_frame = if state.player.onion_skin {
        state
            .player
            .prev_frame_index()
            .and_then(|i| state.player.frames.get(i))
            .cloned()
    } else {
        None
    };
    let palette: Vec<conjure_core::PaletteColor> = if state.selection.is_empty() {
        if let Some(g) = &state.r#gen.pending {
            g.request.style_card.palette.clone()
        } else {
            return;
        }
    } else if let Some(card_hash) = state.selected_card.clone() {
        let Ok(store) = open_store(state) else {
            return;
        };
        let Ok(card) = store.load_card(&card_hash) else {
            return;
        };
        resolve_active_palette(state, &card).to_vec()
    } else {
        return;
    };
    let opts = state.preview_opts();
    if let Some((w, h, eff_zoom, rgba)) = pixels::compose_rgba_with_onion_skin(
        &frame,
        prev_frame.as_ref(),
        &palette,
        state.zoom,
        opts.backdrop,
        opts.pixel_grid,
        opts.tile_3x3,
    ) {
        state.preview_rgba = Some(rgba.clone());
        let px = rune::Pixels::new();
        px.set(w, h, rgba);
        state.preview = Some(crate::pixels::Preview {
            pixels: px,
            w,
            h,
            zoom: eff_zoom,
            palette: pixels::palette_entries_rgba(&palette),
        });
    }
}

pub fn toggle_anim_play(state: &mut AppState) {
    if !state.player.can_play() {
        return;
    }
    state.player.playing = !state.player.playing;
    state.player.accum_secs = 0.0;
}

pub fn step_anim_prev(state: &mut AppState) {
    if !state.player.can_play() {
        return;
    }
    state.player.playing = false;
    state.player.step_prev();
    refresh_anim_frame_preview(state);
}

pub fn step_anim_next(state: &mut AppState) {
    if !state.player.can_play() {
        return;
    }
    state.player.playing = false;
    state.player.step_next();
    refresh_anim_frame_preview(state);
}

pub fn set_anim_fps(state: &mut AppState, fps: u32) {
    state.player.fps = fps.max(1);
}

pub fn toggle_anim_mode(state: &mut AppState) {
    state.player.mode = match state.player.mode {
        crate::state::PlaybackMode::Loop => crate::state::PlaybackMode::PingPong,
        crate::state::PlaybackMode::PingPong => crate::state::PlaybackMode::Loop,
    };
}

pub fn toggle_anim_onion_skin(state: &mut AppState) {
    state.player.onion_skin = !state.player.onion_skin;
    refresh_anim_frame_preview(state);
}

pub fn tick_animation(state: &mut AppState, dt: f64) -> bool {
    if state.player.tick(dt) {
        refresh_anim_frame_preview(state);
        true
    } else {
        false
    }
}
pub fn toggle_wall_mode(state: &mut AppState) {
    set_wall_mode(state, !state.wall_mode);
}

pub fn set_wall_mode(state: &mut AppState, on: bool) {
    state.wall_mode = on;
    if on {
        rebuild_wall_tiles(state);
    } else {
        state.wall_tiles.clear();
    }
}

pub fn rebuild_wall_tiles(state: &mut AppState) {
    let visible: Vec<(String, String, String, String)> = state
        .visible_assets()
        .into_iter()
        .map(|row| {
            (
                row.hash.clone(),
                row.name.clone(),
                row.kind.clone(),
                row.card_hash.clone(),
            )
        })
        .collect();
    if visible.is_empty() {
        state.wall_tiles.clear();
        return;
    }
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(e.to_string());
            state.wall_tiles.clear();
            return;
        }
    };
    let mut tiles = Vec::with_capacity(visible.len());
    for (hash, name, kind, card_hash) in visible {
        let Ok(asset) = store.load_asset(&hash) else {
            continue;
        };
        let Ok(card) = store.load_card(&card_hash) else {
            continue;
        };
        let palette = resolve_active_palette(state, &card);
        let (w, h, rgba) = pixels::compose_rgba_with_palette(
            &asset,
            palette,
            state.zoom,
            state.backdrop,
            state.pixel_grid,
            false,
        );
        if w > 0 && h > 0 && !rgba.is_empty() {
            let pixels = rune::Pixels::new();
            pixels.set(w, h, rgba.clone());
            tiles.push(crate::state::WallTile {
                hash,
                name,
                kind,
                w,
                h,
                zoom: state.zoom,
                pixels,
                rgba,
            });
        }
    }
    state.wall_tiles = tiles;
}

pub fn select_from_wall(state: &mut AppState, hash: &str, name: &str) {
    state.wall_mode = false;
    state.wall_tiles.clear();
    select(state, hash, name);
}

fn load_library(
    store: &Store,
    existing_assets: &mut [AssetRow],
) -> Result<(Vec<CardRow>, Vec<AssetRow>), StoreError> {
    let cards = store.list_cards()?;
    let assets = store.list_assets(&ListFilter { tag: None })?;
    let card_rows = cards
        .into_iter()
        .map(|card| {
            let loaded = store.load_card(&card.hash)?;
            Ok(CardRow {
                hash: card.hash,
                id: card.id,
                name: card.name,
                palette: pixels::palette_rgba(&loaded),
                card: loaded,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    let mut cached_thumbnails: HashMap<(String, String), Vec<pixels::Thumbnail>> = HashMap::new();
    for row in existing_assets.iter_mut() {
        if let Some(thumb) = row.thumbnail.take() {
            cached_thumbnails
                .entry((row.hash.clone(), row.card_hash.clone()))
                .or_default()
                .push(thumb);
        }
    }
    let card_map: HashMap<&str, &conjure_core::StyleCard> = card_rows
        .iter()
        .map(|c| (c.hash.as_str(), &c.card))
        .collect();
    let asset_rows = assets
        .into_iter()
        .map(|asset| {
            let thumbnail = cached_thumbnails
                .get_mut(&(asset.hash.clone(), asset.style_card_hash.clone()))
                .and_then(Vec::pop)
                .or_else(|| {
                    card_map
                        .get(asset.style_card_hash.as_str())
                        .and_then(|card| {
                            store
                                .load_asset(&asset.hash)
                                .ok()
                                .and_then(|loaded| pixels::compose_thumbnail(&loaded, card))
                        })
                });
            AssetRow {
                hash: asset.hash,
                name: asset.name,
                kind: asset.kind,
                w: asset.width,
                h: asset.height,
                tags: asset.tags,
                card_hash: asset.style_card_hash,
                thumbnail,
            }
        })
        .collect();
    Ok((card_rows, asset_rows))
}

pub fn refresh(state: &mut AppState) {
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let (cards, assets) = match load_library(&store, &mut state.assets) {
        Ok(lib) => lib,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    state.cards = cards;
    state.assets = assets;
    state.screen = Screen::Browse;
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
}

pub fn initialize(state: &mut AppState) {
    if let Err(e) = Store::create(&state.root) {
        state.notice = Some(format!("error: {e}"));
        return;
    }
    state.notice = None;
    refresh(state);
}

pub fn add_starter_card(state: &mut AppState, starter_id: &str) {
    let Some(card) = conjure_core::starter_card(starter_id) else {
        state.notice = Some(format!("error: unknown starter card '{starter_id}'"));
        return;
    };
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };
    let hash = match store.save_card(&card) {
        Ok(hash) => hash,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };
    state.notice = None;
    refresh(state);
    select_card(state, &hash);
}

pub fn open_project(state: &mut AppState, dir: &Path) {
    let store_res = if dir.join(".conjure").exists() {
        Store::open(dir)
    } else {
        Store::create(dir)
    };
    let store = match store_res {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };
    let (cards, assets) = match load_library(&store, &mut []) {
        Ok(lib) => lib,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };

    state.r#gen.run_id = state.r#gen.run_id.wrapping_add(1);
    if state.r#gen.state == RunState::Running
        && let Some(tx) = &state.gen_tx
    {
        let _ = tx.send(GenCommand::Cancel);
    }

    state.root = dir.to_path_buf();
    state.screen = Screen::Browse;
    state.notice = None;
    state.cards = cards;
    state.assets = assets;
    state.selected_card = None;
    state.selection.clear();
    state.selected_pivot = None;
    state.preview = None;
    state.preview_max_index = None;
    state.active_swap = None;
    state.player.clear();
    state.wall_mode = false;
    state.wall_tiles.clear();
    state.card_editor = None;
    state.r#gen.pending_preview = None;
    state.r#gen.pending_tile = 0;
    state.export = crate::state::ExportPanel {
        grid: false,
        columns: 4,
        scale: 1,
        format: conjure_export::ExportFormat::Conjure,
        extrude: 0,
        padding: 0,
        message: None,
    };
    state.r#gen.card_hash = None;
    state.r#gen.state = RunState::Idle;
    state.r#gen.events.clear();
    state.r#gen.note = None;
    state.r#gen.used_fallback = false;
    state.r#gen.pending = None;
    state.r#gen.pending_card = None;
    state.r#gen.set_refine_prompt("");
    state.set_search_query("");
    state.tag_filter = None;
    state.set_new_tag("");
    state.r#gen.event_timings_ms.clear();
    state.r#gen.last_elapsed_ms = None;
    state.r#gen.pending_provenance = None;
    apply_session(state);
}

pub fn eligible_exemplars<'a>(state: &'a AppState, card_hash: &str) -> Vec<&'a AssetRow> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for row in &state.assets {
        if row.card_hash == card_hash
            && row.w <= conjure_core::MAX_EXEMPLAR_DIM
            && row.h <= conjure_core::MAX_EXEMPLAR_DIM
            && seen.insert(row.hash.as_str())
        {
            out.push(row);
            if out.len() >= conjure_core::MAX_EXEMPLARS {
                break;
            }
        }
    }
    out
}

pub fn load_exemplars(state: &AppState, card_hash: &str) -> Vec<conjure_core::ReferenceExemplar> {
    if !state.r#gen.use_exemplars {
        return Vec::new();
    }
    let Ok(store) = open_store(state) else {
        return Vec::new();
    };
    eligible_exemplars(state, card_hash)
        .into_iter()
        .filter_map(|row| {
            let asset = store.load_asset(&row.hash).ok()?;
            conjure_core::exemplar_from_asset(&row.name, &asset).ok()
        })
        .take(conjure_core::MAX_EXEMPLARS)
        .collect()
}

pub fn select(state: &mut AppState, hash: &str, name: &str) {
    state.ui_dirty = true;
    let Some(row) = state
        .assets
        .iter()
        .find(|row| row.hash == hash && row.name == name)
    else {
        state.notice = Some(format!("no asset {hash}"));
        return;
    };
    let row_kind = row.kind.clone();
    let card_hash = row.card_hash.clone();
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let asset = match store.load_asset(hash) {
        Ok(asset) => asset,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let card = match store.load_card(&card_hash) {
        Ok(card) => card,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let card_changed = state.selected_card.as_deref() != Some(card_hash.as_str());
    state.selection = vec![(hash.to_string(), name.to_string())];
    state.selected_pivot = store.get_pivot(hash).ok().flatten();
    state.selected_card = Some(card_hash.clone());
    if state.r#gen.card_hash.as_deref() != Some(card_hash.as_str()) {
        state.r#gen.sync_dims_from_card(&card);
    }
    state.r#gen.card_hash = Some(card_hash.clone());
    state.preview_max_index = asset.pixels.iter().copied().max();
    if !is_swap_compatible(state, &card_hash, &card, state.preview_max_index) {
        state.active_swap = None;
    }
    let opts = state.preview_opts();
    let palette = resolve_active_palette(state, &card);
    match pixels::compose_with_palette(
        &asset,
        palette,
        state.zoom,
        opts.backdrop,
        opts.pixel_grid,
        opts.tile_3x3,
    ) {
        Some(preview) => state.preview = Some(preview),
        None => {
            state.preview = None;
            state.notice = Some(format!(
                "preview too large: {}x{} at zoom {} exceeds the viewer cap",
                asset.width, asset.height, state.zoom
            ));
        }
    }
    state.player.clear();
    if row_kind == "animation"
        && let Some((base, _)) = name.rsplit_once('#')
    {
        let mut matching: Vec<(usize, String, String)> = state
            .assets
            .iter()
            .filter_map(|a| {
                if a.kind == "animation"
                    && a.card_hash == card_hash
                    && let Some((b, s)) = a.name.rsplit_once('#')
                    && b == base
                    && let Ok(idx) = s.parse::<usize>()
                {
                    return Some((idx, a.hash.clone(), a.name.clone()));
                }
                None
            })
            .collect();
        matching.sort_by_key(|(idx, _, _)| *idx);
        let mut frames = Vec::new();
        let mut frame_names = Vec::new();
        for (_, fhash, fname) in matching {
            if let Ok(fasset) = store.load_asset(&fhash) {
                frames.push(fasset);
                frame_names.push(fname);
            }
        }
        if frames.len() >= 2 {
            let fps = store
                .animation_meta(hash)
                .ok()
                .flatten()
                .map(|m| m.fps.max(1))
                .unwrap_or(8);
            let start_idx = frame_names.iter().position(|n| n == name).unwrap_or(0);
            state.player.frames = frames;
            state.player.frame_names = frame_names;
            state.player.frame_index = start_idx;
            state.player.fps = fps;
            state.player.mode = crate::state::PlaybackMode::Loop;
            state.player.direction_forward = true;
        }
    }
    if card_changed {
        persist_session(state);
    }
}

pub fn select_card(state: &mut AppState, card_hash: &str) {
    state.ui_dirty = true;
    state.selected_card = Some(card_hash.to_string());
    state.r#gen.card_hash = Some(card_hash.to_string());
    if let Some(row) = state.cards.iter().find(|row| row.hash == card_hash) {
        state.r#gen.sync_dims_from_card(&row.card);
    }
    state.selection.clear();
    state.selected_pivot = None;
    state.preview = None;
    state.preview_max_index = None;
    state.active_swap = None;
    state.player.clear();
    state.wall_mode = false;
    state.wall_tiles.clear();
    state.card_editor = None;
    state.r#gen.pending_preview = None;
    persist_session(state);
}

pub fn select_gen_card(state: &mut AppState, card_hash: &str) {
    state.r#gen.card_hash = Some(card_hash.to_string());
    if let Some(row) = state.cards.iter().find(|row| row.hash == card_hash) {
        state.r#gen.sync_dims_from_card(&row.card);
    }
}

pub fn select_pending_tile(state: &mut AppState, index: usize) {
    let opts = state.preview_opts();
    let composed = if let Some(pending) = &state.r#gen.pending
        && let Some(asset) = pending.assets.get(index)
    {
        Some((
            asset.width,
            asset.height,
            pixels::compose_with_opts(asset, &pending.request.style_card, state.zoom, opts),
        ))
    } else {
        None
    };
    let Some((w, h, preview)) = composed else {
        return;
    };
    state.r#gen.pending_tile = index;
    state.selection.clear();
    state.selected_pivot = None;
    state.preview = None;
    match preview {
        Some(preview) => state.r#gen.pending_preview = Some(preview),
        None => {
            state.r#gen.pending_preview = None;
            state.notice = Some(format!(
                "preview too large: {w}x{h} at zoom {} exceeds the viewer cap",
                state.zoom
            ));
        }
    }
}

pub fn discard_generated(state: &mut AppState) {
    state.r#gen.pending = None;
    state.r#gen.pending_preview = None;
    state.r#gen.pending_tile = 0;
    state.r#gen.note = None;
    if state.r#gen.state == RunState::Passed {
        state.r#gen.state = RunState::Idle;
    }
}

pub fn zoom(state: &mut AppState, delta: i32) {
    state.zoom = if delta > 0 {
        ZOOM_STEPS
            .iter()
            .copied()
            .find(|&z| z > state.zoom)
            .unwrap_or(ZOOM_STEPS[ZOOM_STEPS.len() - 1])
    } else if delta < 0 {
        ZOOM_STEPS
            .iter()
            .copied()
            .rev()
            .find(|&z| z < state.zoom)
            .unwrap_or(ZOOM_STEPS[0])
    } else {
        state.zoom
    };
    recompose_preview(state);
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
    persist_session(state);
}

pub fn save_pending_card(state: &mut AppState) {
    let Some(card) = state.r#gen.pending_card.take() else {
        return;
    };
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.r#gen.pending_card = Some(card);
            state.r#gen.note = Some(format!("error: {e}"));
            return;
        }
    };
    match store.save_card(&card) {
        Ok(hash) => {
            refresh(state);
            select_card(state, &hash);
            state.r#gen.mode = crate::state::GenMode::Asset;
            state.r#gen.state = RunState::Idle;
            state.r#gen.note = None;
            state.notice = Some(format!("saved style card {}", card.name));
        }
        Err(e) => {
            state.r#gen.pending_card = Some(card);
            state.r#gen.note = Some(format!("error: {e}"));
        }
    }
}

pub fn discard_pending_card(state: &mut AppState) {
    state.r#gen.pending_card = None;
    state.r#gen.events.clear();
    state.r#gen.note = None;
    if state.r#gen.state == RunState::Passed {
        state.r#gen.state = RunState::Idle;
    }
}

pub fn save_generated(state: &mut AppState) {
    let Some(pending) = state.r#gen.pending.take() else {
        return;
    };
    let saved_prov = state.r#gen.pending_provenance.take();
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.r#gen.pending = Some(pending);
            state.r#gen.pending_provenance = saved_prov;
            state.r#gen.note = Some(format!("error: {e}"));
            return;
        }
    };
    let mut prov = saved_prov
        .clone()
        .unwrap_or_else(|| conjure_store::Provenance {
            prompt: pending.request.prompt.clone(),
            model: if state.r#gen.model.trim().is_empty() {
                None
            } else {
                Some(state.r#gen.model.clone())
            },
            provider: Some(state.r#gen.provider_name().to_string()),
            repairs_used: None,
            parent_hash: None,
            spec_json: None,
        });
    if prov.prompt.is_none() {
        prov.prompt = pending.request.prompt.clone();
    }
    if prov.provider.is_none() {
        prov.provider = Some(state.r#gen.provider_name().to_string());
    }
    if pending.used_fallback {
        prov.spec_json = None;
    }
    match store.save_assets_with_provenance(&pending.request, &pending.assets, &prov) {
        Err(StoreError::Verify(Verification(report))) => {
            let first = report
                .errors
                .first()
                .map(|diagnostic| diagnostic.message.as_str())
                .unwrap_or("no diagnostics");
            state.r#gen.note = Some(format!("verification failed: {first}"));
            state.r#gen.pending = Some(pending);
            state.r#gen.pending_provenance = saved_prov;
        }
        Err(e) => {
            state.r#gen.note = Some(format!("error: {e}"));
            state.r#gen.pending = Some(pending);
            state.r#gen.pending_provenance = saved_prov;
        }
        Ok(ids) => {
            state.r#gen.pending_preview = None;
            state.r#gen.pending_tile = 0;
            if state.r#gen.state == RunState::Passed {
                state.r#gen.state = RunState::Idle;
            }
            refresh(state);
            let first_name = match pending.request.kind {
                conjure_core::AssetKind::Sprite { .. } => pending.request.name.clone(),
                conjure_core::AssetKind::Tileset { .. } => format!("{}#0", pending.request.name),
                conjure_core::AssetKind::Animation { .. } => format!("{}#0", pending.request.name),
            };
            if let Some(first_hash) = ids.first() {
                select(state, first_hash, &first_name);
            }
            state.notice = Some(format!("saved {} assets", pending.assets.len()));
        }
    }
}

/// Mirrors conjure-cli's refusal rule: rejects (never sanitizes) any output
/// name that could escape the export directory.
fn safe_output_stem(file: &str) -> Option<String> {
    let stem = file.strip_suffix(".png")?;
    if stem.is_empty() {
        return None;
    }
    if stem.starts_with('.') {
        return None;
    }
    if !stem
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return None;
    }
    if stem.split('.').any(|part| part.is_empty()) {
        return None;
    }
    Some(stem.to_string())
}

fn export_failed(state: &mut AppState, e: impl std::fmt::Display) {
    state.export.message = Some(format!("error: {e}"));
}

fn active_saved_selection(state: &AppState) -> Option<(String, u32, u32)> {
    if state.r#gen.pending_preview.is_some() || state.preview.is_none() {
        return None;
    }
    let (hash, _) = state.selection.last()?;
    let row = state.assets.iter().find(|r| r.hash == *hash)?;
    Some((hash.clone(), row.w, row.h))
}

fn sync_selected_pivot_from_store(state: &mut AppState) {
    let Some((hash, _)) = state.selection.last() else {
        state.selected_pivot = None;
        return;
    };
    state.selected_pivot = open_store(state)
        .ok()
        .and_then(|store| store.get_pivot(hash).ok().flatten());
}

pub fn set_selected_pivot(state: &mut AppState, pivot: conjure_core::Pivot) {
    state.ui_dirty = true;
    let Some((hash, w, h)) = active_saved_selection(state) else {
        return;
    };
    let clamped = conjure_core::Pivot {
        x: pivot.x.min(w),
        y: pivot.y.min(h),
    };
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let res = if clamped == conjure_core::Pivot::ZERO {
        store.clear_pivot(&hash)
    } else {
        store.set_pivot(&hash, clamped)
    };
    if let Err(e) = res {
        state.notice = Some(e.to_string());
        return;
    }
    state.selected_pivot = if clamped == conjure_core::Pivot::ZERO {
        None
    } else {
        Some(clamped)
    };
}

pub fn set_selected_pivot_preset(state: &mut AppState, preset: conjure_core::PivotPreset) {
    state.ui_dirty = true;
    let Some((_, w, h)) = active_saved_selection(state) else {
        return;
    };
    set_selected_pivot(state, preset.resolve(w, h));
}

pub fn adjust_selected_pivot(state: &mut AppState, dx: i32, dy: i32) {
    state.ui_dirty = true;
    let Some((_, w, h)) = active_saved_selection(state) else {
        return;
    };
    let cur = state.selected_pivot.unwrap_or(conjure_core::Pivot::ZERO);
    let x = (cur.x as i64 + dx as i64).clamp(0, w as i64) as u32;
    let y = (cur.y as i64 + dy as i64).clamp(0, h as i64) as u32;
    set_selected_pivot(state, conjure_core::Pivot { x, y });
}

pub fn export(state: &mut AppState, dir: &Path) {
    if state.selection.is_empty() {
        state.export.message = Some("no assets selected".to_string());
        return;
    }
    let mut picks: Vec<(String, String, String, String)> =
        Vec::with_capacity(state.selection.len());
    let mut missing: Option<String> = None;
    for (hash, name) in &state.selection {
        let Some(row) = state
            .assets
            .iter()
            .find(|row| row.hash == *hash && row.name == *name)
        else {
            missing = Some(hash.clone());
            break;
        };
        picks.push((
            row.hash.clone(),
            row.name.clone(),
            row.card_hash.clone(),
            row.kind.clone(),
        ));
    }
    if let Some(hash) = missing {
        state.export.message = Some(format!("error: no asset {hash}"));
        return;
    }
    let card_hash = picks[0].2.clone();
    if picks.iter().any(|(_, _, card, _)| *card != card_hash) {
        state.export.message = Some("export requires assets from one style card".to_string());
        return;
    }
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => return export_failed(state, e),
    };
    let card = match store.load_card(&card_hash) {
        Ok(card) => card,
        Err(e) => return export_failed(state, e),
    };
    let mut assets = Vec::with_capacity(picks.len());
    let mut names = Vec::with_capacity(picks.len());
    let mut pivots = Vec::with_capacity(picks.len());
    for (hash, name, _, _) in &picks {
        match store.load_asset(hash) {
            Ok(asset) => {
                assets.push(asset);
                names.push(name.clone());
            }
            Err(e) => return export_failed(state, e),
        }
        match store.get_pivot(hash) {
            Ok(pivot) => pivots.push(pivot.unwrap_or(conjure_core::Pivot::ZERO)),
            Err(e) => return export_failed(state, e),
        }
    }
    let mut animation: Option<conjure_export::ManifestAnimation> = None;
    if !picks.is_empty() && picks.iter().all(|(_, _, _, kind)| kind == "animation") {
        let mut metas = Vec::with_capacity(picks.len());
        for (hash, _, _, _) in &picks {
            match store.animation_meta(hash) {
                Ok(Some(meta)) => metas.push(meta),
                Ok(None) => break,
                Err(e) => return export_failed(state, e),
            }
        }
        if metas.len() == picks.len()
            && metas
                .windows(2)
                .all(|w| w[0].fps == w[1].fps && w[0].looping == w[1].looping)
        {
            animation = Some(conjure_export::ManifestAnimation {
                fps: metas[0].fps,
                looping: metas[0].looping,
            });
        }
    }
    let swap_palette = if state.active_swap.is_some() {
        let palette = resolve_active_palette(state, &card);
        let swap_name = match &state.active_swap {
            Some(crate::state::ActivePaletteSwap::CardSwap { swap_name, .. }) => swap_name.as_str(),
            Some(crate::state::ActivePaletteSwap::OtherCard { card_name, .. }) => {
                card_name.as_str()
            }
            None => "",
        };
        Some(conjure_export::PaletteSwapRef {
            name: swap_name,
            palette,
        })
    } else {
        None
    };
    let bundle_opts = conjure_export::ExportBundleOpts {
        layout: if state.export.grid {
            conjure_export::SheetLayout::Grid {
                columns: state.export.columns,
            }
        } else {
            conjure_export::SheetLayout::StripHorizontal
        },
        scale: state.export.scale,
        extrude: state.export.extrude,
        padding: state.export.padding,
        format: state.export.format,
        swap: swap_palette,
        animation,
        pivots: Some(&pivots),
        card_hash: Some(&card_hash),
    };
    let bundle = match conjure_export::export_bundle(&card, &assets, &names, &bundle_opts) {
        Ok(bundle) => bundle,
        Err(e) => return export_failed(state, e),
    };
    let Some(_stem) = safe_output_stem(&bundle.png_name) else {
        state.export.message = Some(format!(
            "export output name {:?} is unsafe",
            bundle.png_name
        ));
        return;
    };
    if let Err(e) = std::fs::create_dir_all(dir) {
        return export_failed(state, e);
    }
    let png_path = dir.join(&bundle.png_name);
    if let Err(e) = std::fs::write(&png_path, &bundle.png) {
        return export_failed(state, e);
    }
    let mut written = vec![png_path.display().to_string()];
    for file in &bundle.files {
        let path = dir.join(&file.name);
        if let Err(e) = std::fs::write(&path, &file.content) {
            return export_failed(state, e);
        }
        written.push(path.display().to_string());
    }
    state.export.message = Some(written.join("\n"));
}

fn open_store(state: &AppState) -> Result<Store, StoreError> {
    let root = conjure_store::locate(&state.root)?;
    Store::open(&root)
}

pub fn toggle_select(state: &mut AppState, hash: &str, name: &str) {
    if let Some(pos) = state
        .selection
        .iter()
        .position(|(h, n)| h == hash && n == name)
    {
        state.selection.remove(pos);
    } else {
        state.selection.push((hash.to_string(), name.to_string()));
    }
    if state.selection.is_empty() {
        state.selected_pivot = None;
        state.preview = None;
        state.player.clear();
    } else {
        sync_selected_pivot_from_store(state);
        recompose_preview(state);
        state.player.clear();
        if state.selection.len() >= 2
            && let Ok(store) = open_store(state)
        {
            let mut frames = Vec::new();
            let mut names = Vec::new();
            for (h, n) in &state.selection {
                if let Ok(a) = store.load_asset(h) {
                    frames.push(a);
                    names.push(n.clone());
                }
            }
            if frames.len() >= 2 {
                let (w, h) = (frames[0].width, frames[0].height);
                if frames.iter().all(|f| f.width == w && f.height == h) {
                    state.player.frames = frames;
                    state.player.frame_names = names;
                    state.player.fps = 8;
                    state.player.mode = crate::state::PlaybackMode::Loop;
                    state.player.direction_forward = true;
                }
            }
        }
    }
}

pub fn select_all_visible(state: &mut AppState) {
    state.selection = state
        .visible_assets()
        .into_iter()
        .map(|a| (a.hash.clone(), a.name.clone()))
        .collect();
    if state.selection.is_empty() {
        state.selected_pivot = None;
        state.preview = None;
        state.player.clear();
    } else {
        sync_selected_pivot_from_store(state);
        recompose_preview(state);
        state.player.clear();
        if state.selection.len() >= 2
            && let Ok(store) = open_store(state)
        {
            let mut frames = Vec::new();
            let mut names = Vec::new();
            for (h, n) in &state.selection {
                if let Ok(a) = store.load_asset(h) {
                    frames.push(a);
                    names.push(n.clone());
                }
            }
            if frames.len() >= 2 {
                let (w, h) = (frames[0].width, frames[0].height);
                if frames.iter().all(|f| f.width == w && f.height == h) {
                    state.player.frames = frames;
                    state.player.frame_names = names;
                    state.player.fps = 8;
                    state.player.mode = crate::state::PlaybackMode::Loop;
                    state.player.direction_forward = true;
                }
            }
        }
    }
}

pub fn clear_selection(state: &mut AppState) {
    state.selection.clear();
    state.selected_pivot = None;
    state.preview = None;
}

pub fn recompose_preview(state: &mut AppState) {
    let opts = state.preview_opts();
    let Some((hash, _name)) = state.selection.last().cloned() else {
        if let Some(pending) = &state.r#gen.pending
            && state.r#gen.pending_preview.is_some()
            && let Some(asset) = pending.assets.get(state.r#gen.pending_tile)
        {
            match pixels::compose_with_opts(asset, &pending.request.style_card, state.zoom, opts) {
                Some(preview) => state.r#gen.pending_preview = Some(preview),
                None => {
                    state.notice = Some(format!(
                        "preview too large: {}x{} at zoom {} exceeds the viewer cap",
                        asset.width, asset.height, state.zoom
                    ));
                }
            }
        }
        return;
    };
    let Some(row) = state.assets.iter().find(|row| row.hash == hash) else {
        return;
    };
    let card_hash = row.card_hash.clone();
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let asset = match store.load_asset(&hash) {
        Ok(asset) => asset,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let card = match store.load_card(&card_hash) {
        Ok(card) => card,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let palette = resolve_active_palette(state, &card);
    match pixels::compose_with_palette(
        &asset,
        palette,
        state.zoom,
        opts.backdrop,
        opts.pixel_grid,
        opts.tile_3x3,
    ) {
        Some(preview) => state.preview = Some(preview),
        // Keep the last composable preview on screen instead of blanking it.
        None => {
            state.notice = Some(format!(
                "preview too large: {}x{} at zoom {} exceeds the viewer cap",
                asset.width, asset.height, state.zoom
            ));
        }
    }
}

pub fn set_zoom(state: &mut AppState, zoom: u32) {
    state.zoom = zoom.clamp(1, 8);
    recompose_preview(state);
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
    persist_session(state);
}

pub fn set_backdrop(state: &mut AppState, backdrop: crate::pixels::PreviewBackdrop) {
    state.backdrop = backdrop;
    recompose_preview(state);
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
    persist_session(state);
}

pub fn toggle_pixel_grid(state: &mut AppState) {
    state.pixel_grid = !state.pixel_grid;
    recompose_preview(state);
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
    persist_session(state);
}

pub fn toggle_tile_3x3(state: &mut AppState) {
    state.tile_3x3 = !state.tile_3x3;
    recompose_preview(state);
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
    persist_session(state);
}

pub fn set_tag_filter(state: &mut AppState, tag: Option<String>) {
    state.tag_filter = tag;
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
}

pub fn add_tag_to_selected(state: &mut AppState, tag: &str) {
    let trimmed = tag.trim();
    if trimmed.is_empty() {
        state.notice = Some("tag must not be empty".to_string());
        return;
    }
    if state.selection.is_empty() {
        return;
    }
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };
    for (hash, _) in &state.selection {
        if let Err(e) = store.tag(hash, trimmed) {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    }
    state.set_new_tag("");
    refresh(state);
}

pub fn remove_tag_from_selected(state: &mut AppState, tag: &str) {
    if state.selection.is_empty() {
        return;
    }
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };
    for (hash, _) in &state.selection {
        if let Err(e) = store.untag(hash, tag) {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    }
    refresh(state);
    if state.tag_filter.as_deref() == Some(tag) && !state.all_tags().iter().any(|t| t == tag) {
        state.tag_filter = None;
    }
}

pub fn delete_asset(state: &mut AppState, hash: &str) {
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };
    if let Err(e) = store.delete_asset(hash) {
        state.notice = Some(format!("error: {e}"));
        return;
    }
    state.selection.retain(|(h, _)| h != hash);
    refresh(state);
    if state.selection.is_empty() {
        state.selected_pivot = None;
        state.preview = None;
        state.player.clear();
    } else {
        sync_selected_pivot_from_store(state);
        recompose_preview(state);
        state.player.clear();
        if state.selection.len() >= 2
            && let Ok(store) = open_store(state)
        {
            let mut frames = Vec::new();
            let mut names = Vec::new();
            for (h, n) in &state.selection {
                if let Ok(a) = store.load_asset(h) {
                    frames.push(a);
                    names.push(n.clone());
                }
            }
            if frames.len() >= 2 {
                let (w, h) = (frames[0].width, frames[0].height);
                if frames.iter().all(|f| f.width == w && f.height == h) {
                    state.player.frames = frames;
                    state.player.frame_names = names;
                    state.player.fps = 8;
                    state.player.mode = crate::state::PlaybackMode::Loop;
                    state.player.direction_forward = true;
                }
            }
        }
    }
}

pub fn delete_card(state: &mut AppState, hash: &str) {
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(format!("error: {e}"));
            return;
        }
    };
    if let Err(e) = store.delete_card(hash) {
        state.notice = Some(format!("error: {e}"));
        return;
    }
    if state.selected_card.as_deref() == Some(hash) {
        state.selected_card = None;
    }
    if state.r#gen.card_hash.as_deref() == Some(hash) {
        state.r#gen.card_hash = None;
    }
    refresh(state);
    persist_session(state);
}

pub fn persist_session(state: &AppState) {
    if let Ok(store_root) = conjure_store::locate(&state.root) {
        crate::session::save_session(&store_root, &state.to_session());
    }
}

pub fn apply_session(state: &mut AppState) {
    if let Ok(store_root) = conjure_store::locate(&state.root) {
        let session = crate::session::load_session(&store_root);
        state.apply_loaded_session(&session);
    }
}

fn resolve_active_palette<'a>(
    state: &'a AppState,
    base_card: &'a conjure_core::StyleCard,
) -> &'a [conjure_core::PaletteColor] {
    match &state.active_swap {
        None => &base_card.palette,
        Some(crate::state::ActivePaletteSwap::CardSwap { swap_name, .. }) => base_card
            .swaps
            .get(swap_name)
            .map(Vec::as_slice)
            .unwrap_or(&base_card.palette),
        Some(crate::state::ActivePaletteSwap::OtherCard { card_hash, .. }) => state
            .cards
            .iter()
            .find(|c| c.hash == *card_hash)
            .map(|c| c.card.palette.as_slice())
            .unwrap_or(&base_card.palette),
    }
}

fn is_swap_compatible(
    state: &AppState,
    asset_card_hash: &str,
    asset_card: &conjure_core::StyleCard,
    max_index: Option<u8>,
) -> bool {
    match &state.active_swap {
        None => true,
        Some(crate::state::ActivePaletteSwap::CardSwap {
            card_hash,
            swap_name,
        }) => card_hash == asset_card_hash && asset_card.swaps.contains_key(swap_name),
        Some(crate::state::ActivePaletteSwap::OtherCard { card_hash, .. }) => {
            card_hash != asset_card_hash
                && state.cards.iter().any(|row| {
                    row.hash == *card_hash
                        && max_index.is_none_or(|m| row.card.palette.len() > m as usize)
                })
        }
    }
}

pub fn start_edit_card(state: &mut AppState) {
    if let Some(card) = &state.r#gen.pending_card {
        state.card_editor = Some(crate::card_editor::CardEditorState::from_card(
            card, None, true,
        ));
        return;
    }
    let Some(hash) = state
        .selected_card
        .as_deref()
        .or(state.r#gen.card_hash.as_deref())
    else {
        return;
    };
    if let Some(row) = state.cards.iter().find(|row| row.hash == hash) {
        state.card_editor = Some(crate::card_editor::CardEditorState::from_card(
            &row.card,
            Some(row.hash.clone()),
            false,
        ));
    }
}

pub fn start_fork_card(state: &mut AppState) {
    if let Some(card) = &state.r#gen.pending_card {
        state.card_editor = Some(crate::card_editor::CardEditorState::from_fork(card));
        return;
    }
    let Some(hash) = state
        .selected_card
        .as_deref()
        .or(state.r#gen.card_hash.as_deref())
    else {
        return;
    };
    if let Some(row) = state.cards.iter().find(|row| row.hash == hash) {
        state.card_editor = Some(crate::card_editor::CardEditorState::from_fork(&row.card));
    }
}

pub fn cancel_edit_card(state: &mut AppState) {
    state.card_editor = None;
}

pub fn save_edited_card(state: &mut AppState) {
    let Some(editor) = state.card_editor.as_ref() else {
        return;
    };
    let card = match editor.to_style_card() {
        Ok(card) => card,
        Err(e) => {
            state.notice = Some(e);
            return;
        }
    };
    let from_pending = editor.from_pending;
    let store = match open_store(state) {
        Ok(store) => store,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    let saved_hash = match store.save_card(&card) {
        Ok(hash) => hash,
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    };
    if from_pending {
        state.r#gen.pending_card = Some(card.clone());
    }
    match load_library(&store, &mut []) {
        Ok((cards, assets)) => {
            state.cards = cards;
            state.assets = assets;
        }
        Err(e) => {
            state.notice = Some(e.to_string());
            return;
        }
    }
    state.selected_card = Some(saved_hash.clone());
    state.r#gen.card_hash = Some(saved_hash);
    state.r#gen.sync_dims_from_card(&card);
    state.card_editor = None;
    state.notice = None;
    recompose_preview(state);
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
    persist_session(state);
}

pub fn import_palette_into_editor(state: &mut AppState, path: &std::path::Path) {
    match conjure_store::read_palette_file(path) {
        Ok(palette) => {
            if let Some(editor) = &mut state.card_editor {
                editor.replace_palette(palette);
                state.notice = None;
            }
        }
        Err(e) => {
            state.notice = Some(e.to_string());
        }
    }
}

pub fn import_swap_into_editor(state: &mut AppState, path: &std::path::Path) {
    match conjure_store::read_palette_file(path) {
        Ok(palette) => {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("imported")
                .to_string();
            if let Some(editor) = &mut state.card_editor {
                if let Err(e) = editor.upsert_swap(name, palette) {
                    state.notice = Some(e);
                } else {
                    state.notice = None;
                }
            }
        }
        Err(e) => {
            state.notice = Some(e.to_string());
        }
    }
}

pub fn set_active_swap(state: &mut AppState, swap: Option<crate::state::ActivePaletteSwap>) {
    state.active_swap = swap;
    recompose_preview(state);
    if state.wall_mode {
        rebuild_wall_tiles(state);
    }
}

pub fn compatible_swap_cards<'a>(
    state: &'a AppState,
    asset_card_hash: &str,
    max_index: Option<u8>,
) -> Vec<&'a crate::state::CardRow> {
    state
        .cards
        .iter()
        .filter(|row| {
            row.hash != asset_card_hash
                && max_index.is_none_or(|m| row.card.palette.len() > m as usize)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use conjure_core::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style};
    use conjure_core::{Asset, AssetKind, AssetRequest, StyleCard};

    use super::*;
    use crate::state::{AppState, Generated};

    struct TempRoot(PathBuf);

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temp_root(label: &str) -> TempRoot {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or(0);
        TempRoot(std::env::temp_dir().join(format!(
            "conjure-app-store-test-{}-{nanos}-{label}",
            std::process::id()
        )))
    }

    fn test_card() -> StyleCard {
        StyleCard {
            id: "card-1".into(),
            name: "card one".into(),
            palette: vec![
                PaletteColor {
                    name: "a".into(),
                    hex: "#000000".into(),
                },
                PaletteColor {
                    name: "b".into(),
                    hex: "#111111".into(),
                },
                PaletteColor {
                    name: "c".into(),
                    hex: "#222222".into(),
                },
                PaletteColor {
                    name: "d".into(),
                    hex: "#333333".into(),
                },
            ],
            grid: Grid {
                tile_size: Dimensions { w: 16, h: 16 },
                unit_scale: 1,
            },
            style: Style {
                outline: Outline::None,
                outline_color: "#000000".into(),
                shading: Shading::Flat,
                proportions: "1:1".into(),
                era: "modern".into(),
                theme: "pixel".into(),
                notes: None,
            },
            swaps: Default::default(),
        }
    }

    fn sprite_request(name: &str, width: u32, height: u32) -> AssetRequest {
        AssetRequest {
            name: name.into(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions {
                    w: width,
                    h: height,
                },
            },
            style_card: test_card(),
        }
    }

    fn tileset_request(count: usize) -> AssetRequest {
        AssetRequest {
            name: "floor".into(),
            prompt: None,
            kind: AssetKind::Tileset {
                tile_size: Dimensions { w: 2, h: 2 },
                count,
                autotile: None,
            },
            style_card: test_card(),
        }
    }

    fn asset(width: u32, height: u32, pixels: Vec<u8>) -> Asset {
        Asset {
            style_card_id: "card-1".into(),
            width,
            height,
            pixels,
        }
    }

    fn tiles(count: usize) -> Vec<Asset> {
        (0..count).map(|i| asset(2, 2, vec![i as u8; 4])).collect()
    }

    fn blob_count(root: &Path) -> usize {
        std::fs::read_dir(root.join(".conjure").join("blobs"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    }

    #[test]
    fn refresh_fills_rows_in_store_order() {
        let root = temp_root("refresh");
        let store = Store::create(&root.0).unwrap();
        store.save_assets(&tileset_request(3), &tiles(3)).unwrap();
        store
            .save_assets(
                &sprite_request("hero", 2, 2),
                &[asset(2, 2, vec![0, 1, 1, 0])],
            )
            .unwrap();

        let mut state = AppState::init_from(&root.0);
        assert!(matches!(state.screen, Screen::Browse));
        assert_eq!(state.cards.len(), 1);
        assert_eq!(state.cards[0].id, "card-1");
        assert_eq!(state.assets.len(), 4);
        let names: Vec<&str> = state.assets.iter().map(|row| row.name.as_str()).collect();
        for name in ["floor#0", "floor#1", "floor#2", "hero"] {
            assert!(names.contains(&name), "missing row {name}");
        }
        for row in &state.assets {
            assert_eq!(
                row.kind,
                if row.name.starts_with("floor") {
                    "tile"
                } else {
                    "sprite"
                }
            );
            assert_eq!(row.w, 2);
            assert_eq!(row.h, 2);
            assert!(row.tags.is_empty());
        }

        let before: Vec<String> = state.assets.iter().map(|row| row.hash.clone()).collect();
        refresh(&mut state);
        let after: Vec<String> = state.assets.iter().map(|row| row.hash.clone()).collect();
        assert_eq!(after, before);
    }

    #[test]
    fn initialize_creates_a_store_and_lands_on_browse() {
        let root = temp_root("initialize");
        std::fs::create_dir_all(&root.0).unwrap();
        let mut state = AppState::init_from(&root.0);
        assert!(matches!(state.screen, Screen::NoLibrary));

        initialize(&mut state);

        assert!(matches!(state.screen, Screen::Browse));
        assert!(state.notice.is_none());
        assert!(root.0.join(".conjure").join("conjure.sqlite").exists());
    }

    #[test]
    fn initialize_failure_sets_notice() {
        let dir = temp_root("initialize-fail-parent");
        std::fs::create_dir_all(&dir.0).unwrap();
        let root = dir.0.join("occupied");
        std::fs::write(&root, b"not a directory").unwrap();
        let mut state = AppState::init_from(&root);
        assert!(matches!(state.screen, Screen::NoLibrary));

        initialize(&mut state);

        assert!(matches!(state.screen, Screen::NoLibrary));
        let notice = state.notice.unwrap();
        assert!(notice.starts_with("error: "), "got: {notice}");
    }

    #[test]
    fn select_loads_preview_and_single_card_selection() {
        let root = temp_root("select");
        let store = Store::create(&root.0).unwrap();
        let hashes = store.save_assets(&tileset_request(3), &tiles(3)).unwrap();
        let mut state = AppState::init_from(&root.0);
        let card_hash = state.assets[0].card_hash.clone();
        let name = state
            .assets
            .iter()
            .find(|r| r.hash == hashes[1])
            .unwrap()
            .name
            .clone();

        select(&mut state, &hashes[1], &name);

        assert_eq!(state.selection, vec![(hashes[1].clone(), name)]);
        assert_eq!(state.selected_card.as_deref(), Some(card_hash.as_str()));
        let preview = state.preview.as_ref().unwrap();
        assert_eq!(preview.w, 2);
        assert_eq!(preview.h, 2);
        assert_eq!(preview.zoom, 1);
        assert_eq!(preview.palette.len(), 4);
    }

    #[test]
    fn select_card_clears_asset_selection_and_preview() {
        let root = temp_root("select-card");
        let store = Store::create(&root.0).unwrap();
        let hashes = store.save_assets(&tileset_request(3), &tiles(3)).unwrap();
        let mut state = AppState::init_from(&root.0);
        let name = state
            .assets
            .iter()
            .find(|r| r.hash == hashes[0])
            .unwrap()
            .name
            .clone();
        select(&mut state, &hashes[0], &name);
        assert!(state.preview.is_some());

        select_card(&mut state, "abcd1234");

        assert_eq!(state.selected_card.as_deref(), Some("abcd1234"));
        assert!(state.selection.is_empty());
        assert!(state.preview.is_none());
    }

    #[test]
    fn zoom_cycles_the_sequence_and_recomposes_the_preview() {
        let root = temp_root("zoom");
        let store = Store::create(&root.0).unwrap();
        let hashes = store.save_assets(&tileset_request(3), &tiles(3)).unwrap();
        let mut state = AppState::init_from(&root.0);
        let name = state
            .assets
            .iter()
            .find(|r| r.hash == hashes[0])
            .unwrap()
            .name
            .clone();
        select(&mut state, &hashes[0], &name);

        zoom(&mut state, 1);
        assert_eq!(state.zoom, 2);
        assert_eq!(state.preview.as_ref().unwrap().w, 4);
        zoom(&mut state, 1);
        assert_eq!(state.zoom, 4);
        assert_eq!(state.preview.as_ref().unwrap().w, 8);
        zoom(&mut state, 1);
        assert_eq!(state.zoom, 8);
        assert_eq!(state.preview.as_ref().unwrap().w, 16);
        zoom(&mut state, 1);
        assert_eq!(state.zoom, 8);
        assert_eq!(state.preview.as_ref().unwrap().w, 16);
        zoom(&mut state, -1);
        assert_eq!(state.zoom, 4);
        assert_eq!(state.preview.as_ref().unwrap().w, 8);
        zoom(&mut state, -1);
        assert_eq!(state.zoom, 2);
        assert_eq!(state.preview.as_ref().unwrap().w, 4);
        zoom(&mut state, -1);
        assert_eq!(state.zoom, 1);
        assert_eq!(state.preview.as_ref().unwrap().w, 2);
        zoom(&mut state, -1);
        assert_eq!(state.zoom, 1);
        assert_eq!(state.preview.as_ref().unwrap().w, 2);
    }

    #[test]
    fn select_refuses_a_preview_over_the_viewer_cap_and_clears_it() {
        let root = temp_root("select-too-large");
        let store = Store::create(&root.0).unwrap();
        let hashes = store
            .save_assets(
                &sprite_request("big", 2048, 2048),
                &[asset(2048, 2048, vec![0u8; 2048 * 2048])],
            )
            .unwrap();
        let mut state = AppState::init_from(&root.0);
        state.zoom = 8;
        let card_hash = state.assets[0].card_hash.clone();
        let name = state
            .assets
            .iter()
            .find(|r| r.hash == hashes[0])
            .unwrap()
            .name
            .clone();

        select(&mut state, &hashes[0], &name);

        // Selection bookkeeping happens either way; only the preview refuses.
        assert_eq!(state.selection, vec![(hashes[0].clone(), name.clone())]);
        assert_eq!(state.selected_card.as_deref(), Some(card_hash.as_str()));
        assert!(state.preview.is_none());
        assert_eq!(
            state.notice.as_deref(),
            Some("preview too large: 2048x2048 at zoom 8 exceeds the viewer cap")
        );

        // The same asset at zoom 1 is under the cap and composes fine.
        state.zoom = 1;
        state.notice = None;
        select(&mut state, &hashes[0], &name);
        assert!(state.notice.is_none());
        let preview = state.preview.as_ref().unwrap();
        assert_eq!((preview.w, preview.h, preview.zoom), (2048, 2048, 1));
    }

    #[test]
    fn zoom_beyond_the_viewer_cap_keeps_the_existing_preview_and_notifies() {
        let root = temp_root("zoom-too-large");
        let store = Store::create(&root.0).unwrap();
        let hashes = store
            .save_assets(
                &sprite_request("big", 2048, 2048),
                &[asset(2048, 2048, vec![0u8; 2048 * 2048])],
            )
            .unwrap();
        let mut state = AppState::init_from(&root.0);
        let name = state
            .assets
            .iter()
            .find(|r| r.hash == hashes[0])
            .unwrap()
            .name
            .clone();
        select(&mut state, &hashes[0], &name);
        assert_eq!(state.preview.as_ref().unwrap().zoom, 1);

        // 2048x2048 at zoom 2 hits the cap exactly (16,777,216 px) and composes.
        zoom(&mut state, 1);
        assert_eq!(state.zoom, 2);
        assert!(state.notice.is_none());
        assert_eq!(state.preview.as_ref().unwrap().w, 4096);

        // Zoom 4 would compose 67,108,864 px: refused, zoom-2 preview kept.
        zoom(&mut state, 1);
        assert_eq!(state.zoom, 4);
        assert_eq!(
            state.notice.as_deref(),
            Some("preview too large: 2048x2048 at zoom 4 exceeds the viewer cap")
        );
        let preview = state.preview.as_ref().unwrap();
        assert_eq!((preview.w, preview.h, preview.zoom), (4096, 4096, 2));
    }

    #[test]
    fn save_generated_keeps_pending_when_verification_fails() {
        let root = temp_root("save-verify");
        Store::create(&root.0).unwrap();
        let mut state = AppState::init_from(&root.0);
        state.r#gen.pending = Some(Generated {
            request: tileset_request(3),
            assets: tiles(1),
            used_fallback: false,
        });

        save_generated(&mut state);

        let note = state.r#gen.note.as_deref().unwrap();
        assert!(note.starts_with("verification failed: "), "got: {note}");
        assert!(state.r#gen.pending.is_some());
        assert!(state.assets.is_empty());
        assert_eq!(blob_count(&root.0), 0);
        assert!(state.notice.is_none());
    }

    #[test]
    fn save_generated_success_adds_rows() {
        let root = temp_root("save-ok");
        Store::create(&root.0).unwrap();
        let mut state = AppState::init_from(&root.0);
        state.r#gen.pending = Some(Generated {
            request: sprite_request("hero", 2, 2),
            assets: vec![asset(2, 2, vec![0, 1, 1, 0])],
            used_fallback: false,
        });

        save_generated(&mut state);

        assert_eq!(state.notice.as_deref(), Some("saved 1 assets"));
        assert!(state.r#gen.pending.is_none());
        assert_eq!(state.assets.len(), 1);
        assert_eq!(state.assets[0].name, "hero");
        assert_eq!(blob_count(&root.0), 1);
    }

    #[test]
    fn export_writes_files_byte_identical_to_conjure_export() {
        let root = temp_root("export");
        let out_dir = temp_root("export-out");
        let store = Store::create(&root.0).unwrap();
        store.save_assets(&tileset_request(3), &tiles(3)).unwrap();
        let mut state = AppState::init_from(&root.0);
        let card_hash = state.assets[0].card_hash.clone();
        let mut assets = Vec::new();
        let mut names = Vec::new();
        for row in &state.assets {
            assets.push(store.load_asset(&row.hash).unwrap());
            names.push(row.name.clone());
            state.selection.push((row.hash.clone(), row.name.clone()));
        }

        export(&mut state, &out_dir.0);

        let message = state.export.message.as_deref().unwrap();
        let lines: Vec<&str> = message.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("floor.png"), "got: {message}");
        assert!(lines[1].ends_with("floor.json"), "got: {message}");

        let opts = conjure_export::ExportOpts {
            layout: conjure_export::SheetLayout::StripHorizontal,
            scale: 1,
        };
        let card = store.load_card(&card_hash).unwrap();
        let expected_png = conjure_export::export_png(&card, &assets, &opts).unwrap();
        let mut expected_manifest =
            conjure_export::export_manifest(&card, &assets, &names, &opts).unwrap();
        expected_manifest.style_card.hash = Some(card_hash);
        let expected_json = serde_json::to_string_pretty(&expected_manifest).unwrap();

        let written_png = std::fs::read(out_dir.0.join("floor.png")).unwrap();
        let written_json = std::fs::read_to_string(out_dir.0.join("floor.json")).unwrap();
        assert_eq!(written_png, expected_png);
        assert_eq!(written_json, expected_json);
    }

    #[test]
    fn export_refuses_assets_from_mixed_style_cards() {
        let root = temp_root("export-mixed");
        let store = Store::create(&root.0).unwrap();
        let hashes_a = store
            .save_assets(
                &sprite_request("hero", 2, 2),
                &[asset(2, 2, vec![0, 1, 1, 0])],
            )
            .unwrap();
        let mut other = sprite_request("sidekick", 2, 2);
        other.style_card.id = "card-2".into();
        other.style_card.name = "card two".into();
        let mut other_asset = asset(2, 2, vec![1, 0, 0, 1]);
        other_asset.style_card_id = "card-2".into();
        let hashes_b = store.save_assets(&other, &[other_asset]).unwrap();
        let mut state = AppState::init_from(&root.0);
        let name_a = state
            .assets
            .iter()
            .find(|r| r.hash == hashes_a[0])
            .unwrap()
            .name
            .clone();
        let name_b = state
            .assets
            .iter()
            .find(|r| r.hash == hashes_b[0])
            .unwrap()
            .name
            .clone();
        state.selection = vec![(hashes_a[0].clone(), name_a), (hashes_b[0].clone(), name_b)];

        export(&mut state, &root.0.join("out"));

        assert_eq!(
            state.export.message.as_deref(),
            Some("export requires assets from one style card")
        );
        assert!(!root.0.join("out").exists());
    }

    #[test]
    fn export_refuses_an_unsafe_output_name() {
        let root = temp_root("export-unsafe");
        let store = Store::create(&root.0).unwrap();
        let hashes = store
            .save_assets(
                &sprite_request("../evil", 2, 2),
                &[asset(2, 2, vec![0, 1, 1, 0])],
            )
            .unwrap();
        let mut state = AppState::init_from(&root.0);
        let name = state
            .assets
            .iter()
            .find(|r| r.hash == hashes[0])
            .unwrap()
            .name
            .clone();
        state.selection = vec![(hashes[0].clone(), name)];

        export(&mut state, &root.0);

        assert_eq!(
            state.export.message.as_deref(),
            Some("export output name \"../evil.png\" is unsafe")
        );
    }

    #[test]
    fn export_uses_the_selected_name_for_shared_pixels() {
        let root = temp_root("export-shared-name");
        let out_dir = temp_root("export-shared-name-out");
        let store = Store::create(&root.0).unwrap();
        store
            .save_assets(
                &sprite_request("coin", 2, 2),
                &[asset(2, 2, vec![0, 1, 1, 0])],
            )
            .unwrap();
        store
            .save_assets(
                &sprite_request("hero", 2, 2),
                &[asset(2, 2, vec![0, 1, 1, 0])],
            )
            .unwrap();
        let mut state = AppState::init_from(&root.0);
        let hash = state
            .assets
            .iter()
            .find(|row| row.name == "hero")
            .unwrap()
            .hash
            .clone();

        select(&mut state, &hash, "hero");
        export(&mut state, &out_dir.0);

        let message = state.export.message.as_deref().unwrap();
        let lines: Vec<&str> = message.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(!message.contains("error"), "got: {message}");
        assert!(lines[0].ends_with("hero.png"), "got: {message}");
        assert!(out_dir.0.join("hero.png").exists());
        let json = std::fs::read_to_string(out_dir.0.join("hero.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(manifest["frames"][0]["name"], "hero");
    }

    #[test]
    fn export_refuses_an_empty_selection() {
        let root = temp_root("export-empty");
        Store::create(&root.0).unwrap();
        let mut state = AppState::init_from(&root.0);

        export(&mut state, &root.0);

        assert_eq!(state.export.message.as_deref(), Some("no assets selected"));
    }
}
