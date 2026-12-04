use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use conjure_core::MAX_ANIMATION_FRAMES;
use conjure_core::asset::Asset;
use conjure_core::spec::{AssetKind, AssetRequest};
use conjure_core::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard};
use conjure_core::verify::{DiagnosticCode, verify_animation};
use conjure_store::{ListFilter, Store};
use rusqlite::Connection;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "conjure_anim_store_test_{prefix}_{}_{}",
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
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "red".to_string(),
                hex: "#FF0000FF".to_string(),
            },
            PaletteColor {
                name: "green".to_string(),
                hex: "#00FF00FF".to_string(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w: 2, h: 2 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#000000FF".to_string(),
            shading: Shading::Flat,
            proportions: "chibi".to_string(),
            era: "16-bit".to_string(),
            theme: "fantasy".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn sample_asset(card_id: &str, width: u32, height: u32, pixels: Vec<u8>) -> Asset {
    Asset {
        style_card_id: card_id.to_string(),
        width,
        height,
        pixels,
    }
}

#[test]
fn invalid_animation_request_and_frame_mismatch_rejected_with_zero_writes() {
    let dir = TempDir::new("e1");
    let store = Store::create(dir.path()).expect("create store");
    let card = sample_card("anim-e1");
    store.save_card(&card).expect("save card");

    let size = Dimensions { w: 2, h: 2 };
    let two_frames = vec![
        sample_asset(&card.id, 2, 2, vec![1, 2, 1, 2]),
        sample_asset(&card.id, 2, 2, vec![2, 1, 2, 1]),
    ];

    let invalid_requests = [
        AssetRequest {
            name: "idle".to_string(),
            prompt: Some("idle".to_string()),
            kind: AssetKind::Animation {
                size,
                frames: 0,
                fps: 8,
                looping: true,
            },
            style_card: card.clone(),
        },
        AssetRequest {
            name: "idle".to_string(),
            prompt: Some("idle".to_string()),
            kind: AssetKind::Animation {
                size,
                frames: 4,
                fps: 0,
                looping: true,
            },
            style_card: card.clone(),
        },
        AssetRequest {
            name: "idle".to_string(),
            prompt: Some("idle".to_string()),
            kind: AssetKind::Animation {
                size,
                frames: MAX_ANIMATION_FRAMES + 1,
                fps: 8,
                looping: true,
            },
            style_card: card.clone(),
        },
    ];

    for req in &invalid_requests {
        let err = req
            .validate()
            .expect_err("invalid animation request must be rejected");
        assert!(!err.is_empty());
        assert!(
            store.save_assets(req, &two_frames).is_err(),
            "saving invalid animation request must fail"
        );
    }

    // Frame count mismatch in verifier
    let report = verify_animation(&card, size, 4, &two_frames);
    assert!(!report.passed);
    assert!(
        report
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::CountMismatch),
        "expected CountMismatch diagnostic, got: {:?}",
        report.errors
    );

    // Zero writes to store
    let listed = store
        .list_assets(&ListFilter { tag: None })
        .expect("list assets");
    assert!(listed.is_empty(), "expected zero assets written to store");
}

#[test]
fn pre_0016_store_migrates_idempotently_preserving_records_and_hashes() {
    let dir = TempDir::new("e7");
    let card = sample_card("pre-0016-card");
    let asset = sample_asset(&card.id, 2, 2, vec![1, 2, 2, 1]);
    let sprite_req = AssetRequest {
        name: "hero".to_string(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 2, h: 2 },
        },
        style_card: card.clone(),
    };

    let (card_hash, original_hash) = {
        let store = Store::create(dir.path()).expect("create store");
        let card_hash = store.save_card(&card).expect("save card");
        let original_hash = store
            .save_assets(&sprite_req, std::slice::from_ref(&asset))
            .expect("save asset")
            .remove(0);
        store.tag(&original_hash, "hero").expect("add tag");
        store
            .set_add("starter-pack", std::slice::from_ref(&original_hash))
            .expect("save set");
        (card_hash, original_hash)
    };

    // Simulate a pre-0016 SQLite store without the `asset_animations` table.
    let db_path = dir.path().join(".conjure").join("conjure.sqlite");
    {
        let conn = Connection::open(&db_path).expect("open raw sqlite");
        conn.execute("DROP TABLE IF EXISTS asset_animations", [])
            .expect("drop asset_animations");
    }

    // Reopen twice to verify idempotent migration.
    for _ in 0..2 {
        let store = Store::open(dir.path()).expect("reopen store");
        let loaded_card = store.load_card(&card_hash).expect("load card");
        assert_eq!(loaded_card.id, card.id);

        let listed = store
            .list_assets(&ListFilter { tag: None })
            .expect("list assets");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].hash, original_hash);

        let loaded_asset = store.load_asset(&original_hash).expect("load asset");
        assert_eq!(loaded_asset, asset);

        let tagged = store
            .list_assets(&ListFilter {
                tag: Some("hero".to_string()),
            })
            .expect("list tagged assets");
        assert_eq!(tagged.len(), 1);
        assert_eq!(tagged[0].hash, original_hash);

        let set_assets = store
            .list_set_assets("starter-pack", None)
            .expect("list set assets");
        assert_eq!(set_assets.len(), 1);
        assert_eq!(set_assets[0].hash, original_hash);

        let anim_meta = store
            .animation_meta(&original_hash)
            .expect("query animation_meta");
        assert_eq!(anim_meta, None);
    }
}
