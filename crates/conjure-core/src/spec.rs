use serde::{Deserialize, Serialize};

use crate::style::{Dimensions, StyleCard};

pub const MAX_ANIMATION_FRAMES: usize = 64;
pub const GRID_3X3_ROLES: [&str; 9] = ["nw", "n", "ne", "w", "center", "e", "sw", "s", "se"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutotileLayout {
    Seamless,
    Grid3x3,
}

fn default_looping() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AssetKind {
    Sprite {
        size: Dimensions,
    },
    Tileset {
        tile_size: Dimensions,
        count: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        autotile: Option<AutotileLayout>,
    },
    Animation {
        size: Dimensions,
        frames: usize,
        fps: u32,
        #[serde(default = "default_looping")]
        looping: bool,
    },
}

impl AssetKind {
    pub fn validate(&self) -> Result<(), String> {
        match *self {
            Self::Sprite { size } => {
                if size.w == 0 || size.h == 0 {
                    return Err("sprite dimensions must be non-zero".to_string());
                }
            }
            Self::Tileset {
                tile_size,
                count,
                autotile,
            } => {
                if tile_size.w == 0 || tile_size.h == 0 {
                    return Err("tileset tile_size dimensions must be non-zero".to_string());
                }
                if count == 0 {
                    return Err("tileset count must be at least 1".to_string());
                }
                if matches!(autotile, Some(AutotileLayout::Grid3x3)) && count != 9 {
                    return Err(format!("grid3x3 autotile requires count == 9, got {count}"));
                }
            }
            Self::Animation {
                size, frames, fps, ..
            } => {
                if size.w == 0 || size.h == 0 {
                    return Err("animation dimensions must be non-zero".to_string());
                }
                if frames == 0 || frames > MAX_ANIMATION_FRAMES {
                    return Err(format!(
                        "animation frames must be between 1 and {MAX_ANIMATION_FRAMES}, got {frames}"
                    ));
                }
                if fps == 0 {
                    return Err("animation fps must be at least 1".to_string());
                }
            }
        }
        Ok(())
    }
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
    pub fn validate(&self) -> Result<(), String> {
        self.kind.validate()
    }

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
