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

fn dungeon_sprite_request(name: &str) -> AssetRequest {
    let card = starter_cards()
        .into_iter()
        .find(|c| c.id == "dungeon-16bit")
        .expect("dungeon-16bit starter card");
    AssetRequest {
        name: name.to_string(),
        prompt: Some("8x8 dungeon shield".to_string()),
        kind: AssetKind::Sprite {
            size: Dimensions { w: 8, h: 8 },
        },
        style_card: card,
    }
}

fn dungeon_tileset_request(name: &str, count: usize) -> AssetRequest {
    let card = starter_cards()
        .into_iter()
        .find(|c| c.id == "dungeon-16bit")
        .expect("dungeon-16bit starter card");
    AssetRequest {
        name: name.to_string(),
        prompt: Some("8x8 stone floor tiles".to_string()),
        kind: AssetKind::Tileset {
            tile_size: Dimensions { w: 8, h: 8 },
            count,
            autotile: None,
        },
        style_card: card,
    }
}

fn rows_to_pixels(rows: &[&str]) -> Vec<u8> {
    rows.iter()
        .flat_map(|row| {
            row.chars().map(|ch| {
                ch.to_digit(36)
                    .expect("valid base-36 palette index character") as u8
            })
        })
        .collect()
}

fn is_critique_turn(raw_body: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(raw_body)
        .ok()
        .and_then(|v| v["messages"].as_array().map(|arr| arr.len() >= 4))
        .unwrap_or(false)
}

fn extract_prompt_text(raw_body: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(raw_body).expect("valid request JSON");
    let last = v["messages"]
        .as_array()
        .expect("messages array")
        .last()
        .expect("non-empty messages array");
    assert_eq!(
        last["role"].as_str(),
        Some("user"),
        "final message in critique turn must have role 'user', got: {last}"
    );
    last["content"]
        .as_str()
        .expect("final message content must be a string")
        .to_string()
}

fn assert_palette_legend_present(prompt_text: &str, req: &AssetRequest) {
    let lower = prompt_text.to_lowercase();
    let sample_colors = req
        .style_card
        .palette
        .iter()
        .skip(1)
        .take(3)
        .collect::<Vec<_>>();
    assert!(!sample_colors.is_empty(), "expected non-empty palette");
    for color in sample_colors {
        let hex = color.hex.to_lowercase();
        assert!(
            lower.contains(&hex),
            "critique prompt should contain palette hex {}, got:\n{prompt_text}",
            color.hex
        );
        if !color.name.is_empty() {
            assert!(
                lower.contains(&color.name.to_lowercase()),
                "critique prompt should contain palette color name '{}', got:\n{prompt_text}",
                color.name
            );
        }
    }
}

const INITIAL_SPRITE_ROWS: [&str; 8] = [
    "00000000", "00111100", "01222210", "01233210", "01233210", "01222210", "00111100", "00000000",
];

const REVISED_SPRITE_ROWS: [&str; 8] = [
    "00111100", "01222210", "12333321", "12322321", "12322321", "12333321", "01222210", "00111100",
];

