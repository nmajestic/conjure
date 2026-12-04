//! Integration tests for Specflow run `0014-style-card-workbench-and-palette-swaps`:
//! `conjure palette import` (`.hex`/`.gpl`/`.pal`, `--card`, `--as-swap`) and
//! `conjure export --palette-swap` (named swap, card prefix, palette file).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{
    Asset, AssetKind, AssetRequest, Dimensions, Grid, Outline, PaletteColor, Shading, Style,
    StyleCard,
};
use conjure_export::{Manifest, decode_indexed_png};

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
        "conjure-cli-0014-{}-{nanos}-{label}",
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

fn make_card(id: &str, c1: &str, c2: &str, c3: &str) -> StyleCard {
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
                hex: c1.to_string(),
            },
            PaletteColor {
                name: "secondary".to_string(),
                hex: c2.to_string(),
            },
            PaletteColor {
                name: "highlight".to_string(),
                hex: c3.to_string(),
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

fn write_json<T: serde::Serialize + ?Sized>(dir: &Path, filename: &str, value: &T) -> PathBuf {
    let path = dir.join(filename);
    let text = serde_json::to_string_pretty(value).expect("serialize json");
    fs::write(&path, text).expect("write json");
    path
}

fn save_card(dir: &Path, filename: &str, card: &StyleCard) -> String {
    let path = write_json(dir, filename, card);
    let out = run(dir, &["save-card", path.to_str().unwrap()]);
    assert_eq!(code(&out), 0, "save-card failed: {}", stderr(&out));
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout(&out)).expect("parse save-card json");
    parsed["card_hash"].as_str().expect("card_hash").to_string()
}

fn save_asset(dir: &Path, name: &str, card: &StyleCard, asset: &Asset) -> String {
    let req = AssetRequest {
        kind: AssetKind::Sprite {
            size: Dimensions {
                w: asset.width,
                h: asset.height,
            },
        },
        name: name.to_string(),
        prompt: Some("test".to_string()),
        style_card: card.clone(),
    };
    let req_path = write_json(dir, &format!("{name}.req.json"), &req);
    let asset_path = write_json(
        dir,
        &format!("{name}.asset.json"),
        std::slice::from_ref(asset),
    );
    let out = run(
        dir,
        &[
            "save",
            req_path.to_str().unwrap(),
            asset_path.to_str().unwrap(),
        ],
    );
    assert_eq!(code(&out), 0, "save failed: {}", stderr(&out));
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&out)).expect("parse save json");
    parsed["asset_hashes"][0]
        .as_str()
        .expect("asset_hash")
        .to_string()
}

#[test]
fn cli_palette_import_prints_json_and_saves_card_or_named_swap() {
    let proj = new_project("import");
    let dir = &proj.0;

    let base_card = make_card("base", "#112233", "#445566", "#778899");
    let base_hash = save_card(dir, "base.card.json", &base_card);
    let base_prefix = &base_hash[..8];

    // AC-1: .hex with #000000, #ff0000, duplicate #FF0000, #00ff00
    let hex_path = dir.join("lospec.hex");
    fs::write(&hex_path, "#000000\n#ff0000\n#FF0000\n#00ff00\n").expect("write hex");

    let out = run(dir, &["palette", "import", hex_path.to_str().unwrap()]);
    assert_eq!(code(&out), 0, "palette import failed: {}", stderr(&out));
    let parsed: Vec<PaletteColor> =
        serde_json::from_str(&stdout(&out)).expect("parse palette import json");
    assert_eq!(parsed.len(), 4);
    assert_ne!(parsed[0].hex.to_lowercase(), "#000000");
    assert_eq!(parsed[1].hex.to_lowercase(), "#000000");
    assert_eq!(parsed[2].hex.to_lowercase(), "#ff0000");
    assert_eq!(parsed[3].hex.to_lowercase(), "#00ff00");

    // --card <prefix> saves a new content-addressed card, leaving original intact
    let out = run(
        dir,
        &[
            "palette",
            "import",
            hex_path.to_str().unwrap(),
            "--card",
            base_prefix,
        ],
    );
    assert_eq!(
        code(&out),
        0,
        "palette import --card failed: {}",
        stderr(&out)
    );
    let new_card_hash = stdout(&out).trim().to_string();
    assert_ne!(new_card_hash, base_hash);

    // AC-2: --card <prefix> --as-swap night saves a new card with "night" swap
    let out = run(
        dir,
        &[
            "palette",
            "import",
            hex_path.to_str().unwrap(),
            "--card",
            base_prefix,
            "--as-swap",
            "night",
        ],
    );
    assert_eq!(
        code(&out),
        0,
        "palette import --as-swap failed: {}",
        stderr(&out)
    );
    let swap_card_hash = stdout(&out).trim().to_string();
    assert_ne!(swap_card_hash, base_hash);

    let show_out = run(dir, &["show", &swap_card_hash[..8]]);
    assert_eq!(code(&show_out), 0);
    let loaded: StyleCard = serde_json::from_str(&stdout(&show_out)).expect("parse shown card");
    assert_eq!(loaded.swaps.get("night").map(Vec::len), Some(4));

    // E-3: wrong-length --as-swap exits 2
    let short_hex = dir.join("short.hex");
    fs::write(&short_hex, "#111111\n#222222\n").expect("write short hex");
    let bad_out = run(
        dir,
        &[
            "palette",
            "import",
            short_hex.to_str().unwrap(),
            "--card",
            base_prefix,
            "--as-swap",
            "broken",
        ],
    );
    assert_eq!(code(&bad_out), 2, "expected exit 2 for wrong-length swap");
}

