use crate::asset::Asset;
use crate::draw::{DrawCanvas, DrawOp, rasterize_canvas};
use crate::spec::{AssetKind, AssetRequest, AutotileLayout};
use crate::style::{Dimensions, StyleCard};

pub fn generate(request: &AssetRequest, seed: u64) -> Vec<Asset> {
    let (size, count) = match request.kind {
        AssetKind::Sprite { size } => (size, 1),
        AssetKind::Tileset {
            tile_size, count, ..
        } => (tile_size, count),
        AssetKind::Animation { size, frames, .. } => (size, frames),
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
        AssetKind::Tileset { autotile, .. } => {
            let mut assets = generate_tileset_assets(card, size, count, seed);
            if let Some(layout) = autotile {
                enforce_autotile_seams(&mut assets, layout);
            }
            assets
        }
        AssetKind::Animation { size, frames, .. } => {
            generate_animation_assets(card, size, frames, seed)
        }
    }
}

fn generate_animation_assets(
    card: &StyleCard,
    size: Dimensions,
    frames: usize,
    seed: u64,
) -> Vec<Asset> {
    let base = generate_sprite_pixels(card, size, seed);
    let w = size.w as usize;
    let h = size.h as usize;

    (0..frames)
        .map(|f| {
            let mut pixels = base.clone();
            if f > 0 && w >= 2 && h >= 2 {
                let dy = if f % 2 == 1 { 1 } else { 0 };
                if dy > 0 {
                    let mut shifted = vec![0u8; w * h];
                    for y in 0..h {
                        let dst_y = (y + dy).min(h - 1);
                        for x in 0..w {
                            let v = base[y * w + x];
                            if v != 0 {
                                shifted[dst_y * w + x] = v;
                            }
                        }
                    }
                    pixels = shifted;
                }
            }
            Asset {
                style_card_id: card.id.clone(),
                width: size.w,
                height: size.h,
                pixels,
            }
        })
        .collect()
}

