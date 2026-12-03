//! In-process MCP integration tests for natural-order `conjure_list`,
//! `set` filtering, `conjure_export` `tag`/`set` selectors, and selector errors.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use conjure_core::{Asset, AssetKind, AssetRequest, Dimensions, StyleCard, starter_card};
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
        "conjure-mcp-sets-export-test-{}-{nanos}-{label}",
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

fn make_sprite(name: &str, card: &StyleCard, fill: u8) -> (AssetRequest, Asset) {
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
        pixels: vec![fill; 16],
    };
    (request, asset)
}

fn decode_png_header(b64: &str) -> (u32, u32, Vec<u8>) {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .expect("valid base64 png");
    assert!(bytes.len() >= 24, "png too short");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "invalid png signature");
    let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
    let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
    (width, height, bytes)
}

#[tokio::test]
async fn ac2_ac3_mcp_list_natural_order_and_set_filter() {
    let root = temp_root("ac2_ac3");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let store = Store::open(&root.0).expect("open store");
    let card = starter_card("dungeon-16bit").expect("starter card");

    // Save out of lexicographic/natural order.
    for (idx, name) in ["floor#10", "floor#2", "floor#0", "floor#1"]
        .iter()
        .enumerate()
    {
        let (req, asset) = make_sprite(name, &card, (idx as u8) + 1);
        store.save_assets(&req, &[asset]).expect("save floor");
    }

    let (req_t2, asset_t2) = make_sprite("tile#2", &card, 5);
    let id_t2 = store
        .save_assets(&req_t2, &[asset_t2])
        .expect("save tile#2")[0]
        .clone();
    store.tag(&id_t2, "keep").expect("tag tile#2");

    let (req_t10, asset_t10) = make_sprite("tile#10", &card, 6);
    let id_t10 = store
        .save_assets(&req_t10, &[asset_t10])
        .expect("save tile#10")[0]
        .clone();

    // Set "pack" has explicit order [tile#10, tile#2].
    store
        .set_add("pack", &[id_t10.clone(), id_t2.clone()])
        .expect("set_add pack");

    // AC-2: natural numeric order for conjure_list.
    let list_all = call(&client, "conjure_list", json!({})).await;
    assert_eq!(list_all.is_error, Some(false), "{}", first_text(&list_all));
    let all_json: serde_json::Value =
        serde_json::from_str(&first_text(&list_all)).expect("valid json");
    let all_names: Vec<&str> = all_json["assets"]
        .as_array()
        .expect("assets array")
        .iter()
        .map(|v| v["name"].as_str().expect("name"))
        .collect();
    assert_eq!(
        all_names,
        vec![
            "floor#0", "floor#1", "floor#2", "floor#10", "tile#2", "tile#10"
        ]
    );

    // AC-3: conjure_list with set: "pack" preserves exact set order [tile#10, tile#2].
    let list_pack = call(&client, "conjure_list", json!({ "set": "pack" })).await;
    assert_eq!(
        list_pack.is_error,
        Some(false),
        "{}",
        first_text(&list_pack)
    );
    let pack_json: serde_json::Value =
        serde_json::from_str(&first_text(&list_pack)).expect("valid json");
    let pack_names: Vec<&str> = pack_json["assets"]
        .as_array()
        .expect("assets array")
        .iter()
        .map(|v| v["name"].as_str().expect("name"))
        .collect();
    assert_eq!(pack_names, vec!["tile#10", "tile#2"]);

    // Intersection of set + tag.
    let list_intersect = call(
        &client,
        "conjure_list",
        json!({ "set": "pack", "tag": "keep" }),
    )
    .await;
    assert_eq!(
        list_intersect.is_error,
        Some(false),
        "{}",
        first_text(&list_intersect)
    );
    let intersect_json: serde_json::Value =
        serde_json::from_str(&first_text(&list_intersect)).expect("valid json");
    let intersect_names: Vec<&str> = intersect_json["assets"]
        .as_array()
        .expect("assets array")
        .iter()
        .map(|v| v["name"].as_str().expect("name"))
        .collect();
    assert_eq!(intersect_names, vec!["tile#2"]);
}

