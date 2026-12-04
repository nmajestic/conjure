use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use conjure_core::Pivot;
use conjure_core::asset::Asset;
use conjure_core::spec::{AssetKind, AssetRequest};
use conjure_core::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard};
use conjure_store::{ListFilter, Store};
use rusqlite::Connection;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "conjure_pivot_store_test_{prefix}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample_card(id: &str) -> StyleCard {
    StyleCard {
        id: id.to_string(),
        name: id.to_string(),
        palette: vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#000000".to_string(),
            },
            PaletteColor {
                name: "red".to_string(),
                hex: "#FF0000".to_string(),
            },
            PaletteColor {
                name: "green".to_string(),
                hex: "#00FF00".to_string(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w: 8, h: 8 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#000000".to_string(),
            shading: Shading::Flat,
            proportions: "chibi".to_string(),
            era: "16-bit".to_string(),
            theme: "fantasy".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn sample_asset_8x8(card_id: &str, fill: u8) -> Asset {
    Asset {
        style_card_id: card_id.to_string(),
        width: 8,
        height: 8,
        pixels: vec![fill; 64],
    }
}

#[test]
fn ac1_store_set_get_clear_pivot_preserves_hash_and_populates_asset_meta() {
    let dir = TempDir::new("ac1");
    let store = Store::create(dir.path()).expect("create store");
    let card = sample_card("pivot-ac1");
    store.save_card(&card).expect("save card");

    let req1 = AssetRequest {
        name: "hero".to_string(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card.clone(),
    };
    let req2 = AssetRequest {
        name: "slime".to_string(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card.clone(),
    };

    let a1 = sample_asset_8x8(&card.id, 1);
    let a2 = sample_asset_8x8(&card.id, 2);

    let h1 = store
        .save_assets(&req1, std::slice::from_ref(&a1))
        .expect("save asset 1")
        .remove(0);
    let h2 = store
        .save_assets(&req2, std::slice::from_ref(&a2))
        .expect("save asset 2")
        .remove(0);
    assert_ne!(h1, h2);

    assert_eq!(store.get_pivot(&h1).expect("get_pivot h1"), None);
    let meta_initial = store.asset_meta(&h1).expect("asset_meta h1");
    assert_eq!(meta_initial.pivot, None);
    let meta_json = serde_json::to_string(&meta_initial).expect("serialize AssetMeta");
    assert!(
        !meta_json.contains("\"pivot\""),
        "expected serialized AssetMeta to omit pivot when None, got: {meta_json}"
    );

    let pivot = Pivot { x: 4, y: 8 };
    store.set_pivot(&h1, pivot).expect("set_pivot h1");

    let loaded_a1 = store.load_asset(&h1).expect("load_asset h1");
    assert_eq!(loaded_a1.pixels, a1.pixels);
    assert_eq!(
        store.get_pivot(&h1).expect("get_pivot after set"),
        Some(pivot)
    );

    let pivots = store
        .get_pivots(&[h1.clone(), h2.clone()])
        .expect("get_pivots");
    assert_eq!(pivots.len(), 1);
    assert_eq!(pivots.get(&h1), Some(&pivot));
    assert_eq!(pivots.get(&h2), None);

    let meta_after = store.asset_meta(&h1).expect("asset_meta after set");
    assert_eq!(meta_after.pivot, Some(pivot));

    assert!(
        store.set_pivot(&h1, Pivot { x: 9, y: 0 }).is_err(),
        "out-of-bounds pivot should fail"
    );
    assert!(
        store
            .set_pivot("00000000000000000000000000000000", Pivot { x: 0, y: 0 })
            .is_err(),
        "missing hash should fail"
    );
    assert_eq!(
        store
            .get_pivot(&h1)
            .expect("get_pivot unchanged after error"),
        Some(pivot)
    );

    store.clear_pivot(&h1).expect("clear_pivot h1");
    assert_eq!(store.get_pivot(&h1).expect("get_pivot after clear"), None);
    assert_eq!(
        store.asset_meta(&h1).expect("asset_meta after clear").pivot,
        None
    );

    store.delete_asset(&h1).expect("delete_asset h1");
}

#[test]
fn e7_pre_0017_store_migrates_idempotently_with_default_pivots() {
    let dir = TempDir::new("e7");
    let card = sample_card("pre-0017-card");
    let sprite = sample_asset_8x8(&card.id, 1);
    let mut anim_frame_1 = sample_asset_8x8(&card.id, 1);
    for (i, px) in anim_frame_1.pixels.iter_mut().enumerate() {
        *px = if i % 2 == 0 { 1 } else { 2 };
    }
    let anim_frames = vec![sample_asset_8x8(&card.id, 2), anim_frame_1];

    let sprite_req = AssetRequest {
        name: "hero".to_string(),
        prompt: Some("pixel hero".to_string()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card.clone(),
    };
    let anim_req = AssetRequest {
        name: "hero_walk".to_string(),
        prompt: Some("walking hero".to_string()),
        kind: AssetKind::Animation {
            size: Dimensions { w: 8, h: 8 },
            frames: 2,
            fps: 8,
            looping: true,
        },
        style_card: card.clone(),
    };

    let (card_hash, sprite_hash, anim_hashes) = {
        let store = Store::create(dir.path()).expect("create store");
        let card_hash = store.save_card(&card).expect("save card");
        let sprite_hash = store
            .save_assets_with_provenance(
                &sprite_req,
                std::slice::from_ref(&sprite),
                &conjure_store::Provenance {
                    prompt: Some("pixel hero".into()),
                    ..Default::default()
                },
            )
            .expect("save sprite")
            .remove(0);
        let anim_hashes = store
            .save_assets(&anim_req, &anim_frames)
            .expect("save animation");
        store.tag(&sprite_hash, "hero").expect("tag sprite");
        store
            .set_add("starter-pack", std::slice::from_ref(&sprite_hash))
            .expect("add to set");
        (card_hash, sprite_hash, anim_hashes)
    };

    let db_path = dir.path().join(".conjure").join("conjure.sqlite");
    {
        let conn = Connection::open(&db_path).expect("open raw sqlite");
        conn.execute("DROP TABLE IF EXISTS asset_pivots", [])
            .expect("drop asset_pivots");
    }

    for _ in 0..2 {
        let store = Store::open(dir.path()).expect("reopen store");
        let loaded_card = store.load_card(&card_hash).expect("load card");
        assert_eq!(loaded_card.id, card.id);

        let listed = store
            .list_assets(&ListFilter { tag: None })
            .expect("list assets");
        assert_eq!(listed.len(), 3);

        let loaded_sprite = store.load_asset(&sprite_hash).expect("load sprite");
        assert_eq!(loaded_sprite, sprite);

        let anim_meta = store
            .animation_meta(&anim_hashes[0])
            .expect("animation_meta");
        assert!(anim_meta.is_some());

        let tagged = store
            .list_assets(&ListFilter {
                tag: Some("hero".to_string()),
            })
            .expect("list tagged");
        assert_eq!(tagged.len(), 1);
        assert_eq!(tagged[0].hash, sprite_hash);

        let set_assets = store
            .list_set_assets("starter-pack", None)
            .expect("list set assets");
        assert_eq!(set_assets.len(), 1);
        assert_eq!(set_assets[0].hash, sprite_hash);

        let meta = store.asset_meta(&sprite_hash).expect("asset_meta");
        assert_eq!(meta.prompt.as_deref(), Some("pixel hero"));
        assert_eq!(meta.pivot, None);
        assert_eq!(store.get_pivot(&sprite_hash).expect("get_pivot"), None);
    }

    let store = Store::open(dir.path()).expect("open store for set_pivot");
    let pivot = Pivot { x: 4, y: 8 };
    store
        .set_pivot(&sprite_hash, pivot)
        .expect("set_pivot after migration");
    assert_eq!(
        store.get_pivot(&sprite_hash).expect("get_pivot after set"),
        Some(pivot)
    );
}
