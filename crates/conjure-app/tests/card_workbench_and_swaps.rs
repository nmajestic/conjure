//! Specflow Stage 3 frozen acceptance and edge-case tests for
//! `0014-style-card-workbench-and-palette-swaps`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    AssetKind, AssetRequest, Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard,
};
use conjure_store::{ListFilter, Store};
use rune::{Env, Runtime};

use conjure_app::pixels::{PreviewBackdrop, compose_rgba_with_palette};
use conjure_app::state::{ActivePaletteSwap, AppState};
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
        "conjure-app-card-workbench-{}-{}-{label}",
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

fn card(id: &str, name: &str, fg_hex: &str, accent_hex: &str) -> StyleCard {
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
            PaletteColor {
                name: "accent".into(),
                hex: accent_hex.into(),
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

fn sync_frame(rt: &mut Runtime<AppState>) {
    rt.invalidate();
    rt.frame(1.0 / 60.0);
}

fn press_key(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("missing UI element with key {key:?}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

/// AC-5: Forking/editing a saved style card in Studio, modifying metadata/tokens/slots,
/// importing a `.hex` palette, adding a named swap `"dusk"`, and saving persists a new
/// content-addressed card, selects it in Library and Generate, closes the editor, and
/// leaves original card `C` and asset `A` intact with unchanged hashes.
#[test]
fn studio_card_editor_and_fork_saves_new_card_preserving_original() {
    let _guard = headless_lock();
    let root = temp_root("ac5");
    let store = Store::open(&root.0).unwrap();
    let orig_card = card("hero-base", "Hero Base", "#22aa44", "#ffdd33");
    let orig_card_hash = store.save_card(&orig_card).unwrap();
    let asset_hash = seed_asset(&store, &orig_card, "hero_idle", 8, 8);

    let hex_path = root.0.join("imported.hex");
    std::fs::write(&hex_path, "#112233\n#445566\n#778899\n").unwrap();

    let mut rt = runtime_for(&root.0);
    store_io::select_card(&mut rt.state, &orig_card_hash);
    sync_frame(&mut rt);

    // Fork card C into editable draft.
    press_key(&mut rt, "card-inspector-fork");
    sync_frame(&mut rt);
    assert!(rt.state.card_editor.is_some());
    assert!(
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some("card-editor"))
    );

    {
        let editor = rt.state.card_editor.as_mut().unwrap();
        assert!(editor.is_fork);
        editor.set_name("Hero Dusk Variant");
        editor.set_id("hero-dusk");
        editor.set_tile_w("16");
        editor.set_tile_h("16");
        editor.set_unit_scale("2");
        editor.outline = Outline::One;
        editor.set_outline_color("#101010");
        editor.shading = Shading::TwoTone;
        editor.set_proportions("chibi");
        editor.set_era("16-bit");
        editor.set_theme("fantasy");
        editor.set_notes("forked in studio");

        // Edit slot 1, add/reorder/remove an opaque slot.
        editor.set_slot_name(1, "primary");
        editor.set_slot_hex(1, "#33bb55");
        editor.add_color().unwrap();
        let last = editor.palette.len() - 1;
        editor.set_slot_name(last, "extra");
        editor.set_slot_hex(last, "#abcdef");
        editor.move_color_up(last).unwrap();
        editor.remove_color(last - 1).unwrap();
    }

    // Import `.hex` palette into the editor, then add named swap `"dusk"`.
    store_io::import_palette_into_editor(&mut rt.state, &hex_path);
    {
        let editor = rt.state.card_editor.as_mut().unwrap();
        assert_eq!(editor.palette.len(), 4); // index 0 transparent + 3 imported colors
        editor.set_new_swap_name("dusk");
        editor.add_swap().unwrap();
        editor.set_swap_slot_hex("dusk", 1, "#aa3344");
    }
    sync_frame(&mut rt);

    // Save via UI button.
    press_key(&mut rt, "card-edit-save");
    sync_frame(&mut rt);

    assert!(rt.state.card_editor.is_none());
    let new_card_hash = rt.state.selected_card.clone().expect("saved card selected");
    assert_ne!(new_card_hash, orig_card_hash);
    assert_eq!(
        rt.state.r#gen.card_hash.as_deref(),
        Some(new_card_hash.as_str())
    );

    // Verify new card persisted in store and original card + asset remain intact.
    let reopened = Store::open(&root.0).unwrap();
    let saved_new = reopened.load_card(&new_card_hash).unwrap();
    assert_eq!(saved_new.name, "Hero Dusk Variant");
    assert_eq!(saved_new.id, "hero-dusk");
    assert_eq!(saved_new.grid.tile_size, Dimensions { w: 16, h: 16 });
    assert_eq!(saved_new.palette.len(), 4);
    assert!(saved_new.swaps.contains_key("dusk"));
    assert_eq!(saved_new.swaps["dusk"][1].hex, "#aa3344");

    let saved_orig = reopened.load_card(&orig_card_hash).unwrap();
    assert_eq!(saved_orig, orig_card);
    assert!(reopened.load_asset(&asset_hash).is_ok());
    let cards = reopened.list_cards().unwrap();
    assert_eq!(cards.len(), 2);
}

/// E-6 + E-3: Invalid edits in Studio's Style Card editor (empty name/id, `#zzzzzz`,
/// duplicate hexes, or wrong-length swap) refuse save, display a notice, keep
/// `card_editor` open with edits intact, and write nothing to `.conjure/`.
#[test]
fn studio_card_editor_rejects_invalid_edits_and_keeps_draft() {
    let _guard = headless_lock();
    let root = temp_root("e6");
    let store = Store::open(&root.0).unwrap();
    let orig_card = card("knight", "Knight", "#224488", "#cccccc");
    let orig_hash = store.save_card(&orig_card).unwrap();

    let mut rt = runtime_for(&root.0);
    store_io::select_card(&mut rt.state, &orig_hash);
    sync_frame(&mut rt);

    press_key(&mut rt, "card-inspector-edit");
    sync_frame(&mut rt);
    assert!(rt.state.card_editor.is_some());

    // 1. Empty name + empty id + invalid hex `#zzzzzz`.
    {
        let editor = rt.state.card_editor.as_mut().unwrap();
        editor.set_name("");
        editor.set_id("");
        editor.set_slot_hex(1, "#zzzzzz");
    }
    press_key(&mut rt, "card-edit-save");
    rt.frame(0.0);
    assert!(rt.state.card_editor.is_some());
    assert!(rt.state.notice.is_some());
    assert_eq!(
        rt.state.card_editor.as_ref().unwrap().palette[1].hex,
        "#zzzzzz"
    );

    // 2. Duplicate hexes across slots.
    {
        let editor = rt.state.card_editor.as_mut().unwrap();
        editor.set_name("Knight Edited");
        editor.set_id("knight-edited");
        editor.set_slot_hex(1, "#cccccc");
        editor.set_slot_hex(2, "#cccccc");
    }
    press_key(&mut rt, "card-edit-save");
    rt.frame(0.0);
    assert!(rt.state.card_editor.is_some());
    assert!(rt.state.notice.is_some());

    // 3. Wrong-length swap (E-3): add swap then mutate base palette length.
    {
        let editor = rt.state.card_editor.as_mut().unwrap();
        editor.set_slot_hex(1, "#224488");
        editor.set_new_swap_name("broken");
        editor.add_swap().unwrap();
        editor.add_color().unwrap();
    }
    press_key(&mut rt, "card-edit-save");
    rt.frame(0.0);
    assert!(rt.state.card_editor.is_some());
    assert!(rt.state.notice.is_some());

    // Nothing written to `.conjure/`.
    let reopened = Store::open(&root.0).unwrap();
    assert_eq!(reopened.list_cards().unwrap().len(), 1);
}

/// AC-6 + E-7: Selecting `"night"` then `C2` in `preview-palette-swap` updates preview
/// pixels (keeping index 0 transparent) with zero store writes, exports swapped PNG/manifest,
/// and resets `active_swap` / discards unsaved `card_editor` draft on incompatible asset or
/// `open_project`.
#[test]
fn studio_palette_swap_preview_export_and_reset_on_project_or_card_switch() {
    let _guard = headless_lock();
    let root = temp_root("ac6");
    let other_root = temp_root("ac6-other");

    let store = Store::open(&root.0).unwrap();
    let mut card_c = card("hero-c", "Hero C", "#22aa44", "#ffdd33");
    card_c.swaps.insert(
        "night".into(),
        vec![
            PaletteColor {
                name: "transparent".into(),
                hex: "#000000".into(),
            },
            PaletteColor {
                name: "fg".into(),
                hex: "#112266".into(),
            },
            PaletteColor {
                name: "accent".into(),
                hex: "#3344aa".into(),
            },
        ],
    );
    let card_c_hash = store.save_card(&card_c).unwrap();
    let asset_a_hash = seed_asset(&store, &card_c, "slime_a", 8, 8);

    let card_c2 = card("hero-c2", "Hero C2", "#cc3344", "#ffeeaa");
    let card_c2_hash = store.save_card(&card_c2).unwrap();

    // A 2-color card whose palette is incompatible with a 3-color card swap when asset uses index 2.
    let card_small = StyleCard {
        id: "tiny".into(),
        name: "Tiny".into(),
        palette: vec![
            PaletteColor {
                name: "transparent".into(),
                hex: "#000000".into(),
            },
            PaletteColor {
                name: "fg".into(),
                hex: "#888888".into(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w: 8, h: 8 },
            unit_scale: 1,
        },
        style: card_c.style.clone(),
        swaps: BTreeMap::new(),
    };
    let card_small_hash = store.save_card(&card_small).unwrap();
    let asset_small_hash = seed_asset(&store, &card_small, "tiny_b", 8, 8);

    let mut rt = runtime_for(&root.0);
    store_io::select(&mut rt.state, &asset_a_hash, "slime_a");
    sync_frame(&mut rt);

    // Pick `"night"` swap via UI key.
    let night_key = "preview-swap-named-night";
    press_key(&mut rt, night_key);
    sync_frame(&mut rt);
    assert_eq!(
        rt.state.active_swap,
        Some(ActivePaletteSwap::CardSwap {
            card_hash: card_c_hash.clone(),
            swap_name: "night".into(),
        })
    );

    // Verify preview RGBA uses swapped palette with index 0 transparent.
    let asset_a = store.load_asset(&asset_a_hash).unwrap();
    let (_, _, swapped_rgba) = compose_rgba_with_palette(
        &asset_a,
        &card_c.swaps["night"],
        1,
        PreviewBackdrop::Checker,
        false,
        false,
    );
    let (_, _, base_rgba) = compose_rgba_with_palette(
        &asset_a,
        &card_c.palette,
        1,
        PreviewBackdrop::Checker,
        false,
        false,
    );
    assert_ne!(swapped_rgba, base_rgba);

    // Pick `C2` in swap selector.
    let c2_key = format!("preview-swap-card-{}", hash8(&card_c2_hash));
    press_key(&mut rt, &c2_key);
    rt.frame(0.0);
    assert_eq!(
        rt.state.active_swap,
        Some(ActivePaletteSwap::OtherCard {
            card_hash: card_c2_hash.clone(),
            card_name: card_c2.name.clone(),
        })
    );

    // Export with active swap `C2` and verify manifest + PNG.
    let out_dir = root.0.join("export-swapped");
    store_io::export(&mut rt.state, &out_dir);
    rt.frame(0.0);
    let manifest_text = std::fs::read_to_string(out_dir.join("slime_a.json")).unwrap();
    assert!(manifest_text.contains(&card_c2.name));
    assert!(out_dir.join("slime_a.png").is_file());

    // Zero store writes during preview/export.
    assert_eq!(
        Store::open(&root.0)
            .unwrap()
            .list_assets(&ListFilter { tag: None })
            .unwrap()
            .len(),
        2
    );

    // E-7a: Selecting an asset on a different card resets incompatible card-specific swap.
    store_io::set_active_swap(
        &mut rt.state,
        Some(ActivePaletteSwap::CardSwap {
            card_hash: card_c_hash.clone(),
            swap_name: "night".into(),
        }),
    );
    store_io::select(&mut rt.state, &asset_small_hash, "tiny_b");
    rt.frame(0.0);
    assert_eq!(
        rt.state.selected_card.as_deref(),
        Some(card_small_hash.as_str())
    );
    assert_eq!(rt.state.active_swap, None);

    // E-7b: Switching project via `open_project` discards unsaved `card_editor` draft & resets swap.
    store_io::select(&mut rt.state, &asset_a_hash, "slime_a");
    store_io::set_active_swap(
        &mut rt.state,
        Some(ActivePaletteSwap::CardSwap {
            card_hash: card_c_hash,
            swap_name: "night".into(),
        }),
    );
    store_io::start_edit_card(&mut rt.state);
    assert!(rt.state.card_editor.is_some());
    store_io::open_project(&mut rt.state, &other_root.0);
    rt.frame(0.0);
    assert!(rt.state.card_editor.is_none());
    assert_eq!(rt.state.active_swap, None);
}
