//! Integration tests for Specflow run `0012-provenance-and-library-ergonomics`:
//! generation provenance, `show --meta`, natural numeric sorting, ordered sets,
//! library mutations (`untag`, `rename`, `rm`), and `--tag`/`--set` export selectors.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    Asset, AssetKind, AssetRequest, Dimensions, Grid, Outline, PaletteColor, Shading, Style,
    StyleCard,
};
use conjure_export::Manifest;
use serde_json::Value;

/// Project dir that removes itself (and everything under it) on drop.
struct TempProject(PathBuf);

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn nonce_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "conjure-cli-0012-{}-{nanos}-{label}",
        std::process::id()
    ))
}

fn new_project(label: &str) -> TempProject {
    let dir = nonce_dir(label);
    fs::create_dir_all(&dir).expect("create temp project dir");
    let out = run(&dir, &["init"]);
    assert_eq!(code(&out), 0, "init failed: {}", stderr(&out));
    TempProject(dir)
}

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_conjure-cli"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|err| panic!("failed to run conjure-cli {args:?}: {err}"))
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn make_card(id: &str, seed_byte: u8) -> StyleCard {
    StyleCard {
        id: id.to_string(),
        name: id.to_string(),
        palette: vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#000000".to_string(),
            },
            PaletteColor {
                name: "primary".to_string(),
                hex: format!("#{seed_byte:02x}2030"),
            },
            PaletteColor {
                name: "secondary".to_string(),
                hex: format!("#40{seed_byte:02x}80"),
            },
            PaletteColor {
                name: "highlight".to_string(),
                hex: format!("#c8d2{seed_byte:02x}"),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w: 2, h: 2 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#000000".to_string(),
            shading: Shading::Flat,
            proportions: "chibi".to_string(),
            era: "16bit".to_string(),
            theme: "fantasy".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn make_asset(card: &StyleCard, fill: u8) -> Asset {
    Asset {
        style_card_id: card.id.clone(),
        width: 2,
        height: 2,
        pixels: vec![fill, fill, fill, fill],
    }
}

fn write_json<T: serde::Serialize + ?Sized>(dir: &Path, filename: &str, value: &T) -> PathBuf {
    let path = dir.join(filename);
    let text = serde_json::to_string_pretty(value).expect("serialize json");
    fs::write(&path, text).expect("write json");
    path
}

fn save_card(dir: &Path, filename: &str, card: &StyleCard) -> String {
    let path = write_json(dir, filename, card);
    let out = run(dir, &["save-card", path.to_str().unwrap()]);
    assert_eq!(code(&out), 0, "save card failed: {}", stderr(&out));
    let v: Value = serde_json::from_str(&stdout(&out)).expect("parse save card json");
    v["card_hash"].as_str().expect("card hash").to_string()
}

fn make_unique_asset(card: &StyleCard, id: u8) -> Asset {
    Asset {
        style_card_id: card.id.clone(),
        width: 2,
        height: 2,
        pixels: vec![1, (id % 3) + 1, ((id / 3) % 3) + 1, ((id / 9) % 3) + 1],
    }
}

fn tag_asset(dir: &Path, hash: &str, tag: &str) {
    let out = run(dir, &["tag", &hash[..12], tag]);
    assert_eq!(code(&out), 0, "tag failed: {}", stderr(&out));
}

fn ls_asset_names(ls_stdout: &str) -> Vec<&str> {
    ls_stdout
        .lines()
        .skip_while(|line| line.trim() != "assets:")
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .collect()
}

fn save_assets(
    dir: &Path,
    req_file: &str,
    assets_file: &str,
    req: &AssetRequest,
    assets: &[Asset],
    extra_args: &[&str],
) -> Vec<String> {
    let req_path = write_json(dir, req_file, req);
    let assets_path = write_json(dir, assets_file, assets);
    let mut args = vec![
        "save",
        req_path.to_str().unwrap(),
        assets_path.to_str().unwrap(),
    ];
    args.extend_from_slice(extra_args);
    let out = run(dir, &args);
    assert_eq!(code(&out), 0, "save assets failed: {}", stderr(&out));
    let v: Value = serde_json::from_str(&stdout(&out)).expect("parse save assets json");
    v["asset_hashes"]
        .as_array()
        .expect("asset_hashes array")
        .iter()
        .map(|entry| entry.as_str().expect("asset hash").to_string())
        .collect()
}

fn simple_request(name: &str, kind: AssetKind, card: &StyleCard) -> AssetRequest {
    AssetRequest {
        name: name.to_string(),
        prompt: Some(format!("pixel art {name}")),
        kind,
        style_card: card.clone(),
    }
}

fn sprite_kind() -> AssetKind {
    AssetKind::Sprite {
        size: Dimensions { w: 2, h: 2 },
    }
}

fn tileset_kind(count: usize) -> AssetKind {
    AssetKind::Tileset {
        tile_size: Dimensions { w: 2, h: 2 },
        count,
        autotile: None,
    }
}

#[test]
fn ac1_cli_save_provenance_and_show_vs_show_meta() {
    let bare_proj = new_project("ac1-bare");
    let prov_proj = new_project("ac1-prov");

    let card = make_card("iron", 10);
    let card_hash_bare = save_card(&bare_proj.0, "card.json", &card);
    let card_hash_prov = save_card(&prov_proj.0, "card.json", &card);
    assert_eq!(card_hash_bare, card_hash_prov);

    let asset = make_asset(&card, 1);
    let req = simple_request("shield", sprite_kind(), &card);

    let bare_hashes = save_assets(
        &bare_proj.0,
        "req.json",
        "assets.json",
        &req,
        std::slice::from_ref(&asset),
        &[],
    );

    let prov_file = prov_proj.0.join("prov.json");
    fs::write(
        &prov_file,
        serde_json::json!({
            "prompt": "file prompt",
            "model": "qwen-file",
            "provider": "offline",
            "repairs_used": 0,
            "parent_hash": "0".repeat(64),
            "spec_json": "{\"type\":\"sprite\",\"from\":\"file\"}"
        })
        .to_string(),
    )
    .expect("write prov.json");

    let spec_file = prov_proj.0.join("spec.json");
    let spec_text = r#"{"type":"sprite","w":2,"h":2}"#;
    fs::write(&spec_file, spec_text).expect("write spec.json");
    let parent_hex = "a".repeat(64);

    let prov_hashes = save_assets(
        &prov_proj.0,
        "req.json",
        "assets.json",
        &req,
        std::slice::from_ref(&asset),
        &[
            "--provenance",
            prov_file.to_str().unwrap(),
            "--prompt",
            "iron shield",
            "--model",
            "qwen",
            "--provider",
            "http",
            "--repairs-used",
            "1",
            "--parent-hash",
            &parent_hex,
            "--spec",
            spec_file.to_str().unwrap(),
        ],
    );
    tag_asset(&prov_proj.0, &prov_hashes[0], "gear");

    assert_eq!(
        bare_hashes[0], prov_hashes[0],
        "provenance must not alter asset content hash"
    );
    let prefix = &prov_hashes[0][..12];

    let show_raw = run(&prov_proj.0, &["show", prefix]);
    assert_eq!(code(&show_raw), 0, "show failed: {}", stderr(&show_raw));
    let raw_val: Value = serde_json::from_str(&stdout(&show_raw)).expect("parse show json");
    let raw_obj = raw_val.as_object().expect("show object");
    for key in [
        "prompt",
        "model",
        "provider",
        "repairs_used",
        "parent_hash",
        "spec_json",
        "tags",
        "sets",
    ] {
        assert!(
            !raw_obj.contains_key(key),
            "raw `conjure show` must not contain {key}"
        );
    }

    for args in [
        &["show", "--meta", prefix][..],
        &["show", prefix, "--meta"][..],
    ] {
        let show_meta = run(&prov_proj.0, args);
        assert_eq!(
            code(&show_meta),
            0,
            "show --meta failed ({args:?}): {}",
            stderr(&show_meta)
        );
        let meta: Value = serde_json::from_str(&stdout(&show_meta)).expect("parse show --meta");
        assert_eq!(meta["hash"], prov_hashes[0]);
        assert_eq!(meta["prompt"], "iron shield");
        assert_eq!(meta["model"], "qwen");
        assert_eq!(meta["provider"], "http");
        assert_eq!(meta["repairs_used"], 1);
        assert_eq!(meta["parent_hash"], parent_hex);
        assert_eq!(meta["spec_json"], spec_text);
        assert_eq!(meta["tags"], serde_json::json!(["gear"]));
        assert_eq!(meta["sets"], serde_json::json!([]));
    }

    let card_meta = run(&prov_proj.0, &["show", "--meta", &card_hash_prov[..12]]);
    assert_eq!(
        code(&card_meta),
        2,
        "show --meta on a style card should exit 2"
    );
}

#[test]
fn ac2_ac3_ac4_ac5_cli_ls_sets_untag_rename_rm() {
    let proj = new_project("ac2-5");
    let card_c = make_card("c", 30);
    let card_u = make_card("u", 60);
    let card_c_hash = save_card(&proj.0, "card_c.json", &card_c);
    let card_u_hash = save_card(&proj.0, "card_u.json", &card_u);

    // AC-2: Natural numeric ordering across floor#0..#10, hero_2, hero_10.
    for (idx, name) in [
        "floor#10", "floor#2", "floor#1", "floor#0", "hero_10", "hero_2",
    ]
    .iter()
    .enumerate()
    {
        let a = make_unique_asset(&card_c, idx as u8);
        let req = simple_request(name, sprite_kind(), &card_c);
        save_assets(
            &proj.0,
            &format!("req_{idx}.json"),
            &format!("assets_{idx}.json"),
            &req,
            &[a],
            &[],
        );
    }

    let ls_out = run(&proj.0, &["ls"]);
    assert_eq!(code(&ls_out), 0, "ls failed: {}", stderr(&ls_out));
    let ls_text = stdout(&ls_out);
    let listed_names = ls_asset_names(&ls_text);
    assert_eq!(
        listed_names,
        vec![
            "floor#0", "floor#1", "floor#2", "floor#10", "hero_2", "hero_10"
        ]
    );

    // AC-3: Tileset auto-set + manual set add/rm + ls --set.
    let dungeon_tiles = vec![
        make_unique_asset(&card_c, 10),
        make_unique_asset(&card_c, 11),
        make_unique_asset(&card_c, 12),
    ];
    let dungeon_req = simple_request("dungeon", tileset_kind(3), &card_c);
    save_assets(
        &proj.0,
        "dungeon_req.json",
        "dungeon_assets.json",
        &dungeon_req,
        &dungeon_tiles,
        &[],
    );

    let hero_hash = save_assets(
        &proj.0,
        "hero_req.json",
        "hero_assets.json",
        &simple_request("hero", sprite_kind(), &card_c),
        &[make_unique_asset(&card_c, 13)],
        &[],
    )[0]
    .clone();
    let slime_hash = save_assets(
        &proj.0,
        "slime_req.json",
        "slime_assets.json",
        &simple_request("slime", sprite_kind(), &card_c),
        &[make_unique_asset(&card_c, 14)],
        &[],
    )[0]
    .clone();

    let sets_out = run(&proj.0, &["sets"]);
    assert_eq!(code(&sets_out), 0, "sets failed: {}", stderr(&sets_out));
    assert!(stdout(&sets_out).contains("dungeon 3"));

    let add_pack = run(
        &proj.0,
        &["set", "add", "pack", &hero_hash[..12], &slime_hash[..12]],
    );
    assert_eq!(code(&add_pack), 0, "set add failed: {}", stderr(&add_pack));

    let ls_pack = run(&proj.0, &["ls", "--set", "pack"]);
    assert_eq!(
        code(&ls_pack),
        0,
        "ls --set pack failed: {}",
        stderr(&ls_pack)
    );
    let ls_pack_text = stdout(&ls_pack);
    let pack_names = ls_asset_names(&ls_pack_text);
    assert_eq!(pack_names, vec!["hero", "slime"]);

    let rm_pack = run(&proj.0, &["set", "rm", "pack", &hero_hash[..12]]);
    assert_eq!(code(&rm_pack), 0, "set rm failed: {}", stderr(&rm_pack));
    let ls_pack_after = run(&proj.0, &["ls", "--set", "pack"]);
    assert_eq!(code(&ls_pack_after), 0);
    let ls_pack_after_text = stdout(&ls_pack_after);
    let pack_after_names = ls_asset_names(&ls_pack_after_text);
    assert_eq!(pack_after_names, vec!["slime"]);

    // AC-4: untag (present & missing) + rename (preserves hash, removes old name).
    let tagged_hash = save_assets(
        &proj.0,
        "old_req.json",
        "old_assets.json",
        &simple_request("old_name", sprite_kind(), &card_c),
        &[make_unique_asset(&card_c, 15)],
        &[],
    )[0]
    .clone();
    tag_asset(&proj.0, &tagged_hash, "hero");
    tag_asset(&proj.0, &tagged_hash, "ui");

    assert_eq!(code(&run(&proj.0, &["untag", &tagged_hash[..12], "ui"])), 0);
    assert_eq!(
        code(&run(&proj.0, &["untag", &tagged_hash[..12], "nonexistent"])),
        0
    );
    assert_eq!(
        code(&run(&proj.0, &["rename", &tagged_hash[..12], "new_name"])),
        0
    );

    let meta_out = run(&proj.0, &["show", "--meta", &tagged_hash[..12]]);
    assert_eq!(code(&meta_out), 0);
    let meta: Value = serde_json::from_str(&stdout(&meta_out)).expect("parse meta");
    assert_eq!(meta["hash"], tagged_hash);
    assert_eq!(meta["tags"], serde_json::json!(["hero"]));

    let ls_after_rename = stdout(&run(&proj.0, &["ls"]));
    assert!(ls_after_rename.contains("new_name"));
    assert!(!ls_after_rename.contains("old_name"));

    // AC-5: rm on shared-blob asset keeps sibling + blob for gc; rm on referenced card fails (2);
    // rm on unreferenced card succeeds (0).
    let shared_pixels = vec![0, 1, 2, 3, 3, 2, 1, 0];
    let a1_req = simple_request(
        "shared_a1",
        AssetKind::Sprite {
            size: Dimensions { w: 2, h: 4 },
        },
        &card_c,
    );
    let a2_req = simple_request(
        "shared_a2",
        AssetKind::Sprite {
            size: Dimensions { w: 4, h: 2 },
        },
        &card_c,
    );
    let a1_asset = Asset {
        style_card_id: card_c.id.clone(),
        width: 2,
        height: 4,
        pixels: shared_pixels.clone(),
    };
    let a2_asset = Asset {
        style_card_id: card_c.id.clone(),
        width: 4,
        height: 2,
        pixels: shared_pixels,
    };
    let a1_hash = save_assets(
        &proj.0,
        "a1_req.json",
        "a1_assets.json",
        &a1_req,
        &[a1_asset],
        &[],
    )[0]
    .clone();
    tag_asset(&proj.0, &a1_hash, "temp");
    let a2_hash = save_assets(
        &proj.0,
        "a2_req.json",
        "a2_assets.json",
        &a2_req,
        &[a2_asset],
        &[],
    )[0]
    .clone();
    assert_ne!(a1_hash, a2_hash);

    assert_eq!(code(&run(&proj.0, &["rm", &a1_hash[..12]])), 0);
    assert_eq!(code(&run(&proj.0, &["show", &a1_hash[..12]])), 2);
    assert_eq!(code(&run(&proj.0, &["show", &a2_hash[..12]])), 0);

    assert_eq!(code(&run(&proj.0, &["rm", &card_c_hash[..12]])), 2);
    assert_eq!(code(&run(&proj.0, &["show", &card_c_hash[..12]])), 0);

    assert_eq!(code(&run(&proj.0, &["rm", &card_u_hash[..12]])), 0);
    assert_eq!(code(&run(&proj.0, &["show", &card_u_hash[..12]])), 2);
}

#[test]
fn ac6_cli_export_tag_set_and_flexible_out() {
    let proj = new_project("ac6");
    let card = make_card("pack", 40);
    save_card(&proj.0, "card.json", &card);

    let tile10 = make_asset(&card, 1);
    let tile2 = make_asset(&card, 2);

    let h10 = save_assets(
        &proj.0,
        "r10.json",
        "a10.json",
        &simple_request("tile#10", sprite_kind(), &card),
        &[tile10],
        &[],
    )[0]
    .clone();
    tag_asset(&proj.0, &h10, "batch");
    let h2 = save_assets(
        &proj.0,
        "r2.json",
        "a2.json",
        &simple_request("tile#2", sprite_kind(), &card),
        &[tile2],
        &[],
    )[0]
    .clone();
    tag_asset(&proj.0, &h2, "batch");

    assert_eq!(
        code(&run(
            &proj.0,
            &["set", "add", "custom", &h10[..12], &h2[..12]]
        )),
        0
    );

    // --out before --tag (natural order: tile#2 before tile#10)
    let dir1 = proj.0.join("out_tag");
    let out_tag = run(
        &proj.0,
        &["export", "--out", dir1.to_str().unwrap(), "--tag", "batch"],
    );
    assert_eq!(
        code(&out_tag),
        0,
        "export --tag failed: {}",
        stderr(&out_tag)
    );
    let manifest1: Manifest =
        serde_json::from_str(&fs::read_to_string(dir1.join("tile.json")).unwrap()).unwrap();
    let names1: Vec<&str> = manifest1.frames.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names1, vec!["tile#2", "tile#10"]);
    let png1 = fs::read(dir1.join(&manifest1.image.file)).unwrap();
    let decoded1 = conjure_export::decode_indexed_png(&png1).unwrap();
    assert_eq!((decoded1.width, decoded1.height), (4, 2));
    // First tile at (0,0) is tile#2 (palette index 2).
    assert_eq!(decoded1.indices[0], 2);

    // --set before --out (set order: tile#10 before tile#2)
    let dir2 = proj.0.join("out_set");
    let out_set = run(
        &proj.0,
        &["export", "--set", "custom", "--out", dir2.to_str().unwrap()],
    );
    assert_eq!(
        code(&out_set),
        0,
        "export --set failed: {}",
        stderr(&out_set)
    );
    let manifest2: Manifest =
        serde_json::from_str(&fs::read_to_string(dir2.join("tile.json")).unwrap()).unwrap();
    let names2: Vec<&str> = manifest2.frames.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names2, vec!["tile#10", "tile#2"]);
    let png2 = fs::read(dir2.join(&manifest2.image.file)).unwrap();
    let decoded2 = conjure_export::decode_indexed_png(&png2).unwrap();
    assert_eq!((decoded2.width, decoded2.height), (4, 2));
    // First tile at (0,0) is tile#10 (palette index 1).
    assert_eq!(decoded2.indices[0], 1);

    // --out in the middle of flags
    let dir3 = proj.0.join("out_mid");
    let out_mid = run(
        &proj.0,
        &[
            "export",
            "--layout",
            "strip_horizontal",
            "--out",
            dir3.to_str().unwrap(),
            &h10[..12],
            &h2[..12],
        ],
    );
    assert_eq!(
        code(&out_mid),
        0,
        "export --out in middle failed: {}",
        stderr(&out_mid)
    );
    assert!(dir3.join("tile.json").exists());
}

