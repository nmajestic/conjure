//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0013-studio-workbench-essentials`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    Asset, AssetKind, AssetRequest, CompactSpec, Dimensions, Grid, Outline, PaletteColor, Shading,
    Style, StyleCard,
};
use conjure_store::{ListFilter, Store};
use httpmock::{Method, MockServer};
use rune::tooling::{Args, headless};
use rune::{App, AppSpec, Env, Runtime};

use conjure_app::r#gen::run_offline_refine_with_parent;
use conjure_app::pixels::{
    BACKDROP_DARK, BACKDROP_LIGHT, BACKDROP_MAGENTA, CHECKER_DARK, CHECKER_LIGHT, GRID_LINE,
    PreviewBackdrop, PreviewOpts, compose_rgba_with_opts, compose_thumbnail_rgba,
};
use conjure_app::session::{self, StudioSession};
use conjure_app::state::{AppState, Provider};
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
        "conjure-app-studio-workbench-{}-{}-{label}",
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

fn card(id: &str, name: &str, fg_hex: &str) -> StyleCard {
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
                hex: fg_hex.into(),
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
        swaps: Default::default(),
    }
}

fn seed_asset(store: &Store, style_card: &StyleCard, name: &str, w: u32, h: u32) -> String {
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

fn hash8(hash: &str) -> &str {
    &hash[..hash.len().min(8)]
}

fn runtime_for(root: &Path) -> Runtime<AppState> {
    let mut rt = Runtime::new(
        AppState::init_from(root),
        conjure_app::ui::view,
        (1280.0, 1100.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("no element keyed {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
}

fn has_element(rt: &Runtime<AppState>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| e.key.as_deref() == Some(key))
}

fn element_text(rt: &Runtime<AppState>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_default()
}

#[test]
fn ac1_multiselect_select_all_visible_clear_and_batch_sheet_export() {
    let root = temp_root("ac1");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#ff2244");
    let card_d = card("card-d", "Card D", "#22ff44");
    let c_hash = store.save_card(&card_c).unwrap();
    let _d_hash = store.save_card(&card_d).unwrap();

    let hero = seed_asset(&store, &card_c, "hero", 8, 8);
    let _slime = seed_asset(&store, &card_c, "slime", 8, 8);
    let chest = seed_asset(&store, &card_c, "chest", 8, 8);
    let _alt = seed_asset(&store, &card_d, "alt", 8, 8);

    let mut rt = runtime_for(&root.0);

    // Clicking a row body single-selects only that row.
    tap(&mut rt, &format!("browse-asset-{}", hash8(&hero)));
    assert_eq!(rt.state.selection.len(), 1);
    assert_eq!(rt.state.selection[0].0, hero);

    // Toggling multi-select checkboxes maintains multi-selection.
    tap(&mut rt, &format!("browse-asset-check-{}", hash8(&chest)));
    assert_eq!(rt.state.selection.len(), 2);

    // Filter to card C and click Select all visible -> [chest, hero, slime] in natural order.
    rt.state.selected_card = Some(c_hash);
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "library-select-all");

    let selected_names: Vec<&str> = rt
        .state
        .selection
        .iter()
        .map(|(_, name)| name.as_str())
        .collect();
    assert_eq!(selected_names, vec!["chest", "hero", "slime"]);
    assert_eq!(element_text(&rt, "export-count"), "3 selected");

    // Export to an output directory.
    let out_dir = root.0.join("export-out");
    std::fs::create_dir_all(&out_dir).unwrap();
    tap(&mut rt, "export-run");
    if let Some((_, _)) = rt.file_dialog() {
        rt.resolve_file_dialog(Some(out_dir.clone())).unwrap();
        rt.frame(1.0 / 60.0);
    }

    let pngs: Vec<_> = std::fs::read_dir(&out_dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("png"))
        .collect();
    let jsons: Vec<_> = std::fs::read_dir(&out_dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("json"))
        .collect();
    assert_eq!(pngs.len(), 1);
    assert_eq!(jsons.len(), 1);

    let manifest = std::fs::read_to_string(jsons[0].path()).unwrap();
    let chest_pos = manifest.find("chest").unwrap();
    let hero_pos = manifest.find("hero").unwrap();
    let slime_pos = manifest.find("slime").unwrap();
    assert!(chest_pos < hero_pos && hero_pos < slime_pos);

    // Clear selection resets selected count to 0.
    tap(&mut rt, "library-clear-selection");
    assert!(rt.state.selection.is_empty());
}

#[test]
fn ac2_library_pixel_thumbnails_match_card_palette_and_update_on_save() {
    let root = temp_root("ac2");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#1188ff");
    store.save_card(&card_c).unwrap();
    let hero_hash = seed_asset(&store, &card_c, "hero", 8, 8);

    let mut rt = runtime_for(&root.0);
    assert!(has_element(
        &rt,
        &format!("browse-asset-thumb-{}", hash8(&hero_hash))
    ));

    let row = rt
        .state
        .assets
        .iter()
        .find(|r| r.hash == hero_hash)
        .unwrap();
    let thumb = row.thumbnail.as_ref().expect("thumbnail should be present");
    let hero_asset = store.load_asset(&hero_hash).unwrap();
    let (expected_w, expected_h, expected_rgba) =
        compose_thumbnail_rgba(&hero_asset, &card_c).unwrap();
    assert_eq!((thumb.w, thumb.h), (expected_w, expected_h));
    assert_eq!(thumb.rgba, expected_rgba);

    // Save a new asset and refresh; Library thumbnails update accordingly.
    let slime_hash = seed_asset(&store, &card_c, "slime", 16, 16);
    store_io::refresh(&mut rt.state);
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    assert!(has_element(
        &rt,
        &format!("browse-asset-thumb-{}", hash8(&slime_hash))
    ));
}

#[test]
fn ac3_search_tag_filter_tag_mutations_and_asset_card_deletion() {
    let root = temp_root("ac3");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#ffaa00");
    let card_u = card("card-u", "Unused U", "#00aaff");
    store.save_card(&card_c).unwrap();
    let u_hash = store.save_card(&card_u).unwrap();

    let hero = seed_asset(&store, &card_c, "hero", 8, 8);
    let slime = seed_asset(&store, &card_c, "slime", 8, 8);
    let potion = seed_asset(&store, &card_c, "potion", 8, 8);
    store.tag(&hero, "player").unwrap();
    store.tag(&slime, "enemy").unwrap();

    let mut rt = runtime_for(&root.0);

    // Search "HERO" case-insensitively.
    rt.state.set_search_query("HERO");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    let visible: Vec<&str> = rt
        .state
        .visible_assets()
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(visible, vec!["hero"]);

    // Clear search, filter by tag "enemy".
    rt.state.set_search_query("");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "library-tag-filter-enemy");
    let visible: Vec<&str> = rt
        .state
        .visible_assets()
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(visible, vec!["slime"]);

    // Clear tag filter, select slime, add "boss", remove "enemy".
    tap(&mut rt, "library-tag-filter-all");
    tap(&mut rt, &format!("browse-asset-{}", hash8(&slime)));
    rt.state.set_new_tag("boss");
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "asset-tag-add");
    assert!(
        store
            .asset_meta(&slime)
            .unwrap()
            .tags
            .contains(&"boss".to_string())
    );

    tap(&mut rt, "asset-tag-remove-enemy");
    let slime_tags = store.asset_meta(&slime).unwrap().tags;
    assert!(!slime_tags.contains(&"enemy".to_string()));
    assert!(slime_tags.contains(&"boss".to_string()));

    // Delete potion -> removed from .conjure/ and UI, blobs kept on disk.
    tap(&mut rt, &format!("browse-asset-{}", hash8(&potion)));
    tap(&mut rt, "asset-delete");
    assert!(store.asset_meta(&potion).is_err());
    assert!(!rt.state.assets.iter().any(|r| r.hash == potion));

    // Delete unreferenced card U.
    rt.state.selected_card = Some(u_hash.clone());
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "card-inspector-delete");
    assert!(!rt.state.cards.iter().any(|c| c.hash == u_hash));
}

