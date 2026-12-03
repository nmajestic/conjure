use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_agent::{GenContext, GenEvent, GenOpts, Refinement, generate_with_context};
use conjure_core::{
    AssetKind, AssetRequest, CompactSpec, Dimensions, ReferenceExemplar, starter_cards,
    verify_request,
};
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

fn sprite_request(name: &str, w: u32, h: u32) -> AssetRequest {
    let card = starter_cards().into_iter().next().expect("starter card");
    AssetRequest {
        kind: AssetKind::Sprite {
            size: Dimensions { w, h },
        },
        name: name.to_string(),
        prompt: Some("test sprite".to_string()),
        style_card: card,
    }
}

#[tokio::test]
async fn ac2_reference_exemplars_included_in_prompt_and_omitted_when_empty() {
    let valid_spec = serde_json::json!({
        "type": "sprite",
        "rows": ["0110", "1221", "1221", "0110"]
    })
    .to_string();

    // 1. With 2 reference exemplars
    let server = MockServer::start_async().await;
    let bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let bodies_clone = Arc::clone(&bodies);
    let spec_clone = valid_spec.clone();

    let mock = server
        .mock_async(move |when, then| {
            let captured = Arc::clone(&bodies_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    captured.lock().expect("lock").push(s);
                    true
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&spec_clone));
        })
        .await;

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let req = sprite_request("hero-variant", 4, 4);
    let ctx = GenContext {
        exemplars: vec![
            ReferenceExemplar {
                name: "hero".to_string(),
                width: 4,
                height: 4,
                rows: vec![
                    "0110".to_string(),
                    "1221".to_string(),
                    "1221".to_string(),
                    "0110".to_string(),
                ],
            },
            ReferenceExemplar {
                name: "slime".to_string(),
                width: 4,
                height: 4,
                rows: vec![
                    "0000".to_string(),
                    "0110".to_string(),
                    "1221".to_string(),
                    "1111".to_string(),
                ],
            },
        ],
        refinement: None,
    };

    let res = generate_with_context(&backend, &req, &ctx, &GenOpts::default())
        .await
        .expect("generation with exemplars should succeed");
    mock.assert_calls_async(1).await;
    assert!(!res.used_fallback);
    assert!(verify_request(&req, &res.assets).passed);

    let body = bodies.lock().expect("lock").join("\n").to_lowercase();
    assert!(body.contains("reference exemplars"));
    assert!(body.contains("hero"));
    assert!(body.contains("slime"));
    assert!(body.contains("4x4"));
    assert!(body.contains("0110"));
    assert!(body.contains("1221"));

    // 2. With 0 exemplars
    let empty_server = MockServer::start_async().await;
    let empty_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let empty_bodies_clone = Arc::clone(&empty_bodies);
    let empty_spec_clone = valid_spec;

    let empty_mock = empty_server
        .mock_async(move |when, then| {
            let captured = Arc::clone(&empty_bodies_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    captured.lock().expect("lock").push(s);
                    true
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&empty_spec_clone));
        })
        .await;

    let empty_backend = Backend::Http(Client::new(empty_server.base_url(), "test-model"));
    let empty_ctx = GenContext::default();
    let empty_res = generate_with_context(&empty_backend, &req, &empty_ctx, &GenOpts::default())
        .await
        .expect("generation without exemplars should succeed");
    empty_mock.assert_calls_async(1).await;
    assert!(!empty_res.used_fallback);

    let empty_body = empty_bodies.lock().expect("lock").join("\n").to_lowercase();
    assert!(!empty_body.contains("reference exemplars"));
}