#[test]
fn cli_export_palette_swap_supports_named_card_and_file_overrides() {
    let proj = new_project("export-swap");
    let dir = &proj.0;

    let mut card = make_card("hero", "#aa0000", "#00aa00", "#0000aa");
    card.swaps.insert(
        "night".to_string(),
        vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#000000".to_string(),
            },
            PaletteColor {
                name: "n1".to_string(),
                hex: "#101020".to_string(),
            },
            PaletteColor {
                name: "n2".to_string(),
                hex: "#202040".to_string(),
            },
            PaletteColor {
                name: "n3".to_string(),
                hex: "#303060".to_string(),
            },
        ],
    );
    let _card_hash = save_card(dir, "hero.card.json", &card);

    let card2 = make_card("lava", "#ff5500", "#ffaa00", "#ffff00");
    let card2_hash = save_card(dir, "lava.card.json", &card2);

    let asset = Asset {
        style_card_id: card.id.clone(),
        width: 2,
        height: 2,
        pixels: vec![0, 1, 2, 3],
    };
    let asset_hash = save_asset(dir, "hero_idle", &card, &asset);
    let asset_prefix = &asset_hash[..8];

    let ice_hex = dir.join("ice.hex");
    fs::write(&ice_hex, "#88ccff\n#aaddff\n#ffffff\n").expect("write ice.hex");

    // Baseline unswapped export
    let base_out_dir = dir.join("out_base");
    let out = run(
        dir,
        &[
            "export",
            asset_prefix,
            "--out",
            base_out_dir.to_str().unwrap(),
        ],
    );
    assert_eq!(code(&out), 0, "base export failed: {}", stderr(&out));
    let base_png = fs::read(base_out_dir.join("hero_idle.png")).expect("read base png");
    let base_decoded = decode_indexed_png(&base_png).expect("decode base png");

    // 1. Named swap "night"
    let d1 = dir.join("out_night");
    let out1 = run(
        dir,
        &[
            "export",
            asset_prefix,
            "--palette-swap",
            "night",
            "--out",
            d1.to_str().unwrap(),
        ],
    );
    assert_eq!(code(&out1), 0, "night export failed: {}", stderr(&out1));
    let png1 = decode_indexed_png(&fs::read(d1.join("hero_idle.png")).unwrap()).unwrap();
    assert_eq!(png1.indices, base_decoded.indices);
    assert_ne!(png1.palette, base_decoded.palette);
    assert_eq!(png1.trns, Some(vec![0u8]));
    let man1: Manifest =
        serde_json::from_str(&fs::read_to_string(d1.join("hero_idle.json")).unwrap()).unwrap();
    assert_eq!(man1.palette_swap.as_deref(), Some("night"));

    // 2. Card prefix swap C2
    let d2 = dir.join("out_card2");
    let out2 = run(
        dir,
        &[
            "export",
            asset_prefix,
            "--palette-swap",
            &card2_hash[..8],
            "--out",
            d2.to_str().unwrap(),
        ],
    );
    assert_eq!(code(&out2), 0, "card2 export failed: {}", stderr(&out2));
    let png2 = decode_indexed_png(&fs::read(d2.join("hero_idle.png")).unwrap()).unwrap();
    assert_eq!(png2.indices, base_decoded.indices);
    assert_ne!(png2.palette, base_decoded.palette);
    let man2: Manifest =
        serde_json::from_str(&fs::read_to_string(d2.join("hero_idle.json")).unwrap()).unwrap();
    assert!(man2.palette_swap.is_some());

    // 3. File swap ice.hex
    let d3 = dir.join("out_ice");
    let out3 = run(
        dir,
        &[
            "export",
            asset_prefix,
            "--palette-swap",
            ice_hex.to_str().unwrap(),
            "--out",
            d3.to_str().unwrap(),
        ],
    );
    assert_eq!(code(&out3), 0, "ice.hex export failed: {}", stderr(&out3));
    let png3 = decode_indexed_png(&fs::read(d3.join("hero_idle.png")).unwrap()).unwrap();
    assert_eq!(png3.indices, base_decoded.indices);
    assert_ne!(png3.palette, base_decoded.palette);
    let man3: Manifest =
        serde_json::from_str(&fs::read_to_string(d3.join("hero_idle.json")).unwrap()).unwrap();
    assert_eq!(man3.palette_swap.as_deref(), Some("ice.hex"));
}