#[test]
fn ac4_preview_backdrops_pixel_grid_threshold_and_3x3_tile_repeat() {
    let root = temp_root("ac4");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#112233");
    let c_hash = store.save_card(&card_c).unwrap();

    // 2x2 asset: (0,0) transparent, (1,0) fg, (0,1) fg, (1,1) transparent
    let asset = Asset {
        style_card_id: card_c.id.clone(),
        width: 2,
        height: 2,
        pixels: vec![0, 1, 1, 0],
    };
    let req = AssetRequest {
        name: "tile".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 2, h: 2 },
        },
        style_card: card_c.clone(),
    };
    let hash = store.save_assets(&req, &[asset]).unwrap().remove(0);

    let mut rt = runtime_for(&root.0);
    tap(&mut rt, &format!("browse-asset-{}", hash8(&hash)));

    // Checker, Dark, Light, Magenta backdrops.
    tap(&mut rt, "preview-backdrop-dark");
    let asset_loaded = store.load_asset(&hash).unwrap();
    let card_loaded = store.load_card(&c_hash).unwrap();
    let (_, _, _, buf_dark) = compose_rgba_with_opts(
        &asset_loaded,
        &card_loaded,
        rt.state.zoom,
        rt.state.preview_opts(),
    )
    .unwrap();
    assert_eq!(&buf_dark[0..4], &BACKDROP_DARK);
    assert_eq!(&buf_dark[4..8], &[0x11, 0x22, 0x33, 0xff]);

    tap(&mut rt, "preview-backdrop-light");
    let (_, _, _, buf_light) = compose_rgba_with_opts(
        &asset_loaded,
        &card_loaded,
        rt.state.zoom,
        rt.state.preview_opts(),
    )
    .unwrap();
    assert_eq!(&buf_light[0..4], &BACKDROP_LIGHT);

    tap(&mut rt, "preview-backdrop-magenta");
    let (_, _, _, buf_mag) = compose_rgba_with_opts(
        &asset_loaded,
        &card_loaded,
        rt.state.zoom,
        rt.state.preview_opts(),
    )
    .unwrap();
    assert_eq!(&buf_mag[0..4], &BACKDROP_MAGENTA);

    tap(&mut rt, "preview-backdrop-checker");
    let (_, _, _, buf_chk) = compose_rgba_with_opts(
        &asset_loaded,
        &card_loaded,
        rt.state.zoom,
        rt.state.preview_opts(),
    )
    .unwrap();
    assert!(buf_chk[0..4] == CHECKER_DARK || buf_chk[0..4] == CHECKER_LIGHT);

    // Pixel grid: off at 3x, on at 4x.
    store_io::set_zoom(&mut rt.state, 3);
    tap(&mut rt, "preview-grid-toggle");
    let (_, _, _, buf_3x) = compose_rgba_with_opts(
        &asset_loaded,
        &card_loaded,
        rt.state.zoom,
        rt.state.preview_opts(),
    )
    .unwrap();
    assert!(!buf_3x.as_chunks::<4>().0.iter().any(|p| p == &GRID_LINE));

    store_io::set_zoom(&mut rt.state, 4);
    let (_, _, _, buf_4x) = compose_rgba_with_opts(
        &asset_loaded,
        &card_loaded,
        rt.state.zoom,
        rt.state.preview_opts(),
    )
    .unwrap();
    assert!(buf_4x.as_chunks::<4>().0.iter().any(|p| p == &GRID_LINE));

    // 3x3 tile repeat: 3x width and 3x height.
    tap(&mut rt, "preview-tile-3x3");
    let p = rt.state.preview.as_ref().unwrap();
    assert_eq!((p.w, p.h), (2 * 4 * 3, 2 * 4 * 3));

    // Unsaved pending preview recomposes with recompose_preview / compose_with_opts.
    rt.state.selection.clear();
    rt.state.r#gen.pending = Some(conjure_app::state::Generated {
        request: req,
        assets: vec![asset_loaded],
        used_fallback: false,
    });
    rt.state.r#gen.pending_preview = rt.state.preview.take();
    store_io::recompose_preview(&mut rt.state);
    let pending_p = rt.state.r#gen.pending_preview.as_ref().unwrap();
    assert_eq!((pending_p.w, pending_p.h), (2 * 4 * 3, 2 * 4 * 3));
}