#[tokio::test]
async fn ac1_and_ac3_structured_opts_and_critique_revision() {
    let server = MockServer::start_async().await;
    let turn1_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let turn1_auth_headers: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let turn2_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let initial_json = serde_json::json!({
        "type": "sprite",
        "rows": INITIAL_SPRITE_ROWS,
    })
    .to_string();
    let revised_json = serde_json::json!({
        "type": "sprite",
        "rows": REVISED_SPRITE_ROWS,
    })
    .to_string();

    let t1_bodies_clone = Arc::clone(&turn1_bodies);
    let t1_auth_clone = Arc::clone(&turn1_auth_headers);
    let mock_turn1 = server
        .mock_async(move |when, then| {
            let bodies = Arc::clone(&t1_bodies_clone);
            let auths = Arc::clone(&t1_auth_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    if is_critique_turn(&s) {
                        return false;
                    }
                    for (k, v) in req.headers().iter() {
                        if k.as_str().eq_ignore_ascii_case("authorization") {
                            auths
                                .lock()
                                .expect("lock")
                                .push(v.to_str().unwrap_or("<non-utf8>").to_string());
                        }
                    }
                    bodies.lock().expect("lock").push(s);
                    true
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&initial_json));
        })
        .await;

    let t2_bodies_clone = Arc::clone(&turn2_bodies);
    let mock_turn2 = server
        .mock_async(move |when, then| {
            let bodies = Arc::clone(&t2_bodies_clone);
            when.method(POST)
                .path("/chat/completions")
                .is_true(move |req| {
                    let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                    if is_critique_turn(&s) {
                        bodies.lock().expect("lock").push(s);
                        true
                    } else {
                        false
                    }
                });
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&revised_json));
        })
        .await;

    let req = dungeon_sprite_request("shield");
    let events: Arc<Mutex<Vec<GenEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_clone = Arc::clone(&events);
    let observer = Arc::new(move |ev: &GenEvent| {
        events_clone.lock().expect("lock").push(ev.clone());
    });

    let backend = Backend::Http(Client::new(server.base_url(), "test-model"));
    let result = generate(
        &backend,
        &req,
        &GenOpts {
            critique: true,
            temperature: Some(0.2),
            seed: Some(42),
            on_event: Some(observer),
            ..GenOpts::default()
        },
    )
    .await
    .expect("generate with critique should succeed");

    mock_turn1.assert_calls_async(1).await;
    mock_turn2.assert_calls_async(1).await;

    // AC-1 assertions on turn 1 outbound request
    assert!(
        turn1_auth_headers.lock().expect("lock").is_empty(),
        "outbound request must never send an Authorization header"
    );
    let t1_bodies = turn1_bodies.lock().expect("lock");
    assert_eq!(t1_bodies.len(), 1);
    let t1_json: serde_json::Value =
        serde_json::from_str(&t1_bodies[0]).expect("turn 1 body must be JSON");
    assert_eq!(
        t1_json["response_format"],
        serde_json::json!({ "type": "json_object" })
    );
    let temp = t1_json["temperature"]
        .as_f64()
        .expect("temperature must be present as a number");
    assert!(
        (temp - 0.2).abs() < 1e-5,
        "expected temperature ~0.2, got {temp}"
    );
    assert_eq!(t1_json["seed"], serde_json::json!(42));

    // AC-3 assertions on critique turn prompt
    let t2_bodies = turn2_bodies.lock().expect("lock");
    assert_eq!(t2_bodies.len(), 1);
    let critique_prompt = extract_prompt_text(&t2_bodies[0]);
    for row in INITIAL_SPRITE_ROWS {
        assert!(
            critique_prompt.contains(row),
            "critique prompt should contain expanded 8x8 row '{row}'"
        );
    }
    assert_palette_legend_present(&critique_prompt, &req);

    // AC-3 assertions on returned asset and result metadata
    assert!(!result.used_fallback);
    assert_eq!(result.repairs_used, 0);
    assert!(verify_request(&req, &result.assets).passed);
    assert_eq!(result.assets.len(), 1);
    assert_eq!(
        result.assets[0].pixels,
        rows_to_pixels(&REVISED_SPRITE_ROWS)
    );

    let recorded = events.lock().expect("lock");
    assert!(
        recorded.contains(&GenEvent::CritiqueTurn),
        "expected CritiqueTurn in {recorded:?}"
    );
    assert!(
        recorded.contains(&GenEvent::CritiqueRevised),
        "expected CritiqueRevised in {recorded:?}"
    );
    assert!(
        recorded.contains(&GenEvent::Passed),
        "expected Passed in {recorded:?}"
    );
}

