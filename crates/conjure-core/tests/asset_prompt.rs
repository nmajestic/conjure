use conjure_core::{AssetKind, AssetRequest, Dimensions, slugify_asset_name, starter_card};
use serde_json::{Value, json};

fn sample_request_json(prompt: Option<&str>) -> Value {
    let base = AssetRequest {
        name: "brass-owl".to_string(),
        prompt: None,
        kind: AssetKind::Sprite {
            size: Dimensions { w: 16, h: 16 },
        },
        style_card: starter_card("dungeon-16bit").expect("dungeon-16bit starter card exists"),
    };
    let mut value = serde_json::to_value(base).expect("serialize base request");
    let obj = value.as_object_mut().expect("object");
    match prompt {
        Some(p) => {
            obj.insert("prompt".to_string(), json!(p));
        }
        None => {
            obj.remove("prompt");
        }
    }
    value
}

#[test]
fn ac1_and_e4_asset_request_prompt_compat_and_blank_normalization() {
    let without_prompt: AssetRequest =
        serde_json::from_value(sample_request_json(None)).expect("parse without prompt");
    assert_eq!(without_prompt.prompt, None);
    let reserialized = serde_json::to_value(&without_prompt).expect("reserialize");
    assert!(
        reserialized.get("prompt").is_none(),
        "expected no prompt key, got {reserialized}"
    );

    let blank_prompt: AssetRequest =
        serde_json::from_value(sample_request_json(Some("   "))).expect("parse blank prompt");
    assert_eq!(blank_prompt.prompt, None);
    let reserialized_blank = serde_json::to_value(&blank_prompt).expect("reserialize blank");
    assert!(
        reserialized_blank.get("prompt").is_none(),
        "expected blank prompt omitted, got {reserialized_blank}"
    );

    let padded_prompt: AssetRequest =
        serde_json::from_value(sample_request_json(Some("  brass owl  ")))
            .expect("parse padded prompt");
    assert_eq!(padded_prompt.prompt.as_deref(), Some("brass owl"));
    let reserialized_padded = serde_json::to_value(&padded_prompt).expect("reserialize padded");
    assert_eq!(
        reserialized_padded.get("prompt").and_then(Value::as_str),
        Some("brass owl")
    );

    let mut request = without_prompt;
    request.prompt = Some("  brass owl  ".to_string());
    assert_eq!(request.effective_prompt(), Some("brass owl"));

    request.prompt = Some("   ".to_string());
    assert_eq!(request.effective_prompt(), None);
}

#[test]
fn e2_slugify_asset_name_handles_punctuation_and_long_prompts() {
    assert_eq!(
        slugify_asset_name("Brass Mechanical Owl! (v2)"),
        "brass-mechanical-owl-v2"
    );
    assert_eq!(slugify_asset_name("!!!"), "asset");

    let long_prompt =
        "An extraordinarily intricate clockwork brass mechanical owl perched atop an ancient oak";
    assert!(long_prompt.len() > 60);
    let slug = slugify_asset_name(long_prompt);
    assert!(!slug.is_empty());
    assert!(slug.len() <= 40, "slug too long: {slug}");
    assert!(
        !slug.starts_with('-') && !slug.ends_with('-'),
        "slug: {slug}"
    );
    assert!(
        slug.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "unexpected chars in slug: {slug}"
    );
}