#[test]
fn ac5_session_persistence_restores_preferences_and_survives_gc() {
    let root = temp_root("ac5");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#ff00ff");
    let c_hash = store.save_card(&card_c).unwrap();

    {
        let mut s = AppState::init_from(&root.0);
        s.r#gen.provider = Provider::OpenCode;
        s.r#gen.base_url = "http://localhost:11434/v1".into();
        s.r#gen.model = "qwen2.5-coder".into();
        s.selected_card = Some(c_hash.clone());
        s.r#gen.check_quality = true;
        s.r#gen.critique = true;
        s.zoom = 6;
        s.backdrop = PreviewBackdrop::Magenta;
        s.pixel_grid = true;
        s.tile_3x3 = true;
        s.export.grid = true;
        s.export.columns = 4;
        s.export.scale = 3;
        store_io::persist_session(&s);
    }

    let path = session::session_path(&root.0);
    assert!(path.exists());
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(!raw.contains("api_key"));
    assert!(!raw.contains("token"));
    assert!(!raw.contains("authorization"));

    let restored = AppState::init_from(&root.0);
    assert_eq!(restored.r#gen.provider, Provider::OpenCode);
    assert_eq!(restored.r#gen.model, "qwen2.5-coder");
    assert_eq!(restored.selected_card.as_deref(), Some(c_hash.as_str()));
    assert!(restored.r#gen.check_quality);
    assert!(restored.r#gen.critique);
    assert_eq!(restored.zoom, 6);
    assert_eq!(restored.backdrop, PreviewBackdrop::Magenta);
    assert!(restored.pixel_grid);
    assert!(restored.tile_3x3);
    assert!(restored.export.grid);
    assert_eq!(restored.export.columns, 4);
    assert_eq!(restored.export.scale, 3);

    store.gc().unwrap();
    assert!(path.exists());
}

#[test]
fn ac6_live_diagnostics_quality_critique_toggles_timing_and_provenance_save() {
    let _guard = headless_lock();
    let root = temp_root("ac6");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#ff4422");
    let c_hash = store.save_card(&card_c).unwrap();

    let server = MockServer::start();
    // Turn 1: empty 8x8 sprite -> fails check_quality: true with an empty-sprite diagnostic.
    let bad_spec = serde_json::json!({
        "choices": [{
            "message": {
                "content": serde_json::json!({
                    "type": "sprite",
                    "rows": vec!["00000000"; 8]
                }).to_string()
            }
        }]
    });
    // Turn 2: valid 8x8 sprite.
    let good_spec = serde_json::json!({
        "choices": [{
            "message": {
                "content": serde_json::json!({
                    "type": "sprite",
                    "rows": vec!["01111110"; 8]
                }).to_string()
            }
        }]
    });
    // Turn 3: critique approval.
    let critique_ok = serde_json::json!({
        "choices": [{
            "message": {
                "content": serde_json::json!({
                    "approved": true,
                    "notes": "looks clean"
                }).to_string()
            }
        }]
    });

    let turn = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let turn0 = turn.clone();
    server.mock(|when, then| {
        when.method(Method::POST)
            .path("/chat/completions")
            .is_true(move |_| {
                turn0
                    .compare_exchange(
                        0,
                        1,
                        std::sync::atomic::Ordering::SeqCst,
                        std::sync::atomic::Ordering::SeqCst,
                    )
                    .is_ok()
            });
        then.status(200)
            .header("content-type", "application/json")
            .json_body(bad_spec.clone());
    });
    let turn1 = turn.clone();
    server.mock(|when, then| {
        when.method(Method::POST)
            .path("/chat/completions")
            .is_true(move |_| {
                turn1
                    .compare_exchange(
                        1,
                        2,
                        std::sync::atomic::Ordering::SeqCst,
                        std::sync::atomic::Ordering::SeqCst,
                    )
                    .is_ok()
            });
        then.status(200)
            .header("content-type", "application/json")
            .json_body(good_spec.clone());
    });
    let turn2 = turn.clone();
    server.mock(|when, then| {
        when.method(Method::POST)
            .path("/chat/completions")
            .is_true(move |_| turn2.load(std::sync::atomic::Ordering::SeqCst) >= 2);
        then.status(200)
            .header("content-type", "application/json")
            .json_body(critique_ok.clone());
    });

    let mut state = AppState::init_from(&root.0);
    store_io::select_gen_card(&mut state, &c_hash);
    state.r#gen.provider = Provider::Http;
    state.r#gen.base_url = server.base_url();
    state.r#gen.model = "test-model".into();
    state.r#gen.models = vec![(server.base_url(), "test-model".into())];
    state.r#gen.set_prompt("a red hero");
    state.r#gen.set_name("hero");
    state.r#gen.check_quality = false;
    state.r#gen.critique = false;

    let script = r#"[{"t":0.1,"key":"gen-check-quality"},{"t":0.2,"key":"gen-critique"},{"t":0.3,"key":"gen-run"},{"t":1.5,"key":"gen-save"}]"#;
    let script_path = std::env::temp_dir().join(format!(
        "conjure-ac6-{}-{}.json",
        std::process::id(),
        nonce()
    ));
    std::fs::write(&script_path, script).unwrap();

    static AC6_STATE: Mutex<Option<AppState>> = Mutex::new(None);
    *AC6_STATE.lock().unwrap() = Some(state);
    fn init_ac6() -> AppState {
        AC6_STATE.lock().unwrap().take().unwrap()
    }

    static TRACE: Mutex<(Vec<String>, Vec<u64>, Option<u64>)> =
        Mutex::new((Vec::new(), Vec::new(), None));
    *TRACE.lock().unwrap() = (Vec::new(), Vec::new(), None);
    fn record(s: &mut AppState, _dt: f64, _tx: &mut rune::Tx) -> bool {
        let mut t = TRACE.lock().unwrap();
        if s.r#gen.events.len() > t.0.len() {
            t.0 = s.r#gen.events.clone();
            t.1 = s.r#gen.event_timings_ms.clone();
        }
        if s.r#gen.last_elapsed_ms.is_some() {
            t.2 = s.r#gen.last_elapsed_ms;
        }
        false
    }

    let args = Args::parse_from(
        [
            "--script",
            script_path.to_str().unwrap(),
            "--frames",
            "90",
            "--fps",
            "30",
            "--realtime",
            "--scale",
            "1",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
    );
    let spec = AppSpec {
        poll: Some(record),
        ..AppSpec::new("conjure", (1280.0, 1100.0), init_ac6, conjure_app::ui::view)
    };
    let app = App::new(spec);
    let tx = conjure_app::r#gen::spawn(app.handle());
    app.handle().update(move |s, _| {
        s.gen_tx = Some(tx);
    });
    headless(app, args);
    let _ = std::fs::remove_file(&script_path);

    let (events, event_timings_ms, last_elapsed_ms) = TRACE.lock().unwrap().clone();
    assert!(events.iter().any(|e| e.contains("verify failed:")));
    assert!(events.iter().any(|e| e.contains("diagnostic:")));
    assert!(events.iter().any(|e| e.contains("critique turn")));
    assert!(events.iter().any(|e| e.contains("critique approved")));
    assert!(events.iter().any(|e| e.contains("passed")));
    assert_eq!(event_timings_ms.len(), events.len());
    assert!(last_elapsed_ms.is_some());

    let store_after = Store::open(&root.0).unwrap();
    let saved = store_after.list_assets(&ListFilter { tag: None }).unwrap();
    assert_eq!(saved.len(), 1);
    let meta = store_after.asset_meta(&saved[0].hash).unwrap();
    assert_eq!(meta.prompt.as_deref(), Some("a red hero"));
    assert_eq!(meta.model.as_deref(), Some("test-model"));
    assert_eq!(meta.provider.as_deref(), Some("http"));
    assert_eq!(meta.repairs_used, Some(1));
    assert!(meta.spec_json.is_some());
}

#[test]
fn e1_mixed_style_cards_batch_export_refused_preserving_selection() {
    let root = temp_root("e1");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#ff0000");
    let card_d = card("card-d", "Card D", "#00ff00");
    store.save_card(&card_c).unwrap();
    store.save_card(&card_d).unwrap();

    let a = seed_asset(&store, &card_c, "a", 8, 8);
    let b = seed_asset(&store, &card_d, "b", 8, 8);

    let mut state = AppState::init_from(&root.0);
    store_io::toggle_select(&mut state, &a, "a");
    store_io::toggle_select(&mut state, &b, "b");
    assert_eq!(state.selection.len(), 2);

    let out_dir = root.0.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    store_io::export(&mut state, &out_dir);

    assert_eq!(
        state.export.message.as_deref(),
        Some("export requires assets from one style card")
    );
    assert_eq!(state.selection.len(), 2);
    assert_eq!(std::fs::read_dir(&out_dir).unwrap().count(), 0);
}

#[test]
fn e2_missing_corrupt_out_of_range_and_deleted_card_session_fallback() {
    let root = temp_root("e2");

    // 1. Missing session file -> defaults.
    let s1 = AppState::init_from(&root.0);
    assert_eq!(s1.zoom, 1);
    assert_eq!(s1.backdrop, PreviewBackdrop::Checker);
    assert!(s1.notice.is_none());

    // 2. Malformed JSON -> defaults, no crash.
    std::fs::write(session::session_path(&root.0), "{not valid json").unwrap();
    let s2 = AppState::init_from(&root.0);
    assert_eq!(s2.zoom, 1);
    assert!(s2.notice.is_none());

    // 3. Out-of-range zoom/scale, unknown backdrop, deleted card hash, credentialed base_url -> safe fallback.
    std::fs::write(
        session::session_path(&root.0),
        r#"{
            "provider": "http",
            "base_url": "http://user:pass@localhost:11434/v1",
            "model": "",
            "selected_card": "deadbeefdeadbeef",
            "zoom": 99,
            "backdrop": "neon",
            "pixel_grid": false,
            "tile_3x3": false,
            "export_grid": false,
            "export_columns": 4,
            "export_scale": 999,
            "check_quality": false,
            "critique": false
        }"#,
    )
    .unwrap();
    let s3 = AppState::init_from(&root.0);
    assert_eq!(s3.zoom, 1);
    assert_eq!(s3.backdrop, PreviewBackdrop::Checker);
    assert_eq!(s3.export.scale, 1);
    assert!(s3.selected_card.is_none());
    assert_eq!(s3.r#gen.base_url, session::DEFAULT_BASE_URL);
}

#[test]
fn e3_project_switch_isolates_and_loads_target_session() {
    let root_a = temp_root("e3-a");
    let root_b = temp_root("e3-b");

    let session_a = StudioSession {
        zoom: 6,
        backdrop: "magenta".into(),
        model: "model-a".into(),
        ..Default::default()
    };
    session::save_session(&root_a.0, &session_a);

    let mut state = AppState::init_from(&root_a.0);
    assert_eq!(state.zoom, 6);
    assert_eq!(state.backdrop, PreviewBackdrop::Magenta);

    store_io::open_project(&mut state, &root_b.0);
    assert_eq!(state.zoom, 1);
    assert_eq!(state.backdrop, PreviewBackdrop::Checker);
    assert_eq!(state.r#gen.model, "");
    assert!(state.selection.is_empty());
    assert!(state.preview.is_none());
    assert!(!session::session_path(&root_b.0).exists());
}

#[test]
fn e4_delete_shared_blob_asset_and_refuse_referenced_card_deletion() {
    let root = temp_root("e4");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#ff00aa");
    let c_hash = store.save_card(&card_c).unwrap();

    // Two distinct assets sharing one pixel blob [1, 1, 1, 1] via different dimensions.
    let req_2x2 = AssetRequest {
        name: "sq".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 2, h: 2 },
        },
        style_card: card_c.clone(),
    };
    let asset_2x2 = Asset {
        style_card_id: card_c.id.clone(),
        width: 2,
        height: 2,
        pixels: vec![1, 1, 1, 1],
    };
    let hash_2x2 = store.save_assets(&req_2x2, &[asset_2x2]).unwrap().remove(0);

    let req_1x4 = AssetRequest {
        name: "bar".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 1, h: 4 },
        },
        style_card: card_c.clone(),
    };
    let asset_1x4 = Asset {
        style_card_id: card_c.id,
        width: 1,
        height: 4,
        pixels: vec![1, 1, 1, 1],
    };
    let hash_1x4 = store.save_assets(&req_1x4, &[asset_1x4]).unwrap().remove(0);

    let mut state = AppState::init_from(&root.0);
    store_io::select(&mut state, &hash_2x2, "sq");
    store_io::delete_asset(&mut state, &hash_2x2);

    assert!(store.asset_meta(&hash_2x2).is_err());
    assert!(state.selection.is_empty());
    assert!(state.preview.is_none());

    // Sibling asset 1x4 still loads with verified pixels.
    let loaded_1x4 = store.load_asset(&hash_1x4).unwrap();
    assert_eq!(loaded_1x4.pixels, vec![1, 1, 1, 1]);

    // Refusing deletion of referenced style card.
    store_io::delete_card(&mut state, &c_hash);
    assert!(state.cards.iter().any(|c| c.hash == c_hash));
    assert!(state.notice.is_some());
}