#[tokio::test]
async fn ac4_critique_approved_invalid_kept_and_skipped_on_fallback() {
    let initial_json = serde_json::json!({
        "type": "sprite",
        "rows": INITIAL_SPRITE_ROWS,
    })
    .to_string();
    let expected_initial_pixels = rows_to_pixels(&INITIAL_SPRITE_ROWS);

    // (a) Critique replies {"approved": true} -> initial asset unchanged + CritiqueApproved
    {
        let server = MockServer::start_async().await;
        let init_a = initial_json.clone();
        let mock_t1 = server
            .mock_async(move |when, then| {
                when.method(POST).path("/chat/completions").is_true(|req| {
                    !is_critique_turn(&String::from_utf8_lossy(req.body().as_ref()))
                });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&init_a));
            })
            .await;
        let mock_crit = server
            .mock_async(|when, then| {
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(|req| is_critique_turn(&String::from_utf8_lossy(req.body().as_ref())));
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(r#"{"approved": true}"#));
            })
            .await;

        let req = dungeon_sprite_request("shield-approve");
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
                critique: true,
                on_event: Some(observer),
                ..GenOpts::default()
            },
        )
        .await
        .expect("approved critique should succeed");

        mock_t1.assert_calls_async(1).await;
        mock_crit.assert_calls_async(1).await;
        assert!(!res.used_fallback);
        assert_eq!(res.repairs_used, 0);
        assert_eq!(res.assets[0].pixels, expected_initial_pixels);
        let recorded = events.lock().expect("lock");
        assert!(recorded.contains(&GenEvent::CritiqueTurn));
        assert!(recorded.contains(&GenEvent::CritiqueApproved));
        assert!(recorded.contains(&GenEvent::Passed));
    }

    // (b1) Critique replies with invalid JSON -> initial asset retained + CritiqueKept
    {
        let server = MockServer::start_async().await;
        let init_b1 = initial_json.clone();
        let mock_t1 = server
            .mock_async(move |when, then| {
                when.method(POST).path("/chat/completions").is_true(|req| {
                    !is_critique_turn(&String::from_utf8_lossy(req.body().as_ref()))
                });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&init_b1));
            })
            .await;
        let mock_crit = server
            .mock_async(|when, then| {
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(|req| is_critique_turn(&String::from_utf8_lossy(req.body().as_ref())));
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body("not valid json {{{"));
            })
            .await;

        let req = dungeon_sprite_request("shield-invalid-json");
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
                critique: true,
                on_event: Some(observer),
                ..GenOpts::default()
            },
        )
        .await
        .expect("invalid critique JSON should retain initial asset");

        mock_t1.assert_calls_async(1).await;
        mock_crit.assert_calls_async(1).await;
        assert!(!res.used_fallback);
        assert_eq!(res.assets[0].pixels, expected_initial_pixels);
        let recorded = events.lock().expect("lock");
        assert!(recorded.contains(&GenEvent::CritiqueTurn));
        assert!(recorded.contains(&GenEvent::CritiqueKept));
        assert!(recorded.contains(&GenEvent::Passed));
    }

    // (b2) Critique replies with unverified spec (wrong dimensions 4x4) -> initial asset retained + CritiqueKept
    {
        let server = MockServer::start_async().await;
        let init_b2 = initial_json.clone();
        let mock_t1 = server
            .mock_async(move |when, then| {
                when.method(POST).path("/chat/completions").is_true(|req| {
                    !is_critique_turn(&String::from_utf8_lossy(req.body().as_ref()))
                });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&init_b2));
            })
            .await;
        let wrong_dim_json = r#"{"type":"sprite","rows":["1111","1221","1221","1111"]}"#;
        let mock_crit = server
            .mock_async(move |when, then| {
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(|req| is_critique_turn(&String::from_utf8_lossy(req.body().as_ref())));
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(wrong_dim_json));
            })
            .await;

        let req = dungeon_sprite_request("shield-wrong-dims");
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
                critique: true,
                on_event: Some(observer),
                ..GenOpts::default()
            },
        )
        .await
        .expect("unverified critique spec should retain initial asset");

        mock_t1.assert_calls_async(1).await;
        mock_crit.assert_calls_async(1).await;
        assert!(!res.used_fallback);
        assert_eq!(res.assets[0].pixels, expected_initial_pixels);
        let recorded = events.lock().expect("lock");
        assert!(recorded.contains(&GenEvent::CritiqueTurn));
        assert!(recorded.contains(&GenEvent::CritiqueKept));
        assert!(recorded.contains(&GenEvent::Passed));
    }

    // (c) Initial generation exhausts max_repairs -> fallback engaged, zero critique calls
    {
        let server = MockServer::start_async().await;
        let mock_bad = server
            .mock_async(|when, then| {
                when.method(POST).path("/chat/completions");
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body("not json at all"));
            })
            .await;

        let req = dungeon_sprite_request("shield-fallback");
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
                max_repairs: 1,
                critique: true,
                on_event: Some(observer),
                ..GenOpts::default()
            },
        )
        .await
        .expect("fallback should return deterministic asset");

        // Attempt 0 + 1 repair = 2 calls total; zero critique calls.
        mock_bad.assert_calls_async(2).await;
        assert!(res.used_fallback);
        let recorded = events.lock().expect("lock");
        assert!(recorded.contains(&GenEvent::FallbackEngaged));
        assert!(
            !recorded.contains(&GenEvent::CritiqueTurn),
            "critique must be skipped when fallback is engaged: {recorded:?}"
        );
    }
}

