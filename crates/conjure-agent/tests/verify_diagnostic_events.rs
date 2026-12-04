use std::sync::{Arc, Mutex};

use conjure_agent::{GenEvent, GenOpts, generate, generate_card};
use conjure_core::{AssetKind, AssetRequest, Dimensions, StyleCardRequest, starter_cards};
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
async fn ac6_verify_diagnostic_events_emitted_for_asset_and_card_failures() {
    // 1. Asset generation: turn 1 fails quality verification (all-zero 4x4 sprite), turn 2 succeeds.
    {
        let server = MockServer::start_async().await;
        let turn = Arc::new(Mutex::new(0usize));
        let turn_first = Arc::clone(&turn);
        let turn_second = Arc::clone(&turn);

        let empty_sprite_json = r#"{"type":"sprite","rows":["0000","0000","0000","0000"]}"#;
        let valid_sprite_json = r#"{"type":"sprite","rows":["0110","1221","1221","0110"]}"#;

        let _m1 = server
            .mock_async(move |when, then| {
                let t = Arc::clone(&turn_first);
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(move |_| {
                        let mut guard = t.lock().expect("lock");
                        if *guard == 0 {
                            *guard = 1;
                            true
                        } else {
                            false
                        }
                    });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(empty_sprite_json));
            })
            .await;

        let _m2 = server
            .mock_async(move |when, then| {
                let t = Arc::clone(&turn_second);
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(move |_| *t.lock().expect("lock") >= 1);
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(valid_sprite_json));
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
        let events_cb = Arc::clone(&events);
        let opts = GenOpts {
            check_quality: true,
            on_event: Some(Arc::new(move |ev| {
                events_cb.lock().expect("lock").push(ev.clone());
            })),
            ..GenOpts::default()
        };

        let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
        let res = generate(&backend, &req, &opts)
            .await
            .expect("generate should succeed on turn 2");
        assert_eq!(res.repairs_used, 1);

        let recorded = events.lock().expect("lock");
        let failed_idx = recorded
            .iter()
            .position(|e| matches!(e, GenEvent::VerifyFailed { errors } if *errors >= 1))
            .expect("expected VerifyFailed event for asset");
        match recorded.get(failed_idx + 1) {
            Some(GenEvent::VerifyDiagnostic { message }) => {
                assert!(
                    !message.trim().is_empty(),
                    "VerifyDiagnostic message should not be empty"
                );
            }
            other => panic!("expected VerifyDiagnostic right after VerifyFailed, got {other:?}"),
        }
    }

    // 2. Style card generation: turn 1 has wrong palette_size (2 instead of 4), turn 2 succeeds.
    {
        let server = MockServer::start_async().await;
        let turn = Arc::new(Mutex::new(0usize));
        let turn_first = Arc::clone(&turn);
        let turn_second = Arc::clone(&turn);

        let wrong_palette_card = serde_json::json!({
            "id": "custom-4",
            "name": "Custom 4",
            "palette": [
                { "name": "bg", "hex": "#000000" },
                { "name": "fg", "hex": "#ffffff" }
            ],
            "grid": { "tile_size": { "w": 16, "h": 16 }, "unit_scale": 1 },
            "style": {
                "outline": "none",
                "outline_color": "#000000",
                "shading": "flat",
                "proportions": "1:1",
                "era": "modern",
                "theme": "dungeon",
                "notes": "4-color card"
            }
        })
        .to_string();

        let valid_card = serde_json::json!({
            "id": "custom-4",
            "name": "Custom 4",
            "palette": [
                { "name": "bg", "hex": "#000000" },
                { "name": "c1", "hex": "#334455" },
                { "name": "c2", "hex": "#778899" },
                { "name": "fg", "hex": "#ffffff" }
            ],
            "grid": { "tile_size": { "w": 16, "h": 16 }, "unit_scale": 1 },
            "style": {
                "outline": "none",
                "outline_color": "#000000",
                "shading": "flat",
                "proportions": "1:1",
                "era": "modern",
                "theme": "dungeon",
                "notes": "4-color card"
            }
        })
        .to_string();

        let _m1 = server
            .mock_async(move |when, then| {
                let t = Arc::clone(&turn_first);
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(move |_| {
                        let mut guard = t.lock().expect("lock");
                        if *guard == 0 {
                            *guard = 1;
                            true
                        } else {
                            false
                        }
                    });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&wrong_palette_card));
            })
            .await;

        let _m2 = server
            .mock_async(move |when, then| {
                let t = Arc::clone(&turn_second);
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(move |_| *t.lock().expect("lock") >= 1);
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&valid_card));
            })
            .await;

        let req = StyleCardRequest {
            prompt: "4-color dungeon palette".to_string(),
            palette_size: Some(4),
            tile_size: Some(Dimensions { w: 16, h: 16 }),
        };

        let events: Arc<Mutex<Vec<GenEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&events);
        let opts = GenOpts {
            on_event: Some(Arc::new(move |ev| {
                events_cb.lock().expect("lock").push(ev.clone());
            })),
            ..GenOpts::default()
        };

        let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
        let res = generate_card(&backend, &req, &opts)
            .await
            .expect("generate_card should succeed on turn 2");
        assert_eq!(res.repairs_used, 1);

        let recorded = events.lock().expect("lock");
        let failed_idx = recorded
            .iter()
            .position(|e| matches!(e, GenEvent::VerifyFailed { errors: 1 }))
            .expect("expected VerifyFailed { errors: 1 } event for card");
        match recorded.get(failed_idx + 1) {
            Some(GenEvent::VerifyDiagnostic { message }) => {
                assert!(
                    message.contains("palette_size"),
                    "expected VerifyDiagnostic message to mention palette_size, got: {message}"
                );
            }
            other => panic!("expected VerifyDiagnostic right after VerifyFailed, got {other:?}"),
        }
    }
}
