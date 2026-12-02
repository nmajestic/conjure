//! In-process MCP integration tests for `conjure_generate` with
//! `reference_hashes`, `refine_from`, and `refine_instruction`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::{Asset, AssetKind, AssetRequest, Dimensions, starter_card, verify_request};
use conjure_mcp::ConjureMcp;
use conjure_store::Store;
use httpmock::prelude::*;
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
        "conjure-mcp-generate-refine-refs-{}-{nanos}-{label}",
        std::process::id()
    )))
}

async fn spawn_server(root: &Path) -> Client {
    let (client_side, server_side) = tokio::io::duplex(4096);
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

fn make_sprite_asset(card_id: &str, w: u32, h: u32, fill: u8) -> Asset {
    Asset {
        width: w,
        height: h,
        style_card_id: card_id.to_string(),
        pixels: vec![fill; (w * h) as usize],
    }
}

fn sample_compact_spec_json() -> String {
    json!({
        "type": "sprite",
        "rows": [
            "0110",
            "1221",
            "1221",
            "0110"
        ]
    })
    .to_string()
}

#[tokio::test]
async fn ac5_mcp_conjure_generate_with_reference_hashes_and_refinement() {
    let root = temp_root("ac5");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let card = starter_card("dungeon-16bit").expect("starter card");
    let store = Store::open(&root.0).expect("open store");
    let saved_request = AssetRequest {
        name: "saved-exemplar".to_string(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: card.clone(),
        prompt: None,
    };
    let saved_asset = make_sprite_asset(&card.id, 4, 4, 2);
    let saved_hashes = store
        .save_assets(&saved_request, &[saved_asset])
        .expect("save exemplar");
    let saved_hash = saved_hashes[0].clone();

    let server = MockServer::start_async().await;
    let spec_text = sample_compact_spec_json();
    let mock = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/chat/completions")
                .body_includes("2222")
                .body_includes("0110")
                .body_includes("brighter outline");
            then.status(200).json_body(json!({
                "choices": [{
                    "message": { "content": spec_text }
                }]
            }));
        })
        .await;

    let res = call(
        &client,
        "conjure_generate",
        json!({
            "request": {
                "name": "refined-lantern",
                "kind": { "type": "sprite", "size": { "w": 4, "h": 4 } },
                "style_card": card
            },
            "provider": "http",
            "base_url": server.base_url(),
            "model": "test-model",
            "reference_hashes": [saved_hash],
            "refine_from": {
                "type": "sprite",
                "rows": ["0000", "0110", "0110", "0000"]
            },
            "refine_instruction": "brighter outline"
        }),
    )
    .await;

    assert_eq!(
        res.is_error,
        Some(false),
        "tool error: {}",
        first_text(&res)
    );
    let body: serde_json::Value = serde_json::from_str(&first_text(&res)).expect("valid json");
    assert_eq!(body["used_fallback"].as_bool(), Some(false));
    let assets: Vec<Asset> = serde_json::from_value(body["assets"].clone()).expect("valid assets");
    assert!(!assets.is_empty(), "expected at least one returned asset");

    let request = AssetRequest {
        name: "refined-lantern".to_string(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: card,
        prompt: None,
    };
    assert!(
        verify_request(&request, &assets).passed,
        "expected all returned assets to be verified: {assets:?}"
    );
    assert!(
        mock.calls_async().await >= 1,
        "expected mock server to be hit at least once"
    );
}

#[tokio::test]
async fn e1_e2_e3_mcp_conjure_generate_rejects_invalid_refine_and_reference_params() {
    let root = temp_root("e1-e2-e3");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let dungeon_card = starter_card("dungeon-16bit").expect("dungeon card");
    let gameboy_card = starter_card("gameboy-4color").expect("gameboy card");
    let store = Store::open(&root.0).expect("open store");

    let compact_req = AssetRequest {
        name: "compact-ref".to_string(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: dungeon_card.clone(),
        prompt: None,
    };
    let compact_hash = store
        .save_assets(
            &compact_req,
            &[make_sprite_asset(&dungeon_card.id, 4, 4, 1)],
        )
        .expect("save compact")[0]
        .clone();

    let oversized_req = AssetRequest {
        name: "oversized-ref".to_string(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 33, h: 16 },
        },
        style_card: dungeon_card.clone(),
        prompt: None,
    };
    let oversized_hash = store
        .save_assets(
            &oversized_req,
            &[make_sprite_asset(&dungeon_card.id, 33, 16, 1)],
        )
        .expect("save oversized")[0]
        .clone();

    let other_card_req = AssetRequest {
        name: "gameboy-ref".to_string(),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: gameboy_card.clone(),
        prompt: None,
    };
    let other_card_hash = store
        .save_assets(
            &other_card_req,
            &[make_sprite_asset(&gameboy_card.id, 4, 4, 1)],
        )
        .expect("save gameboy")[0]
        .clone();

    let server = MockServer::start_async().await;
    let spec_text = sample_compact_spec_json();
    let mock = server
        .mock_async(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200).json_body(json!({
                "choices": [{
                    "message": { "content": spec_text }
                }]
            }));
        })
        .await;

    let base_request = json!({
        "name": "invalid-test",
        "kind": { "type": "sprite", "size": { "w": 4, "h": 4 } },
        "style_card": dungeon_card
    });
    let valid_refine_from = json!({
        "type": "sprite",
        "rows": ["0000", "0110", "0110", "0000"]
    });

    let cases = [
        (
            "blank refine_instruction",
            json!({
                "request": base_request,
                "provider": "http",
                "base_url": server.base_url(),
                "model": "test-model",
                "refine_from": valid_refine_from,
                "refine_instruction": "   "
            }),
        ),
        (
            "refine_from without refine_instruction",
            json!({
                "request": base_request,
                "provider": "http",
                "base_url": server.base_url(),
                "model": "test-model",
                "refine_from": valid_refine_from
            }),
        ),
        (
            "refine_instruction without refine_from",
            json!({
                "request": base_request,
                "provider": "http",
                "base_url": server.base_url(),
                "model": "test-model",
                "refine_instruction": "brighter outline"
            }),
        ),
        (
            "3 reference_hashes",
            json!({
                "request": base_request,
                "provider": "http",
                "base_url": server.base_url(),
                "model": "test-model",
                "reference_hashes": [compact_hash.clone(), compact_hash.clone(), compact_hash]
            }),
        ),
        (
            "oversized 33x16 saved asset hash",
            json!({
                "request": base_request,
                "provider": "http",
                "base_url": server.base_url(),
                "model": "test-model",
                "reference_hashes": [oversized_hash]
            }),
        ),
        (
            "saved asset hash from different style card",
            json!({
                "request": base_request,
                "provider": "http",
                "base_url": server.base_url(),
                "model": "test-model",
                "reference_hashes": [other_card_hash]
            }),
        ),
    ];

    for (label, args) in cases {
        let res = call(&client, "conjure_generate", args).await;
        assert_eq!(
            res.is_error,
            Some(true),
            "expected error for case '{label}', got: {}",
            first_text(&res)
        );
    }

    assert_eq!(
        mock.calls_async().await,
        0,
        "expected 0 mock server hits for all invalid cases"
    );
}