#[tokio::test]
async fn e3_critique_multitile_tileset_renders_both_grids_and_accepts_revision_and_approval() {
    let tile0_initial: [&str; 8] = [
        "11111111", "11222211", "12222221", "12222221", "12222221", "12222221", "11222211",
        "11111111",
    ];
    let tile1_initial: [&str; 8] = [
        "11111111", "11333311", "13333331", "13333331", "13333331", "13333331", "11333311",
        "11111111",
    ];
    let tile0_revised: [&str; 8] = [
        "11111111", "12233221", "12333321", "12322321", "12322321", "12333321", "12233221",
        "11111111",
    ];
    let tile1_revised: [&str; 8] = [
        "11111111", "13322331", "13222231", "13233231", "13233231", "13222231", "13322331",
        "11111111",
    ];

    let initial_tileset_json = serde_json::json!({
        "type": "tileset",
        "tiles": [tile0_initial, tile1_initial],
    })
    .to_string();
    let revised_tileset_json = serde_json::json!({
        "type": "tileset",
        "tiles": [tile0_revised, tile1_revised],
    })
    .to_string();

    // Case 1: Revised tileset spec accepted
    {
        let server = MockServer::start_async().await;
        let critique_bodies: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let init_json = initial_tileset_json.clone();
        let rev_json = revised_tileset_json.clone();

        let mock_t1 = server
            .mock_async(move |when, then| {
                when.method(POST).path("/chat/completions").is_true(|req| {
                    !is_critique_turn(&String::from_utf8_lossy(req.body().as_ref()))
                });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&init_json));
            })
            .await;

        let crit_clone = Arc::clone(&critique_bodies);
        let mock_crit = server
            .mock_async(move |when, then| {
                let bodies = Arc::clone(&crit_clone);
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(move |req| {
                        let s = String::from_utf8_lossy(req.body().as_ref()).into_owned();
                        if is_critique_turn(&s) {
                            bodies.lock().expect("lock").push(s);
                            true
                        } else {
                            false
                        }
                    });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&rev_json));
            })
            .await;

        let req = dungeon_tileset_request("floor-revise", 2);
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
                critique: true,
                on_event: Some(observer),
                ..GenOpts::default()
            },
        )
        .await
        .expect("tileset critique revision should succeed");

        mock_t1.assert_calls_async(1).await;
        mock_crit.assert_calls_async(1).await;

        let bodies = critique_bodies.lock().expect("lock");
        assert_eq!(bodies.len(), 1);
        let prompt = extract_prompt_text(&bodies[0]);
        let prompt_lower = prompt.to_lowercase();
        assert!(
            prompt.contains("11222211") && prompt.contains("11333311"),
            "critique prompt must render both tile grids, got:\n{prompt}"
        );
        assert!(
            (prompt_lower.contains("tile 0")
                || prompt_lower.contains("tile #0")
                || prompt_lower.contains("tile_0"))
                && (prompt_lower.contains("tile 1")
                    || prompt_lower.contains("tile #1")
                    || prompt_lower.contains("tile_1")),
            "critique prompt must label both tiles by index, got:\n{prompt}"
        );
        assert_palette_legend_present(&prompt, &req);

        assert!(!res.used_fallback);
        assert!(verify_request(&req, &res.assets).passed);
        assert_eq!(res.assets.len(), 2);
        assert_eq!(res.assets[0].pixels, rows_to_pixels(&tile0_revised));
        assert_eq!(res.assets[1].pixels, rows_to_pixels(&tile1_revised));
        let recorded = events.lock().expect("lock");
        assert!(recorded.contains(&GenEvent::CritiqueTurn));
        assert!(recorded.contains(&GenEvent::CritiqueRevised));
    }

    // Case 2: {"approved": true} accepted on tileset
    {
        let server = MockServer::start_async().await;
        let init_json = initial_tileset_json.clone();
        let mock_t1 = server
            .mock_async(move |when, then| {
                when.method(POST).path("/chat/completions").is_true(|req| {
                    !is_critique_turn(&String::from_utf8_lossy(req.body().as_ref()))
                });
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(&init_json));
            })
            .await;
        let mock_crit = server
            .mock_async(|when, then| {
                when.method(POST)
                    .path("/chat/completions")
                    .is_true(|req| is_critique_turn(&String::from_utf8_lossy(req.body().as_ref())));
                then.status(200)
                    .header("content-type", "application/json")
                    .json_body(chat_completion_body(r#"{"approved": true}"#));
            })
            .await;

        let req = dungeon_tileset_request("floor-approve", 2);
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
                critique: true,
                on_event: Some(observer),
                ..GenOpts::default()
            },
        )
        .await
        .expect("tileset critique approval should succeed");

        mock_t1.assert_calls_async(1).await;
        mock_crit.assert_calls_async(1).await;
        assert!(!res.used_fallback);
        assert_eq!(res.assets.len(), 2);
        assert_eq!(res.assets[0].pixels, rows_to_pixels(&tile0_initial));
        assert_eq!(res.assets[1].pixels, rows_to_pixels(&tile1_initial));
        let recorded = events.lock().expect("lock");
        assert!(recorded.contains(&GenEvent::CritiqueTurn));
        assert!(recorded.contains(&GenEvent::CritiqueApproved));
    }
}

