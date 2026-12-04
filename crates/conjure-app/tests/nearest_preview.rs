//! Acceptance tests for Run 0004: Rune revision upgrade and crisp
//! nearest-neighbor pixel-art preview scaling.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style};
use conjure_core::{Asset, AssetKind, AssetRequest, StyleCard};
use conjure_store::Store;
use rune::{Env, Runtime};

use conjure_app::pixels::{CHECKER_DARK, CHECKER_LIGHT};
use conjure_app::state::AppState;

static PREVIEW_LOCK: Mutex<()> = Mutex::new(());

fn lock_preview() -> MutexGuard<'static, ()> {
    PREVIEW_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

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
    TempRoot(std::env::temp_dir().join(format!(
        "conjure-nearest-preview-{}-{}-{label}",
        std::process::id(),
        nonce()
    )))
}

struct TempScript(PathBuf);

impl Drop for TempScript {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn script_file(body: &str) -> TempScript {
    let path = std::env::temp_dir().join(format!(
        "conjure-nearest-script-{}-{}",
        std::process::id(),
        nonce()
    ));
    std::fs::write(&path, body).unwrap();
    TempScript(path)
}

fn seed_sprite_store(root: &Path, width: u32, height: u32, pixels: Vec<u8>) -> String {
    let store = Store::create(root).expect("store creates");
    let card = StyleCard {
        id: "nearest-test".into(),
        name: "Nearest Test".into(),
        palette: vec![
            PaletteColor {
                name: "transparent".into(),
                hex: "#000000".into(),
            },
            PaletteColor {
                name: "red".into(),
                hex: "#ff0000".into(),
            },
            PaletteColor {
                name: "green".into(),
                hex: "#00ff00".into(),
            },
            PaletteColor {
                name: "blue".into(),
                hex: "#0000ff".into(),
            },
            PaletteColor {
                name: "white".into(),
                hex: "#ffffff".into(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions {
                w: width,
                h: height,
            },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#000000".into(),
            shading: Shading::Flat,
            proportions: "1:1".into(),
            era: "16-bit".into(),
            theme: "test".into(),
            notes: None,
        },
        swaps: Default::default(),
    };
    let request = AssetRequest {
        name: "test-sprite".into(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions {
                w: width,
                h: height,
            },
        },
        style_card: card,
    };
    let asset = Asset {
        style_card_id: "nearest-test".into(),
        width,
        height,
        pixels,
    };
    let hashes = store.save_assets(&request, &[asset]).expect("save asset");
    let hash = hashes.into_iter().next().expect("saved hash");
    hash[..hash.len().min(8)].to_string()
}

fn decode_png_rgb(path: &Path) -> (u32, u32, Vec<[u8; 3]>) {
    let file = File::open(path).expect("open snapped PNG");
    let decoder = png::Decoder::new(BufReader::new(file));
    let mut reader = decoder.read_info().expect("read PNG info");
    let mut buf = vec![0; reader.output_buffer_size().expect("PNG buffer size")];
    let info = reader.next_frame(&mut buf).expect("decode PNG frame");
    let bytes = &buf[..info.buffer_size()];
    let pixels = match info.color_type {
        png::ColorType::Rgba => bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2]])
            .collect(),
        png::ColorType::Rgb => bytes.as_chunks::<3>().0.to_vec(),
        other => panic!("unexpected PNG color type: {other:?}"),
    };
    (info.width, info.height, pixels)
}

fn snap_preview(
    root: &Path,
    out: &Path,
    name: &str,
    script_body: &str,
    at: &str,
) -> (u32, u32, Vec<[u8; 3]>) {
    std::fs::create_dir_all(out).unwrap();
    let png = out.join(format!("{name}.png"));
    let script = script_file(script_body);
    let status = Command::new(env!("CARGO_BIN_EXE_conjure-app"))
        .current_dir(root)
        .args([
            "--snap",
            png.to_str().unwrap(),
            "--crop",
            "preview",
            "--size",
            "1100x760",
            "--scale",
            "1",
            "--script",
            script.0.to_str().unwrap(),
            "--at",
            at,
        ])
        .status()
        .expect("conjure-app --snap ran");
    assert!(status.success(), "--snap exited with {status}");
    let meta = std::fs::metadata(&png).expect("PNG exists");
    assert!(meta.len() > 0, "PNG is empty");
    decode_png_rgb(&png)
}

