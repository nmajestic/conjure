use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use conjure_agent::{GenEvent, GenOpts, generate, generate_card};
use conjure_core::{
    AssetKind, AssetRequest, Dimensions, Grid, PaletteColor, Shading, Style, StyleCard,
    StyleCardRequest, starter_cards,
};
use conjure_inference::{Backend, Client, OpenCodeCli};
use httpmock::prelude::*;

fn valid_style_card_json(name: &str) -> String {
    let base = starter_cards().into_iter().next().expect("starter card");
    let card = StyleCard {
        id: "victorian-steampunk".to_string(),
        name: name.to_string(),
        grid: Grid {
            tile_size: Dimensions { w: 16, h: 16 },
            unit_scale: 1,
        },
        palette: vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "brass".to_string(),
                hex: "#B5892E".to_string(),
            },
            PaletteColor {
                name: "amber".to_string(),
                hex: "#FFBF00".to_string(),
            },
        ],
        style: Style {
            outline: base.style.outline,
            outline_color: "#1B1410".to_string(),
            shading: Shading::TwoTone,
            proportions: "compact".to_string(),
            era: "victorian".to_string(),
            theme: "steampunk".to_string(),
            notes: Some("tarnished brass, copper rivets, warm amber glow".to_string()),
        },
        swaps: Default::default(),
    };
    serde_json::to_string(&card).expect("serialize valid style card")
}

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
async fn ac1_asset_prompt_includes_style_notes() {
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

    let mut card = starter_cards().into_iter().next().expect("starter card");
    card.style.notes = Some("tarnished brass, copper rivets, warm amber glow".to_string());

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let request = AssetRequest {
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        name: "brass-lantern".to_string(),
        prompt: None,
        style_card: card,
    };

    let _ = generate(&backend, &request, &GenOpts::default()).await;
    mock.assert_calls_async(1).await;

    let bodies = captured_bodies.lock().expect("lock").clone();
    assert!(
        bodies
            .iter()
            .any(|b| b.contains("tarnished brass, copper rivets, warm amber glow")),
        "expected captured request body to include style notes, got: {bodies:?}"
    );
}

#[tokio::test]
async fn ac3_card_generation_repairs_and_emits_events() {
    // 1. Backend::Http: turn 1 invalid JSON, turn 2 valid StyleCard JSON.
    let server = MockServer::start_async().await;
    let call_count = Arc::new(Mutex::new(0usize));
    let captured_bodies = Arc::new(Mutex::new(Vec::<String>::new()));

    let c1 = Arc::clone(&call_count);
    let b1 = Arc::clone(&captured_bodies);
    let valid_json = valid_style_card_json("Victorian Steampunk");
    let valid_json_clone = valid_json.clone();

    let m1 = server
        .mock_async(move |when, then| {
            let c = Arc::clone(&c1);
            let b = Arc::clone(&b1);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let mut guard = c.lock().expect("lock");
                    *guard += 1;
                    let turn = *guard;
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    b.lock().expect("lock").push(s);
                    turn == 1
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body("not valid json at all"));
        })
        .await;

    let m2 = server
        .mock_async(move |when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&valid_json_clone));
        })
        .await;

    let events = Arc::new(Mutex::new(Vec::<GenEvent>::new()));
    let events_clone = Arc::clone(&events);
    let opts = GenOpts {
        max_repairs: 3,
        check_quality: false,
        on_event: Some(Arc::new(move |ev| {
            events_clone.lock().expect("lock").push(ev.clone());
        })),
        ..GenOpts::default()
    };

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let req = StyleCardRequest {
        prompt: "Victorian steampunk with brass and warm amber glow".to_string(),
        palette_size: None,
        tile_size: None,
    };

    let res = generate_card(&backend, &req, &opts)
        .await
        .expect("http repair should succeed");
    assert_eq!(res.repairs_used, 1);
    assert!(res.style_card.validate().is_ok());

    m1.assert_calls_async(1).await;
    m2.assert_calls_async(1).await;

    let recorded = events.lock().expect("lock").clone();
    assert_eq!(
        recorded,
        vec![
            GenEvent::ModelCall,
            GenEvent::RepairTurn { turn: 1 },
            GenEvent::ModelCall,
            GenEvent::SpecParsed,
            GenEvent::Passed,
        ]
    );

    let bodies = captured_bodies.lock().expect("lock").clone();
    assert_eq!(bodies.len(), 2);
    assert!(
        bodies[1].contains("not valid json")
            || bodies[1].contains("parse")
            || bodies[1].contains("JSON"),
        "repair prompt should include the first error, got: {}",
        bodies[1]
    );

    // 2. Backend::Http validation-error repair turn (valid JSON, invalid card on turn 1).
    let server_val = MockServer::start_async().await;
    let val_count = Arc::new(Mutex::new(0usize));
    let vc = Arc::clone(&val_count);
    let invalid_card_json = serde_json::json!({
        "id": "   ",
        "name": "Bad Card",
        "grid": { "tile_size": { "w": 16, "h": 16 }, "unit_scale": 1 },
        "palette": [
            { "name": "transparent", "hex": "#00000000" },
            { "name": "brass", "hex": "#B5892E" }
        ],
        "style": {
            "outline": "one",
            "outline_color": "#1B1410",
            "shading": "two_tone",
            "proportions": "compact",
            "era": "victorian",
            "theme": "steampunk"
        }
    })
    .to_string();

    let vm1 = server_val
        .mock_async(move |when, then| {
            let c = Arc::clone(&vc);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |_| {
                    let mut g = c.lock().expect("lock");
                    *g += 1;
                    *g == 1
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&invalid_card_json));
        })
        .await;

    let valid_json_2 = valid_json.clone();
    let vm2 = server_val
        .mock_async(move |when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&valid_json_2));
        })
        .await;

    let backend_val = Backend::Http(Client::new(server_val.base_url(), "test-model"));
    let res_val = generate_card(&backend_val, &req, &GenOpts::default())
        .await
        .expect("validation repair should succeed");
    assert_eq!(res_val.repairs_used, 1);
    assert!(res_val.style_card.validate().is_ok());
    vm1.assert_calls_async(1).await;
    vm2.assert_calls_async(1).await;

    // 3. Backend::OpenCode stub binary using a state counter file.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let tmp_dir = std::env::temp_dir().join(format!("conjure-opencode-test-{nanos}"));
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
    let state_file = tmp_dir.join("counter.txt");
    let script_path = tmp_dir.join("opencode-stub.sh");

    let valid_event_line = serde_json::json!({
        "type": "text",
        "part": { "text": valid_json }
    })
    .to_string();
    let script = format!(
        "#!/usr/bin/env bash\n\
         set -euo pipefail\n\
         STATE=\"{}\"\n\
         COUNT=0\n\
         if [ -f \"$STATE\" ]; then COUNT=$(cat \"$STATE\"); fi\n\
         COUNT=$((COUNT + 1))\n\
         echo \"$COUNT\" > \"$STATE\"\n\
         if [ \"$COUNT\" -eq 1 ]; then\n\
           echo '{{\"type\":\"text\",\"part\":{{\"text\":\"invalid json\"}}}}'\n\
         else\n\
           cat <<'EOF'\n\
{}\n\
EOF\n\
         fi\n",
        state_file.display(),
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

    let oc_events = Arc::new(Mutex::new(Vec::<GenEvent>::new()));
    let oc_events_clone = Arc::clone(&oc_events);
    let oc_opts = GenOpts {
        max_repairs: 3,
        check_quality: false,
        on_event: Some(Arc::new(move |ev| {
            oc_events_clone.lock().expect("lock").push(ev.clone());
        })),
        ..GenOpts::default()
    };

    let oc_backend = Backend::OpenCode(OpenCodeCli::new(
        script_path.to_string_lossy().into_owned(),
        "test-model",
    ));
    let oc_res = generate_card(&oc_backend, &req, &oc_opts)
        .await
        .expect("opencode repair should succeed");
    assert_eq!(oc_res.repairs_used, 1);
    assert!(oc_res.style_card.validate().is_ok());
    assert_eq!(
        *oc_events.lock().expect("lock"),
        vec![
            GenEvent::ModelCall,
            GenEvent::RepairTurn { turn: 1 },
            GenEvent::ModelCall,
            GenEvent::SpecParsed,
            GenEvent::Passed,
        ]
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn ac4_card_generation_exhausted_repairs_fails_without_fallback() {
    let server = MockServer::start_async().await;
    let mock = server
        .mock_async(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body("still not valid json"));
        })
        .await;

    let events = Arc::new(Mutex::new(Vec::<GenEvent>::new()));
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
    let req = StyleCardRequest {
        prompt: "Victorian steampunk".to_string(),
        palette_size: None,
        tile_size: None,
    };

    let err = generate_card(&backend, &req, &opts)
        .await
        .expect_err("exhausted repairs should fail");
    assert!(
        err.contains("failed after 2 repair turn(s)"),
        "unexpected error message: {err}"
    );
    mock.assert_calls_async(3).await;

    let recorded = events.lock().expect("lock");
    assert!(
        !recorded.contains(&GenEvent::FallbackEngaged),
        "FallbackEngaged must not be emitted"
    );
}

