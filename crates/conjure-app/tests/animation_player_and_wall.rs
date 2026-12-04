//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0016-animations-autotiles-and-consistency-wall` (AC-5, AC-6, E-5, E-6).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    AssetKind, AssetRequest, Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard,
};
use conjure_store::{ListFilter, Store};
use rune::{Env, Runtime};

use conjure_app::pixels::PreviewBackdrop;
use conjure_app::state::{
    ANIM_FPS_PRESETS, ActivePaletteSwap, AppState, GenAssetKind, PlaybackMode, Provider,
};
use conjure_app::store_io;

fn nonce() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0)
}

struct TempRoot(PathBuf);

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_root(label: &str) -> TempRoot {
    let dir = std::env::temp_dir().join(format!(
        "conjure-app-anim-wall-{}-{}-{label}",
        std::process::id(),
        nonce()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    Store::create(&dir).unwrap();
    TempRoot(dir)
}

static HEADLESS_LOCK: Mutex<()> = Mutex::new(());

fn headless_lock() -> MutexGuard<'static, ()> {
    HEADLESS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn card_with_swap(id: &str, name: &str) -> StyleCard {
    let mut swaps = BTreeMap::new();
    swaps.insert(
        "dusk".to_string(),
        vec![
            PaletteColor {
                name: "transparent".into(),
                hex: "#000000".into(),
            },
            PaletteColor {
                name: "fg".into(),
                hex: "#aa2233".into(),
            },
            PaletteColor {
                name: "accent".into(),
                hex: "#3344aa".into(),
            },
        ],
    );
    StyleCard {
        id: id.into(),
        name: name.into(),
        palette: vec![
            PaletteColor {
                name: "transparent".into(),
                hex: "#000000".into(),
            },
            PaletteColor {
                name: "fg".into(),
                hex: "#22aa44".into(),
            },
            PaletteColor {
                name: "accent".into(),
                hex: "#ffdd33".into(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w: 8, h: 8 },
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
        swaps,
    }
}

fn seed_sprite(store: &Store, style_card: &StyleCard, name: &str, w: u32, h: u32) -> String {
    let mut seed: u64 = 0xcbf29ce484222325;
    for b in name.as_bytes() {
        seed ^= u64::from(*b);
        seed = seed.wrapping_mul(0x100000001b3);
    }
    let request = AssetRequest {
        name: name.into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w, h },
        },
        style_card: style_card.clone(),
    };
    let assets = conjure_core::generate(&request, seed);
    store.save_assets(&request, &assets).unwrap().remove(0)
}

fn seed_animation(
    store: &Store,
    style_card: &StyleCard,
    name: &str,
    size: Dimensions,
    frames: usize,
    fps: u32,
    looping: bool,
) -> Vec<String> {
    let request = AssetRequest {
        name: name.into(),
        prompt: None,
        kind: AssetKind::Animation {
            size,
            frames,
            fps,
            looping,
        },
        style_card: style_card.clone(),
    };
    let assets = conjure_core::generate(&request, 42);
    store.save_assets(&request, &assets).unwrap()
}

fn runtime_for(root: &Path) -> Runtime<AppState> {
    let mut rt = Runtime::new(
        AppState::init_from(root),
        conjure_app::ui::view,
        (1280.0, 1100.0),
        Env::new(true, 1.0),
    );
    rt.poll = conjure_app::spec().poll;
    rt.frame(0.0);
    rt
}

/// AC-5: Given a saved 4-frame animation in Studio, when the user clicks Play,
/// advances frames via `dt`, clicks Step Prev / Next, changes FPS (4/8/12/16/24),
/// and toggles Loop / Ping-Pong and Onion-skin over the active backdrop and palette
/// swap, then the preview updates deterministically with zero store writes.
#[test]
fn studio_animation_player_controls_dt_playback_onion_skin_and_swap() {
    let _guard = headless_lock();
    let root = temp_root("ac5");
    let store = Store::open(&root.0).unwrap();
    let card = card_with_swap("hero", "Hero");
    let card_hash = store.save_card(&card).unwrap();
    let frame_hashes = seed_animation(
        &store,
        &card,
        "hero_walk",
        Dimensions { w: 8, h: 8 },
        4,
        8,
        true,
    );
    assert_eq!(frame_hashes.len(), 4);

    let before_hashes: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .unwrap()
        .into_iter()
        .map(|m| m.hash)
        .collect();

    let mut rt = runtime_for(&root.0);
    store_io::select_card(&mut rt.state, &card_hash);
    store_io::select(&mut rt.state, &frame_hashes[0], "hero_walk#0");
    rt.state.backdrop = PreviewBackdrop::Dark;
    rt.state.active_swap = Some(ActivePaletteSwap::CardSwap {
        card_hash: card_hash.clone(),
        swap_name: "dusk".into(),
    });
    rt.frame(1.0 / 60.0);

    assert!(rt.state.player.can_play());
    assert_eq!(rt.state.player.frames.len(), 4);
    assert_eq!(rt.state.player.frame_index, 0);
    assert!(!rt.state.player.playing);

    // Step Next / Prev manually.
    store_io::step_anim_next(&mut rt.state);
    assert_eq!(rt.state.player.frame_index, 1);
    let rgba_frame_1 = rt.state.preview_rgba.clone().unwrap();

    store_io::step_anim_prev(&mut rt.state);
    assert_eq!(rt.state.player.frame_index, 0);
    let rgba_frame_0 = rt.state.preview_rgba.clone().unwrap();
    assert_ne!(rgba_frame_0, rgba_frame_1);

    // Toggle Onion-skin on frame 1 and verify preview changes.
    store_io::step_anim_next(&mut rt.state);
    store_io::toggle_anim_onion_skin(&mut rt.state);
    assert!(rt.state.player.onion_skin);
    let rgba_frame_1_onion = rt.state.preview_rgba.clone().unwrap();
    assert_ne!(rgba_frame_1, rgba_frame_1_onion);

    // Verify FPS presets and set FPS = 4 (0.25s per frame).
    assert_eq!(ANIM_FPS_PRESETS, [4, 8, 12, 16, 24]);
    store_io::set_anim_fps(&mut rt.state, 4);
    assert_eq!(rt.state.player.fps, 4);

    // Play and advance via dt through Runtime::frame(dt) using spec().poll.
    store_io::toggle_anim_play(&mut rt.state);
    assert!(rt.state.player.playing);
    rt.frame(0.26);
    assert_eq!(rt.state.player.frame_index, 2);
    rt.frame(0.26);
    assert_eq!(rt.state.player.frame_index, 3);

    // Switch to Ping-Pong and advance via dt: 3 -> 2 -> 1.
    store_io::toggle_anim_mode(&mut rt.state);
    assert_eq!(rt.state.player.mode, PlaybackMode::PingPong);
    rt.frame(0.26);
    assert_eq!(rt.state.player.frame_index, 2);

    // Zero store writes.
    let after_hashes: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .unwrap()
        .into_iter()
        .map(|m| m.hash)
        .collect();
    assert_eq!(before_hashes, after_hashes);
}

/// AC-6: Given multiple saved assets under a style card in Studio, when the user
/// toggles Wall, then all visible assets render side-by-side at uniform zoom sharing
/// the active backdrop, pixel grid, and palette swap with zero store writes, and
/// clicking a tile selects that asset and returns to single-asset preview.
#[test]
fn studio_consistency_wall_renders_shared_settings_and_selects_tile() {
    let _guard = headless_lock();
    let root = temp_root("ac6");
    let store = Store::open(&root.0).unwrap();
    let card = card_with_swap("hero", "Hero");
    let card_hash = store.save_card(&card).unwrap();
    let h1 = seed_sprite(&store, &card, "hero_idle", 8, 8);
    let h2 = seed_sprite(&store, &card, "hero_jump", 16, 16);

    let before_hashes: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .unwrap()
        .into_iter()
        .map(|m| m.hash)
        .collect();

    let mut rt = runtime_for(&root.0);
    store_io::select_card(&mut rt.state, &card_hash);
    rt.state.backdrop = PreviewBackdrop::Light;
    rt.state.pixel_grid = true;
    rt.state.active_swap = Some(ActivePaletteSwap::CardSwap {
        card_hash: card_hash.clone(),
        swap_name: "dusk".into(),
    });
    rt.frame(1.0 / 60.0);

    store_io::toggle_wall_mode(&mut rt.state);
    assert!(rt.state.wall_mode);
    assert_eq!(rt.state.wall_tiles.len(), 2);

    // Uniform zoom across all wall tiles.
    let zooms: Vec<u32> = rt.state.wall_tiles.iter().map(|t| t.zoom).collect();
    assert!(zooms.iter().all(|&z| z == zooms[0] && z > 0));
    assert!(rt.state.wall_tiles.iter().all(|t| !t.rgba.is_empty()));

    // Selecting a tile returns to single-asset preview with that asset selected.
    store_io::select_from_wall(&mut rt.state, &h2, "hero_jump");
    assert!(!rt.state.wall_mode);
    assert_eq!(
        rt.state.selection.last().map(|(h, _)| h.as_str()),
        Some(h2.as_str())
    );
    assert_ne!(
        rt.state.selection.last().map(|(h, _)| h.as_str()),
        Some(h1.as_str())
    );

    // Zero store writes.
    let after_hashes: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .unwrap()
        .into_iter()
        .map(|m| m.hash)
        .collect();
    assert_eq!(before_hashes, after_hashes);
}

/// E-5: Studio Animation Player on 1-frame asset or mismatched-dimension multi-select;
/// Generate cockpit animation mode preview; open folder while playing or in Wall mode
/// stops playback, resets frame 0, disables onion-skin, and exits Wall mode.
#[test]
fn studio_player_guards_single_frame_mismatched_select_gen_preview_and_open_folder_reset() {
    let _guard = headless_lock();
    let root = temp_root("e5");
    let store = Store::open(&root.0).unwrap();
    let card = card_with_swap("hero", "Hero");
    let card_hash = store.save_card(&card).unwrap();
    let h_8x8 = seed_sprite(&store, &card, "sprite_8", 8, 8);
    let h_16x16 = seed_sprite(&store, &card, "sprite_16", 16, 16);
    let anim_hashes = seed_animation(&store, &card, "walk", Dimensions { w: 8, h: 8 }, 3, 8, true);

    let mut rt = runtime_for(&root.0);
    store_io::select_card(&mut rt.state, &card_hash);

    // 1-frame asset: cannot play, no panic on controls.
    store_io::select(&mut rt.state, &h_8x8, "sprite_8");
    assert!(!rt.state.player.can_play());
    store_io::toggle_anim_play(&mut rt.state);
    assert!(!rt.state.player.playing);

    // Mismatched-dimension multi-select: cannot play.
    store_io::toggle_select(&mut rt.state, &h_16x16, "sprite_16");
    assert!(!rt.state.player.can_play());

    // Generate cockpit in animation mode previews pending frames in inline player before saving.
    rt.state.r#gen.provider = Provider::Offline;
    rt.state.r#gen.set_asset_kind(GenAssetKind::Animation);
    rt.state.r#gen.anim_w = 8;
    rt.state.r#gen.anim_h = 8;
    rt.state.r#gen.anim_frames = 3;
    rt.state.r#gen.anim_fps = 12;
    rt.state.r#gen.anim_looping = true;
    let gen_req = AssetRequest {
        name: "pending_anim".into(),
        prompt: Some("slime bounce".into()),
        kind: AssetKind::Animation {
            size: Dimensions { w: 8, h: 8 },
            frames: 3,
            fps: 12,
            looping: true,
        },
        style_card: card.clone(),
    };
    conjure_app::r#gen::run_offline(&mut rt.state, gen_req);
    assert!(rt.state.player.can_play());
    assert_eq!(rt.state.player.frames.len(), 3);
    assert_eq!(rt.state.player.fps, 12);

    // Multi-frame animation: start playing, enable onion-skin, enter Wall mode, then open_project.
    store_io::select(&mut rt.state, &anim_hashes[0], "walk#0");
    assert!(rt.state.player.can_play());
    store_io::step_anim_next(&mut rt.state);
    store_io::toggle_anim_onion_skin(&mut rt.state);
    store_io::toggle_anim_play(&mut rt.state);
    store_io::set_wall_mode(&mut rt.state, true);
    assert!(rt.state.player.playing);
    assert!(rt.state.player.onion_skin);
    assert!(rt.state.wall_mode);

    let root2 = temp_root("e5-2");
    store_io::open_project(&mut rt.state, &root2.0);
    assert!(!rt.state.player.playing);
    assert_eq!(rt.state.player.frame_index, 0);
    assert!(!rt.state.player.onion_skin);
    assert!(!rt.state.wall_mode);
}

/// E-6: Consistency Wall with active search/tag filter or zero matches renders only
/// matching assets (or clean empty state) and honors active palette swap with zero
/// store writes.
#[test]
fn studio_consistency_wall_respects_search_tag_filter_empty_state_and_swap() {
    let _guard = headless_lock();
    let root = temp_root("e6");
    let store = Store::open(&root.0).unwrap();
    let card = card_with_swap("hero", "Hero");
    let card_hash = store.save_card(&card).unwrap();
    let h_slime = seed_sprite(&store, &card, "slime_idle", 8, 8);
    let _h_hero = seed_sprite(&store, &card, "hero_idle", 8, 8);
    store.tag(&h_slime, "enemy").unwrap();

    let before_hashes: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .unwrap()
        .into_iter()
        .map(|m| m.hash)
        .collect();

    let mut rt = runtime_for(&root.0);
    store_io::select_card(&mut rt.state, &card_hash);
    store_io::set_wall_mode(&mut rt.state, true);
    assert_eq!(rt.state.wall_tiles.len(), 2);

    // Tag filter narrows wall_tiles to tagged asset only.
    store_io::set_tag_filter(&mut rt.state, Some("enemy".into()));
    assert_eq!(rt.state.wall_tiles.len(), 1);
    assert_eq!(rt.state.wall_tiles[0].hash, h_slime);
    store_io::set_tag_filter(&mut rt.state, None);
    assert_eq!(rt.state.wall_tiles.len(), 2);

    // Search filter narrows wall_tiles to matching asset only.
    rt.state.set_search_query("slime");
    store_io::rebuild_wall_tiles(&mut rt.state);
    assert_eq!(rt.state.wall_tiles.len(), 1);
    assert_eq!(rt.state.wall_tiles[0].hash, h_slime);

    // Palette swap updates wall tile pixels.
    let unswapped_rgba = rt.state.wall_tiles[0].rgba.clone();
    rt.state.active_swap = Some(ActivePaletteSwap::CardSwap {
        card_hash: card_hash.clone(),
        swap_name: "dusk".into(),
    });
    store_io::rebuild_wall_tiles(&mut rt.state);
    assert_ne!(rt.state.wall_tiles[0].rgba, unswapped_rgba);

    // Zero matches yields clean empty state.
    rt.state.set_search_query("nonexistent_xyz");
    store_io::rebuild_wall_tiles(&mut rt.state);
    assert!(rt.state.wall_tiles.is_empty());

    // Zero store writes.
    let after_hashes: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .unwrap()
        .into_iter()
        .map(|m| m.hash)
        .collect();
    assert_eq!(before_hashes, after_hashes);
}