#[test]
fn cli_palette_import_and_export_reject_invalid_inputs() {
    let proj = new_project("invalid");
    let dir = &proj.0;

    // E-1: malformed .hex exits 2
    let bad_hex = dir.join("bad.hex");
    fs::write(&bad_hex, "#zzzzzz\n").expect("write bad.hex");
    let out = run(dir, &["palette", "import", bad_hex.to_str().unwrap()]);
    assert_eq!(code(&out), 2, "expected exit 2 for malformed hex");

    // E-1: oversized palette (32 unique colors -> 33 with transparent) exits 2
    let big_hex = dir.join("big.hex");
    let lines: String = (1..=32).map(|i| format!("#{i:02x}0000\n")).collect();
    fs::write(&big_hex, lines).expect("write big.hex");
    let out = run(dir, &["palette", "import", big_hex.to_str().unwrap()]);
    assert_eq!(code(&out), 2, "expected exit 2 for >31 opaque colors");

    // E-4: unknown --palette-swap and too-short swap exit 2 and write zero files
    let card = make_card("hero", "#aa0000", "#00aa00", "#0000aa");
    let _card_hash = save_card(dir, "hero.card.json", &card);
    let asset = Asset {
        style_card_id: card.id.clone(),
        width: 2,
        height: 2,
        pixels: vec![0, 1, 2, 3],
    };
    let asset_hash = save_asset(dir, "hero_idle", &card, &asset);
    let asset_prefix = &asset_hash[..8];

    let out_unknown = dir.join("out_unknown");
    let bad_swap = run(
        dir,
        &[
            "export",
            asset_prefix,
            "--palette-swap",
            "does_not_exist",
            "--out",
            out_unknown.to_str().unwrap(),
        ],
    );
    assert_eq!(code(&bad_swap), 2, "expected exit 2 for unknown swap");
    assert!(!out_unknown.exists(), "unknown swap must write zero files");

    let short_hex = dir.join("too_short.hex");
    fs::write(&short_hex, "#111111\n#222222\n").expect("write too_short.hex");
    let out_short = dir.join("out_short");
    let bad_short = run(
        dir,
        &[
            "export",
            asset_prefix,
            "--palette-swap",
            short_hex.to_str().unwrap(),
            "--out",
            out_short.to_str().unwrap(),
        ],
    );
    assert_eq!(code(&bad_short), 2, "expected exit 2 for too-short swap");
    assert!(!out_short.exists(), "too-short swap must write zero files");
}
