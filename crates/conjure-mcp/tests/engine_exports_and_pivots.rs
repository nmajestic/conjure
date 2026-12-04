//! In-process MCP integration tests for per-asset pivots, engine-specific
//! inline exports, and the 8 MiB PNG cap (Specflow 0017: AC-6, E-1, E-5).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{Asset, AssetKind, AssetRequest, Dimensions, starter_card};
use conjure_mcp::ConjureMcp;
use conjure_store::Store;
use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult, ContentBlock};
use rmcp::service::{RoleClient, RunningService};
use serde_json::json;

type Client = RunningService<RoleClient, ()>;

struct TempRoot(PathBuf);

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp_root(label: &str) -> TempRoot {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0);
    TempRoot(std::env::temp_dir().join(format!(
        "conjure-mcp-engine-exports-pivots-test-{}-{nanos}-{label}",
        std::process::id()
    )))
}

async fn spawn_server(root: &Path) -> Client {
    let (client_side, server_side) = tokio::io::duplex(65536);
    let server = ConjureMcp::new(root.to_path_buf());
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_side).await {
            let _ = running.waiting().await;
        }
    });
    ().serve(client_side).await.expect("client handshake")
}

async fn call_with_timeout(
    client: &Client,
    name: &str,
    arguments: serde_json::Value,
    timeout_secs: u64,
) -> CallToolResult {
    let arguments = arguments.as_object().cloned().expect("object arguments");
    tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs),
        client.call_tool(CallToolRequestParams::new(name.to_owned()).with_arguments(arguments)),
    )
    .await
    .expect("call_tool timed out")
    .expect("call_tool")
}

async fn call(client: &Client, name: &str, arguments: serde_json::Value) -> CallToolResult {
    call_with_timeout(client, name, arguments, 15).await
}

fn first_text(result: &CallToolResult) -> String {
    match result.content.first() {
        Some(ContentBlock::Text(text)) => text.text.clone(),
        other => panic!("expected a text content block, got {other:?}"),
    }
}

fn non_conjure_entries(root: &Path) -> Vec<PathBuf> {
    let mut entries = Vec::new();
    if let Ok(read_dir) = std::fs::read_dir(root) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.file_name().and_then(|n| n.to_str()) != Some(".conjure") {
                entries.push(path);
            }
        }
    }
    entries
}

fn make_8x8_asset(card: &conjure_core::StyleCard, fill: u8) -> Asset {
    let mut pixels = vec![0u8; 64];
    for y in 1..7 {
        for x in 1..7 {
            pixels[y * 8 + x] = fill;
        }
    }
    Asset {
        style_card_id: card.id.clone(),
        width: 8,
        height: 8,
        pixels,
    }
}

fn make_noise_asset(card: &conjure_core::StyleCard, width: u32, height: u32) -> Asset {
    let palette_len = card.palette.len() as u64;
    let count = (width as usize) * (height as usize);
    let mut pixels = Vec::with_capacity(count);
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    for _ in 0..count {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        pixels.push((state % palette_len) as u8);
    }
    Asset {
        style_card_id: card.id.clone(),
        width,
        height,
        pixels,
    }
}