#[tokio::test]
async fn ac6_mcp_export_tag_and_set_selectors() {
    let root = temp_root("ac6");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let store = Store::open(&root.0).expect("open store");
    let card = starter_card("dungeon-16bit").expect("starter card");

    let (req_t10, asset_t10) = make_sprite("tile#10", &card, 1);
    let id_t10 = store
        .save_assets(&req_t10, &[asset_t10])
        .expect("save tile#10")[0]
        .clone();
    store.tag(&id_t10, "batch").expect("tag tile#10");

    let (req_t2, asset_t2) = make_sprite("tile#2", &card, 2);
    let id_t2 = store
        .save_assets(&req_t2, &[asset_t2])
        .expect("save tile#2")[0]
        .clone();
    store.tag(&id_t2, "batch").expect("tag tile#2");

    store
        .set_add("custom", &[id_t10.clone(), id_t2.clone()])
        .expect("set_add custom");

    // Export by tag: natural numeric order => tile#2 before tile#10.
    let tag_res = call(&client, "conjure_export", json!({ "tag": "batch" })).await;
    assert_eq!(tag_res.is_error, Some(false), "{}", first_text(&tag_res));
    let tag_json: serde_json::Value =
        serde_json::from_str(&first_text(&tag_res)).expect("valid json");
    let tag_frames: Vec<&str> = tag_json["manifest"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .map(|f| f["name"].as_str().expect("frame name"))
        .collect();
    assert_eq!(tag_frames, vec!["tile#2", "tile#10"]);
    let (w, h, png_tag) = decode_png_header(tag_json["png_base64"].as_str().expect("png_base64"));
    assert_eq!((w, h), (8, 4));
    let decoded_tag = conjure_export::decode_indexed_png(&png_tag).expect("decode tag png");
    assert_eq!(decoded_tag.indices[0], 2);

    // Export by set: stored set order => tile#10 before tile#2.
    let set_res = call(&client, "conjure_export", json!({ "set": "custom" })).await;
    assert_eq!(set_res.is_error, Some(false), "{}", first_text(&set_res));
    let set_json: serde_json::Value =
        serde_json::from_str(&first_text(&set_res)).expect("valid json");
    let set_frames: Vec<&str> = set_json["manifest"]["frames"]
        .as_array()
        .expect("frames")
        .iter()
        .map(|f| f["name"].as_str().expect("frame name"))
        .collect();
    assert_eq!(set_frames, vec!["tile#10", "tile#2"]);
    let (w2, h2, png_set) = decode_png_header(set_json["png_base64"].as_str().expect("png_base64"));
    assert_eq!((w2, h2), (8, 4));
    let decoded_set = conjure_export::decode_indexed_png(&png_set).expect("decode set png");
    assert_eq!(decoded_set.indices[0], 1);
    assert_ne!(png_tag, png_set);
}

#[tokio::test]
async fn e1_e2_mcp_export_selector_errors_and_mixed_cards() {
    let root = temp_root("e1_e2");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let store = Store::open(&root.0).expect("open store");
    let card_a = starter_card("dungeon-16bit").expect("starter card a");
    let mut card_b = card_a.clone();
    card_b.id = "other-card".to_string();
    card_b.name = "other-card".to_string();

    let (req_a, asset_a) = make_sprite("alpha", &card_a, 1);
    let id_a = store.save_assets(&req_a, &[asset_a]).expect("save a")[0].clone();
    store.tag(&id_a, "mixed").expect("tag a");

    let (req_b, asset_b) = make_sprite("beta", &card_b, 2);
    let id_b = store.save_assets(&req_b, &[asset_b]).expect("save b")[0].clone();
    store.tag(&id_b, "mixed").expect("tag b");

    store
        .set_add("mixed-set", &[id_a.clone(), id_b.clone()])
        .expect("set_add mixed-set");

    // E-1: mixed selectors, empty selectors, nonexistent set.
    let cases = [
        json!({ "hashes": [id_a], "tag": "mixed" }),
        json!({ "hashes": [id_a], "set": "mixed-set" }),
        json!({ "tag": "mixed", "set": "mixed-set" }),
        json!({}),
        json!({ "set": "nonexistent" }),
        // E-2: mixed style cards via tag and via set.
        json!({ "tag": "mixed" }),
        json!({ "set": "mixed-set" }),
    ];

    for args in cases {
        let res = call(&client, "conjure_export", args.clone()).await;
        assert_eq!(
            res.is_error,
            Some(true),
            "expected isError: true for {args}, got: {}",
            first_text(&res)
        );
    }
}
