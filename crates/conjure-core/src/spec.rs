use serde::{Deserialize, Serialize};

use crate::style::{Dimensions, StyleCard};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssetKind {
    Sprite { size: Dimensions },
    Tileset { tile_size: Dimensions, count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetRequest {
    pub name: String,
    #[serde(
        default,
        deserialize_with = "deserialize_optional_prompt",
        skip_serializing_if = "is_blank_prompt"
    )]
    pub prompt: Option<String>,
    pub kind: AssetKind,
    pub style_card: StyleCard,
}

impl AssetRequest {
    pub fn effective_prompt(&self) -> Option<&str> {
        self.prompt
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

pub fn normalize_prompt(raw: Option<String>) -> Option<String> {
    raw.and_then(|s| {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn deserialize_optional_prompt<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(normalize_prompt(Option::<String>::deserialize(
        deserializer,
    )?))
}

#[allow(clippy::ref_option)]
fn is_blank_prompt(prompt: &Option<String>) -> bool {
    prompt.as_deref().is_none_or(|s| s.trim().is_empty())
}

pub fn slugify_asset_name(prompt: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = false;

    for ch in prompt.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_was_dash = false;
        } else if !last_was_dash && !slug.is_empty() {
            slug.push('-');
            last_was_dash = true;
        }
    }

    let trimmed = slug.trim_matches('-');
    let truncated = if trimmed.len() > 40 {
        trimmed[..40].trim_end_matches('-')
    } else {
        trimmed
    };

    if truncated.is_empty() {
        "asset".to_string()
    } else {
        truncated.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Grid, Outline, PaletteColor, Shading, Style};

    fn test_style_card() -> StyleCard {
        StyleCard {
            id: "test".into(),
            name: "Test".into(),
            palette: vec![
                PaletteColor {
                    name: "a".into(),
                    hex: "#000000".into(),
                },
                PaletteColor {
                    name: "b".into(),
                    hex: "#ffffff".into(),
                },
            ],
            grid: Grid {
                tile_size: Dimensions { w: 4, h: 4 },
                unit_scale: 1,
            },
            style: Style {
                outline: Outline::None,
                outline_color: "#000000".into(),
                shading: Shading::Flat,
                proportions: "chibi".into(),
                era: "16-bit".into(),
                theme: "test".into(),
                notes: None,
            },
            swaps: Default::default(),
        }
    }

    #[test]
    fn sprite_kind_and_request_hold_fields() {
        let kind = AssetKind::Sprite {
            size: Dimensions { w: 4, h: 4 },
        };

        let request = AssetRequest {
            name: "demo".into(),
            prompt: None,
            kind,
            style_card: test_style_card(),
        };

        assert!(matches!(request.kind, AssetKind::Sprite { size } if size.w == 4 && size.h == 4));
        assert_eq!(request.name, "demo");
        assert_eq!(request.style_card.id, "test");
        assert_eq!(request.style_card.name, "Test");
        assert_eq!(request.style_card.palette.len(), 2);
        assert_eq!(request.style_card.grid.tile_size, Dimensions { w: 4, h: 4 });
        assert_eq!(request.style_card.grid.unit_scale, 1);
        assert_eq!(request.style_card.style.outline, Outline::None);
        assert_eq!(request.style_card.style.shading, Shading::Flat);
    }
}
