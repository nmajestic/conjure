use crate::asset::Asset;
use crate::draw::{DrawCanvas, DrawOp, rasterize_canvas};
use crate::spec::{AssetKind, AssetRequest};
use crate::style::{Dimensions, StyleCard};

pub fn generate(request: &AssetRequest, seed: u64) -> Vec<Asset> {
    let (size, count) = match request.kind {
        AssetKind::Sprite { size } => (size, 1),
        AssetKind::Tileset { tile_size, count } => (tile_size, count),
    };

    let card = &request.style_card;
    let w = size.w;
    let h = size.h;

    if w == 0 || h == 0 {
        return (0..count)
            .map(|_| Asset {
                style_card_id: card.id.clone(),
                width: w,
                height: h,
                pixels: Vec::new(),
            })
            .collect();
    }

    if card.palette.len() <= 2 || w < 4 || h < 4 {
        return generate_small_fallback(card, size, count, seed);
    }

    match request.kind {
        AssetKind::Sprite { .. } => {
            let pixels = generate_sprite_pixels(card, size, seed);
            vec![Asset {
                style_card_id: card.id.clone(),
                width: w,
                height: h,
                pixels,
            }]
        }
        AssetKind::Tileset { .. } => generate_tileset_assets(card, size, count, seed),
    }
}

fn generate_small_fallback(
    card: &StyleCard,
    size: Dimensions,
    count: usize,
    seed: u64,
) -> Vec<Asset> {
    let palette_len = card.palette.len().max(1);
    let pixel_count = size.w as usize * size.h as usize;
    let mut rng = SplitMix64::new(seed);
    let mut assets = Vec::with_capacity(count);

    for _ in 0..count {
        let mut pixels = Vec::with_capacity(pixel_count);
        for _ in 0..pixel_count {
            pixels.push((rng.next() % palette_len as u64) as u8);
        }
        assets.push(Asset {
            style_card_id: card.id.clone(),
            width: size.w,
            height: size.h,
            pixels,
        });
    }

    assets
}

fn generate_sprite_pixels(card: &StyleCard, size: Dimensions, seed: u64) -> Vec<u8> {
    let w = size.w as i32;
    let h = size.h as i32;
    let mut rng = SplitMix64::new(seed);

    let margin = if w >= 8 && h >= 8 { 2 } else { 1 };
    let use_outline = w >= 6 && h >= 6;
    let pad = if use_outline { margin + 1 } else { margin };

    let shadow = 1u8;
    let mid = 2u8;
    let highlight = if card.palette.len() >= 4 { 3u8 } else { 2u8 };
    let accent = if card.palette.len() >= 5 {
        4u8
    } else {
        highlight
    };

    let inner_w = (w - 2 * pad).max(1);
    let inner_h = (h - 2 * pad).max(1);
    let half_w = ((w + 1) / 2) - pad;

    let mut ops = Vec::new();

    // Torso / body
    let body_top = pad + (inner_h / 3);
    let body_h = (inner_h - (inner_h / 3)).max(1);
    let body_w = (half_w - (rng.next() % 2) as i32).max(1);
    ops.push(DrawOp::Rect {
        x: pad + (half_w - body_w).max(0),
        y: body_top,
        w: body_w as u32,
        h: body_h as u32,
        color: shadow,
        filled: true,
    });

    // Midtone inner band
    if body_w > 1 && body_h > 1 {
        ops.push(DrawOp::Rect {
            x: pad + (half_w - body_w).max(0) + 1,
            y: body_top,
            w: (body_w - 1).max(1) as u32,
            h: (body_h - 1).max(1) as u32,
            color: mid,
            filled: true,
        });
    }

    // Head / crown
    let head_h = (inner_h / 3).max(1);
    let head_w = (half_w - (rng.next() % 2) as i32).max(1);
    ops.push(DrawOp::Rect {
        x: pad + (half_w - head_w).max(0),
        y: pad,
        w: head_w as u32,
        h: head_h as u32,
        color: mid,
        filled: true,
    });

    // Symmetric highlight on upper head/chest
    ops.push(DrawOp::Rect {
        x: pad + (half_w - head_w).max(0),
        y: pad,
        w: (head_w / 2).max(1) as u32,
        h: (head_h / 2).max(1) as u32,
        color: highlight,
        filled: true,
    });

    // Optional symmetric accent pixel
    if inner_w >= 2 && inner_h >= 3 {
        let ax = pad + half_w - 1;
        let ay = pad + (head_h / 2);
        ops.push(DrawOp::Pixel {
            x: ax,
            y: ay,
            color: accent,
        });
    }

    let canvas = DrawCanvas {
        ops,
        mirror_x: true,
        mirror_y: false,
        auto_outline: use_outline,
        auto_shade: false,
        overlay: Vec::new(),
    };

    rasterize_canvas(&canvas, size, card)
}

