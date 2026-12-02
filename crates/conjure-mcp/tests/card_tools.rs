//! In-process MCP integration tests for `conjure_generate_card` and
//! `conjure_save_card` over a real `rmcp` duplex transport.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_mcp::ConjureMcp;
use httpmock::prelude::*;
use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult, ContentBlock};
use rmcp::service::{RoleClient, RunningService};
use serde_json::json;
use tokio::sync::Mutex;

type Client = RunningService<RoleClient, ()>;

static ENV_LOCK: Mutex<()> = Mutex::const_new(());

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
        "conjure-mcp-card-tools-test-{}-{nanos}-{label}",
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

fn sample_valid_card() -> serde_json::Value {
    json!({
        "id": "forest-moss",
        "name": "Forest Moss",
        "grid": {
            "tile_size": { "w": 16, "h": 16 },
            "unit_scale": 1
        },
        "style": {
            "outline": "one",
            "outline_color": "#1a1c2c",
            "shading": "two_tone",
            "proportions": "chibi",
            "era": "16-bit",
            "theme": "forest"
        },
        "palette": [
            { "name": "ink", "hex": "#1a1c2c" },
            { "name": "moss", "hex": "#38b764" },
            { "name": "leaf", "hex": "#a7f070" },
            { "name": "bark", "hex": "#5d275d" }
        ]
    })
}

fn is_hex_64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn write_opencode_stub(dir: &Path, card: &serde_json::Value) -> PathBuf {
    std::fs::create_dir_all(dir).expect("create stub dir");
    let stub_path = dir.join("opencode-stub.sh");
    let card_str = serde_json::to_string(card).expect("serialize card");
    let event = json!({
        "type": "text",
        "part": { "text": card_str }
    });
    let event_str = serde_json::to_string(&event).expect("serialize event");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' '{}'\n",
        event_str.replace('\'', "'\\''")
    );
    std::fs::write(&stub_path, script).expect("write stub");
    let mut perms = std::fs::metadata(&stub_path)
        .expect("metadata")
        .permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&stub_path, perms).expect("chmod");
    stub_path
}

#[tokio::test]
async fn ac7_mcp_generate_card_and_save_card() {
    let root = temp_root("ac7");
    let client = spawn_server(&root.0).await;

    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    // 1. Offline provider
    let offline_res = call(
        &client,
        "conjure_generate_card",
        json!({
            "prompt": "cozy 16-bit forest moss",
            "provider": "offline"
        }),
    )
    .await;
    assert_eq!(offline_res.is_error, Some(false));
    let offline_json: serde_json::Value =
        serde_json::from_str(&first_text(&offline_res)).expect("offline json");
    assert!(offline_json.get("style_card").is_some());
    assert!(offline_json.get("repairs_used").is_some());

    // 2. HTTP provider via httpmock
    let server = MockServer::start_async().await;
    let card_for_http = sample_valid_card();
    let card_text = serde_json::to_string(&card_for_http).expect("serialize card");
    let _mock = server
        .mock_async(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200).json_body(json!({
                "choices": [{
                    "message": { "content": card_text }
                }]
            }));
        })
        .await;

    let http_res = call(
        &client,
        "conjure_generate_card",
        json!({
            "prompt": "cozy 16-bit forest moss",
            "provider": "http",
            "base_url": server.base_url(),
            "model": "test-model"
        }),
    )
    .await;
    assert_eq!(http_res.is_error, Some(false));
    let http_json: serde_json::Value =
        serde_json::from_str(&first_text(&http_res)).expect("http json");
    assert!(http_json.get("style_card").is_some());
    assert!(http_json.get("repairs_used").is_some());

    // 3. OpenCode provider via executable stub
    let stub_path = write_opencode_stub(&root.0.join("bin"), &sample_valid_card());
    let opencode_res = {
        let _guard = ENV_LOCK.lock().await;
        let prev = std::env::var_os("CONJURE_OPENCODE_BIN");
        unsafe { std::env::set_var("CONJURE_OPENCODE_BIN", &stub_path) };
        let res = call(
            &client,
            "conjure_generate_card",
            json!({
                "prompt": "cozy 16-bit forest moss",
                "provider": "opencode",
                "model": "test-model"
            }),
        )
        .await;
        match prev {
            Some(v) => unsafe { std::env::set_var("CONJURE_OPENCODE_BIN", v) },
            None => unsafe { std::env::remove_var("CONJURE_OPENCODE_BIN") },
        }
        res
    };
    assert_eq!(opencode_res.is_error, Some(false));
    let opencode_json: serde_json::Value =
        serde_json::from_str(&first_text(&opencode_res)).expect("opencode json");
    assert!(opencode_json.get("style_card").is_some());
    assert!(opencode_json.get("repairs_used").is_some());

    // 4. Save returned card via conjure_save_card and verify in conjure_list
    let save_res = call(
        &client,
        "conjure_save_card",
        json!({ "style_card": offline_json["style_card"] }),
    )
    .await;
    assert_eq!(save_res.is_error, Some(false));
    let save_json: serde_json::Value =
        serde_json::from_str(&first_text(&save_res)).expect("save json");
    let card_hash = save_json["card_hash"].as_str().expect("card_hash string");
    assert!(
        is_hex_64(card_hash),
        "expected 64-char hex, got {card_hash}"
    );

    let list_res = call(&client, "conjure_list", json!({})).await;
    assert_eq!(list_res.is_error, Some(false));
    let list_json: serde_json::Value =
        serde_json::from_str(&first_text(&list_res)).expect("list json");
    let cards = list_json["cards"].as_array().expect("cards array");
    assert!(
        cards.iter().any(|c| c["hash"].as_str() == Some(card_hash)),
        "saved card hash {card_hash} not found in conjure_list: {list_json}"
    );

    // 5. Invalid card returns is_error == Some(false) with {"ok": false, "error": "..."}
    let mut invalid_card = sample_valid_card();
    invalid_card["id"] = json!("");
    let invalid_res = call(
        &client,
        "conjure_save_card",
        json!({ "style_card": invalid_card }),
    )
    .await;
    assert_eq!(invalid_res.is_error, Some(false));
    let invalid_json: serde_json::Value =
        serde_json::from_str(&first_text(&invalid_res)).expect("invalid json");
    assert_eq!(invalid_json["ok"], json!(false));
    assert!(
        invalid_json["error"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "expected non-empty error string, got {invalid_json}"
    );
}

