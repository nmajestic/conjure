use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use conjure_core::asset::Asset;
use conjure_core::spec::{AssetKind, AssetRequest};
use conjure_core::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard};
use conjure_store::{ListFilter, Provenance, Store};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "conjure_store_test_{prefix}_{}_{}",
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

fn sample_card(name: &str) -> StyleCard {
    StyleCard {
        id: name.to_string(),
        name: name.to_string(),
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

fn sample_request(
    name: &str,
    card: &StyleCard,
    prompt: Option<&str>,
    count: usize,
) -> AssetRequest {
    AssetRequest {
        name: name.to_string(),
        prompt: prompt.map(ToString::to_string),
        kind: if count > 1 {
            AssetKind::Tileset {
                tile_size: Dimensions { w: 2, h: 2 },
                count,
                autotile: None,
            }
        } else {
            AssetKind::Sprite {
                size: Dimensions { w: 2, h: 2 },
            }
        },
        style_card: card.clone(),
    }
}

#[test]
fn ac1_and_e4_provenance_hash_invariance_resave_merge_and_meta() {
    let dir_a = TempDir::new("prov_a");
    let dir_b = TempDir::new("prov_b");
    let store_a = Store::create(dir_a.path()).expect("create store_a");
    let store_b = Store::create(dir_b.path()).expect("create store_b");

    let card = sample_card("base");
    let card_id_a = store_a.save_card(&card).expect("save card a");
    let card_id_b = store_b.save_card(&card).expect("save card b");
    assert_eq!(card_id_a, card_id_b);

    let pixels = vec![0, 1, 2, 1];
    let asset = sample_asset(&card.id, 2, 2, pixels);
    let req = sample_request("shield", &card, Some("iron shield"), 1);

    let id_no_prov = store_a
        .save_assets(&req, std::slice::from_ref(&asset))
        .expect("save without provenance")
        .into_iter()
        .next()
        .unwrap();

    let prov = Provenance {
        prompt: Some("iron shield".to_string()),
        model: Some("qwen".to_string()),
        provider: Some("http".to_string()),
        repairs_used: Some(1),
        parent_hash: Some("a".repeat(64)),
        spec_json: Some("{\"type\":\"sprite\"}".to_string()),
    };
    let id_with_prov = store_b
        .save_assets_with_provenance(&req, std::slice::from_ref(&asset), &prov)
        .expect("save with provenance")
        .into_iter()
        .next()
        .unwrap();

    // Provenance never changes content hashes.
    assert_eq!(id_no_prov, id_with_prov);

    // Automatic prompt capture from request.prompt when Provenance::default() is used.
    let meta_a = store_a.asset_meta(&id_no_prov).expect("meta_a");
    assert_eq!(meta_a.prompt.as_deref(), Some("iron shield"));
    assert_eq!(meta_a.model, None);
    assert_eq!(meta_a.provider, None);
    assert_eq!(meta_a.repairs_used, None);
    assert_eq!(meta_a.parent_hash, None);
    assert_eq!(meta_a.spec_json, None);

    // Full provenance + tags + sets in asset_meta.
    store_b.tag(&id_with_prov, "armor").expect("tag");
    store_b
        .set_add("gear", std::slice::from_ref(&id_with_prov))
        .expect("set_add");
    let meta_b = store_b.asset_meta(&id_with_prov).expect("meta_b");
    assert_eq!(meta_b.prompt.as_deref(), Some("iron shield"));
    assert_eq!(meta_b.model.as_deref(), Some("qwen"));
    assert_eq!(meta_b.provider.as_deref(), Some("http"));
    assert_eq!(meta_b.repairs_used, Some(1));
    assert_eq!(meta_b.parent_hash.as_deref(), Some(&"a".repeat(64)[..]));
    assert_eq!(meta_b.spec_json.as_deref(), Some("{\"type\":\"sprite\"}"));
    assert_eq!(meta_b.tags, vec!["armor".to_string()]);
    assert_eq!(meta_b.sets, vec!["gear".to_string()]);

    // E-4: Re-saving identical pixels with partial/empty provenance merges new fields
    // without wiping existing non-null fields.
    let partial_prov = Provenance {
        prompt: None,
        model: Some("qwen-v2".to_string()),
        provider: None,
        repairs_used: None,
        parent_hash: None,
        spec_json: None,
    };
    let req_empty_prompt = sample_request("shield", &card, None, 1);
    let id_resaved = store_b
        .save_assets_with_provenance(&req_empty_prompt, &[asset], &partial_prov)
        .expect("resave partial")
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(id_resaved, id_with_prov);
    let meta_after = store_b.asset_meta(&id_with_prov).expect("meta_after");
    assert_eq!(meta_after.prompt.as_deref(), Some("iron shield"));
    assert_eq!(meta_after.model.as_deref(), Some("qwen-v2"));
    assert_eq!(meta_after.provider.as_deref(), Some("http"));
    assert_eq!(meta_after.repairs_used, Some(1));

    // E-4: Deleting last set member cleans up empty set.
    store_b.delete_asset(&id_with_prov).expect("delete_asset");
    assert!(store_b.list_sets().expect("list_sets").is_empty());
}

#[test]
fn ac2_and_ac3_natural_sort_and_ordered_sets() {
    let dir = TempDir::new("nat_sets");
    let store = Store::create(dir.path()).expect("create");
    let card = sample_card("base");
    store.save_card(&card).expect("save_card");

    let names = [
        "hero_10", "floor#2", "floor#10", "hero_2", "floor#0", "floor#1",
    ];
    let mut hashes = Vec::new();
    for (idx, name) in names.iter().enumerate() {
        let pixels = vec![1, 2, (idx % 3) as u8, ((idx / 3) % 3) as u8];
        let asset = sample_asset(&card.id, 2, 2, pixels);
        let req = sample_request(name, &card, Some(name), 1);
        let id = store
            .save_assets(&req, &[asset])
            .expect("save")
            .into_iter()
            .next()
            .unwrap();
        store.tag(&id, "all").expect("tag");
        hashes.push((name.to_string(), id));
    }

    // Single-sprite saves do not auto-create sets.
    assert!(store.list_sets().expect("list_sets").is_empty());

    let listed: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .expect("list_assets")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(
        listed,
        vec![
            "floor#0", "floor#1", "floor#2", "floor#10", "hero_2", "hero_10"
        ]
    );

    let tagged_unique: Vec<String> = store
        .list_tagged_assets_unique("all")
        .expect("list_tagged_assets_unique")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(tagged_unique, listed);

    // Saving a 3-tile tileset auto-creates ordered set "dungeon".
    let tileset_req = sample_request("dungeon", &card, Some("dungeon tiles"), 3);
    let tiles = vec![
        sample_asset(&card.id, 2, 2, vec![0, 0, 1, 2]),
        sample_asset(&card.id, 2, 2, vec![0, 1, 0, 2]),
        sample_asset(&card.id, 2, 2, vec![0, 2, 1, 0]),
    ];
    let tile_ids = store
        .save_assets(&tileset_req, &tiles)
        .expect("save tileset");
    assert_eq!(tile_ids.len(), 3);

    let sets = store.list_sets().expect("list_sets");
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].name, "dungeon");
    assert_eq!(sets[0].asset_count, 3);

    let dungeon_members: Vec<String> = store
        .list_set_assets("dungeon", None)
        .expect("list_set_assets")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(dungeon_members, vec!["dungeon#0", "dungeon#1", "dungeon#2"]);

    // set_add appends & deduplicates, preserving insertion order.
    let hero_10_hash = hashes
        .iter()
        .find(|(n, _)| n == "hero_10")
        .unwrap()
        .1
        .clone();
    let hero_2_hash = hashes
        .iter()
        .find(|(n, _)| n == "hero_2")
        .unwrap()
        .1
        .clone();
    store
        .set_add(
            "pack",
            &[
                hero_10_hash.clone(),
                hero_2_hash.clone(),
                hero_10_hash.clone(),
            ],
        )
        .expect("set_add");

    let pack_members: Vec<String> = store
        .list_set_assets("pack", None)
        .expect("list_set_assets pack")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(pack_members, vec!["hero_10", "hero_2"]);

    // Optional tag intersection preserves set order.
    store.tag(&hero_2_hash, "picked").expect("tag");
    let pack_picked: Vec<String> = store
        .list_set_assets("pack", Some("picked"))
        .expect("list_set_assets tagged")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(pack_picked, vec!["hero_2"]);

    // set_remove removes member and deletes set when empty.
    store
        .set_remove("pack", std::slice::from_ref(&hero_10_hash))
        .expect("set_remove 1");
    let pack_after: Vec<String> = store
        .list_set_assets("pack", None)
        .expect("pack_after")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(pack_after, vec!["hero_2"]);

    store
        .set_remove("pack", &[hero_2_hash])
        .expect("set_remove 2");
    assert!(
        store
            .list_sets()
            .expect("list_sets")
            .iter()
            .all(|s| s.name != "pack")
    );
}

