use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteColor {
    pub name: String,
    pub hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dimensions {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    pub tile_size: Dimensions,
    pub unit_scale: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outline {
    None,
    One,
    Two,
    Heavy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shading {
    Flat,
    TwoTone,
    Dither,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Style {
    pub outline: Outline,
    pub outline_color: String,
    pub shading: Shading,
    pub proportions: String,
    pub era: String,
    pub theme: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleCard {
    pub id: String,
    pub name: String,
    pub palette: Vec<PaletteColor>,
    pub grid: Grid,
    pub style: Style,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub swaps: std::collections::BTreeMap<String, Vec<PaletteColor>>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StyleCardRequest {
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette_size: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile_size: Option<Dimensions>,
}

impl StyleCardRequest {
    pub fn validate(&self) -> Result<(), String> {
        if self.prompt.trim().is_empty() {
            return Err("style card prompt must not be empty".to_string());
        }
        if let Some(size) = self.palette_size
            && !(StyleCard::MIN_PALETTE..=StyleCard::MAX_PALETTE).contains(&size)
        {
            return Err(format!(
                "palette_size must be between {} and {}, found {}",
                StyleCard::MIN_PALETTE,
                StyleCard::MAX_PALETTE,
                size
            ));
        }
        if let Some(ts) = self.tile_size
            && (ts.w == 0 || ts.h == 0)
        {
            return Err(format!(
                "tile_size must be positive, found {}x{}",
                ts.w, ts.h
            ));
        }
        Ok(())
    }
}

pub(crate) fn parse_hex_rgb(hex: &str) -> Result<[u8; 3], String> {
    let bytes = hex.strip_prefix('#').unwrap_or(hex).as_bytes();
    if bytes.len() != 6 && bytes.len() != 8 {
        return Err(format!("invalid hex {hex}"));
    }
    let mut out = [0u8; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        let start = i * 2;
        let pair = std::str::from_utf8(&bytes[start..start + 2])
            .map_err(|_| format!("invalid hex {hex}"))?;
        *slot = u8::from_str_radix(pair, 16).map_err(|_| format!("invalid hex {hex}"))?;
    }
    Ok(out)
}

impl PaletteColor {
    pub fn rgb(&self) -> Result<[u8; 3], String> {
        parse_hex_rgb(&self.hex)
    }
}

impl Dimensions {
    pub fn pixel_count(self) -> usize {
        self.w as usize * self.h as usize
    }
}

impl StyleCard {
    pub const MIN_PALETTE: usize = 2;
    pub const MAX_PALETTE: usize = 32;

    pub fn with_palette(&self, _palette: Vec<PaletteColor>) -> StyleCard {
        todo!()
    }

    pub fn fork_copy(&self) -> StyleCard {
        todo!()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("style card id must not be empty".to_string());
        }
        if self.name.trim().is_empty() {
            return Err("style card name must not be empty".to_string());
        }
        if self.grid.tile_size.w == 0 || self.grid.tile_size.h == 0 {
            return Err(format!(
                "grid tile_size must be positive, found {}x{}",
                self.grid.tile_size.w, self.grid.tile_size.h
            ));
        }
        if self.grid.unit_scale == 0 {
            return Err("grid unit_scale must be positive, found 0".to_string());
        }
        parse_hex_rgb(&self.style.outline_color)
            .map_err(|_| format!("invalid outline_color hex {}", self.style.outline_color))?;

        let len = self.palette.len();
        if len < Self::MIN_PALETTE {
            return Err(format!(
                "palette must contain at least {} colors, found {}",
                Self::MIN_PALETTE,
                len
            ));
        }
        if len > Self::MAX_PALETTE {
            return Err(format!(
                "palette exceeds max {} colors, found {}",
                Self::MAX_PALETTE,
                len
            ));
        }
        let mut seen = std::collections::HashSet::new();
        for (i, color) in self.palette.iter().enumerate() {
            if color.name.trim().is_empty() {
                return Err(format!(
                    "palette color at index {i} must have a non-empty name"
                ));
            }
            color.rgb()?;
            let key = color.hex.trim_start_matches('#').to_lowercase();
            if !seen.insert(key) {
                return Err(format!("duplicate palette color {}", color.hex));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_card() -> StyleCard {
        StyleCard {
            id: "card-1".to_string(),
            name: "card".to_string(),
            palette: vec![
                PaletteColor {
                    name: "a".to_string(),
                    hex: "#4a6a2a".to_string(),
                },
                PaletteColor {
                    name: "b".to_string(),
                    hex: "#ffffff".to_string(),
                },
            ],
            grid: Grid {
                tile_size: Dimensions { w: 16, h: 16 },
                unit_scale: 1,
            },
            style: Style {
                outline: Outline::None,
                outline_color: "#000000".to_string(),
                shading: Shading::Flat,
                proportions: "1:1".to_string(),
                era: "modern".to_string(),
                theme: "pixel".to_string(),
                notes: None,
            },
            swaps: Default::default(),
        }
    }

    #[test]
    fn valid_card_passes_validate() {
        assert!(valid_card().validate().is_ok());
    }

    #[test]
    fn duplicate_color_fails() {
        let mut card = valid_card();
        card.palette.push(PaletteColor {
            name: "dup".to_string(),
            hex: "#4A6A2A".to_string(),
        });
        let err = card.validate().unwrap_err();
        assert!(err.contains("duplicate"));
    }

    #[test]
    fn too_few_colors_fails() {
        let mut card = valid_card();
        card.palette.truncate(1);
        let err = card.validate().unwrap_err();
        assert!(err.contains("at least"));
    }

    #[test]
    fn bad_hex_fails() {
        let mut card = valid_card();
        card.palette[0].hex = "#zzzzzz".to_string();
        assert!(card.validate().is_err());
    }

    #[test]
    fn rgb_parses_rrggbb() {
        let color = PaletteColor {
            name: "c".to_string(),
            hex: "#4a6a2a".to_string(),
        };
        assert_eq!(color.rgb().unwrap(), [0x4a, 0x6a, 0x2a]);
    }
}