#[tokio::test]
async fn e1_e2_e3_mcp_generate_card_rejects_bad_inputs() {
    let root = temp_root("e1-e2-e3");
    let client = spawn_server(&root.0).await;

    let bad_cases = [
        json!({ "prompt": "   ", "provider": "offline" }),
        json!({ "prompt": "forest", "provider": "offline", "palette_size": 1 }),
        json!({ "prompt": "forest", "provider": "offline", "palette_size": 33 }),
        json!({ "prompt": "forest", "provider": "offline", "tile_size": { "w": 0, "h": 8 } }),
        json!({ "prompt": "forest", "provider": "http", "model": "m" }),
        json!({ "prompt": "forest", "provider": "http", "base_url": "http://localhost:1234" }),
        json!({ "prompt": "forest", "provider": "opencode", "base_url": "http://localhost:1234", "model": "m" }),
        json!({ "prompt": "forest", "provider": "opencode" }),
        json!({ "prompt": "forest", "provider": "offline", "base_url": "http://localhost:1234" }),
        json!({ "prompt": "forest", "provider": "offline", "model": "m" }),
        json!({ "prompt": "forest", "provider": "unknown" }),
    ];

    for args in bad_cases {
        let res = call(&client, "conjure_generate_card", args.clone()).await;
        assert_eq!(
            res.is_error,
            Some(true),
            "expected is_error == Some(true) for {args}"
        );
    }
}

#[tokio::test]
async fn e5_e6_mcp_save_card_missing_store_and_idempotent() {
    let root = temp_root("e5-e6");
    std::fs::create_dir_all(&root.0).expect("create temp root");
    let client = spawn_server(&root.0).await;

    // E-5: missing .conjure/ store returns tool error and does NOT create .conjure/
    let missing_res = call(
        &client,
        "conjure_save_card",
        json!({ "style_card": sample_valid_card() }),
    )
    .await;
    assert_eq!(missing_res.is_error, Some(true));
    let err_text = first_text(&missing_res);
    assert!(
        err_text.contains("no .conjure/ found (run conjure init)"),
        "unexpected error text: {err_text}"
    );
    assert!(
        !root.0.join(".conjure").exists(),
        ".conjure/ must not be created on missing store error"
    );

    // E-6: after conjure_init, saving the same valid card twice is idempotent
    let init = call(&client, "conjure_init", json!({})).await;
    assert_eq!(init.is_error, Some(false));

    let card = sample_valid_card();
    let first_save = call(&client, "conjure_save_card", json!({ "style_card": card })).await;
    assert_eq!(first_save.is_error, Some(false));
    let first_json: serde_json::Value =
        serde_json::from_str(&first_text(&first_save)).expect("first save json");
    let first_hash = first_json["card_hash"].as_str().expect("first card_hash");

    let second_save = call(&client, "conjure_save_card", json!({ "style_card": card })).await;
    assert_eq!(second_save.is_error, Some(false));
    let second_json: serde_json::Value =
        serde_json::from_str(&first_text(&second_save)).expect("second save json");
    let second_hash = second_json["card_hash"].as_str().expect("second card_hash");

    assert_eq!(first_hash, second_hash);

    let list_res = call(&client, "conjure_list", json!({})).await;
    assert_eq!(list_res.is_error, Some(false));
    let list_json: serde_json::Value =
        serde_json::from_str(&first_text(&list_res)).expect("list json");
    let cards = list_json["cards"].as_array().expect("cards array");
    assert_eq!(cards.len(), 1, "expected 1 card in store, got {list_json}");
}
