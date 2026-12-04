//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0017-engine-exports-extrusion-and-pivots` (AC-7, E-6).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    AssetKind, AssetRequest, Dimensions, Grid, Outline, PaletteColor, Pivot, PivotPreset, Shading,
    Style, StyleCard,
};
use conjure_export::{ExportBundleOpts, ExportFormat, SheetLayout, export_bundle};
use conjure_store::Store;
use rune::{Env, Runtime};

use conjure_app::state::AppState;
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
        "conjure-app-pivots-exports-{}-{}-{label}",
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

fn sample_card(id: &str, name: &str) -> StyleCard {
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
        swaps: BTreeMap::new(),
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

/// AC-7: Given a saved asset selected in Studio, when the user sets its pivot
/// via presets or X/Y steppers and exports using Studio's Format, Extrude, and
/// Padding controls, then the pivot persists in `.conjure/` across project
/// reload without changing pixels or hash, and Studio writes the exact same
/// output files as `conjure export`.
#[test]
fn ac7_studio_pivot_controls_persist_and_export_formats_match_cli() {
    let _guard = headless_lock();
    let root = temp_root("ac7");
    let store = Store::open(&root.0).unwrap();
    let card = sample_card("card-ac7", "ac7-style");
    let card_hash = store.save_card(&card).unwrap();
    let hash0 = seed_sprite(&store, &card, "hero-idle", 8, 8);
    let _hash1 = seed_sprite(&store, &card, "hero-walk", 8, 8);

    let orig_asset = store.load_asset(&hash0).unwrap();
    let orig_pixels = orig_asset.pixels.clone();
    assert_eq!(store.get_pivot(&hash0).unwrap(), None);

    let mut rt = runtime_for(&root.0);
    store_io::select_card(&mut rt.state, &card_hash);
    store_io::select(&mut rt.state, &hash0, "hero-idle");
    rt.frame(0.0);

    // Tap Bottom-Center (4, 8) then step X down -> (3, 8) and Y down -> (3, 7).
    tap(&mut rt, "pivot-bottom-center");
    assert_eq!(rt.state.selected_pivot, Some(Pivot { x: 4, y: 8 }));

    tap(&mut rt, "pivot-x-down");
    tap(&mut rt, "pivot-y-down");
    let expected_pivot = Pivot { x: 3, y: 7 };
    assert_eq!(rt.state.selected_pivot, Some(expected_pivot));

    // Verify store persisted the exact pivot without changing asset hash or pixels.
    let reloaded_asset = store.load_asset(&hash0).unwrap();
    assert_eq!(store.get_pivot(&hash0).unwrap(), Some(expected_pivot));
    assert_eq!(reloaded_asset.pixels, orig_pixels);

    // Reload AppState from disk and select the asset; saved pivot must be restored.
    let mut reloaded_state = AppState::init_from(&root.0);
    store_io::select_card(&mut reloaded_state, &card_hash);
    store_io::select(&mut reloaded_state, &hash0, "hero-idle");
    assert_eq!(reloaded_state.selected_pivot, Some(expected_pivot));

    // Configure Godot format, extrude = 1, padding = 1 via Studio UI taps.
    tap(&mut rt, "export-format-godot");
    tap(&mut rt, "export-extrude-up");
    tap(&mut rt, "export-padding-up");
    assert_eq!(rt.state.export.format, ExportFormat::Godot);
    assert_eq!(rt.state.export.extrude, 1);
    assert_eq!(rt.state.export.padding, 1);

    let out_dir = root.0.join("out-godot");
    store_io::export(&mut rt.state, &out_dir);

    // Build expected bundle via conjure_export::export_bundle for comparison.
    let assets: Vec<_> = rt
        .state
        .selection
        .iter()
        .map(|(h, _)| store.load_asset(h).unwrap())
        .collect();
    let names: Vec<_> = rt.state.selection.iter().map(|(_, n)| n.clone()).collect();
    let pivots: Vec<_> = rt
        .state
        .selection
        .iter()
        .map(|(h, _)| store.get_pivot(h).unwrap().unwrap_or_default())
        .collect();
    let scale = rt.state.export.scale;

    let expected_godot = export_bundle(
        &card,
        &assets,
        &names,
        &ExportBundleOpts {
            layout: SheetLayout::StripHorizontal,
            scale,
            extrude: 1,
            padding: 1,
            format: ExportFormat::Godot,
            swap: None,
            animation: None,
            pivots: Some(&pivots),
            card_hash: Some(&card_hash),
        },
    )
    .unwrap();

    assert_eq!(
        std::fs::read(out_dir.join(&expected_godot.png_name)).unwrap(),
        expected_godot.png
    );
    for file in &expected_godot.files {
        assert_eq!(
            std::fs::read_to_string(out_dir.join(&file.name)).unwrap(),
            file.content,
            "Godot sidecar {} should match export_bundle byte-for-byte",
            file.name
        );
    }

    // Verify Aseprite and Unity format taps write their exact sidecar files.
    tap(&mut rt, "export-format-aseprite");
    assert_eq!(rt.state.export.format, ExportFormat::Aseprite);
    let out_aseprite = root.0.join("out-aseprite");
    store_io::export(&mut rt.state, &out_aseprite);
    let expected_aseprite = export_bundle(
        &card,
        &assets,
        &names,
        &ExportBundleOpts {
            layout: SheetLayout::StripHorizontal,
            scale,
            extrude: 1,
            padding: 1,
            format: ExportFormat::Aseprite,
            swap: None,
            animation: None,
            pivots: Some(&pivots),
            card_hash: Some(&card_hash),
        },
    )
    .unwrap();
    for file in &expected_aseprite.files {
        assert_eq!(
            std::fs::read_to_string(out_aseprite.join(&file.name)).unwrap(),
            file.content,
            "Aseprite sidecar {} should match export_bundle byte-for-byte",
            file.name
        );
    }

    tap(&mut rt, "export-format-unity");
    assert_eq!(rt.state.export.format, ExportFormat::Unity);
    let out_unity = root.0.join("out-unity");
    store_io::export(&mut rt.state, &out_unity);
    let expected_unity = export_bundle(
        &card,
        &assets,
        &names,
        &ExportBundleOpts {
            layout: SheetLayout::StripHorizontal,
            scale,
            extrude: 1,
            padding: 1,
            format: ExportFormat::Unity,
            swap: None,
            animation: None,
            pivots: Some(&pivots),
            card_hash: Some(&card_hash),
        },
    )
    .unwrap();
    for file in &expected_unity.files {
        assert_eq!(
            std::fs::read_to_string(out_unity.join(&file.name)).unwrap(),
            file.content,
            "Unity sidecar {} should match export_bundle byte-for-byte",
            file.name
        );
    }
}

/// E-6: Studio pivot controls on an unsaved pending preview are hidden/disabled
/// with zero store writes, and switching projects via `open_project` clears
/// selection and export state cleanly without cross-project bleed.
#[test]
fn e6_studio_hides_pivots_on_unsaved_preview_and_resets_cleanly_on_project_switch() {
    let _guard = headless_lock();
    let root1 = temp_root("e6-p1");
    let root2 = temp_root("e6-p2");

    let store1 = Store::open(&root1.0).unwrap();
    let card1 = sample_card("card-e6", "e6-style");
    let card1_hash = store1.save_card(&card1).unwrap();
    let hash1 = seed_sprite(&store1, &card1, "e6-sprite", 8, 8);

    let mut rt = runtime_for(&root1.0);

    // Stage an unsaved offline preview.
    store_io::select_card(&mut rt.state, &card1_hash);
    store_io::select(&mut rt.state, &hash1, "e6-sprite");
    let staged_preview = rt.state.preview.take().unwrap();
    rt.state.r#gen.pending_preview = Some(staged_preview);
    assert!(rt.state.r#gen.pending_preview.is_some());
    rt.frame(0.0);

    // Pivot widgets must NOT be rendered on an unsaved preview.
    assert!(
        rt.find("pivot-bottom-center").is_none(),
        "pivot-bottom-center should be hidden on unsaved preview"
    );
    assert!(
        rt.find("pivot-x-up").is_none(),
        "pivot-x-up should be hidden on unsaved preview"
    );

    // Calling set_selected_pivot_preset on an unsaved preview is a safe no-op with zero store writes.
    store_io::set_selected_pivot_preset(&mut rt.state, PivotPreset::BottomCenter);
    assert_eq!(store1.get_pivot(&hash1).unwrap(), None);

    // Clear pending preview, select the saved asset, and mutate export state.
    rt.state.r#gen.pending_preview = None;
    store_io::select_card(&mut rt.state, &card1_hash);
    store_io::select(&mut rt.state, &hash1, "e6-sprite");
    rt.state.export.format = ExportFormat::Godot;
    rt.state.export.extrude = 2;
    rt.state.export.padding = 3;
    rt.state.export.message = Some("exported".into());

    // Switch to a second fresh project directory.
    store_io::open_project(&mut rt.state, &root2.0);
    assert_eq!(rt.state.selected_pivot, None);
    assert_eq!(rt.state.export.format, ExportFormat::Conjure);
    assert_eq!(rt.state.export.extrude, 0);
    assert_eq!(rt.state.export.padding, 0);
    assert_eq!(rt.state.export.message, None);
}
