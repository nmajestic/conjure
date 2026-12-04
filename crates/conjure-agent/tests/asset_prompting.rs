use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_agent::{GenOpts, generate};
use conjure_core::{AssetKind, AssetRequest, Dimensions, starter_cards, verify_request};
use conjure_inference::{Backend, Client, OpenCodeCli};
use httpmock::prelude::*;

static OPENCODE_LOCK: Mutex<()> = Mutex::new(());

fn chat_completion_body(content: &str) -> serde_json::Value {
    serde_json::json!({
        "choices": [
            {
                "message": {
                    "role": "assistant",
                    "content": content
                }
            }
        ]
    })
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn ac1_model_prompt_includes_asset_prompt_style_notes_and_composition_guidance() {
    let mut card = starter_cards().into_iter().next().expect("starter card");
    card.style.notes = Some("tarnished brass, copper rivets".to_string());

    // 1. Sprite request via Backend::Http
    let sprite_server = MockServer::start_async().await;
    let sprite_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let sprite_bodies_clone = Arc::clone(&sprite_bodies);

    let sprite_spec_json = serde_json::json!({
        "type": "sprite",
        "rows": vec!["0111111111111110"; 16]
    })
    .to_string();

    let sprite_spec_json_clone = sprite_spec_json.clone();
    let sprite_mock = sprite_server
        .mock_async(move |when, then| {
            let captured = Arc::clone(&sprite_bodies_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    captured.lock().expect("lock").push(s);
                    true
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&sprite_spec_json_clone));
        })
        .await;

    let sprite_backend = Backend::Http(Client::new(sprite_server.base_url(), "test-model"));
    let sprite_req = AssetRequest {
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        name: "brass-owl".to_string(),
        prompt: Some("brass mechanical owl with glowing amber eyes".to_string()),
        style_card: card.clone(),
    };

    let sprite_res = generate(&sprite_backend, &sprite_req, &GenOpts::default())
        .await
        .expect("sprite generation should succeed");
    sprite_mock.assert_calls_async(1).await;
    assert!(verify_request(&sprite_req, &sprite_res.assets).passed);
    assert!(!sprite_res.used_fallback);

    let sprite_body = sprite_bodies.lock().expect("lock").join("\n");
    for expected in [
        "brass mechanical owl with glowing amber eyes",
        "palette chart:",
        "style tokens:",
        "tarnished brass, copper rivets",
        "sprite",
        "16x16",
    ] {
        assert!(
            sprite_body.contains(expected),
            "expected sprite request body to contain {expected:?}, got: {sprite_body}"
        );
    }

    // 2. Tileset request via Backend::Http
    let tileset_server = MockServer::start_async().await;
    let tileset_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let tileset_bodies_clone = Arc::clone(&tileset_bodies);

    let tile_rows = vec!["1111111111111111"; 16];
    let tileset_spec_json = serde_json::json!({
        "type": "tileset",
        "tiles": [tile_rows.clone(), tile_rows]
    })
    .to_string();

    let tileset_mock = tileset_server
        .mock_async(move |when, then| {
            let captured = Arc::clone(&tileset_bodies_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    captured.lock().expect("lock").push(s);
                    true
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&tileset_spec_json));
        })
        .await;

    let tileset_backend = Backend::Http(Client::new(tileset_server.base_url(), "test-model"));
    let tileset_req = AssetRequest {
        kind: AssetKind::Tileset {
            tile_size: Dimensions { w: 16, h: 16 },
            count: 2,
            autotile: None,
        },
        name: "brass-floor".to_string(),
        prompt: Some("brass mechanical owl with glowing amber eyes".to_string()),
        style_card: card,
    };

    let tileset_res = generate(&tileset_backend, &tileset_req, &GenOpts::default())
        .await
        .expect("tileset generation should succeed");
    tileset_mock.assert_calls_async(1).await;
    assert!(verify_request(&tileset_req, &tileset_res.assets).passed);
    assert!(!tileset_res.used_fallback);

    let tileset_body = tileset_bodies.lock().expect("lock").join("\n");
    for expected in [
        "brass mechanical owl with glowing amber eyes",
        "palette chart:",
        "style tokens:",
        "tarnished brass, copper rivets",
        "tileset",
        "2 tiles",
    ] {
        assert!(
            tileset_body.contains(expected),
            "expected tileset request body to contain {expected:?}, got: {tileset_body}"
        );
    }

    // 3. Sprite request via stub OpenCodeCli
    let _guard = OPENCODE_LOCK.lock().expect("opencode lock");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let tmp_dir = std::env::temp_dir().join(format!("conjure-asset-prompting-{nonce}"));
    std::fs::create_dir_all(&tmp_dir).expect("create tmp dir");
    let capture_file = tmp_dir.join("captured_prompt.txt");
    let script_path = tmp_dir.join("opencode-stub.sh");

    let valid_event_line = serde_json::json!({
        "type": "text",
        "part": { "text": sprite_spec_json }
    })
    .to_string();

    let script = format!(
        "#!/usr/bin/env sh\n\
         printf '%s\\n' \"$@\" > \"{}\"\n\
         cat <<'EOF'\n\
         {}\n\
         EOF\n",
        capture_file.display(),
        valid_event_line
    );
    std::fs::write(&script_path, script).expect("write stub script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&script_path)
            .expect("metadata")
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script_path, perms).expect("chmod");
    }

    let oc_backend = Backend::OpenCode(OpenCodeCli::new(
        script_path.to_string_lossy().into_owned(),
        "test-model",
    ));
    let oc_res = generate(&oc_backend, &sprite_req, &GenOpts::default())
        .await
        .expect("opencode sprite generation should succeed");
    assert!(verify_request(&sprite_req, &oc_res.assets).passed);
    assert!(!oc_res.used_fallback);

    let captured_prompt = std::fs::read_to_string(&capture_file).expect("read captured prompt");
    for expected in [
        "brass mechanical owl with glowing amber eyes",
        "palette chart:",
        "style tokens:",
        "tarnished brass, copper rivets",
        "sprite",
    ] {
        assert!(
            captured_prompt.contains(expected),
            "expected opencode captured prompt to contain {expected:?}, got: {captured_prompt}"
        );
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn e4_blank_asset_prompt_omits_subject_prompt_directive() {
    let server = MockServer::start_async().await;
    let captured_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let captured_clone = Arc::clone(&captured_bodies);

    let spec_json = serde_json::json!({
        "type": "sprite",
        "rows": vec!["0111111111111110"; 16]
    })
    .to_string();

    let mock = server
        .mock_async(move |when, then| {
            let captured_inner = Arc::clone(&captured_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    captured_inner.lock().expect("lock").push(s);
                    true
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&spec_json));
        })
        .await;

    let card = starter_cards().into_iter().next().expect("starter card");
    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let request = AssetRequest {
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        name: "brass-lantern".to_string(),
        prompt: Some("   ".to_string()),
        style_card: card,
    };

    let result = generate(&backend, &request, &GenOpts::default())
        .await
        .expect("generation with blank prompt should succeed");
    mock.assert_calls_async(1).await;
    assert!(verify_request(&request, &result.assets).passed);
    assert!(!result.used_fallback);

    let bodies = captured_bodies.lock().expect("lock").join("\n");
    assert!(
        !bodies.contains("subject prompt:"),
        "expected blank prompt to omit 'subject prompt:', got: {bodies}"
    );
}
