use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use conjure_agent::{GenOpts, generate};
use conjure_core::{AssetKind, AssetRequest, Dimensions, starter_cards, verify_request};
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

fn valid_8x8_sprite_json(distinctive_row: &str) -> String {
    serde_json::json!({
        "type": "sprite",
        "rows": [
            "00111100",
            distinctive_row,
            "01222210",
            "01211210",
            "01222210",
            "00111100",
            "00100100",
            "00100100"
        ]
    })
    .to_string()
}

#[tokio::test]
async fn animation_generation_anchors_frame_zero_repairs_and_falls_back() {
    let card = starter_cards().into_iter().next().expect("starter card");
    let server = MockServer::start_async().await;

    let call_count = Arc::new(AtomicUsize::new(0));
    let captured_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let frame0_json = valid_8x8_sprite_json("01333310");
    let frame1_json = valid_8x8_sprite_json("01233210");
    let frame3_json = valid_8x8_sprite_json("01223210");
    let invalid_json = serde_json::json!({
        "type": "sprite",
        "rows": ["01", "10"]
    })
    .to_string();

    let call_count_clone = Arc::clone(&call_count);
    let captured_clone = Arc::clone(&captured_bodies);

    let mock = server
        .mock_async(move |when, then| {
            let bodies = Arc::clone(&captured_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let body = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    bodies.lock().expect("lock").push(body);
                    true
                });

            let count = Arc::clone(&call_count_clone);
            let f0 = frame0_json.clone();
            let f1 = frame1_json.clone();
            let f3 = frame3_json.clone();
            let bad = invalid_json.clone();
            then.status(200)
                .header("content-type", "application/json")
                .respond_with(move |_req| {
                    let idx = count.fetch_add(1, Ordering::SeqCst);
                    let content = match idx {
                        0 => f0.clone(),  // frame 0: valid
                        1 => bad.clone(), // frame 1: invalid -> triggers repair
                        2 => f1.clone(),  // frame 1 repair: valid
                        3 => bad.clone(), // frame 2: invalid -> triggers repair
                        4 => bad.clone(), // frame 2 repair: invalid -> exhausts repairs, falls back
                        _ => f3.clone(),  // frame 3: valid
                    };
                    httpmock::HttpMockResponse::builder()
                        .status(200)
                        .header("content-type", "application/json")
                        .body(serde_json::to_vec(&chat_completion_body(&content)).expect("json"))
                        .build()
                });
        })
        .await;

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let req = AssetRequest {
        kind: AssetKind::Animation {
            size: Dimensions { w: 8, h: 8 },
            frames: 4,
            fps: 12,
            looping: true,
        },
        name: "hero-walk".to_string(),
        prompt: Some("walking knight".to_string()),
        style_card: card,
    };

    let opts = GenOpts {
        max_repairs: 1,
        ..GenOpts::default()
    };

    let res = generate(&backend, &req, &opts)
        .await
        .expect("animation generation should succeed with per-frame fallback");

    mock.assert_calls_async(6).await;
    assert_eq!(res.assets.len(), 4, "expected 4 animation frames");
    assert!(
        res.used_fallback,
        "expected used_fallback=true when frame 2 repairs exhaust"
    );
    assert!(
        res.repairs_used >= 2,
        "expected repair turns for frames 1 and 2"
    );
    assert!(
        verify_request(&req, &res.assets).passed,
        "generated animation frames should pass verification"
    );

    let bodies = captured_bodies.lock().expect("lock");
    assert_eq!(bodies.len(), 6);
    // Frame 0 is generated first without frame-0 anchor; frames 1..3 receive frame 0's distinctive row as anchor.
    assert!(
        !bodies[0].contains("01333310"),
        "frame 0 request should not contain frame 0 anchor"
    );
    for (i, idx) in [1usize, 3, 5].iter().enumerate() {
        assert!(
            bodies[*idx].contains("01333310"),
            "frame {} request (call {}) should include frame 0 as an anchor reference",
            i + 1,
            idx
        );
    }
}
