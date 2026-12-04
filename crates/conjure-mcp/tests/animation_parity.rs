//! In-process MCP integration tests for `animation` support across
//! `conjure_validate`, `conjure_expand`, `conjure_save`, and `conjure_export`
//! with `manifest.animation` parity (AC-7).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_core::starter_card;
use conjure_mcp::ConjureMcp;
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
        "conjure-mcp-animation-parity-test-{}-{nanos}-{label}",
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
    tokio::time::timeout(
        std::time::Duration::from_secs(10),
        client.call_tool(CallToolRequestParams::new(name.to_owned()).with_arguments(arguments)),
    )
    .await
    .expect("call_tool timed out")
    .expect("call_tool")
}

fn first_text(result: &CallToolResult) -> String {
    match result.content.first() {
        Some(ContentBlock::Text(text)) => text.text.clone(),
        other => panic!("expected a text content block, got {other:?}"),
    }
}

#[tokio::test]
async fn mcp_validate_expand_save_and_export_support_animations_with_manifest_parity() {
    let root = temp_root("ac7");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let card = starter_card("dungeon-16bit").expect("starter card");
    let request = json!({
        "name": "hero-idle",
        "kind": {
            "type": "animation",
            "size": { "w": 4, "h": 4 },
            "frames": 2,
            "fps": 8,
            "looping": true
        },
        "style_card": card,
        "prompt": null
    });

    let compact_spec = json!({
        "type": "animation",
        "frames": [
            ["0000", "0110", "0220", "0000"],
            ["0000", "0220", "0110", "0000"]
        ]
    });

    // 1. conjure_expand
    let expand_res = call(
        &client,
        "conjure_expand",
        json!({
            "request": request,
            "spec": compact_spec
        }),
    )
    .await;
    assert_eq!(
        expand_res.is_error,
        Some(false),
        "conjure_expand failed: {}",
        first_text(&expand_res)
    );
    let expanded: serde_json::Value =
        serde_json::from_str(&first_text(&expand_res)).expect("parse expand output");
    let assets = expanded
        .get("assets")
        .cloned()
        .unwrap_or_else(|| expanded.clone());
    assert_eq!(
        assets.as_array().map(Vec::len),
        Some(2),
        "expected 2 expanded frames, got: {expanded}"
    );

    // 2. conjure_validate
    let validate_res = call(
        &client,
        "conjure_validate",
        json!({
            "request": request,
            "assets": assets
        }),
    )
    .await;
    assert_eq!(
        validate_res.is_error,
        Some(false),
        "conjure_validate failed: {}",
        first_text(&validate_res)
    );
    let report: serde_json::Value =
        serde_json::from_str(&first_text(&validate_res)).expect("parse validate output");
    assert_eq!(report["passed"], json!(true), "report: {report}");

    // 3. conjure_save
    let save_res = call(
        &client,
        "conjure_save",
        json!({
            "request": request,
            "assets": assets
        }),
    )
    .await;
    assert_eq!(
        save_res.is_error,
        Some(false),
        "conjure_save failed: {}",
        first_text(&save_res)
    );
    let saved: serde_json::Value =
        serde_json::from_str(&first_text(&save_res)).expect("parse save output");
    let hashes: Vec<String> = saved["asset_hashes"]
        .as_array()
        .expect("asset_hashes array")
        .iter()
        .map(|v| v.as_str().expect("hash string").to_string())
        .collect();
    assert_eq!(hashes.len(), 2);

    // 4. conjure_export
    let export_res = call(
        &client,
        "conjure_export",
        json!({
            "hashes": hashes
        }),
    )
    .await;
    assert_eq!(
        export_res.is_error,
        Some(false),
        "conjure_export failed: {}",
        first_text(&export_res)
    );
    let exported: serde_json::Value =
        serde_json::from_str(&first_text(&export_res)).expect("parse export output");
    assert_eq!(
        exported["manifest"]["animation"],
        json!({ "fps": 8, "looping": true }),
        "manifest should include animation metadata: {exported}"
    );

    // 5. Non-animation sprite export omits manifest.animation
    let sprite_req = json!({
        "name": "hero-static",
        "kind": {
            "type": "sprite",
            "size": { "w": 4, "h": 4 }
        },
        "style_card": card,
        "prompt": null
    });
    let sprite_assets = json!([{
        "style_card_id": card.id,
        "width": 4,
        "height": 4,
        "pixels": [0, 0, 0, 0, 0, 1, 1, 0, 0, 2, 2, 0, 0, 0, 0, 0]
    }]);
    let save_sprite = call(
        &client,
        "conjure_save",
        json!({ "request": sprite_req, "assets": sprite_assets }),
    )
    .await;
    assert_eq!(save_sprite.is_error, Some(false));
    let saved_sprite: serde_json::Value =
        serde_json::from_str(&first_text(&save_sprite)).expect("parse sprite save");
    let sprite_hash = saved_sprite["asset_hashes"][0].as_str().unwrap();
    let export_sprite = call(
        &client,
        "conjure_export",
        json!({ "hashes": [sprite_hash] }),
    )
    .await;
    assert_eq!(export_sprite.is_error, Some(false));
    let exported_sprite: serde_json::Value =
        serde_json::from_str(&first_text(&export_sprite)).expect("parse sprite export");
    assert!(
        exported_sprite["manifest"].get("animation").is_none(),
        "non-animation manifest should omit animation: {exported_sprite}"
    );
}