#[test]
fn e5_3x3_tile_repeat_large_asset_clamps_within_cap_and_grid_zoom_guard() {
    let card_c = card("card-c", "Card C", "#ffffff");
    let big = Asset {
        style_card_id: card_c.id.clone(),
        width: 256,
        height: 256,
        pixels: vec![1; 256 * 256],
    };

    let (_, _, _, rgba) = compose_rgba_with_opts(
        &big,
        &card_c,
        8,
        PreviewOpts {
            backdrop: PreviewBackdrop::Dark,
            pixel_grid: false,
            tile_3x3: true,
        },
    )
    .unwrap();

    // 256 * 3 * 8 = 6144; 6144^2 > 16,777,216 => clamps eff_zoom down to 5 (3840^2 <= 16,777,216).
    assert_eq!(rgba.len(), 3840 * 3840 * 4);

    // Grid off at 1x, 2x, 3x and on at 4x, 8x.
    let small = Asset {
        style_card_id: card_c.id.clone(),
        width: 4,
        height: 4,
        pixels: vec![1; 16],
    };
    for z in [1, 2, 3] {
        let (_, _, _, buf) = compose_rgba_with_opts(
            &small,
            &card_c,
            z,
            PreviewOpts {
                backdrop: PreviewBackdrop::Dark,
                pixel_grid: true,
                tile_3x3: false,
            },
        )
        .unwrap();
        assert!(!buf.as_chunks::<4>().0.iter().any(|p| p == &GRID_LINE));
    }
    for z in [4, 8] {
        let (_, _, _, buf) = compose_rgba_with_opts(
            &small,
            &card_c,
            z,
            PreviewOpts {
                backdrop: PreviewBackdrop::Dark,
                pixel_grid: true,
                tile_3x3: false,
            },
        )
        .unwrap();
        assert!(buf.as_chunks::<4>().0.iter().any(|p| p == &GRID_LINE));
    }
}

