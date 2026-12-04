use std::collections::HashSet;

use crate::{Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard, StyleCardRequest};

const DEFAULT_PALETTE_SIZE: usize = 8;
const DEFAULT_TILE_SIZE: Dimensions = Dimensions { w: 16, h: 16 };
const DEFAULT_UNIT_SCALE: u32 = 1;

pub fn generate_card(request: &StyleCardRequest) -> Result<StyleCard, String> {
    request.validate()?;

    let trimmed = request.prompt.trim();
    let palette_size = request.palette_size.unwrap_or(DEFAULT_PALETTE_SIZE);
    let tile_size = request.tile_size.unwrap_or(DEFAULT_TILE_SIZE);

    let seed = seed_from_request(trimmed, palette_size, tile_size);
    let mut rng = SplitMix64::new(seed);

    let id = derive_slug(trimmed, seed);
    let name = derive_name(trimmed, seed);

    let outline = match rng.next_u64() % 4 {
        0 => Outline::None,
        1 => Outline::One,
        2 => Outline::Two,
        _ => Outline::Heavy,
    };
    let shading = match rng.next_u64() % 3 {
        0 => Shading::Flat,
        1 => Shading::TwoTone,
        _ => Shading::Dither,
    };

    let palette = generate_palette(&mut rng, palette_size);
    let outline_color = palette[1].hex.clone();

    let card = StyleCard {
        id,
        name,
        palette,
        grid: Grid {
            tile_size,
            unit_scale: DEFAULT_UNIT_SCALE,
        },
        style: Style {
            outline,
            outline_color,
            shading,
            proportions: "1:1 pixel".to_string(),
            era: "16-bit".to_string(),
            theme: trimmed.to_string(),
            notes: Some(trimmed.to_string()),
        },
        swaps: Default::default(),
    };

    card.validate()?;
    Ok(card)
}

fn seed_from_request(prompt: &str, palette_size: usize, tile_size: Dimensions) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in prompt.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    for b in (palette_size as u64).to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    for b in tile_size.w.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    for b in tile_size.h.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

fn derive_slug(prompt: &str, seed: u64) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in prompt.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
        if slug.len() >= 40 {
            break;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        format!("style-{:08x}", (seed & 0xffff_ffff) as u32)
    } else {
        slug
    }
}

fn derive_name(prompt: &str, seed: u64) -> String {
    let words: Vec<String> = prompt
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(5)
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = String::new();
                    s.push(first.to_ascii_uppercase());
                    s.push_str(&chars.as_str().to_ascii_lowercase());
                    s
                }
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        format!("Style {:08x}", (seed & 0xffff_ffff) as u32)
    } else {
        words.join(" ")
    }
}

fn generate_palette(rng: &mut SplitMix64, count: usize) -> Vec<PaletteColor> {
    let mut used = HashSet::with_capacity(count);
    let mut palette = Vec::with_capacity(count);

    // Index 0: transparent background
    let bg_hex = next_unique_hex(rng, &mut used, Some((0, 12)));
    palette.push(PaletteColor {
        name: "transparent".to_string(),
        hex: bg_hex,
    });

    // Index 1: outline color (dark)
    let outline_hex = next_unique_hex(rng, &mut used, Some((10, 48)));
    palette.push(PaletteColor {
        name: "outline".to_string(),
        hex: outline_hex,
    });

    for i in 2..count {
        let hex = next_unique_hex(rng, &mut used, None);
        palette.push(PaletteColor {
            name: format!("tone_{i}"),
            hex,
        });
    }

    palette
}

fn next_unique_hex(
    rng: &mut SplitMix64,
    used: &mut HashSet<String>,
    channel_range: Option<(u8, u8)>,
) -> String {
    loop {
        let raw = rng.next_u64();
        let (r, g, b) = match channel_range {
            Some((lo, hi)) => {
                let span = u64::from(hi.saturating_sub(lo).max(1));
                let r = lo + (raw % span) as u8;
                let g = lo + ((raw >> 8) % span) as u8;
                let b = lo + ((raw >> 16) % span) as u8;
                (r, g, b)
            }
            None => (
                ((raw >> 16) & 0xff) as u8,
                ((raw >> 8) & 0xff) as u8,
                (raw & 0xff) as u8,
            ),
        };
        let hex = format!("#{r:02x}{g:02x}{b:02x}");
        if used.insert(hex.clone()) {
            return hex;
        }
    }
}
