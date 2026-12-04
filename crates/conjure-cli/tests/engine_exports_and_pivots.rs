//! Integration tests for Specflow run `0017-engine-exports-extrusion-and-pivots`:
//! per-asset pivots (`conjure pivot`, `show --meta`), tile extrusion & padding,
//! engine-specific export formats (`godot`, `aseprite`, `unity`), and CLI
//! validation/safety rejections (E-1..E-3).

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
        "conjure-cli-0017-{}-{nanos}-{label}",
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

fn write_json<T: serde::Serialize + ?Sized>(dir: &Path, filename: &str, value: &T) -> PathBuf {
    let path = dir.join(filename);
    let text = serde_json::to_string_pretty(value).expect("serialize json");
    fs::write(&path, text).expect("write json");
    path
}

fn make_card(id: &str) -> StyleCard {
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
                hex: "#d04040".to_string(),
            },
            PaletteColor {
                name: "secondary".to_string(),
                hex: "#4080d0".to_string(),
            },
            PaletteColor {
                name: "highlight".to_string(),
                hex: "#e0e060".to_string(),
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
            era: "16bit".to_string(),
            theme: "fantasy".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn save_card(dir: &Path, filename: &str, card: &StyleCard) -> String {
    let path = write_json(dir, filename, card);
    let out = run(dir, &["save-card", path.to_str().unwrap()]);
    assert_eq!(code(&out), 0, "save-card failed: {}", stderr(&out));
    let v: Value = serde_json::from_str(&stdout(&out)).expect("parse save-card json");
    v["card_hash"].as_str().expect("card_hash").to_string()
}

fn make_8x8_asset(card: &StyleCard, fill_top_left: u8, fill_bottom_right: u8) -> Asset {
    let mut pixels = vec![1u8; 64];
    pixels[0] = fill_top_left;
    pixels[7] = fill_top_left;
    pixels[56] = fill_bottom_right;
    pixels[63] = fill_bottom_right;
    Asset {
        style_card_id: card.id.clone(),
        width: 8,
        height: 8,
        pixels,
    }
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
    assert_eq!(
        code(&out),
        0,
        "save failed: stdout={} stderr={}",
        stdout(&out),
        stderr(&out)
    );
    let v: Value = serde_json::from_str(&stdout(&out)).expect("parse save-assets json");
    v["asset_hashes"]
        .as_array()
        .expect("asset_hashes")
        .iter()
        .map(|h| h.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn ac1_to_ac5_cli_pivot_and_engine_export_formats_end_to_end() {
    let proj = new_project("ac1-to-ac5");
    let dir = &proj.0;
    let card = make_card("hero-card");
    save_card(dir, "card.json", &card);

    let req0 = AssetRequest {
        name: "hero".to_string(),
        style_card: card.clone(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        prompt: Some("8x8 hero 0".to_string()),
    };
    let req1 = AssetRequest {
        name: "hero_b".to_string(),
        style_card: card.clone(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        prompt: Some("8x8 hero 1".to_string()),
    };
    let a0 = make_8x8_asset(&card, 2, 3);
    let a1 = make_8x8_asset(&card, 3, 2);
    let h0_vec = save_assets(dir, "req0.json", "assets0.json", &req0, &[a0], &[]);
    let h1_vec = save_assets(dir, "req1.json", "assets1.json", &req1, &[a1], &[]);
    let h0 = &h0_vec[0];
    let h1 = &h1_vec[0];
    let p0 = &h0[..12];
    let p1 = &h1[..12];

    // Save a 2-frame animation via save_assets.
    let anim_req = AssetRequest {
        name: "walk".into(),
        kind: AssetKind::Animation {
            size: Dimensions { w: 8, h: 8 },
            frames: 2,
            fps: 10,
            looping: false,
        },
        style_card: card.clone(),
        prompt: None,
    };
    let anim_a0 = make_8x8_asset(&card, 4, 5);
    let anim_a1 = make_8x8_asset(&card, 5, 4);
    let anim_hashes = save_assets(
        dir,
        "anim_req.json",
        "anim_assets.json",
        &anim_req,
        &[anim_a0, anim_a1],
        &[],
    );
    let anim_p0 = &anim_hashes[0][..12];
    let anim_p1 = &anim_hashes[1][..12];

    // AC-1: Set pivot bottom-center on first sprite, verify show --meta & unchanged hash.
    let pivot_out = run(dir, &["pivot", p0, "bottom-center"]);
    assert_eq!(code(&pivot_out), 0, "pivot failed: {}", stderr(&pivot_out));

    let meta_out = run(dir, &["show", p0, "--meta"]);
    assert_eq!(
        code(&meta_out),
        0,
        "show --meta failed: {}",
        stderr(&meta_out)
    );
    let meta_str = stdout(&meta_out);
    let meta: Value = serde_json::from_str(&meta_str).expect("parse show --meta json");
    assert_eq!(
        meta["pivot"],
        serde_json::json!({ "x": 4, "y": 8 }),
        "expected pivot {{ x: 4, y: 8 }} in --meta, got:\n{meta_str}"
    );
    assert_eq!(
        meta["hash"], *h0,
        "expected unchanged asset hash {h0} in --meta, got:\n{meta_str}"
    );

    // Default conjure export prints 2 lines and writes frames[0].origin == { x: 4, y: 8 }.
    let out_dir = dir.join("out_default");
    let exp_out = run(dir, &["export", p0, "--out", out_dir.to_str().unwrap()]);
    assert_eq!(code(&exp_out), 0, "export failed: {}", stderr(&exp_out));
    let exp_stdout = stdout(&exp_out);
    let exp_lines: Vec<&str> = exp_stdout.lines().collect();
    assert_eq!(exp_lines.len(), 2, "expected 2 lines, got: {exp_lines:?}");
    let manifest_bytes = fs::read(out_dir.join("hero.json")).expect("read manifest");
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes).expect("parse manifest");
    assert_eq!(manifest.frames[0].origin.x, 4);
    assert_eq!(manifest.frames[0].origin.y, 8);

    // Clear pivot: --meta omits pivot and export reverts to { 0, 0 }.
    let clear_out = run(dir, &["pivot", p0, "--clear"]);
    assert_eq!(
        code(&clear_out),
        0,
        "pivot --clear failed: {}",
        stderr(&clear_out)
    );
    let meta_cleared_str = stdout(&run(dir, &["show", p0, "--meta"]));
    let meta_cleared: Value =
        serde_json::from_str(&meta_cleared_str).expect("parse cleared show --meta json");
    assert!(
        meta_cleared.get("pivot").is_none(),
        "expected pivot omitted after --clear, got:\n{meta_cleared_str}"
    );
    let out_cleared = dir.join("out_cleared");
    let exp_cleared = run(dir, &["export", p0, "--out", out_cleared.to_str().unwrap()]);
    assert_eq!(code(&exp_cleared), 0);
    let manifest_cleared: Manifest =
        serde_json::from_slice(&fs::read(out_cleared.join("hero.json")).unwrap()).unwrap();
    assert_eq!(manifest_cleared.frames[0].origin.x, 0);
    assert_eq!(manifest_cleared.frames[0].origin.y, 0);

    // Re-apply bottom-center pivot for engine format checks.
    assert_eq!(code(&run(dir, &["pivot", p0, "bottom-center"])), 0);

    // AC-2: Extrude 1, padding 2.
    let out_ext = dir.join("out_extrude");
    let ext_out = run(
        dir,
        &[
            "export",
            p0,
            p1,
            "--extrude",
            "1",
            "--padding",
            "2",
            "--out",
            out_ext.to_str().unwrap(),
        ],
    );
    assert_eq!(
        code(&ext_out),
        0,
        "extrude export failed: {}",
        stderr(&ext_out)
    );
    let ext_manifest: Value =
        serde_json::from_slice(&fs::read(out_ext.join("hero.json")).unwrap()).unwrap();
    assert_eq!(ext_manifest["image"]["extrude"], 1);
    assert_eq!(ext_manifest["image"]["padding"], 2);
    assert_eq!(ext_manifest["image"]["png_width"], 22);
    assert_eq!(ext_manifest["image"]["png_height"], 10);

    // AC-3: --format godot (3 lines: .png, .png.import, .tres).
    let out_godot = dir.join("out_godot");
    let godot_out = run(
        dir,
        &[
            "export",
            anim_p0,
            anim_p1,
            "--format",
            "godot",
            "--out",
            out_godot.to_str().unwrap(),
        ],
    );
    assert_eq!(
        code(&godot_out),
        0,
        "godot export failed: {}",
        stderr(&godot_out)
    );
    let godot_stdout = stdout(&godot_out);
    let godot_lines: Vec<&str> = godot_stdout.lines().collect();
    assert_eq!(
        godot_lines.len(),
        3,
        "expected 3 lines for godot: {godot_lines:?}"
    );
    assert!(out_godot.join("walk.png").exists());
    assert!(out_godot.join("walk.png.import").exists());
    assert!(out_godot.join("walk.tres").exists());
    let tres = fs::read_to_string(out_godot.join("walk.tres")).unwrap();
    assert!(tres.contains("SpriteFrames") && tres.contains("res://walk.png"));

    // AC-4: --format aseprite (2 lines: .png, .json).
    let out_ase = dir.join("out_aseprite");
    let ase_out = run(
        dir,
        &[
            "export",
            anim_p0,
            anim_p1,
            "--format",
            "aseprite",
            "--scale",
            "2",
            "--extrude",
            "1",
            "--out",
            out_ase.to_str().unwrap(),
        ],
    );
    assert_eq!(
        code(&ase_out),
        0,
        "aseprite export failed: {}",
        stderr(&ase_out)
    );
    let ase_stdout = stdout(&ase_out);
    let ase_lines: Vec<&str> = ase_stdout.lines().collect();
    assert_eq!(
        ase_lines.len(),
        2,
        "expected 2 lines for aseprite: {ase_lines:?}"
    );
    assert!(out_ase.join("walk.png").exists());
    let ase_json: Value =
        serde_json::from_slice(&fs::read(out_ase.join("walk.json")).unwrap()).unwrap();
    assert_eq!(ase_json["meta"]["image"], "walk.png");
    assert_eq!(ase_json["frames"].as_array().unwrap().len(), 2);
    assert_eq!(ase_json["meta"]["frameTags"][0]["repeat"], "1");

    // AC-5: --format unity (2 lines: .png, .png.meta).
    let out_unity = dir.join("out_unity");
    let unity_out = run(
        dir,
        &[
            "export",
            p0,
            p1,
            "--layout",
            "grid",
            "--columns",
            "1",
            "--scale",
            "2",
            "--format",
            "unity",
            "--out",
            out_unity.to_str().unwrap(),
        ],
    );
    assert_eq!(
        code(&unity_out),
        0,
        "unity export failed: {}",
        stderr(&unity_out)
    );
    let unity_stdout = stdout(&unity_out);
    let unity_lines: Vec<&str> = unity_stdout.lines().collect();
    assert_eq!(
        unity_lines.len(),
        2,
        "expected 2 lines for unity: {unity_lines:?}"
    );
    assert!(out_unity.join("hero.png").exists());
    let meta_yaml = fs::read_to_string(out_unity.join("hero.png.meta")).unwrap();
    assert!(meta_yaml.contains("textureType: 8"));
    assert!(meta_yaml.contains("spriteMode: 2"));
    assert!(meta_yaml.contains("filterMode: 0"));
}

#[test]
fn e1_to_e3_cli_rejects_invalid_pivots_card_hashes_bad_flags_and_unsafe_stems() {
    let proj = new_project("e1-to-e3");
    let dir = &proj.0;
    let card = make_card("card-e");
    let card_hash = save_card(dir, "card.json", &card);
    let card_prefix = &card_hash[..12];

    let req = AssetRequest {
        name: "edge".to_string(),
        style_card: card.clone(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        prompt: Some("8x8".to_string()),
    };
    let a0 = make_8x8_asset(&card, 2, 3);
    let hashes = save_assets(dir, "req.json", "assets.json", &req, &[a0], &[]);
    let p0 = &hashes[0][..12];

    // E-1: out-of-bounds, negative, unknown preset, and style card hash.
    for bad_pivot in ["9,0", "-1,0", "middle"] {
        let out = run(dir, &["pivot", p0, bad_pivot]);
        assert_eq!(
            code(&out),
            2,
            "expected exit 2 for pivot {bad_pivot}, got {}: {}",
            code(&out),
            stderr(&out)
        );
    }
    let card_pivot = run(dir, &["pivot", card_prefix, "center"]);
    assert_eq!(
        code(&card_pivot),
        2,
        "expected exit 2 for card hash pivot, got {}",
        code(&card_pivot)
    );

    // E-2: out-of-range --extrude 5, --padding 17, --format bogus.
    let bad_out_dir = dir.join("should_not_exist");
    for extra in [
        vec!["--extrude", "5"],
        vec!["--padding", "17"],
        vec!["--format", "bogus"],
    ] {
        let mut args = vec!["export", p0, "--out", bad_out_dir.to_str().unwrap()];
        args.extend(extra);
        let out = run(dir, &args);
        assert_eq!(
            code(&out),
            2,
            "expected exit 2 for {args:?}, got {}: {}",
            code(&out),
            stderr(&out)
        );
        assert!(
            !bad_out_dir.exists(),
            "output dir must not be created on rejected export {args:?}"
        );
    }

    // E-3: unsafe stems `../escape` and `.hidden` across godot, unity, aseprite.
    for stem in ["../escape", ".hidden"] {
        let ren_out = run(dir, &["rename", p0, stem]);
        assert_eq!(
            code(&ren_out),
            0,
            "rename to {stem} failed: {}",
            stderr(&ren_out)
        );
        for fmt in ["godot", "unity", "aseprite"] {
            let out = run(
                dir,
                &[
                    "export",
                    p0,
                    "--format",
                    fmt,
                    "--out",
                    bad_out_dir.to_str().unwrap(),
                ],
            );
            assert_eq!(
                code(&out),
                2,
                "expected exit 2 for format={fmt} stem={stem}, got {}: {}",
                code(&out),
                stderr(&out)
            );
            assert!(
                !bad_out_dir.exists(),
                "output dir must not be created for unsafe stem {stem} ({fmt})"
            );
        }
    }
}