#[test]
fn ac4_ac5_e3_e5_untag_rename_delete_and_validation() {
    let dir = TempDir::new("mutations");
    let store = Store::create(dir.path()).expect("create");
    let card_c = sample_card("card_c");
    let card_u = sample_card("card_u");
    let card_c_id = store.save_card(&card_c).expect("save card_c");
    let card_u_id = store.save_card(&card_u).expect("save card_u");

    // Two distinct assets (2x4 and 4x2) sharing identical 8-byte pixels/blob under card C.
    let shared_pixels = vec![0, 1, 2, 1, 2, 0, 1, 2];
    let a1 = sample_asset(&card_c.id, 2, 4, shared_pixels.clone());
    let a2 = sample_asset(&card_c.id, 4, 2, shared_pixels.clone());
    let mut req1 = sample_request("old_name", &card_c, Some("p1"), 1);
    req1.kind = AssetKind::Sprite {
        size: Dimensions { w: 2, h: 4 },
    };
    let mut req2 = sample_request("other_name", &card_c, Some("p2"), 1);
    req2.kind = AssetKind::Sprite {
        size: Dimensions { w: 4, h: 2 },
    };
    let id1 = store
        .save_assets(&req1, &[a1])
        .expect("save a1")
        .into_iter()
        .next()
        .unwrap();
    let id2 = store
        .save_assets(&req2, &[a2])
        .expect("save a2")
        .into_iter()
        .next()
        .unwrap();
    assert_ne!(id1, id2);

    // AC-4: untag (present + idempotent missing) & rename_asset (hash unchanged, blank rejected).
    store.tag(&id1, "hero").expect("tag hero");
    store.tag(&id1, "ui").expect("tag ui");
    store.untag(&id1, "ui").expect("untag ui");
    store.untag(&id1, "nonexistent").expect("untag idempotent");
    let meta1 = store.asset_meta(&id1).expect("meta1");
    assert_eq!(meta1.tags, vec!["hero".to_string()]);

    store.rename_asset(&id1, "new_name").expect("rename_asset");
    let listed_names: Vec<String> = store
        .list_assets(&ListFilter { tag: None })
        .expect("list_assets")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert!(listed_names.contains(&"new_name".to_string()));
    assert!(!listed_names.contains(&"old_name".to_string()));

    // E-3: blank rename / blank set_add rejected.
    assert!(store.rename_asset(&id1, "   ").is_err());
    assert!(store.set_add("   ", std::slice::from_ref(&id1)).is_err());

    // E-5: unknown prefix rejected.
    let unknown = "deadbeefdeadbeef";
    assert!(store.untag(unknown, "hero").is_err());
    assert!(store.rename_asset(unknown, "x").is_err());
    assert!(store.delete_asset(unknown).is_err());
    assert!(store.asset_meta(unknown).is_err());
    assert!(store.set_add("s", &[unknown.to_string()]).is_err());

    // AC-5: delete_asset removes a1 while a2 still loads verified pixels and blob remains until gc.
    store
        .set_add("s1", std::slice::from_ref(&id1))
        .expect("set_add s1");
    store.delete_asset(&id1).expect("delete a1");
    assert!(store.asset_meta(&id1).is_err());
    assert!(store.list_sets().expect("list_sets").is_empty());

    let loaded_a2 = store.load_asset(&id2).expect("load a2");
    assert_eq!(loaded_a2.pixels, shared_pixels);

    // delete_card refuses card C referenced by a2, deletes unreferenced card U.
    assert!(store.delete_card(&card_c_id).is_err());
    store.delete_card(&card_u_id).expect("delete card_u");
    assert!(store.load_card(&card_u_id).is_err());

    // gc_with_grace(ZERO) reaps nothing while a2 still references the shared blob;
    // after deleting a2, gc_with_grace(ZERO) reaps the blob.
    let gc1 = store.gc_with_grace(Duration::ZERO).expect("gc1");
    assert_eq!(gc1.removed, 0);
    store.delete_asset(&id2).expect("delete a2");
    let gc2 = store.gc_with_grace(Duration::ZERO).expect("gc2");
    assert!(gc2.removed >= 1);
}

