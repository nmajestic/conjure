use conjure_agent::{GenOpts, generate};
use conjure_core::{AssetKind, AssetRequest, Dimensions, starter_cards};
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

fn valid_sprite_spec_json(fill_char: char) -> String {
    let mid: String = std::iter::repeat_n(fill_char, 6).collect();
    let row = format!("0{mid}0");
    serde_json::json!({
        "type": "sprite",
        "w": 8,
        "h": 8,
        "rows": [
            "00000000",
            row,
            row,
            row,
            row,
            row,
            row,
            "00000000",
        ]
    })
    .to_string()
}

#[tokio::test]
async fn ac1_agent_captures_spec_json_on_pass_and_critique_and_none_on_fallback() {
    let req = dungeon_sprite_request("shield");

    // (a) Passing attempt-0 sprite populates result.spec_json with the winning CompactSpec.
    {
        let server = MockServer::start();
        let initial_spec = valid_sprite_spec_json('1');
        let _m = server.mock(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .json_body(chat_completion_body(&initial_spec));
        });

        let backend = Backend::Http(Client::new(server.base_url(), "test-model"));

        let result = generate(
            &backend,
            &req,
            &GenOpts {
                max_repairs: 1,
                critique: false,
                ..GenOpts::default()
            },
        )
        .await
        .expect("generate should succeed");

        assert!(!result.used_fallback);
        let spec_str = result
            .spec_json
            .as_deref()
            .expect("spec_json should be Some on passing attempt-0");
        let parsed: serde_json::Value =
            serde_json::from_str(spec_str).expect("spec_json should be valid JSON");
        assert_eq!(parsed["type"], "sprite");
        assert_eq!(parsed["w"], 8);
        assert_eq!(parsed["h"], 8);
        assert_eq!(parsed["rows"][1], "01111110");
    }

    // (b) With critique: true and a valid revised spec, result.spec_json holds the revised spec.
    {
        let server = MockServer::start();
        let initial_spec = valid_sprite_spec_json('1');
        let revised_spec = valid_sprite_spec_json('2');

        let _critique_mock = server.mock(|when, then| {
            when.method(POST)
                .path("/v1/chat/completions")
                .body_includes("01111110");
            then.status(200)
                .json_body(chat_completion_body(&revised_spec));
        });
        let _initial_mock = server.mock(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .json_body(chat_completion_body(&initial_spec));
        });

        let backend = Backend::Http(Client::new(server.base_url(), "test-model"));

        let result = generate(
            &backend,
            &req,
            &GenOpts {
                max_repairs: 1,
                critique: true,
                ..GenOpts::default()
            },
        )
        .await
        .expect("generate with critique should succeed");

        assert!(!result.used_fallback);
        let spec_str = result
            .spec_json
            .as_deref()
            .expect("spec_json should be Some after critique");
        let parsed: serde_json::Value =
            serde_json::from_str(spec_str).expect("spec_json should be valid JSON");
        assert_eq!(parsed["rows"][1], "02222220");
    }

    // (c) On exhausted repairs (used_fallback == true), result.spec_json is None.
    {
        let server = MockServer::start();
        let _m = server.mock(|when, then| {
            when.method(POST).path("/chat/completions");
            then.status(200)
                .json_body(chat_completion_body("not valid json"));
        });

        let backend = Backend::Http(Client::new(server.base_url(), "test-model"));

        let result = generate(
            &backend,
            &req,
            &GenOpts {
                max_repairs: 1,
                critique: false,
                ..GenOpts::default()
            },
        )
        .await
        .expect("generate should fall back deterministically");

        assert!(result.used_fallback);
        assert!(
            result.spec_json.is_none(),
            "spec_json must be None when deterministic fallback is used"
        );
    }
}
