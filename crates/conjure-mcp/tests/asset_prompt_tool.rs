//! In-process MCP integration test for `conjure_generate` passing
//! `request.prompt` to the model over a real `rmcp` duplex transport.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_mcp::ConjureMcp;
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
        "conjure-mcp-asset-prompt-test-{}-{nanos}-{label}",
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
async fn ac2_mcp_conjure_generate_passes_request_prompt_to_model() {
    let root = temp_root("ac2");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let server = MockServer::start_async().await;
    let spec_text = sample_compact_spec_json();
    let mock = server
        .mock_async(|when, then| {
            when.method(POST)
                .path("/chat/completions")
                .body_includes("crystal lantern");
            then.status(200).json_body(json!({
                "choices": [{
                    "message": { "content": spec_text }
                }]
            }));
        })
        .await;

    let card = conjure_core::starter_card("dungeon-16bit").expect("starter card");
    let res = call(
        &client,
        "conjure_generate",
        json!({
            "request": {
                "name": "crystal-lantern",
                "kind": { "type": "sprite", "size": { "w": 4, "h": 4 } },
                "style_card": card,
                "prompt": "crystal lantern"
            },
            "provider": "http",
            "base_url": server.base_url(),
            "model": "test-model"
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
    let assets: Vec<conjure_core::Asset> =
        serde_json::from_value(body["assets"].clone()).expect("valid assets");
    assert!(!assets.is_empty(), "expected at least one returned asset");
    let request = conjure_core::AssetRequest {
        name: "crystal-lantern".to_string(),
        kind: conjure_core::AssetKind::Sprite {
            size: conjure_core::Dimensions { w: 4, h: 4 },
        },
        style_card: card,
        prompt: Some("crystal lantern".to_string()),
    };
    assert!(
        conjure_core::verify_request(&request, &assets).passed,
        "expected all returned assets to be verified: {assets:?}"
    );
    assert!(
        mock.calls_async().await >= 1,
        "expected mock server to be hit at least once"
    );
}