#[tokio::test]
#[allow(clippy::await_holding_lock)]
async fn ac3_conversational_refinement_over_http_and_opencode_with_repair_loop() {
    let previous = CompactSpec::Sprite {
        rows: vec![
            "0110".to_string(),
            "1221".to_string(),
            "1221".to_string(),
            "0110".to_string(),
        ],
    };
    let updated_json = serde_json::json!({
        "type": "sprite",
        "rows": ["3333", "1221", "1221", "0110"]
    })
    .to_string();

    let req = sprite_request("hero-refined", 4, 4);
    let ctx = GenContext {
        exemplars: Vec::new(),
        refinement: Some(Refinement {
            previous,
            instruction: "add bright gold trim along the top edge".to_string(),
        }),
    };

    // 1. HTTP backend with repair loop (turn 0 invalid JSON -> turn 1 valid CompactSpec)
    let server = MockServer::start_async().await;
    let bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let bodies_clone = Arc::clone(&bodies);
    let turn = Arc::new(AtomicUsize::new(0));
    let turn_for_invalid = Arc::clone(&turn);
    let turn_for_valid = Arc::clone(&turn);

    let invalid_mock = server
        .mock_async(move |when, then| {
            let captured = Arc::clone(&bodies_clone);
            let t = Arc::clone(&turn_for_invalid);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    if t.load(Ordering::SeqCst) == 0 {
                        let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                        captured.lock().expect("lock").push(s);
                        t.fetch_add(1, Ordering::SeqCst);
                        true
                    } else {
                        false
                    }
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body("not valid json"));
        })
        .await;

    let bodies_clone2 = Arc::clone(&bodies);
    let updated_json_clone = updated_json.clone();
    let valid_mock = server
        .mock_async(move |when, then| {
            let captured = Arc::clone(&bodies_clone2);
            let t = Arc::clone(&turn_for_valid);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    if t.load(Ordering::SeqCst) >= 1 {
                        let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                        captured.lock().expect("lock").push(s);
                        true
                    } else {
                        false
                    }
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&updated_json_clone));
        })
        .await;

    let events: Arc<Mutex<Vec<GenEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_clone = Arc::clone(&events);
    let opts = GenOpts {
        max_repairs: 2,
        check_quality: false,
        on_event: Some(Arc::new(move |ev| {
            events_clone.lock().expect("lock").push(ev.clone());
        })),
        ..GenOpts::default()
    };

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let res = generate_with_context(&backend, &req, &ctx, &opts)
        .await
        .expect("HTTP refinement with repair should succeed");
    invalid_mock.assert_calls_async(1).await;
    valid_mock.assert_calls_async(1).await;
    assert!(!res.used_fallback);
    assert_eq!(res.repairs_used, 1);
    assert!(verify_request(&req, &res.assets).passed);

    let captured_events = events.lock().expect("lock").clone();
    assert!(captured_events.contains(&GenEvent::RepairTurn { turn: 1 }));
    assert!(captured_events.contains(&GenEvent::Passed));

    let body = bodies.lock().expect("lock").join("\n");
    assert!(body.contains("add bright gold trim along the top edge"));
    assert!(body.contains("0110"));

    // 2. OpenCode CLI backend
    let _guard = OPENCODE_LOCK.lock().expect("opencode lock");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let tmp_dir = std::env::temp_dir().join(format!("conjure_refine_test_{nanos}"));
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
    let prompt_file = tmp_dir.join("prompt.txt");
    let script_path = tmp_dir.join("opencode_stub.sh");
    let ndjson = serde_json::json!({
        "type": "text",
        "part": { "text": updated_json }
    })
    .to_string();
    let script = format!(
        "#!/usr/bin/env sh\nfor arg in \"$@\"; do last=\"$arg\"; done\nprintf '%s' \"$last\" > \"{}\"\nprintf '%s\\n' '{}'\n",
        prompt_file.display(),
        ndjson
    );
    std::fs::write(&script_path, script).expect("write stub script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755))
            .expect("chmod");
    }

    let prev_env = std::env::var_os("CONJURE_OPENCODE_BIN");
    unsafe {
        std::env::set_var("CONJURE_OPENCODE_BIN", &script_path);
    }

    let oc_backend = Backend::OpenCode(OpenCodeCli::new(
        script_path.to_string_lossy(),
        "test-model",
    ));
    let oc_res = generate_with_context(&oc_backend, &req, &ctx, &GenOpts::default()).await;

    unsafe {
        match prev_env {
            Some(v) => std::env::set_var("CONJURE_OPENCODE_BIN", v),
            None => std::env::remove_var("CONJURE_OPENCODE_BIN"),
        }
    }

    let oc_res = oc_res.expect("OpenCode refinement should succeed");
    assert!(!oc_res.used_fallback);
    assert!(verify_request(&req, &oc_res.assets).passed);

    let captured_prompt = std::fs::read_to_string(&prompt_file).expect("read prompt file");
    assert!(captured_prompt.contains("add bright gold trim along the top edge"));
    assert!(captured_prompt.contains("0110"));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn e1_blank_refine_instruction_rejected_before_model_call() {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body("{}"));
        })
        .await;

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let req = sprite_request("hero-blank", 4, 4);
    let ctx = GenContext {
        exemplars: Vec::new(),
        refinement: Some(Refinement {
            previous: CompactSpec::Sprite {
                rows: vec![
                    "0110".to_string(),
                    "1221".to_string(),
                    "1221".to_string(),
                    "0110".to_string(),
                ],
            },
            instruction: "   ".to_string(),
        }),
    };

    let err = generate_with_context(&backend, &req, &ctx, &GenOpts::default()).await;
    assert!(err.is_err());
    assert_eq!(mock.calls_async().await, 0);
}