#[test]
fn e6_e7_unreadable_thumbnail_empty_tag_and_refine_fallback_provenance() {
    let root = temp_root("e6-e7");
    let store = Store::open(&root.0).unwrap();
    let card_c = card("card-c", "Card C", "#44cc88");
    store.save_card(&card_c).unwrap();

    let p_hash = seed_asset(&store, &card_c, "parent", 8, 8);
    let broken_req = AssetRequest {
        name: "broken".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card_c.clone(),
    };
    let broken_asset_seed = Asset {
        style_card_id: card_c.id.clone(),
        width: 8,
        height: 8,
        pixels: vec![0; 64],
    };
    let broken_hash = store
        .save_assets(&broken_req, &[broken_asset_seed])
        .unwrap()
        .remove(0);

    // Corrupt/delete the blob file for broken_hash on disk.
    let broken_asset = store.load_asset(&broken_hash).unwrap();
    let b_hash = conjure_store::blob_hash(&broken_asset.pixels);
    let blob_path = root.0.join(".conjure").join("blobs").join(&b_hash);
    let _ = std::fs::remove_file(&blob_path);

    let mut rt = runtime_for(&root.0);
    let broken_row = rt
        .state
        .assets
        .iter()
        .find(|r| r.hash == broken_hash)
        .unwrap();
    assert!(broken_row.thumbnail.is_none());

    // Empty/whitespace tag rejected with notice and 0 tags added.
    tap(&mut rt, &format!("browse-asset-{}", hash8(&p_hash)));
    store_io::add_tag_to_selected(&mut rt.state, "   ");
    assert!(rt.state.notice.is_some());
    assert!(store.asset_meta(&p_hash).unwrap().tags.is_empty());

    // Refine saved asset P and save -> parent_hash == Some(P).
    let req = AssetRequest {
        name: "refined".into(),
        prompt: Some("brighter".into()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card_c.clone(),
    };
    let prev = CompactSpec::Sprite {
        rows: vec!["01111110".into(); 8],
    };
    run_offline_refine_with_parent(&mut rt.state, req, prev, "brighter", Some(p_hash.clone()));
    store_io::save_generated(&mut rt.state);

    let store_after = Store::open(&root.0).unwrap();
    let refined_row = store_after
        .list_assets(&ListFilter { tag: None })
        .unwrap()
        .into_iter()
        .find(|e| e.name == "refined")
        .unwrap();
    let refined_meta = store_after.asset_meta(&refined_row.hash).unwrap();
    assert_eq!(refined_meta.parent_hash.as_deref(), Some(p_hash.as_str()));
    assert_eq!(refined_meta.provider.as_deref(), Some("offline"));
    assert_eq!(refined_meta.prompt.as_deref(), Some("brighter"));
    assert!(refined_meta.spec_json.is_none());
}