#[tokio::test]
async fn ac6_mcp_set_pivot_and_engine_exports_return_inline_files_with_backcompat() {
    let root = temp_root("ac6");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let card = starter_card("dungeon-16bit").expect("starter card");
    let asset_a = make_8x8_asset(&card, 1);
    let asset_b = make_8x8_asset(&card, 2);

    let save_card = call(&client, "conjure_save_card", json!({ "style_card": card })).await;
    assert_eq!(
        save_card.is_error,
        Some(false),
        "{}",
        first_text(&save_card)
    );
    let card_hash = serde_json::from_str::<serde_json::Value>(&first_text(&save_card))
        .expect("parse save_card")["card_hash"]
        .as_str()
        .expect("card_hash")
        .to_owned();

    let req_a = AssetRequest {
        name: "crates".to_owned(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card.clone(),
        prompt: None,
    };
    let save_a = call(
        &client,
        "conjure_save",
        json!({ "request": req_a, "assets": [asset_a] }),
    )
    .await;
    assert_eq!(save_a.is_error, Some(false), "{}", first_text(&save_a));
    let hash_a = serde_json::from_str::<serde_json::Value>(&first_text(&save_a))
        .expect("parse save_a")["asset_hashes"][0]
        .as_str()
        .expect("hash_a")
        .to_owned();

    let req_b = AssetRequest {
        name: "crates_b".to_owned(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card.clone(),
        prompt: None,
    };
    let save_b = call(
        &client,
        "conjure_save",
        json!({ "request": req_b, "assets": [asset_b] }),
    )
    .await;
    assert_eq!(save_b.is_error, Some(false), "{}", first_text(&save_b));
    let hash_b = serde_json::from_str::<serde_json::Value>(&first_text(&save_b))
        .expect("parse save_b")["asset_hashes"][0]
        .as_str()
        .expect("hash_b")
        .to_owned();

    // 1. Set pivot with preset "bottom-center" -> { x: 4, y: 8 }.
    let set_preset = call(
        &client,
        "conjure_set_pivot",
        json!({ "hash": hash_a, "pivot": "bottom-center" }),
    )
    .await;
    assert_eq!(
        set_preset.is_error,
        Some(false),
        "{}",
        first_text(&set_preset)
    );
    let preset_json: serde_json::Value =
        serde_json::from_str(&first_text(&set_preset)).expect("parse set_preset");
    assert_eq!(preset_json["hash"], hash_a);
    assert_eq!(preset_json["pivot"], json!({ "x": 4, "y": 8 }));

    let store = Store::open(&root.0).expect("open store");
    assert_eq!(
        store.get_pivot(&hash_a).expect("get_pivot"),
        Some(conjure_core::Pivot { x: 4, y: 8 })
    );

    // 2. Set pivot with explicit { x: 2, y: 6 }.
    let set_coords = call(
        &client,
        "conjure_set_pivot",
        json!({ "hash": hash_a, "pivot": { "x": 2, "y": 6 } }),
    )
    .await;
    assert_eq!(
        set_coords.is_error,
        Some(false),
        "{}",
        first_text(&set_coords)
    );
    let coords_json: serde_json::Value =
        serde_json::from_str(&first_text(&set_coords)).expect("parse set_coords");
    assert_eq!(coords_json["hash"], hash_a);
    assert_eq!(coords_json["pivot"], json!({ "x": 2, "y": 6 }));
    assert_eq!(
        store.get_pivot(&hash_a).expect("get_pivot"),
        Some(conjure_core::Pivot { x: 2, y: 6 })
    );

    // 3. Clear pivot with null.
    let clear_pivot = call(
        &client,
        "conjure_set_pivot",
        json!({ "hash": hash_a, "pivot": null }),
    )
    .await;
    assert_eq!(
        clear_pivot.is_error,
        Some(false),
        "{}",
        first_text(&clear_pivot)
    );
    let clear_json: serde_json::Value =
        serde_json::from_str(&first_text(&clear_pivot)).expect("parse clear_pivot");
    assert_eq!(clear_json["hash"], hash_a);
    assert_eq!(clear_json["pivot"], serde_json::Value::Null);
    assert_eq!(store.get_pivot(&hash_a).expect("get_pivot"), None);

    // Re-set pivot on asset_a for export origin verification.
    let reset_pivot = call(
        &client,
        "conjure_set_pivot",
        json!({ "hash": hash_a, "pivot": "bottom-center" }),
    )
    .await;
    assert_eq!(reset_pivot.is_error, Some(false));

    // E-1: Invalid pivots & style card hash must return is_error == Some(true) with zero writes.
    for invalid_call in [
        json!({ "hash": hash_a, "pivot": { "x": 9, "y": 0 } }),
        json!({ "hash": hash_a, "pivot": { "x": -1, "y": 0 } }),
        json!({ "hash": hash_a, "pivot": "unknown-preset" }),
        json!({ "hash": card_hash, "pivot": "center" }),
    ] {
        let err = call(&client, "conjure_set_pivot", invalid_call).await;
        assert_eq!(
            err.is_error,
            Some(true),
            "expected error for invalid pivot, got: {}",
            first_text(&err)
        );
    }
    assert_eq!(
        store.get_pivot(&hash_a).expect("pivot unchanged"),
        Some(conjure_core::Pivot { x: 4, y: 8 })
    );

    // 4. Default conjure_export (omitted format) preserves exact { png_base64, manifest } shape.
    let default_export = call(
        &client,
        "conjure_export",
        json!({
            "hashes": [hash_a, hash_b]
        }),
    )
    .await;
    assert_eq!(
        default_export.is_error,
        Some(false),
        "{}",
        first_text(&default_export)
    );
    let default_json: serde_json::Value =
        serde_json::from_str(&first_text(&default_export)).expect("parse default_export");
    assert!(default_json.get("png_base64").is_some());
    assert!(default_json.get("manifest").is_some());
    assert!(default_json.get("format").is_none());
    assert!(default_json.get("files").is_none());
    assert_eq!(
        default_json["manifest"]["frames"][0]["origin"],
        json!({ "x": 4, "y": 8 })
    );
    assert_eq!(
        default_json["manifest"]["frames"][1]["origin"],
        json!({ "x": 0, "y": 0 })
    );

    // 5. Engine-specific inline exports ("godot", "aseprite", "unity") with extrude & padding.
    for (format, expected_names) in [
        ("godot", vec!["crates.png.import", "crates.tres"]),
        ("aseprite", vec!["crates.json"]),
        ("unity", vec!["crates.png.meta"]),
    ] {
        let res = call(
            &client,
            "conjure_export",
            json!({
                "hashes": [hash_a, hash_b],
                "format": format,
                "extrude": 1,
                "padding": 1
            }),
        )
        .await;
        assert_eq!(res.is_error, Some(false), "{format}: {}", first_text(&res));
        let parsed: serde_json::Value =
            serde_json::from_str(&first_text(&res)).expect("parse engine export");
        assert!(parsed.get("png_base64").and_then(|v| v.as_str()).is_some());
        assert_eq!(parsed["format"], format);
        let files = parsed["files"].as_array().expect("files array");
        let names: Vec<&str> = files
            .iter()
            .map(|f| f["name"].as_str().expect("file name"))
            .collect();
        assert_eq!(names, expected_names, "unexpected file names for {format}");
        for file in files {
            assert!(
                !file["content"].as_str().expect("file content").is_empty(),
                "empty content in {format}"
            );
        }
    }

    assert!(
        non_conjure_entries(&root.0).is_empty(),
        "expected zero files written outside .conjure/, found: {:?}",
        non_conjure_entries(&root.0)
    );
}

#[tokio::test]
async fn e5_mcp_export_refuses_extruded_scaled_png_over_8_mib_cap() {
    let root = temp_root("e5");
    let store = Store::create(&root.0).expect("create store");
    let mut card = starter_card("dungeon-16bit").expect("starter card");
    card.palette = (0u8..32)
        .map(|i| conjure_core::PaletteColor {
            hex: format!(
                "#{:02x}{:02x}{:02x}",
                i.wrapping_mul(8),
                i.wrapping_mul(16),
                i.wrapping_mul(24)
            ),
            name: format!("c{i}"),
        })
        .collect();
    store.save_card(&card).expect("save style card");

    let client = spawn_server(&root.0).await;
    let mut refused = false;
    for size in [3072u32, 4096] {
        let asset = make_noise_asset(&card, size, size);
        let req = AssetRequest {
            name: "big-noise".to_owned(),
            kind: AssetKind::Sprite {
                size: Dimensions { w: size, h: size },
            },
            style_card: card.clone(),
            prompt: None,
        };
        let hash = store
            .save_assets(&req, &[asset])
            .expect("save noise asset")
            .into_iter()
            .next()
            .expect("saved hash");

        let res = call_with_timeout(
            &client,
            "conjure_export",
            json!({
                "hashes": [hash],
                "format": "godot",
                "extrude": 1,
                "scale": 1
            }),
            30,
        )
        .await;

        if res.is_error == Some(true) {
            let msg = first_text(&res);
            assert!(
                msg.contains("8 MiB"),
                "expected error message to mention '8 MiB', got: {msg}"
            );
            refused = true;
            break;
        }
    }
    assert!(refused, "expected oversize export to be refused");
    assert!(
        non_conjure_entries(&root.0).is_empty(),
        "expected zero files written outside .conjure/, found: {:?}",
        non_conjure_entries(&root.0)
    );
}