fn max_channel_diff(a: [u8; 3], b: [u8; 3]) -> u8 {
    a[0].abs_diff(b[0])
        .max(a[1].abs_diff(b[1]))
        .max(a[2].abs_diff(b[2]))
}

fn assert_crisp_interior(w: u32, h: u32, pixels: &[[u8; 3]], allowed: &[[u8; 3]]) {
    assert!(w > 2 && h > 2, "expected upscaled preview, got {w}x{h}");
    let mut blurred = 0usize;
    let mut non_exact = 0usize;
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let px = pixels[(y * w + x) as usize];
            let min_diff = allowed
                .iter()
                .map(|&c| max_channel_diff(px, c))
                .min()
                .unwrap();
            if min_diff > 10 {
                blurred += 1;
            } else if min_diff > 2 {
                non_exact += 1;
            }
        }
    }
    assert_eq!(
        blurred, 0,
        "found {blurred} blurred interior pixels differing by >10 from all allowed colors"
    );
    assert_eq!(
        non_exact, 0,
        "found {non_exact} interior pixels differing by >2 from all allowed colors"
    );
}

#[test]
fn ac1_upscaled_sprite_preview_has_crisp_nearest_edges() {
    let _guard = lock_preview();
    let root = temp_root("ac1");
    let out = temp_root("ac1-out");
    // 2x2 sprite with 4 distinct opaque colors: red (1), green (2), blue (3), white (4).
    let hash = seed_sprite_store(&root.0, 2, 2, vec![1, 2, 3, 4]);

    let script = format!(r#"[{{"t": 0.1, "key": "browse-asset-{hash}"}}]"#);
    let (w, h, pixels) = snap_preview(&root.0, &out.0, "ac1", &script, "0.5");

    let allowed = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
    for &color in &allowed {
        assert!(
            pixels.iter().any(|&px| max_channel_diff(px, color) <= 2),
            "expected palette color {color:?} to appear in {w}x{h} preview"
        );
    }
    assert_crisp_interior(w, h, &pixels, &allowed);
}

#[test]
fn ac2_workspace_pins_target_rune_revision() {
    let _guard = lock_preview();
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");

    let target_rev = "49e88231aa09fdd9467d2febd2180b5c396ef8d6";
    let old_rev = "1505f9210322e9bc75bf0f67c4134dde950fa9d2";

    for cargo_toml in [
        workspace_root.join("Cargo.toml"),
        manifest_dir.join("Cargo.toml"),
    ] {
        let content = std::fs::read_to_string(&cargo_toml)
            .unwrap_or_else(|e| panic!("read {}: {e}", cargo_toml.display()));
        assert!(
            content.contains(target_rev),
            "{} must pin anomalyco/rune to {target_rev}",
            cargo_toml.display()
        );
        assert!(
            !content.contains(old_rev),
            "{} must not reference old revision {old_rev}",
            cargo_toml.display()
        );
    }

    let root = temp_root("ac2");
    let out = temp_root("ac2-out");
    seed_sprite_store(&root.0, 2, 2, vec![1, 2, 3, 4]);
    std::fs::create_dir_all(&out.0).unwrap();
    let png = out.0.join("ac2.png");
    let status = Command::new(env!("CARGO_BIN_EXE_conjure-app"))
        .current_dir(&root.0)
        .args(["--snap", png.to_str().unwrap(), "--size", "1100x760"])
        .status()
        .expect("conjure-app --snap ran");
    assert!(status.success(), "--snap exited with {status}");
    let (w, h, _pixels) = decode_png_rgb(&png);
    assert!(w > 0 && h > 0, "smoke snap produced empty image");
}

#[test]
fn ac3_transparent_and_opaque_preview_crisp_across_zoom_levels() {
    let _guard = lock_preview();
    let root = temp_root("ac3");
    let out = temp_root("ac3-out");
    // 2x2 sprite mixing transparent (0) and opaque red (1), ensuring both
    // checkerboard tones and red appear at 1x, 2x, 4x, and 8x.
    let hash = seed_sprite_store(&root.0, 2, 2, vec![0, 0, 1, 0]);

    // Verify zoom clamping via bare Runtime.
    let mut rt = Runtime::new(
        AppState::init_from(&root.0),
        conjure_app::ui::view,
        (1100.0, 760.0),
        Env::new(true, 1.0),
    );
    rt.frame(1.0 / 60.0);
    let asset_key = format!("browse-asset-{hash}");
    let (ax, ay) = rt
        .find(&asset_key)
        .unwrap_or_else(|| panic!("missing {asset_key}"));
    rt.pointer_down(ax, ay);
    rt.pointer_up(ax, ay);
    rt.frame(1.0 / 60.0);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.zoom, 1);
    let (zx, zy) = rt.find("zoom-out").expect("missing zoom-out");
    rt.pointer_down(zx, zy);
    rt.pointer_up(zx, zy);
    rt.frame(1.0 / 60.0);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(rt.state.zoom, 1, "zoom-out should clamp at 1");

    for id in ["zoom-in", "zoom-in", "zoom-in", "zoom-in"] {
        let (x, y) = rt.find(id).unwrap_or_else(|| panic!("missing {id}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
    }
    assert_eq!(rt.state.zoom, 8, "zoom-in should clamp at 8");

    let checker_light = [CHECKER_LIGHT[0], CHECKER_LIGHT[1], CHECKER_LIGHT[2]];
    let checker_dark = [CHECKER_DARK[0], CHECKER_DARK[1], CHECKER_DARK[2]];
    let red = [255, 0, 0];
    let allowed = [checker_light, checker_dark, red];

    let zoom_scripts = [
        (
            "1x",
            format!(r#"[{{"t": 0.1, "key": "browse-asset-{hash}"}}]"#),
            "0.5",
        ),
        (
            "2x",
            format!(
                r#"[{{"t": 0.1, "key": "browse-asset-{hash}"}}, {{"t": 0.3, "key": "zoom-in"}}]"#
            ),
            "0.6",
        ),
        (
            "4x",
            format!(
                r#"[{{"t": 0.1, "key": "browse-asset-{hash}"}}, {{"t": 0.3, "key": "zoom-in"}}, {{"t": 0.45, "key": "zoom-in"}}]"#
            ),
            "0.7",
        ),
        (
            "8x",
            format!(
                r#"[{{"t": 0.1, "key": "browse-asset-{hash}"}}, {{"t": 0.3, "key": "zoom-in"}}, {{"t": 0.45, "key": "zoom-in"}}, {{"t": 0.6, "key": "zoom-in"}}]"#
            ),
            "0.8",
        ),
    ];

    for (label, script, at) in zoom_scripts {
        let (w, h, pixels) = snap_preview(&root.0, &out.0, &format!("ac3-{label}"), &script, at);
        for &color in &allowed {
            assert!(
                pixels.iter().any(|&px| max_channel_diff(px, color) <= 2),
                "zoom {label}: expected color {color:?} in {w}x{h} preview"
            );
        }
        assert_crisp_interior(w, h, &pixels, &allowed);
    }
}

#[test]
fn e1_non_square_sprite_preserves_aspect_and_crisp_edges() {
    let _guard = lock_preview();
    let root = temp_root("e1");
    let out = temp_root("e1-out");
    // 2x4 sprite with contrasting opaque colors.
    let hash = seed_sprite_store(&root.0, 2, 4, vec![1, 2, 3, 4, 4, 3, 2, 1]);

    let script = format!(r#"[{{"t": 0.1, "key": "browse-asset-{hash}"}}]"#);
    let (w, h, pixels) = snap_preview(&root.0, &out.0, "e1", &script, "0.5");

    let ratio = w as f32 / h as f32;
    assert!(
        (ratio - 0.5).abs() < 0.02,
        "expected 1:2 aspect ratio (~0.5), got {w}x{h} (ratio {ratio:.4})"
    );
    let allowed = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
    assert_crisp_interior(w, h, &pixels, &allowed);
}
