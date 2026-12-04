use std::sync::{Arc, Mutex};

use conjure_agent::{GenOpts, generate, generate_card};
use conjure_core::{
    AssetKind, AssetRequest, Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard,
    StyleCardRequest, starter_cards,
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
async fn ac1_card_prompt_lists_valid_outline_enums_and_succeeds_attempt_zero() {
    let server = MockServer::start_async().await;
    let captured_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let captured_clone = Arc::clone(&captured_bodies);

    let card = StyleCard {
        id: "retro-dungeon".to_string(),
        name: "Retro Dungeon".to_string(),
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
                name: "stone".to_string(),
                hex: "#6E6E78".to_string(),
            },
            PaletteColor {
                name: "shadow".to_string(),
                hex: "#2A2A32".to_string(),
            },
            PaletteColor {
                name: "torch".to_string(),
                hex: "#F2A65A".to_string(),
            },
        ],
        style: Style {
            outline: Outline::One,
            outline_color: "#1B1410".to_string(),
            shading: Shading::TwoTone,
            proportions: "compact".to_string(),
            era: "retro".to_string(),
            theme: "dungeon".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    };
    let card_json = serde_json::to_string(&card).expect("serialize style card");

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
                .json_body(chat_completion_body(&card_json));
        })
        .await;

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let req = StyleCardRequest {
        prompt: "retro dungeon".to_string(),
        palette_size: Some(4),
        tile_size: Some(Dimensions { w: 16, h: 16 }),
    };

    let result = generate_card(&backend, &req, &GenOpts::default())
        .await
        .expect("generate_card should succeed");

    mock.assert_calls_async(1).await;
    assert_eq!(result.repairs_used, 0);
    assert_eq!(result.style_card.style.outline, Outline::One);

    let bodies = captured_bodies.lock().expect("lock");
    let payload: serde_json::Value =
        serde_json::from_str(&bodies[0]).expect("request body should be valid JSON");
    let sys = payload["messages"][0]["content"]
        .as_str()
        .expect("system message content");
    assert!(
        sys.contains("\"none\""),
        "prompt should list 'none' outline"
    );
    assert!(sys.contains("\"one\""), "prompt should list 'one' outline");
    assert!(sys.contains("\"two\""), "prompt should list 'two' outline");
    assert!(
        sys.contains("\"heavy\""),
        "prompt should list 'heavy' outline"
    );
    assert!(
        !sys.contains("\"dark\""),
        "prompt should not list invalid 'dark' outline"
    );
    assert!(
        !sys.contains("\"colored\""),
        "prompt should not list invalid 'colored' outline"
    );
}

#[tokio::test]
async fn ac4_agent_repair_turn_includes_all_expand_defects() {
    let server = MockServer::start_async().await;
    let captured_attempt1: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let captured_clone = Arc::clone(&captured_attempt1);

    let bad_spec_json = serde_json::json!({
        "type": "sprite",
        "rows": ["012", "0123", "01w3", "0129"]
    })
    .to_string();

    let good_spec_json = serde_json::json!({
        "type": "sprite",
        "rows": ["0123", "0123", "0123", "0123"]
    })
    .to_string();

    let attempt0_mock = server
        .mock_async(move |when, then| {
            when.method(POST).path("/chat/completions").is_true(|req| {
                let s = String::from_utf8_lossy(req.body().as_ref());
                !s.contains("spec rejected")
            });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&bad_spec_json));
        })
        .await;

    let attempt1_mock = server
        .mock_async(move |when, then| {
            let captured_inner = Arc::clone(&captured_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    if s.contains("spec rejected") {
                        *captured_inner.lock().expect("lock") = Some(s);
                        true
                    } else {
                        false
                    }
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&good_spec_json));
        })
        .await;

    let mut card = starter_cards().into_iter().next().expect("starter card");
    card.palette.truncate(4);

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let req = AssetRequest {
        kind: AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        },
        name: "gem".to_string(),
        prompt: Some("4x4 gem".to_string()),
        style_card: card,
    };

    let result = generate(&backend, &req, &GenOpts::default())
        .await
        .expect("generate should succeed after repair");

    attempt0_mock.assert_calls_async(1).await;
    attempt1_mock.assert_calls_async(1).await;
    assert_eq!(result.repairs_used, 1);
    assert!(!result.used_fallback);

    let body = captured_attempt1
        .lock()
        .expect("lock")
        .clone()
        .expect("attempt 1 body captured");
    assert!(body.contains("row 0"), "repair prompt should mention row 0");
    assert!(body.contains("row 2"), "repair prompt should mention row 2");
    assert!(body.contains("row 3"), "repair prompt should mention row 3");
}
