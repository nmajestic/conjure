use std::sync::{Arc, Mutex};

use conjure_agent::{GenEvent, GenOpts, generate};
use conjure_core::{
    AssetKind, AssetRequest, Dimensions, starter_cards, verify_quality, verify_request,
};
use conjure_inference::{Backend, Client};
use httpmock::prelude::*;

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
async fn ac6_agent_prompts_draw_spec_and_accepts_sprite_draw_attempt_zero() {
    let server = MockServer::start_async().await;
    let captured_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let captured_clone = Arc::clone(&captured_bodies);

    let sprite_draw_json = serde_json::json!({
        "type": "sprite_draw",
        "w": 16,
        "h": 16,
        "auto_outline": true,
        "mirror_x": true,
        "ops": [
            {
                "op": "ellipse",
                "cx": 8,
                "cy": 8,
                "rx": 5,
                "ry": 6,
                "color": 2
            }
        ],
        "overlay": [
            {
                "op": "pixel",
                "x": 7,
                "y": 6,
                "color": 3
            }
        ]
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
                .json_body(chat_completion_body(&sprite_draw_json));
        })
        .await;

    let card = starter_cards()
        .into_iter()
        .find(|c| c.id == "dungeon-16bit")
        .expect("dungeon-16bit starter card");
    let req = AssetRequest {
        name: "shield".to_string(),
        prompt: Some("16x16 dungeon shield".to_string()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        style_card: card,
    };

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let res = generate(&backend, &req, &GenOpts::default())
        .await
        .expect("generate should succeed");

    mock.assert_async().await;
    assert_eq!(res.repairs_used, 0);
    assert!(!res.used_fallback);
    assert!(verify_request(&req, &res.assets).passed);
    assert!(verify_quality(&req, &res.assets).passed);

    let bodies = captured_bodies.lock().expect("lock");
    assert_eq!(bodies.len(), 1);
    assert!(
        bodies[0].contains(r#"\"type\":\"sprite\""#) || bodies[0].contains(r#""type":"sprite""#),
        "system prompt should document \"type\":\"sprite\""
    );
    assert!(
        bodies[0].contains("sprite_draw"),
        "system prompt should document sprite_draw"
    );
}

#[tokio::test]
async fn ac6_agent_check_quality_repairs_empty_and_monochrome_specs() {
    let server = MockServer::start_async().await;
    let attempt1_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let attempt1_clone = Arc::clone(&attempt1_bodies);

    let empty_sprite_json = r#"{"type":"sprite","rows":["0000","0000","0000","0000"]}"#;
    let valid_draw_json = serde_json::json!({
        "type": "sprite_draw",
        "w": 4,
        "h": 4,
        "auto_outline": true,
        "ops": [
            {
                "op": "rect",
                "x": 1,
                "y": 1,
                "w": 2,
                "h": 2,
                "color": 2
            }
        ],
        "overlay": [
            {
                "op": "pixel",
                "x": 1,
                "y": 1,
                "color": 3
            }
        ]
    })
    .to_string();

    let mock_attempt0 = server
        .mock_async(move |when, then| {
            when.method(POST).path("/chat/completions").is_true(|req| {
                let s = String::from_utf8_lossy(req.body().as_ref());
                !s.contains("verification failed")
            });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(empty_sprite_json));
        })
        .await;

    let mock_attempt1 = server
        .mock_async(move |when, then| {
            let captured_inner = Arc::clone(&attempt1_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    if s.contains("verification failed") {
                        captured_inner.lock().expect("lock").push(s);
                        true
                    } else {
                        false
                    }
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&valid_draw_json));
        })
        .await;

    let card = starter_cards()
        .into_iter()
        .find(|c| c.id == "dungeon-16bit")
        .expect("dungeon-16bit starter card");
    let req = AssetRequest {
        name: "gem".to_string(),
        prompt: Some("4x4 gem".to_string()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        style_card: card,
    };

    let events: Arc<Mutex<Vec<GenEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_clone = Arc::clone(&events);
    let observer = Arc::new(move |ev: &GenEvent| {
        events_clone.lock().expect("lock").push(ev.clone());
    });

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let res = generate(
        &backend,
        &req,
        &GenOpts {
            check_quality: true,
            on_event: Some(observer),
            ..GenOpts::default()
        },
    )
    .await
    .expect("generate should succeed after repair");

    mock_attempt0.assert_async().await;
    mock_attempt1.assert_async().await;

    assert_eq!(res.repairs_used, 1);
    assert!(!res.used_fallback);
    assert!(verify_quality(&req, &res.assets).passed);

    let recorded_events = events.lock().expect("lock");
    assert!(
        recorded_events
            .iter()
            .any(|e| matches!(e, GenEvent::VerifyFailed { errors: 1 })),
        "expected GenEvent::VerifyFailed {{ errors: 1 }}, got {recorded_events:?}"
    );

    let bodies = attempt1_bodies.lock().expect("lock");
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].contains("verification failed"));
}
