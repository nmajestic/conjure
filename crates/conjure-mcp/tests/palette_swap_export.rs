//! In-process MCP integration tests for `conjure_export` `palette_swap`
//! support (AC-4, E-4, E-5).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use conjure_core::{
    Asset, AssetKind, AssetRequest, Dimensions, PaletteColor, StyleCard, starter_card,
};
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
        "conjure-mcp-palette-swap-test-{}-{nanos}-{label}",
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

async fn call(client: &Client, name: &str, arguments: serde_json::Value) -> CallToolResult {
    let arguments = arguments.as_object().cloned().expect("object arguments");
    client
        .call_tool(CallToolRequestParams::new(name.to_owned()).with_arguments(arguments))
        .await
        .expect("call_tool")
}

fn first_text(result: &CallToolResult) -> String {
    match result.content.first() {
        Some(ContentBlock::Text(text)) => text.text.clone(),
        other => panic!("expected a text content block, got {other:?}"),
    }
}

fn decode_png(b64: &str) -> conjure_export::DecodedPng {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .expect("valid base64 png");
    conjure_export::decode_indexed_png(&bytes).expect("decode indexed png")
}

fn make_card(
    id: &str,
    colors: &[(&str, &str)],
    swaps: BTreeMap<String, Vec<PaletteColor>>,
) -> StyleCard {
    let mut card = starter_card("dungeon-16bit").expect("starter card");
    card.id = id.to_string();
    card.name = format!("Card {id}");
    card.palette = colors
        .iter()
        .map(|(name, hex)| PaletteColor {
            name: (*name).to_string(),
            hex: (*hex).to_string(),
        })
        .collect();
    card.swaps = swaps;
    card
}

fn make_sprite(name: &str, card: &StyleCard, pixels: Vec<u8>) -> (AssetRequest, Asset) {
    let size = Dimensions { w: 4, h: 4 };
    let request = AssetRequest {
        name: name.to_string(),
        kind: AssetKind::Sprite { size },
        style_card: card.clone(),
        prompt: None,
    };
    let asset = Asset {
        style_card_id: card.id.clone(),
        width: 4,
        height: 4,
        pixels,
    };
    (request, asset)
}

