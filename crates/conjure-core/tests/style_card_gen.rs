use std::collections::HashSet;

use conjure_core::{Dimensions, StyleCard, StyleCardRequest, generate_card, starter_cards};

#[test]
fn ac1_style_notes_serde_and_hash_compat() {
    let base_card = starter_cards().into_iter().next().unwrap();
    let orig_json = serde_json::to_string(&base_card).unwrap();
    assert!(!orig_json.contains("\"notes\""));

    let parsed: StyleCard = serde_json::from_str(&orig_json).unwrap();
    parsed.validate().unwrap();
    let reserialized = serde_json::to_string(&parsed).unwrap();
    assert_eq!(reserialized, orig_json);

    let mut with_notes = base_card;
    with_notes.style.notes = Some("tarnished brass, copper rivets, warm amber glow".to_string());
    let notes_json = serde_json::to_string(&with_notes).unwrap();
    let parsed_notes: StyleCard = serde_json::from_str(&notes_json).unwrap();
    parsed_notes.validate().unwrap();
    assert_eq!(
        parsed_notes.style.notes.as_deref(),
        Some("tarnished brass, copper rivets, warm amber glow")
    );
}

#[test]
fn ac2_style_card_validate_rejects_malformed_fields() {
    let base = starter_cards().into_iter().next().unwrap();

    let mut bad_id = base.clone();
    bad_id.id = "   ".to_string();
    let err = bad_id.validate().unwrap_err();
    assert!(err.contains("id"), "expected 'id' in error: {err}");

    let mut bad_name = base.clone();
    bad_name.name = "  ".to_string();
    let err = bad_name.validate().unwrap_err();
    assert!(err.contains("name"), "expected 'name' in error: {err}");

    let mut bad_palette_name = base.clone();
    bad_palette_name.palette[0].name = " ".to_string();
    let err = bad_palette_name.validate().unwrap_err();
    assert!(
        err.contains("palette") || err.contains("name"),
        "expected 'palette' or 'name' in error: {err}"
    );

    let mut bad_outline = base.clone();
    bad_outline.style.outline_color = "not-hex".to_string();
    let err = bad_outline.validate().unwrap_err();
    assert!(
        err.contains("outline_color"),
        "expected 'outline_color' in error: {err}"
    );

    let mut bad_w = base.clone();
    bad_w.grid.tile_size.w = 0;
    let err = bad_w.validate().unwrap_err();
    assert!(
        err.contains("tile_size"),
        "expected 'tile_size' in error: {err}"
    );

    let mut bad_h = base.clone();
    bad_h.grid.tile_size.h = 0;
    let err = bad_h.validate().unwrap_err();
    assert!(
        err.contains("tile_size"),
        "expected 'tile_size' in error: {err}"
    );

    let mut bad_scale = base;
    bad_scale.grid.unit_scale = 0;
    let err = bad_scale.validate().unwrap_err();
    assert!(
        err.contains("unit_scale"),
        "expected 'unit_scale' in error: {err}"
    );

    for card in starter_cards() {
        card.validate().unwrap();
    }

    let demo_json: serde_json::Value =
        serde_json::from_str(include_str!("../../../examples/demo/request.json")).unwrap();
    let demo_card: StyleCard = serde_json::from_value(demo_json["style_card"].clone()).unwrap();
    demo_card.validate().unwrap();
}

#[test]
fn ac5_offline_generate_card_deterministic_and_distinct() {
    let req = StyleCardRequest {
        prompt: "steampunk clockwork".to_string(),
        palette_size: Some(8),
        tile_size: Some(Dimensions { w: 16, h: 16 }),
    };

    let card1 = generate_card(&req).unwrap();
    card1.validate().unwrap();
    assert_eq!(card1.palette.len(), 8);
    let unique_hexes: HashSet<String> = card1
        .palette
        .iter()
        .map(|c| c.hex.trim_start_matches('#').to_ascii_lowercase())
        .collect();
    assert_eq!(unique_hexes.len(), 8);
    assert_eq!(card1.grid.tile_size, Dimensions { w: 16, h: 16 });
    let notes = card1.style.notes.as_deref().unwrap_or("");
    assert!(!notes.is_empty() && notes.contains("steampunk clockwork"));

    let card2 = generate_card(&req).unwrap();
    assert_eq!(card1, card2);

    let req_other = StyleCardRequest {
        prompt: "cyberpunk neon".to_string(),
        palette_size: Some(8),
        tile_size: Some(Dimensions { w: 16, h: 16 }),
    };
    let card_other = generate_card(&req_other).unwrap();
    assert_ne!(card1, card_other);

    // E-7: punctuation-only prompt produces valid non-empty id and name.
    let req_punct = StyleCardRequest {
        prompt: "!!!".to_string(),
        palette_size: None,
        tile_size: None,
    };
    let card_punct = generate_card(&req_punct).unwrap();
    card_punct.validate().unwrap();
    assert!(!card_punct.id.trim().is_empty());
    assert!(!card_punct.name.trim().is_empty());
}

#[test]
fn e1_e2_card_request_rejects_blank_prompt_and_invalid_bounds() {
    let invalid_requests = [
        StyleCardRequest {
            prompt: String::new(),
            palette_size: None,
            tile_size: None,
        },
        StyleCardRequest {
            prompt: "   \t\n ".to_string(),
            palette_size: None,
            tile_size: None,
        },
        StyleCardRequest {
            prompt: "valid".to_string(),
            palette_size: Some(1),
            tile_size: None,
        },
        StyleCardRequest {
            prompt: "valid".to_string(),
            palette_size: Some(33),
            tile_size: None,
        },
        StyleCardRequest {
            prompt: "valid".to_string(),
            palette_size: None,
            tile_size: Some(Dimensions { w: 0, h: 16 }),
        },
        StyleCardRequest {
            prompt: "valid".to_string(),
            palette_size: None,
            tile_size: Some(Dimensions { w: 16, h: 0 }),
        },
    ];

    for req in &invalid_requests {
        assert!(
            req.validate().is_err(),
            "expected validate() Err for {req:?}"
        );
        assert!(
            generate_card(req).is_err(),
            "expected generate_card() Err for {req:?}"
        );
    }
}
