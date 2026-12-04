//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0008-prompt-asset-preview`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard};
use conjure_store::{ListFilter, Store};
use rune::{Env, Runtime};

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
        "conjure-app-prompt-asset-{}-{}-{label}",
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

fn runtime_for(root: &Path) -> Runtime<AppState> {
    Runtime::new(
        AppState::init_from(root),
        conjure_app::ui::view,
        (1280.0, 1100.0),
        Env::new(true, 1.0),
    )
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

fn sample_card(name: &str, w: u32, h: u32) -> StyleCard {
    StyleCard {
        id: name.to_string(),
        name: name.to_string(),
        palette: vec![
            PaletteColor {
                hex: "#0f380f".into(),
                name: "dark".into(),
            },
            PaletteColor {
                hex: "#306230".into(),
                name: "mid".into(),
            },
            PaletteColor {
                hex: "#8bac0f".into(),
                name: "light".into(),
            },
            PaletteColor {
                hex: "#9bbc0f".into(),
                name: "bright".into(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w, h },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#0f380f".into(),
            shading: Shading::Flat,
            proportions: "chibi".into(),
            era: "8-bit".into(),
            theme: "retro".into(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

#[test]
fn ac3_sprite_default_and_card_grid_sync() {
    let _guard = headless_lock();
    let root = temp_root("ac3");
    let store = Store::open(&root.0).unwrap();

    let gb = sample_card("gameboy-4color", 8, 8);
    let dungeon = sample_card("dungeon-16bit", 16, 16);
    let custom = sample_card("custom-24x32", 24, 32);
    let gb_hash = store.save_card(&gb).unwrap();
    let dungeon_hash = store.save_card(&dungeon).unwrap();
    let custom_hash = store.save_card(&custom).unwrap();

    let mut rt = runtime_for(&root.0);
    assert!(
        rt.state.r#gen.is_sprite,
        "fresh AppState must default to Sprite mode"
    );
    rt.frame(1.0 / 60.0);

    store_io::select_gen_card(&mut rt.state, &gb_hash);
    assert_eq!((rt.state.r#gen.sprite_w, rt.state.r#gen.sprite_h), (8, 8));
    assert_eq!((rt.state.r#gen.tile_w, rt.state.r#gen.tile_h), (8, 8));

    store_io::select_gen_card(&mut rt.state, &dungeon_hash);
    assert_eq!((rt.state.r#gen.sprite_w, rt.state.r#gen.sprite_h), (16, 16));
    assert_eq!((rt.state.r#gen.tile_w, rt.state.r#gen.tile_h), (16, 16));

    store_io::select_gen_card(&mut rt.state, &custom_hash);
    assert_eq!((rt.state.r#gen.sprite_w, rt.state.r#gen.sprite_h), (24, 32));
    assert_eq!((rt.state.r#gen.tile_w, rt.state.r#gen.tile_h), (24, 32));

    // Selecting via the UI chip also syncs dimensions.
    let gb_chip = format!("gen-card-{}", &gb_hash[..8]);
    tap(&mut rt, &gb_chip);
    assert_eq!((rt.state.r#gen.sprite_w, rt.state.r#gen.sprite_h), (8, 8));

    let custom_chip = format!("gen-card-{}", &custom_hash[..8]);
    tap(&mut rt, &custom_chip);
    assert_eq!((rt.state.r#gen.sprite_w, rt.state.r#gen.sprite_h), (24, 32));

    tap(&mut rt, "gen-w-plus");
    assert_eq!(rt.state.r#gen.sprite_w, 25);
}

#[test]
fn ac4_and_e2_prompt_auto_slugifies_export_safe_name_and_respects_custom_name() {
    let _guard = headless_lock();
    let root = temp_root("ac4");
    let export_dir = temp_root("ac4-export");
    let store = Store::open(&root.0).unwrap();
    let card_hash = store
        .save_card(&sample_card("gameboy-4color", 16, 16))
        .unwrap();

    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.provider = Provider::Offline;
    store_io::select_gen_card(&mut rt.state, &card_hash);
    rt.state.r#gen.set_prompt("Brass Mechanical Owl! (v2)");
    assert_eq!(rt.state.r#gen.name, "brass-mechanical-owl-v2");
    rt.frame(1.0 / 60.0);

    tap(&mut rt, "gen-run");
    assert!(rt.state.r#gen.pending.is_some());
    tap(&mut rt, "pending-asset-save");
    assert!(rt.state.r#gen.pending.is_none());

    store_io::export(&mut rt.state, &export_dir.0);
    assert!(
        rt.state
            .notice
            .as_deref()
            .is_some_and(|n| !n.contains("error")),
        "export should succeed; notice={:?}",
        rt.state.notice
    );
    assert!(export_dir.0.join("brass-mechanical-owl-v2.png").exists());
    assert!(export_dir.0.join("brass-mechanical-owl-v2.json").exists());

    // Punctuation-only prompt falls back to "asset".
    rt.state.r#gen.set_prompt("!!!");
    assert_eq!(rt.state.r#gen.name, "asset");

    // Long prompt truncates cleanly to <= 40 chars without trailing '-'.
    rt.state.r#gen.set_prompt(
        "an extraordinarily detailed ornate ancient brass mechanical clockwork owl with glowing eyes",
    );
    assert!(rt.state.r#gen.name.len() <= 40);
    assert!(!rt.state.r#gen.name.ends_with('-'));

    // Custom name locks against subsequent prompt edits.
    rt.state.r#gen.set_name("clockwork_owl");
    rt.state.r#gen.set_prompt("different prompt");
    assert_eq!(rt.state.r#gen.name, "clockwork_owl");

    // Clearing prompt while keeping custom name generates with request.prompt == None.
    rt.state.r#gen.set_prompt("");
    rt.state.r#gen.set_name("slime");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");
    let pending = rt
        .state
        .r#gen
        .pending
        .as_ref()
        .expect("pending asset should be generated");
    assert_eq!(pending.request.prompt, None);
    assert_eq!(pending.request.name, "slime");
}

#[test]
fn ac5_live_unsaved_preview_for_sprite_and_multitile_tileset() {
    let _guard = headless_lock();
    let root = temp_root("ac5");
    let store = Store::open(&root.0).unwrap();
    let card_hash = store
        .save_card(&sample_card("gameboy-4color", 16, 16))
        .unwrap();

    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.provider = Provider::Offline;
    store_io::select_gen_card(&mut rt.state, &card_hash);
    rt.state.r#gen.set_prompt("ancient brass key");
    rt.frame(1.0 / 60.0);

    tap(&mut rt, "gen-run");
    assert_eq!(
        store.list_assets(&ListFilter { tag: None }).unwrap().len(),
        0,
        "generating must not write to .conjure/"
    );
    assert!(has_element(&rt, "pending-asset-preview"));
    assert!(has_element(&rt, "preview"));
    assert!(
        element_text(&rt, "pending-asset-status").contains("unsaved preview"),
        "status was: {:?}",
        element_text(&rt, "pending-asset-status")
    );
    assert!(has_element(&rt, "swatches"));
    assert!(has_element(&rt, "pending-asset-save"));
    assert!(has_element(&rt, "pending-asset-discard"));

    assert_eq!(rt.state.zoom, 1);
    tap(&mut rt, "zoom-in");
    assert_eq!(rt.state.zoom, 2);
    assert_eq!(
        rt.state
            .r#gen
            .pending_preview
            .as_ref()
            .expect("pending preview")
            .zoom,
        2
    );

    // Toggle to tileset with count = 3 and generate.
    tap(&mut rt, "gen-kind");
    assert!(!rt.state.r#gen.is_sprite);
    rt.state.r#gen.tile_count = 3;
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");

    assert!(has_element(&rt, "pending-tiles"));
    assert!(has_element(&rt, "pending-tile-0"));
    assert!(has_element(&rt, "pending-tile-1"));
    assert!(has_element(&rt, "pending-tile-2"));

    let pixels_0 = rt.state.r#gen.pending.as_ref().unwrap().assets[0]
        .pixels
        .clone();

    tap(&mut rt, "pending-tile-1");
    assert_eq!(rt.state.r#gen.pending_tile, 1);
    let pixels_1 = rt.state.r#gen.pending.as_ref().unwrap().assets[1]
        .pixels
        .clone();

    tap(&mut rt, "pending-tile-2");
    assert_eq!(rt.state.r#gen.pending_tile, 2);
    let pixels_2 = rt.state.r#gen.pending.as_ref().unwrap().assets[2]
        .pixels
        .clone();

    assert!(pixels_0 != pixels_1 || pixels_1 != pixels_2);
}

#[test]
fn ac6_and_e5_save_discard_regenerate_and_project_switch_isolation() {
    let _guard = headless_lock();
    let root_a = temp_root("ac6-a");
    let root_b = temp_root("ac6-b");
    let store_a = Store::open(&root_a.0).unwrap();
    let store_b = Store::open(&root_b.0).unwrap();
    let card_hash = store_a
        .save_card(&sample_card("gameboy-4color", 16, 16))
        .unwrap();

    let mut rt = runtime_for(&root_a.0);
    rt.state.r#gen.provider = Provider::Offline;
    store_io::select_gen_card(&mut rt.state, &card_hash);
    rt.state.r#gen.set_prompt("first sprite");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");

    // Regenerating replaces pending without writing prior asset to .conjure/.
    rt.state.r#gen.set_prompt("second sprite");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");
    assert_eq!(
        store_a
            .list_assets(&ListFilter { tag: None })
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        rt.state.r#gen.pending.as_ref().unwrap().request.name,
        "second-sprite"
    );

    // Discarding writes 0 assets and restores saved card inspector.
    tap(&mut rt, "pending-asset-discard");
    assert_eq!(
        store_a
            .list_assets(&ListFilter { tag: None })
            .unwrap()
            .len(),
        0
    );
    assert!(rt.state.r#gen.pending.is_none());
    assert!(has_element(&rt, "card-inspector"));

    // Generating again and saving writes to .conjure/, refreshes Library, selects first saved asset.
    tap(&mut rt, "gen-run");
    tap(&mut rt, "pending-asset-save");
    assert_eq!(
        store_a
            .list_assets(&ListFilter { tag: None })
            .unwrap()
            .len(),
        1
    );
    assert!(rt.state.r#gen.pending.is_none());
    assert!(!rt.state.selection.is_empty());
    assert!(rt.state.preview.is_some());
    assert!(has_element(&rt, "export-strip"));

    // Stage a pending preview in Project A, then open Project B.
    rt.state.r#gen.set_prompt("unsaved in project a");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");
    assert!(rt.state.r#gen.pending.is_some());

    store_io::open_project(&mut rt.state, &root_b.0);
    assert!(rt.state.r#gen.pending.is_none());
    assert!(rt.state.r#gen.pending_preview.is_none());
    assert_eq!(
        store_b
            .list_assets(&ListFilter { tag: None })
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn ac7_and_e1_offline_prompt_determinism_and_blank_input_guard() {
    let _guard = headless_lock();
    let root = temp_root("ac7");
    let store = Store::open(&root.0).unwrap();
    let card_hash = store
        .save_card(&sample_card("gameboy-4color", 16, 16))
        .unwrap();

    let mut rt = runtime_for(&root.0);
    rt.state.r#gen.provider = Provider::Offline;
    store_io::select_gen_card(&mut rt.state, &card_hash);
    rt.state.r#gen.set_prompt("");
    rt.state.r#gen.set_name("");
    rt.frame(1.0 / 60.0);

    tap(&mut rt, "gen-run");
    assert_eq!(
        rt.state.notice.as_deref(),
        Some("asset prompt or name is required")
    );
    assert!(rt.state.r#gen.pending.is_none());

    // Offline prompt determinism with custom name "weapon".
    rt.state.r#gen.set_name("weapon");
    rt.state.r#gen.set_prompt("iron sword");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");
    assert!(
        element_text(&rt, "pending-asset-fallback").contains("placeholder fallback"),
        "fallback banner was: {:?}",
        element_text(&rt, "pending-asset-fallback")
    );
    let pixels_sword = rt.state.r#gen.pending.as_ref().unwrap().assets[0]
        .pixels
        .clone();

    rt.state.r#gen.set_prompt("wooden shield");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");
    let pixels_shield = rt.state.r#gen.pending.as_ref().unwrap().assets[0]
        .pixels
        .clone();
    assert_ne!(pixels_sword, pixels_shield);

    rt.state.r#gen.set_prompt("iron sword");
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "gen-run");
    let pixels_sword_2 = rt.state.r#gen.pending.as_ref().unwrap().assets[0]
        .pixels
        .clone();
    assert_eq!(pixels_sword, pixels_sword_2);
}