#[tokio::test]
async fn e1_e2_e4_agent_validation_and_code_fences() {
    let server = MockServer::start_async().await;
    let zero_calls_mock = server
        .mock_async(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body("{}"));
        })
        .await;

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let opts = GenOpts::default();

    // E-1: blank prompt fails with 0 HTTP calls.
    let blank_req = StyleCardRequest {
        prompt: "   \n\t  ".to_string(),
        palette_size: None,
        tile_size: None,
    };
    assert!(generate_card(&backend, &blank_req, &opts).await.is_err());

    // E-2: invalid palette_size and tile_size fail with 0 HTTP calls.
    let bad_palette = StyleCardRequest {
        prompt: "steampunk".to_string(),
        palette_size: Some(1),
        tile_size: None,
    };
    assert!(generate_card(&backend, &bad_palette, &opts).await.is_err());

    let bad_tile = StyleCardRequest {
        prompt: "steampunk".to_string(),
        palette_size: None,
        tile_size: Some(Dimensions { w: 0, h: 16 }),
    };
    assert!(generate_card(&backend, &bad_tile, &opts).await.is_err());

    zero_calls_mock.assert_calls_async(0).await;

    // E-4: valid card JSON wrapped in prose + ```json ... ``` succeeds with repairs_used == 0.
    let fenced_server = MockServer::start_async().await;
    let fenced_body = format!(
        "Here is your style card:\n```json\n{}\n```\nHope you like it!",
        valid_style_card_json("Fenced Steampunk")
    );
    let fenced_mock = fenced_server
        .mock_async(move |when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&fenced_body));
        })
        .await;

    let fenced_backend = Backend::Http(Client::new(fenced_server.base_url(), "test-model"));
    let valid_req = StyleCardRequest {
        prompt: "steampunk".to_string(),
        palette_size: None,
        tile_size: None,
    };
    let res = generate_card(&fenced_backend, &valid_req, &opts)
        .await
        .expect("fenced JSON should succeed");
    assert_eq!(res.repairs_used, 0);
    assert!(res.style_card.validate().is_ok());
    fenced_mock.assert_calls_async(1).await;
}