#[tokio::test]
async fn mcp_export_supports_named_card_and_file_palette_swaps() {
    let root = temp_root("ac4");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let store = Store::open(&root.0).expect("open store");

    let night_palette = vec![
        PaletteColor {
            name: "transparent".to_string(),
            hex: "#000000".to_string(),
        },
        PaletteColor {
            name: "night_1".to_string(),
            hex: "#0a0b1a".to_string(),
        },
        PaletteColor {
            name: "night_2".to_string(),
            hex: "#141830".to_string(),
        },
        PaletteColor {
            name: "night_3".to_string(),
            hex: "#283060".to_string(),
        },
    ];
    let mut swaps = BTreeMap::new();
    swaps.insert("night".to_string(), night_palette);

    let card_c = make_card(
        "base-card",
        &[
            ("transparent", "#000000"),
            ("c1", "#112233"),
            ("c2", "#445566"),
            ("c3", "#778899"),
        ],
        swaps,
    );
    store.save_card(&card_c).expect("save card C");

    let card_c2 = make_card(
        "alt-card",
        &[
            ("transparent", "#000000"),
            ("a1", "#aa1111"),
            ("a2", "#bb2222"),
            ("a3", "#cc3333"),
        ],
        BTreeMap::new(),
    );
    let c2_hash = store.save_card(&card_c2).expect("save card C2");
    let c2_prefix = &c2_hash[..8];

    let pixels = vec![0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3];
    let (req, asset) = make_sprite("hero", &card_c, pixels);
    let asset_hash = store
        .save_assets(&req, &[asset])
        .expect("save asset")
        .into_iter()
        .next()
        .expect("hash");

    let ice_hex_path = root.0.join("ice.hex");
    std::fs::write(&ice_hex_path, "#99ccff\n#6699ff\n#3366ff\n").expect("write ice.hex");

    // Unswapped baseline.
    let base_res = call(&client, "conjure_export", json!({ "hashes": [asset_hash] })).await;
    assert_eq!(base_res.is_error, Some(false), "{}", first_text(&base_res));
    let base_json: serde_json::Value =
        serde_json::from_str(&first_text(&base_res)).expect("valid json");
    let base_png = decode_png(base_json["png_base64"].as_str().expect("png_base64"));
    assert!(base_json["manifest"].get("palette_swap").is_none());

    // 1. Named swap "night".
    let night_res = call(
        &client,
        "conjure_export",
        json!({ "hashes": [asset_hash], "palette_swap": "night" }),
    )
    .await;
    assert_eq!(
        night_res.is_error,
        Some(false),
        "{}",
        first_text(&night_res)
    );
    let night_json: serde_json::Value =
        serde_json::from_str(&first_text(&night_res)).expect("valid json");
    let night_png = decode_png(night_json["png_base64"].as_str().expect("png_base64"));
    assert_eq!(night_png.indices, base_png.indices);
    assert_eq!(
        night_png.palette,
        vec![
            [0, 0, 0],
            [0x0a, 0x0b, 0x1a],
            [0x14, 0x18, 0x30],
            [0x28, 0x30, 0x60]
        ]
    );
    assert_eq!(night_json["manifest"]["palette_swap"], "night");

    // 2. Saved card prefix swap (<C2-prefix>).
    let c2_res = call(
        &client,
        "conjure_export",
        json!({ "hashes": [asset_hash], "palette_swap": c2_prefix }),
    )
    .await;
    assert_eq!(c2_res.is_error, Some(false), "{}", first_text(&c2_res));
    let c2_json: serde_json::Value =
        serde_json::from_str(&first_text(&c2_res)).expect("valid json");
    let c2_png = decode_png(c2_json["png_base64"].as_str().expect("png_base64"));
    assert_eq!(c2_png.indices, base_png.indices);
    assert_eq!(
        c2_png.palette,
        vec![
            [0, 0, 0],
            [0xaa, 0x11, 0x11],
            [0xbb, 0x22, 0x22],
            [0xcc, 0x33, 0x33]
        ]
    );
    assert!(
        c2_json["manifest"]["palette_swap"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );

    // 3. Palette file path swap (<path/to/ice.hex>) with basename "ice.hex" in manifest.
    let ice_res = call(
        &client,
        "conjure_export",
        json!({
            "hashes": [asset_hash],
            "palette_swap": ice_hex_path.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(ice_res.is_error, Some(false), "{}", first_text(&ice_res));
    let ice_json: serde_json::Value =
        serde_json::from_str(&first_text(&ice_res)).expect("valid json");
    let ice_png = decode_png(ice_json["png_base64"].as_str().expect("png_base64"));
    assert_eq!(ice_png.indices, base_png.indices);
    assert_eq!(
        ice_png.palette,
        vec![
            [0, 0, 0],
            [0x99, 0xcc, 0xff],
            [0x66, 0x99, 0xff],
            [0x33, 0x66, 0xff]
        ]
    );
    assert_eq!(ice_json["manifest"]["palette_swap"], "ice.hex");
}

#[tokio::test]
async fn mcp_export_validates_palette_swap_and_pixel_index_bounds() {
    let root = temp_root("e4_e5");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let store = Store::open(&root.0).expect("open store");
    let card_c8 = make_card(
        "card-8",
        &[
            ("transparent", "#000000"),
            ("c1", "#111111"),
            ("c2", "#222222"),
            ("c3", "#333333"),
            ("c4", "#444444"),
            ("c5", "#555555"),
            ("c6", "#666666"),
            ("c7", "#777777"),
        ],
        BTreeMap::new(),
    );
    store.save_card(&card_c8).expect("save 8-color card");

    // Asset using only indices 0..=3.
    let (req_low, asset_low) = make_sprite(
        "low",
        &card_c8,
        vec![0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3],
    );
    let hash_low = store
        .save_assets(&req_low, &[asset_low])
        .expect("save low asset")
        .into_iter()
        .next()
        .expect("hash");

    // Asset using index 5.
    let (req_high, asset_high) = make_sprite(
        "high",
        &card_c8,
        vec![0, 1, 2, 5, 0, 1, 2, 5, 0, 1, 2, 5, 0, 1, 2, 5],
    );
    let hash_high = store
        .save_assets(&req_high, &[asset_high])
        .expect("save high asset")
        .into_iter()
        .next()
        .expect("hash");

    let short_hex_path = root.0.join("short.hex");
    std::fs::write(&short_hex_path, "#ff0000\n#00ff00\n#0000ff\n").expect("write short.hex");

    // E-4: Unknown swap name returns isError: true.
    let unknown_res = call(
        &client,
        "conjure_export",
        json!({ "hashes": [hash_low], "palette_swap": "nonexistent-swap" }),
    )
    .await;
    assert_eq!(unknown_res.is_error, Some(true));

    // E-4: Too-short swap for used pixel index (index 5 on 4-color swap) returns isError: true.
    let too_short_res = call(
        &client,
        "conjure_export",
        json!({
            "hashes": [hash_high],
            "palette_swap": short_hex_path.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(too_short_res.is_error, Some(true));

    // E-5: 4-color swap on 8-color card using only 0..=3 succeeds with 4-color PLTE PNG.
    let ok_res = call(
        &client,
        "conjure_export",
        json!({
            "hashes": [hash_low],
            "palette_swap": short_hex_path.to_string_lossy()
        }),
    )
    .await;
    assert_eq!(ok_res.is_error, Some(false), "{}", first_text(&ok_res));
    let ok_json: serde_json::Value =
        serde_json::from_str(&first_text(&ok_res)).expect("valid json");
    let ok_png = decode_png(ok_json["png_base64"].as_str().expect("png_base64"));
    assert_eq!(ok_png.palette.len(), 4);
    assert_eq!(
        ok_png.palette,
        vec![
            [0, 0, 0],
            [0xff, 0x00, 0x00],
            [0x00, 0xff, 0x00],
            [0x00, 0x00, 0xff]
        ]
    );
    assert_eq!(ok_json["manifest"]["palette_swap"], "short.hex");
}