#[tokio::test]
async fn e4_critique_with_check_quality_rejects_all_transparent_revision() {
    let server = MockServer::start_async().await;
    let initial_json = serde_json::json!({
        "type": "sprite",
        "rows": INITIAL_SPRITE_ROWS,
    })
    .to_string();
    let all_transparent_json = serde_json::json!({
        "type": "sprite",
        "rows": [
            "00000000",
            "00000000",
            "00000000",
            "00000000",
            "00000000",
            "00000000",
            "00000000",
            "00000000",
        ],
    })
    .to_string();

    let mock_t1 = server
        .mock_async(move |when, then| {
            when.method(POST)
                .path("/chat/completions")
                .is_true(|req| !is_critique_turn(&String::from_utf8_lossy(req.body().as_ref())));
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&initial_json));
        })
        .await;

    let mock_crit = server
        .mock_async(move |when, then| {
            when.method(POST)
                .path("/chat/completions")
                .is_true(|req| is_critique_turn(&String::from_utf8_lossy(req.body().as_ref())));
            then.status(200)
                .header("content-type", "application/json")
                .json_body(chat_completion_body(&all_transparent_json));
        })
        .await;

    let req = dungeon_sprite_request("shield-quality");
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
            critique: true,
            on_event: Some(observer),
            ..GenOpts::default()
        },
    )
    .await
    .expect("quality-failing critique revision should retain initial asset");

    mock_t1.assert_calls_async(1).await;
    mock_crit.assert_calls_async(1).await;

    assert!(!res.used_fallback);
    assert_eq!(res.repairs_used, 0);
    assert!(verify_request(&req, &res.assets).passed);
    assert!(verify_quality(&req, &res.assets).passed);
    assert_eq!(res.assets.len(), 1);
    assert_eq!(res.assets[0].pixels, rows_to_pixels(&INITIAL_SPRITE_ROWS));

    let recorded = events.lock().expect("lock");
    assert!(recorded.contains(&GenEvent::CritiqueTurn));
    assert!(
        recorded.contains(&GenEvent::CritiqueKept),
        "expected CritiqueKept when revision fails verify_quality, got {recorded:?}"
    );
    assert!(
        !recorded.contains(&GenEvent::CritiqueRevised),
        "revision failing verify_quality must not emit CritiqueRevised"
    );
    assert!(recorded.contains(&GenEvent::Passed));
}
