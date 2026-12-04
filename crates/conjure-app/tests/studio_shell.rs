//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0002-studio-shell-and-controls`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style};
use conjure_core::{Asset, AssetKind, AssetRequest, StyleCard};
use conjure_store::Store;
use rune::{Env, FileDialogKind, Runtime};

use conjure_app::pixels::{self, CHECKER_DARK, CHECKER_LIGHT};
use conjure_app::state::{AppState, Generated, RunState, Screen};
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
        "conjure-app-studio-shell-{}-{}-{label}",
        std::process::id(),
        nonce()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    TempRoot(dir)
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

fn seed_asset(store: &Store, style_card: &StyleCard, name: &str, w: u32, h: u32) -> Vec<String> {
    let request = AssetRequest {
        name: name.into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w, h },
        },
        style_card: style_card.clone(),
    };
    let assets = conjure_core::generate(&request, 42);
    store.save_assets(&request, &assets).unwrap()
}

fn hash8(hash: &str) -> &str {
    &hash[..hash.len().min(8)]
}

fn runtime_for(root: &Path) -> Runtime<AppState> {
    Runtime::new(
        AppState::init_from(root),
        conjure_app::ui::view,
        (1100.0, 760.0),
        Env::new(true, 1.0),
    )
}

fn tap(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("no element keyed {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
}

fn open_via_dialog(rt: &mut Runtime<AppState>, dir: &Path) {
    tap(rt, "open-project");
    let (kind, _) = rt
        .file_dialog()
        .expect("open-project should open a folder dialog");
    assert_eq!(kind, FileDialogKind::Folder);
    rt.resolve_file_dialog(Some(dir.to_path_buf())).unwrap();
    for _ in 0..6 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn ac1_open_existing_project_switches_root_loads_data_and_clears_stale_state() {
    let empty_dir = temp_root("ac1-empty");
    let proj_a = temp_root("ac1-proj-a");
    let proj_b = temp_root("ac1-proj-b");

    let store_a = Store::create(&proj_a.0).unwrap();
    let card_a = card("card-a", "Card A", "#ff0000");
    seed_asset(&store_a, &card_a, "alpha", 8, 8);

    let store_b = Store::create(&proj_b.0).unwrap();
    let card_b = card("card-b", "Card B", "#00ff00");
    seed_asset(&store_b, &card_b, "beta", 8, 8);

    // 1) From NoLibrary -> Project A
    let mut rt = runtime_for(&empty_dir.0);
    rt.frame(0.0);
    assert!(matches!(rt.state.screen, Screen::NoLibrary));

    open_via_dialog(&mut rt, &proj_a.0);
    assert!(matches!(rt.state.screen, Screen::Browse));
    assert_eq!(rt.state.root, proj_a.0);
    assert_eq!(rt.state.assets.len(), 1);
    assert_eq!(rt.state.assets[0].name, "alpha");
    assert!(
        rt.presented("project-path").is_some(),
        "project-path should be rendered"
    );

    // Select an asset and set stale export message in Project A
    let asset_key_a = format!("browse-asset-{}", hash8(&rt.state.assets[0].hash));
    tap(&mut rt, &asset_key_a);
    rt.state.export.message = Some("exported old.png".into());
    assert!(!rt.state.selection.is_empty());
    assert!(rt.state.preview.is_some());

    // 2) From Browse (Project A) -> Project B
    open_via_dialog(&mut rt, &proj_b.0);
    assert!(matches!(rt.state.screen, Screen::Browse));
    assert_eq!(rt.state.root, proj_b.0);
    assert_eq!(rt.state.assets.len(), 1);
    assert_eq!(rt.state.assets[0].name, "beta");
    assert!(rt.state.selection.is_empty());
    assert!(rt.state.preview.is_none());
    assert!(rt.state.export.message.is_none());
}

#[test]
fn ac2_open_empty_writable_folder_silently_creates_store_and_opens_studio() {
    let start_dir = temp_root("ac2-start");
    let target_dir = temp_root("ac2-target");
    assert!(!target_dir.0.join(".conjure").exists());

    let mut rt = runtime_for(&start_dir.0);
    rt.frame(0.0);
    assert!(matches!(rt.state.screen, Screen::NoLibrary));

    open_via_dialog(&mut rt, &target_dir.0);
    assert!(target_dir.0.join(".conjure/conjure.sqlite").exists());
    assert!(matches!(rt.state.screen, Screen::Browse));
    assert_eq!(rt.state.root, target_dir.0);
    assert!(rt.state.cards.is_empty());
    assert!(rt.state.assets.is_empty());
}

#[test]
fn ac3_switch_project_cancels_running_generation_and_clears_pending() {
    let proj_a = temp_root("ac3-proj-a");
    let proj_b = temp_root("ac3-proj-b");
    let store_a = Store::create(&proj_a.0).unwrap();
    let card_a = card("card-a", "Card A", "#ff0000");
    seed_asset(&store_a, &card_a, "alpha", 8, 8);
    Store::create(&proj_b.0).unwrap();

    let mut state = AppState::init_from(&proj_a.0);
    let (tx, rx) = std::sync::mpsc::channel();
    state.gen_tx = Some(tx);
    state.r#gen.state = RunState::Running;
    state.r#gen.run_id = 7;
    state.r#gen.events.push("step 1".into());
    state.r#gen.note = Some("running".into());
    let req = AssetRequest {
        name: "pending_sprite".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card_a.clone(),
    };
    let generated = conjure_core::generate(&req, 1);
    state.r#gen.pending = Some(Generated {
        request: req,
        assets: generated,
        used_fallback: false,
    });

    store_io::open_project(&mut state, &proj_b.0);

    assert_eq!(state.root, proj_b.0);
    assert_eq!(state.r#gen.state, RunState::Idle);
    assert!(state.r#gen.run_id > 7);
    assert!(state.r#gen.events.is_empty());
    assert!(state.r#gen.note.is_none());
    assert!(state.r#gen.pending.is_none());
    assert!(
        matches!(rx.try_recv(), Ok(conjure_app::r#gen::GenCommand::Cancel)),
        "switching projects must send Cancel to active generation"
    );
}

#[test]
fn ac4_three_pane_studio_layout_and_always_visible_global_notice() {
    let proj = temp_root("ac4-proj");
    let store = Store::create(&proj.0).unwrap();
    let c = card("card-a", "Card A", "#ff0000");
    seed_asset(&store, &c, "alpha", 8, 8);

    let mut rt = runtime_for(&proj.0);
    rt.frame(0.0);
    assert!(rt.state.selection.is_empty());

    let (lib, _) = rt.presented("library").expect("library pane should render");
    let (wb, _) = rt
        .presented("workbench")
        .expect("workbench pane should render");
    let (gen_pane, _) = rt.presented("gen").expect("gen pane should render");

    assert!(lib[2] > 0.0 && lib[3] > 0.0);
    assert!(wb[2] > 0.0 && wb[3] > 0.0);
    assert!(gen_pane[2] > 0.0 && gen_pane[3] > 0.0);
    assert!(
        lib[0] + lib[2] <= wb[0] + 1.0,
        "library ({}+{}) should be left of workbench ({})",
        lib[0],
        lib[2],
        wb[0]
    );
    assert!(
        wb[0] + wb[2] <= gen_pane[0] + 1.0,
        "workbench ({}+{}) should be left of gen ({})",
        wb[0],
        wb[2],
        gen_pane[0]
    );

    // Trigger validation error with 0 assets selected
    tap(&mut rt, "gen-run");
    assert!(
        rt.presented("app-notice").is_some(),
        "app-notice should render even with 0 assets selected"
    );
    assert!(
        !rt.state.notice.as_deref().unwrap_or("").is_empty(),
        "app-notice should contain validation error text"
    );
}

#[test]
fn ac5_selecting_card_filters_assets_and_syncs_generate_card() {
    let proj = temp_root("ac5-proj");
    let store = Store::create(&proj.0).unwrap();
    let card_a = card("card-a", "Card A", "#ff0000");
    let card_b = card("card-b", "Card B", "#00ff00");
    let hero_hashes = seed_asset(&store, &card_a, "hero", 8, 8);
    let slime_hashes = seed_asset(&store, &card_b, "slime", 8, 8);

    let mut rt = runtime_for(&proj.0);
    rt.frame(0.0);

    let card_a_row = rt
        .state
        .cards
        .iter()
        .find(|c| c.id == "card-a")
        .expect("card-a loaded")
        .hash
        .clone();
    let card_a_key = format!("browse-card-{}", hash8(&card_a_row));
    tap(&mut rt, &card_a_key);

    let hero_key = format!("browse-asset-{}", hash8(&hero_hashes[0]));
    let slime_key = format!("browse-asset-{}", hash8(&slime_hashes[0]));
    assert!(
        rt.presented(&hero_key).is_some(),
        "hero should be visible when Card A is selected"
    );
    assert!(
        rt.presented(&slime_key).is_none(),
        "slime should be hidden when Card A is selected"
    );
    assert_eq!(rt.state.r#gen.card_hash, Some(card_a_row));
}

#[test]
fn ac6_checkerboard_transparency_and_clamped_zoom() {
    let proj = temp_root("ac6-proj");
    let store = Store::create(&proj.0).unwrap();
    let c = card("card-a", "Card A", "#123456");
    let asset = Asset {
        style_card_id: c.id.clone(),
        width: 2,
        height: 2,
        pixels: vec![0, 0, 1, 0],
    };
    let request = AssetRequest {
        name: "checker".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 2, h: 2 },
        },
        style_card: c.clone(),
    };
    let hashes = store
        .save_assets(&request, std::slice::from_ref(&asset))
        .unwrap();

    let pal = pixels::palette_rgba(&c);
    assert_eq!(pal[0], [0, 0, 0, 0]);

    let rgba = pixels::compose_rgba(&asset, &c, 1).expect("compose_rgba should succeed");
    assert_eq!(rgba.len(), 2 * 2 * 4);
    assert_eq!(&rgba[0..4], &CHECKER_LIGHT);
    assert_eq!(&rgba[4..8], &CHECKER_DARK);
    assert_eq!(&rgba[8..12], &[0x12, 0x34, 0x56, 255]);
    assert_eq!(&rgba[12..16], &CHECKER_LIGHT);

    let mut rt = runtime_for(&proj.0);
    rt.frame(0.0);
    let asset_key = format!("browse-asset-{}", hash8(&hashes[0]));
    tap(&mut rt, &asset_key);

    assert_eq!(rt.state.zoom, 1);
    tap(&mut rt, "zoom-out");
    assert_eq!(rt.state.zoom, 1, "zoom-out at 1x should clamp at 1x");

    for _ in 0..5 {
        tap(&mut rt, "zoom-in");
    }
    assert_eq!(rt.state.zoom, 8, "zoom-in at 8x should clamp at 8x");
}

#[test]
fn ac7_independent_dimension_steppers_and_size_presets() {
    let proj = temp_root("ac7-proj");
    Store::create(&proj.0).unwrap();

    let mut rt = runtime_for(&proj.0);
    rt.frame(0.0);

    // Switch to sprite mode (default is tileset, or toggle gen-kind)
    if !rt.state.r#gen.is_sprite {
        tap(&mut rt, "gen-kind");
    }
    assert!(rt.state.r#gen.is_sprite);
    assert_eq!((rt.state.r#gen.sprite_w, rt.state.r#gen.sprite_h), (16, 16));

    tap(&mut rt, "gen-w-plus");
    tap(&mut rt, "gen-h-minus");
    assert_eq!((rt.state.r#gen.sprite_w, rt.state.r#gen.sprite_h), (17, 15));

    // Switch to tileset mode
    tap(&mut rt, "gen-kind");
    assert!(!rt.state.r#gen.is_sprite);
    assert_eq!(
        (
            rt.state.r#gen.tile_w,
            rt.state.r#gen.tile_h,
            rt.state.r#gen.tile_count
        ),
        (8, 8, 3)
    );

    tap(&mut rt, "gen-count-plus");
    assert_eq!(
        (
            rt.state.r#gen.tile_w,
            rt.state.r#gen.tile_h,
            rt.state.r#gen.tile_count
        ),
        (8, 8, 4)
    );

    tap(&mut rt, "gen-preset-16");
    assert_eq!(
        (
            rt.state.r#gen.tile_w,
            rt.state.r#gen.tile_h,
            rt.state.r#gen.tile_count
        ),
        (16, 16, 4)
    );
}

#[test]
fn e1_failed_project_open_preserves_current_project_and_shows_error_notice() {
    let proj = temp_root("e1-proj");
    let store = Store::create(&proj.0).unwrap();
    let c = card("card-a", "Card A", "#ff0000");
    seed_asset(&store, &c, "alpha", 8, 8);

    let file_dir = temp_root("e1-file");
    let regular_file = file_dir.0.join("not-a-dir.txt");
    std::fs::write(&regular_file, "hello").unwrap();

    let mut rt = runtime_for(&proj.0);
    rt.frame(0.0);
    let asset_key = format!("browse-asset-{}", hash8(&rt.state.assets[0].hash));
    tap(&mut rt, &asset_key);

    let prev_cards = rt.state.cards.len();
    let prev_assets = rt.state.assets.len();
    let prev_selection = rt.state.selection.clone();

    open_via_dialog(&mut rt, &regular_file);

    assert_eq!(rt.state.root, proj.0);
    assert!(matches!(rt.state.screen, Screen::Browse));
    assert_eq!(rt.state.cards.len(), prev_cards);
    assert_eq!(rt.state.assets.len(), prev_assets);
    assert_eq!(rt.state.selection, prev_selection);

    assert!(
        rt.presented("app-notice").is_some(),
        "app-notice should render on failed open"
    );
    let text = rt.state.notice.as_deref().unwrap_or("");
    assert!(
        text.starts_with("error: "),
        "expected 'error: ...' notice, got {text:?}"
    );
}

#[test]
fn e2_identical_pixels_under_two_names_render_distinct_selectable_rows() {
    let proj = temp_root("e2-proj");
    let store = Store::create(&proj.0).unwrap();
    let c = card("card-a", "Card A", "#ff0000");
    let identical = Asset {
        style_card_id: c.id.clone(),
        width: 4,
        height: 4,
        pixels: vec![1; 16],
    };
    let req_a = AssetRequest {
        name: "floor_a".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: c.clone(),
    };
    let req_b = AssetRequest {
        name: "floor_b".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: c.clone(),
    };
    let hashes_a = store
        .save_assets(&req_a, std::slice::from_ref(&identical))
        .unwrap();
    store
        .save_assets(&req_b, std::slice::from_ref(&identical))
        .unwrap();

    let mut rt = runtime_for(&proj.0);
    rt.frame(0.0);

    let key_0 = format!("browse-asset-{}", hash8(&hashes_a[0]));
    let key_1 = format!("browse-asset-{}-1", hash8(&hashes_a[0]));
    assert!(rt.presented(&key_0).is_some(), "first row should render");
    assert!(
        rt.presented(&key_1).is_some(),
        "second row with identical pixels should render with -1 suffix"
    );

    tap(&mut rt, &key_1);
    assert_eq!(rt.state.selection.len(), 1);
    assert_eq!(rt.state.selection[0].1, "floor_b");
}