#[test]
fn e6_legacy_pre_0012_sqlite_migrates_idempotently() {
    let dir = TempDir::new("legacy_db");
    let conjure_dir = dir.path().join(".conjure");
    let blobs_dir = conjure_dir.join("blobs");
    fs::create_dir_all(&blobs_dir).expect("create blobs dir");

    let card = sample_card("legacy_card");
    let card_json = serde_json::to_string(&card).expect("card json");
    let card_hash = conjure_store::card_hash(&card).expect("card_hash");

    let pixels = vec![0u8, 1, 2, 1];
    let blob_hash = conjure_store::blob_hash(&pixels);
    fs::write(blobs_dir.join(&blob_hash), &pixels).expect("write blob");

    let asset_hash = conjure_store::asset_hash(&card.id, 2, 2, &pixels);

    let db_path = conjure_dir.join("conjure.sqlite");
    {
        let conn = rusqlite::Connection::open(&db_path).expect("open legacy sqlite");
        conn.execute_batch(
            "CREATE TABLE style_cards (
                hash TEXT PRIMARY KEY,
                id TEXT NOT NULL,
                name TEXT NOT NULL,
                json TEXT NOT NULL,
                saved_at INTEGER NOT NULL
            );
            CREATE TABLE assets (
                hash TEXT PRIMARY KEY,
                style_card_hash TEXT NOT NULL REFERENCES style_cards(hash),
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                blob_hash TEXT NOT NULL,
                saved_at INTEGER NOT NULL
            );
            CREATE TABLE tags (
                asset_hash TEXT NOT NULL REFERENCES assets(hash),
                tag TEXT NOT NULL,
                PRIMARY KEY (asset_hash, tag)
            );
            CREATE TABLE asset_names (
                asset_hash TEXT NOT NULL REFERENCES assets(hash),
                name TEXT NOT NULL,
                PRIMARY KEY (asset_hash, name)
            );",
        )
        .expect("create legacy schema");

        conn.execute(
            "INSERT INTO style_cards (hash, id, name, json, saved_at) VALUES (?1, ?2, ?3, ?4, 1)",
            rusqlite::params![card_hash, card.id, "legacy_card", card_json],
        )
        .expect("insert card");
        conn.execute(
            "INSERT INTO assets (hash, style_card_hash, name, kind, width, height, blob_hash, saved_at)
             VALUES (?1, ?2, ?3, 'sprite', 2, 2, ?4, 1)",
            rusqlite::params![asset_hash, card_hash, "legacy_sprite", blob_hash],
        )
        .expect("insert asset");
        conn.execute(
            "INSERT INTO asset_names (asset_hash, name) VALUES (?1, ?2)",
            rusqlite::params![asset_hash, "legacy_sprite"],
        )
        .expect("insert asset_name");
        conn.execute(
            "INSERT INTO tags (asset_hash, tag) VALUES (?1, ?2)",
            rusqlite::params![asset_hash, "retro"],
        )
        .expect("insert tag");
    }

    // Open via Store::open -> migrates idempotently.
    let store = Store::open(dir.path()).expect("open migrated store");
    let loaded = store.load_asset(&asset_hash).expect("load legacy asset");
    assert_eq!(loaded.pixels, pixels);

    let meta = store.asset_meta(&asset_hash).expect("asset_meta");
    assert_eq!(meta.name, "legacy_sprite");
    assert_eq!(meta.tags, vec!["retro".to_string()]);
    assert!(meta.sets.is_empty());
    assert_eq!(meta.prompt, None);
    assert_eq!(meta.model, None);
    assert_eq!(meta.provider, None);
    assert_eq!(meta.repairs_used, None);
    assert_eq!(meta.parent_hash, None);
    assert_eq!(meta.spec_json, None);

    // New operations work on migrated store.
    store
        .set_add("migrated_set", std::slice::from_ref(&asset_hash))
        .expect("set_add");
    store
        .rename_asset(&asset_hash, "renamed_legacy")
        .expect("rename_asset");
    drop(store);

    // Re-open idempotently.
    let store2 = Store::open(dir.path()).expect("reopen migrated store");
    let meta2 = store2.asset_meta(&asset_hash).expect("meta2");
    assert_eq!(meta2.name, "renamed_legacy");
    assert_eq!(meta2.sets, vec!["migrated_set".to_string()]);
}