#[test]
fn e1_e2_e3_e5_cli_invalid_selectors_names_and_prefixes() {
    let proj = new_project("errors");
    let card_a = make_card("a", 10);
    let card_b = make_card("b", 90);
    save_card(&proj.0, "card_a.json", &card_a);
    save_card(&proj.0, "card_b.json", &card_b);

    let ha = save_assets(
        &proj.0,
        "ra.json",
        "aa.json",
        &simple_request("alpha", sprite_kind(), &card_a),
        &[make_asset(&card_a, 1)],
        &[],
    )[0]
    .clone();
    tag_asset(&proj.0, &ha, "mixed");
    let hb = save_assets(
        &proj.0,
        "rb.json",
        "ab.json",
        &simple_request("beta", sprite_kind(), &card_b),
        &[make_asset(&card_b, 1)],
        &[],
    )[0]
    .clone();
    tag_asset(&proj.0, &hb, "mixed");

    assert_eq!(
        code(&run(
            &proj.0,
            &["set", "add", "mixed_set", &ha[..12], &hb[..12]]
        )),
        0
    );

    // E-1: mixing hashes with --tag/--set, combining --tag + --set, empty tag, nonexistent set.
    let e1_cases: &[&[&str]] = &[
        &["export", &ha[..12], "--tag", "mixed", "--out", "e1_a"],
        &["export", &ha[..12], "--set", "mixed_set", "--out", "e1_b"],
        &[
            "export",
            "--tag",
            "mixed",
            "--set",
            "mixed_set",
            "--out",
            "e1_c",
        ],
        &["export", "--tag", "no_such_tag", "--out", "e1_d"],
        &["export", "--set", "no_such_set", "--out", "e1_e"],
    ];
    for (idx, args) in e1_cases.iter().enumerate() {
        let out = run(&proj.0, args);
        assert_eq!(code(&out), 2, "E-1 case {idx} should exit 2");
        let dir_name = args.last().unwrap();
        assert!(
            !proj.0.join(dir_name).exists(),
            "E-1 case {idx} must write no files"
        );
    }

    // E-2: mixed style cards on --tag and --set.
    for (idx, args) in [
        &["export", "--tag", "mixed", "--out", "e2_tag"][..],
        &["export", "--set", "mixed_set", "--out", "e2_set"][..],
    ]
    .iter()
    .enumerate()
    {
        let out = run(&proj.0, args);
        assert_eq!(code(&out), 2, "E-2 case {idx} should exit 2");
        assert!(!proj.0.join(args[4]).exists());
    }

    // E-3: blank rename / set add names.
    assert_eq!(code(&run(&proj.0, &["rename", &ha[..12], "   "])), 2);
    assert_eq!(code(&run(&proj.0, &["set", "add", "   ", &ha[..12]])), 2);

    // E-5: unknown prefix on rm / untag / rename / show --meta / set add.
    let unknown = "deadbeef0000";
    for args in [
        &["rm", unknown][..],
        &["untag", unknown, "mixed"][..],
        &["rename", unknown, "valid_name"][..],
        &["show", "--meta", unknown][..],
        &["set", "add", "some_set", unknown][..],
    ] {
        assert_eq!(
            code(&run(&proj.0, args)),
            2,
            "E-5 unknown prefix {args:?} should exit 2"
        );
    }
}