fn generate_tileset_assets(
    card: &StyleCard,
    size: Dimensions,
    count: usize,
    seed: u64,
) -> Vec<Asset> {
    let mut assets: Vec<Asset> = Vec::with_capacity(count);
    let palette_len = card.palette.len();

    for idx in 0..count {
        let tile_seed = seed ^ ((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut pixels = generate_tile_pixels(card, size, idx, tile_seed);

        // Guarantee distinct tiles when possible via deterministic pixel variation.
        if assets.iter().any(|a| a.pixels == pixels) {
            let mut rng = SplitMix64::new(tile_seed ^ 0xA5A5_5A5A_1234_5678);
            let max_attempts = pixels.len() * palette_len;
            for _ in 0..max_attempts {
                if !assets.iter().any(|a| a.pixels == pixels) {
                    break;
                }
                if !pixels.is_empty() && palette_len > 1 {
                    let pos = (rng.next() as usize) % pixels.len();
                    let next_color = 1 + ((rng.next() as usize) % (palette_len - 1));
                    pixels[pos] = next_color as u8;
                }
            }
        }

        assets.push(Asset {
            style_card_id: card.id.clone(),
            width: size.w,
            height: size.h,
            pixels,
        });
    }

    assets
}

fn generate_tile_pixels(card: &StyleCard, size: Dimensions, idx: usize, seed: u64) -> Vec<u8> {
    let w = size.w as i32;
    let h = size.h as i32;
    let mut rng = SplitMix64::new(seed);

    let base = 1u8;
    let mid = 2u8;
    let highlight = if card.palette.len() >= 4 { 3u8 } else { 2u8 };
    let accent = if card.palette.len() >= 5 {
        4u8
    } else {
        highlight
    };

    let mut ops = vec![DrawOp::Rect {
        x: 0,
        y: 0,
        w: size.w,
        h: size.h,
        color: mid,
        filled: true,
    }];

    match idx % 5 {
        0 => {
            // Brick pattern
            let mid_y = h / 2;
            ops.push(DrawOp::Line {
                x0: 0,
                y0: mid_y,
                x1: w - 1,
                y1: mid_y,
                color: base,
            });
            ops.push(DrawOp::Line {
                x0: w / 2,
                y0: 0,
                x1: w / 2,
                y1: mid_y,
                color: base,
            });
            ops.push(DrawOp::Line {
                x0: w / 4,
                y0: mid_y,
                x1: w / 4,
                y1: h - 1,
                color: base,
            });
            ops.push(DrawOp::Line {
                x0: 1,
                y0: 1,
                x1: w - 2,
                y1: 1,
                color: highlight,
            });
        }
        1 => {
            // Bevel block
            ops.push(DrawOp::Rect {
                x: 0,
                y: 0,
                w: size.w,
                h: size.h,
                color: base,
                filled: false,
            });
            ops.push(DrawOp::Line {
                x0: 1,
                y0: 1,
                x1: w - 2,
                y1: 1,
                color: highlight,
            });
            ops.push(DrawOp::Line {
                x0: 1,
                y0: 1,
                x1: 1,
                y1: h - 2,
                color: highlight,
            });
        }
        2 => {
            // Framed floor
            ops.push(DrawOp::Rect {
                x: 1,
                y: 1,
                w: (w - 2).max(1) as u32,
                h: (h - 2).max(1) as u32,
                color: highlight,
                filled: false,
            });
            ops.push(DrawOp::Pixel {
                x: w / 2,
                y: h / 2,
                color: accent,
            });
        }
        3 => {
            // Mossy speckle
            let speckles = ((w * h) / 6).max(2);
            for _ in 0..speckles {
                let sx = (rng.next() as i32).abs() % w;
                let sy = (rng.next() as i32).abs() % h;
                let c = if rng.next().is_multiple_of(2) {
                    accent
                } else {
                    highlight
                };
                ops.push(DrawOp::Pixel {
                    x: sx,
                    y: sy,
                    color: c,
                });
            }
        }
        _ => {
            // Diagonal cobble
            ops.push(DrawOp::Line {
                x0: 0,
                y0: 0,
                x1: w - 1,
                y1: h - 1,
                color: base,
            });
            ops.push(DrawOp::Line {
                x0: w - 1,
                y0: 0,
                x1: 0,
                y1: h - 1,
                color: highlight,
            });
        }
    }

    let canvas = DrawCanvas {
        ops,
        mirror_x: false,
        mirror_y: false,
        auto_outline: false,
        auto_shade: false,
        overlay: Vec::new(),
    };

    rasterize_canvas(&canvas, size, card)
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard};

    fn card() -> StyleCard {
        StyleCard {
            id: "card-1".to_string(),
            name: "card".to_string(),
            palette: vec![
                PaletteColor {
                    name: "a".to_string(),
                    hex: "#000000".to_string(),
                },
                PaletteColor {
                    name: "b".to_string(),
                    hex: "#ffffff".to_string(),
                },
                PaletteColor {
                    name: "c".to_string(),
                    hex: "#ff0000".to_string(),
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
        }
    }

    fn tileset_request() -> AssetRequest {
        AssetRequest {
            name: "tiles".to_string(),
            prompt: None,
            kind: AssetKind::Tileset {
                tile_size: Dimensions { w: 8, h: 8 },
                count: 4,
            },
            style_card: card(),
        }
    }

    fn sprite_request() -> AssetRequest {
        AssetRequest {
            name: "hero".to_string(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions { w: 16, h: 16 },
            },
            style_card: card(),
        }
    }

    #[test]
    fn deterministic_for_same_seed() {
        let req = tileset_request();
        assert_eq!(generate(&req, 42), generate(&req, 42));
    }

    #[test]
    fn tileset_produces_valid_assets() {
        let req = tileset_request();
        let out = generate(&req, 7);
        assert_eq!(out.len(), 4);
        let palette_len = req.style_card.palette.len();
        for asset in &out {
            assert_eq!(asset.width, 8);
            assert_eq!(asset.height, 8);
            assert_eq!(asset.pixels.len(), 64);
            assert_eq!(asset.style_card_id, req.style_card.id);
            assert!(asset.pixels.iter().all(|&i| (i as usize) < palette_len));
        }
    }

    #[test]
    fn sprite_produces_one_asset() {
        let req = sprite_request();
        let out = generate(&req, 1);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].width, 16);
        assert_eq!(out[0].height, 16);
        assert_eq!(out[0].pixels.len(), 256);
    }

    #[test]
    fn extreme_seeds_do_not_panic() {
        let req = sprite_request();
        assert_eq!(generate(&req, 0).len(), 1);
        assert_eq!(generate(&req, u64::MAX).len(), 1);
    }

    #[test]
    fn empty_palette_does_not_panic() {
        let mut req = sprite_request();
        req.style_card.palette.clear();
        let out = generate(&req, 0);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pixels.len(), 256);
    }
}