fn enforce_autotile_seams(assets: &mut [Asset], layout: AutotileLayout) {
    match layout {
        AutotileLayout::Seamless => {
            for asset in assets.iter_mut() {
                let w = asset.width as usize;
                let h = asset.height as usize;
                if w >= 2 && h >= 2 && asset.pixels.len() == w * h {
                    for y in 0..h {
                        asset.pixels[y * w + (w - 1)] = asset.pixels[y * w];
                    }
                    for x in 0..w {
                        asset.pixels[(h - 1) * w + x] = asset.pixels[x];
                    }
                }
            }
        }
        AutotileLayout::Grid3x3 => {
            if assets.len() != 9 {
                return;
            }
            // Horizontal inner seams: (0,1), (1,2), (3,4), (4,5), (6,7), (7,8)
            for &(ia, ib) in &[(0usize, 1usize), (1, 2), (3, 4), (4, 5), (6, 7), (7, 8)] {
                let w = assets[ia].width as usize;
                let h = assets[ia].height as usize;
                if w >= 2
                    && h >= 1
                    && assets[ia].pixels.len() == w * h
                    && assets[ib].pixels.len() == w * h
                {
                    for y in 0..h {
                        let v = assets[ia].pixels[y * w + (w - 1)];
                        assets[ib].pixels[y * w] = v;
                    }
                }
            }
            // Vertical inner seams: (0,3), (1,4), (2,5), (3,6), (4,7), (5,8)
            for &(ia, ib) in &[(0usize, 3usize), (1, 4), (2, 5), (3, 6), (4, 7), (5, 8)] {
                let w = assets[ia].width as usize;
                let h = assets[ia].height as usize;
                if w >= 1
                    && h >= 2
                    && assets[ia].pixels.len() == w * h
                    && assets[ib].pixels.len() == w * h
                {
                    for x in 0..w {
                        let v = assets[ia].pixels[(h - 1) * w + x];
                        assets[ib].pixels[x] = v;
                    }
                }
            }
        }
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
    let non_zero = card.palette.len().saturating_sub(1).max(2);

    let body_idx = (rng.next() as usize) % non_zero;
    let body_color = (1 + body_idx) as u8;
    let head_offset = 1 + ((rng.next() as usize) % (non_zero - 1));
    let head_idx = (body_idx + head_offset) % non_zero;
    let head_color = (1 + head_idx) as u8;
    let highlight = if non_zero >= 3 {
        let hl_offset = 1 + ((rng.next() as usize) % (non_zero - 1));
        (1 + ((head_idx + hl_offset) % non_zero)) as u8
    } else {
        head_color
    };
    let accent = (1 + ((rng.next() as usize) % non_zero)) as u8;

    let use_outline = card.style.outline != crate::style::Outline::None || (w >= 8 && h >= 8);
    let pad = if w >= 12 && h >= 12 {
        3
    } else if w >= 8 && h >= 8 {
        2
    } else {
        1
    };

    let inner_w = (w - 2 * pad).max(1);
    let inner_h = (h - 2 * pad).max(1);
    let half_x = (w + 1) / 2;
    let half_w = (half_x - pad).max(1);

    let mut ops = Vec::new();

    if inner_w < 3 || inner_h < 3 {
        let head_anchor = (pad.min(half_x - 1), pad.min(h - 1));
        let body_anchor = (pad.min(half_x - 1), (pad + 1).min(h - 1));
        for y in 1..h {
            for x in 0..half_x {
                if (x, y) == head_anchor || (x, y) == body_anchor {
                    continue;
                }
                if use_outline && x == 0 && y == h - 1 {
                    continue;
                }
                let pick = rng.next() % (non_zero as u64 + 1);
                if pick > 0 {
                    ops.push(DrawOp::Pixel {
                        x,
                        y,
                        color: pick as u8,
                    });
                }
            }
        }
        ops.push(DrawOp::Pixel {
            x: head_anchor.0,
            y: head_anchor.1,
            color: head_color,
        });
        ops.push(DrawOp::Pixel {
            x: body_anchor.0,
            y: body_anchor.1,
            color: body_color,
        });
    } else {
        let min_head_h = (inner_h / 4).max(1);
        let max_head_h = (inner_h / 2).max(1).min(inner_h - 1).max(min_head_h);
        let head_span = (max_head_h - min_head_h + 1) as u64;
        let head_h = min_head_h + (rng.next() % head_span) as i32;
        let body_top = pad + head_h;
        let body_h = (inner_h - head_h).max(1);
        let body_w = 1 + (rng.next() % half_w as u64) as i32;
        let head_w = 1 + (rng.next() % half_w as u64) as i32;

        // Torso / body
        ops.push(DrawOp::Rect {
            x: half_x - body_w,
            y: body_top,
            w: body_w as u32,
            h: body_h as u32,
            color: body_color,
            filled: true,
        });

        // Midtone inner band
        if body_w > 1 && body_h > 1 {
            ops.push(DrawOp::Rect {
                x: half_x - body_w + 1,
                y: body_top,
                w: (body_w - 1).max(1) as u32,
                h: (body_h - 1).max(1) as u32,
                color: highlight,
                filled: true,
            });
        }

        // Head / crown
        ops.push(DrawOp::Rect {
            x: half_x - head_w,
            y: pad,
            w: head_w as u32,
            h: head_h as u32,
            color: head_color,
            filled: true,
        });

        // Symmetric highlight on upper head
        if head_w > 1 || head_h > 1 {
            ops.push(DrawOp::Rect {
                x: half_x - head_w,
                y: pad,
                w: (head_w / 2).max(1) as u32,
                h: (head_h / 2).max(1) as u32,
                color: accent,
                filled: true,
            });
        }

        // Deterministic symmetric micro-details inside [pad, half_x) x [pad, h - pad)
        let detail_count = ((half_w * inner_h) / 4).clamp(2, 12);
        for _ in 0..detail_count {
            let dx = pad + (rng.next() % half_w as u64) as i32;
            let dy = pad + (rng.next() % inner_h as u64) as i32;
            let dc = (1 + (rng.next() as usize % non_zero)) as u8;
            ops.push(DrawOp::Pixel {
                x: dx,
                y: dy,
                color: dc,
            });
        }

        // Anchor pixels so verify_quality never sees a monochrome sprite
        ops.push(DrawOp::Pixel {
            x: half_x - 1,
            y: pad,
            color: head_color,
        });
        ops.push(DrawOp::Pixel {
            x: half_x - 1,
            y: body_top,
            color: body_color,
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
    let mut seen: std::collections::HashSet<Vec<u8>> =
        std::collections::HashSet::with_capacity(count);
    let palette_len = card.palette.len();

    for idx in 0..count {
        let tile_seed = seed ^ ((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut pixels = generate_tile_pixels(card, size, idx, tile_seed);

        // Guarantee distinct tiles when possible via deterministic pixel variation.
        if seen.contains(&pixels) {
            let mut rng = SplitMix64::new(tile_seed ^ 0xA5A5_5A5A_1234_5678);
            let max_attempts = pixels.len() * palette_len;
            for _ in 0..max_attempts {
                if !seen.contains(&pixels) {
                    break;
                }
                if !pixels.is_empty() && palette_len > 1 {
                    let pos = (rng.next() as usize) % pixels.len();
                    let next_color = 1 + ((rng.next() as usize) % (palette_len - 1));
                    pixels[pos] = next_color as u8;
                }
            }
        }

        seen.insert(pixels.clone());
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
    let non_zero = card.palette.len().saturating_sub(1).max(2);

    let mid_idx = (rng.next() as usize) % non_zero;
    let mid = (1 + mid_idx) as u8;
    let base_offset = 1 + ((rng.next() as usize) % (non_zero - 1));
    let base_idx = (mid_idx + base_offset) % non_zero;
    let base = (1 + base_idx) as u8;
    let highlight = if non_zero >= 3 {
        let hl_offset = 1 + ((rng.next() as usize) % (non_zero - 1));
        (1 + ((base_idx + hl_offset) % non_zero)) as u8
    } else {
        base
    };
    let accent = (1 + ((rng.next() as usize) % non_zero)) as u8;

    let mut ops = vec![DrawOp::Rect {
        x: 0,
        y: 0,
        w: size.w,
        h: size.h,
        color: mid,
        filled: true,
    }];

    match (idx + (rng.next() as usize)) % 5 {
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
                let sx = (rng.next() % w as u64) as i32;
                let sy = (rng.next() % h as u64) as i32;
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

    let speckles = ((w * h) / 16).clamp(1, 4);
    for _ in 0..speckles {
        let sx = (rng.next() % w as u64) as i32;
        let sy = (rng.next() % h as u64) as i32;
        let sc = (1 + ((rng.next() as usize) % non_zero)) as u8;
        ops.push(DrawOp::Pixel {
            x: sx,
            y: sy,
            color: sc,
        });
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
            swaps: Default::default(),
        }
    }

    fn tileset_request() -> AssetRequest {
        AssetRequest {
            name: "tiles".to_string(),
            prompt: None,
            kind: AssetKind::Tileset {
                tile_size: Dimensions { w: 8, h: 8 },
                count: 4,
                autotile: None,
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

    #[test]
    fn small_4x4_sprites_vary_across_seeds_and_pass_quality() {
        for outline in [Outline::None, Outline::One, Outline::Two, Outline::Heavy] {
            let mut c = card();
            c.style.outline = outline;
            let req = AssetRequest {
                name: "tiny".to_string(),
                prompt: None,
                kind: AssetKind::Sprite {
                    size: Dimensions { w: 4, h: 4 },
                },
                style_card: c,
            };
            let a = generate(&req, 11);
            let b = generate(&req, 99);
            assert_ne!(a, b);
            assert!(crate::verify::verify_request(&req, &a).passed);
            assert!(crate::verify::verify_quality(&req, &a).passed);
            assert!(crate::verify::verify_request(&req, &b).passed);
            assert!(crate::verify::verify_quality(&req, &b).passed);
        }
    }
}
