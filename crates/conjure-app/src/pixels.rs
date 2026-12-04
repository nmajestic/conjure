use conjure_core::{Asset, StyleCard};

const MISSING: [u8; 4] = [255, 0, 255, 255];
pub const CHECKER_LIGHT: [u8; 4] = [68, 68, 76, 255];
pub const CHECKER_DARK: [u8; 4] = [44, 44, 50, 255];
pub const BACKDROP_DARK: [u8; 4] = [24, 24, 30, 255];
pub const BACKDROP_LIGHT: [u8; 4] = [228, 228, 234, 255];
pub const BACKDROP_MAGENTA: [u8; 4] = [255, 0, 255, 255];
pub const GRID_LINE: [u8; 4] = [128, 128, 140, 255];
pub const GRID_MIN_ZOOM: u32 = 4;
pub const THUMB_MAX_DIM: u32 = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PreviewBackdrop {
    #[default]
    Checker,
    Dark,
    Light,
    Magenta,
}

impl PreviewBackdrop {
    pub fn as_str(self) -> &'static str {
        todo!()
    }
    pub fn parse(_s: &str) -> Option<Self> {
        todo!()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PreviewOpts {
    pub backdrop: PreviewBackdrop,
    pub pixel_grid: bool,
    pub tile_3x3: bool,
}

pub struct Thumbnail {
    pub pixels: rune::Pixels,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub fn compose_rgba_with_opts(
    _asset: &Asset,
    _card: &StyleCard,
    _zoom: u32,
    _opts: PreviewOpts,
) -> Option<Vec<u8>> {
    todo!()
}

pub fn compose_with_opts(
    _asset: &Asset,
    _card: &StyleCard,
    _zoom: u32,
    _opts: PreviewOpts,
) -> Option<Preview> {
    todo!()
}

pub fn compose_thumbnail_rgba(_asset: &Asset, _card: &StyleCard) -> Option<(u32, u32, Vec<u8>)> {
    todo!()
}

pub fn compose_thumbnail(_asset: &Asset, _card: &StyleCard) -> Option<Thumbnail> {
    todo!()
}

/// Hard cap on composed preview pixels (1 << 24 = 16,777,216 px = 64 MiB RGBA).
/// The export cap guards sheets; this guards the viewer. Like every other cap
/// in Conjure we refuse rather than clamp: a legal stored asset at high zoom
/// must never allocate gigabytes before a failed u32 cast ever surfaces.
pub const MAX_PREVIEW_PIXELS: u64 = 1 << 24;

pub struct Preview {
    pub pixels: rune::Pixels,
    pub w: u32,
    pub h: u32,
    pub zoom: u32,
    pub palette: Vec<[u8; 4]>,
}

pub fn compose(asset: &Asset, card: &StyleCard, zoom: u32) -> Option<Preview> {
    let w = asset.width.checked_mul(zoom)?;
    let h = asset.height.checked_mul(zoom)?;
    let rgba = compose_rgba(asset, card, zoom)?;
    let palette = palette_rgba(card);
    let pixels = rune::Pixels::new();
    pixels.set(w, h, rgba);
    Some(Preview {
        pixels,
        w,
        h,
        zoom,
        palette,
    })
}

pub fn compose_rgba(asset: &Asset, card: &StyleCard, zoom: u32) -> Option<Vec<u8>> {
    let w = asset.width.checked_mul(zoom)?;
    let h = asset.height.checked_mul(zoom)?;
    let total = (w as u64).checked_mul(h as u64)?;
    if total > MAX_PREVIEW_PIXELS {
        return None;
    }
    let palette = palette_rgba(card);
    let mut rgba = Vec::with_capacity((total as usize) * 4);
    for py in 0..h {
        let y = py / zoom;
        for px in 0..w {
            let x = px / zoom;
            let index = asset.pixels[(y as usize) * asset.width as usize + x as usize] as usize;
            let color = palette.get(index).copied().unwrap_or(MISSING);
            let out = if color[3] == 0 {
                if (px + py) % 2 == 0 {
                    CHECKER_LIGHT
                } else {
                    CHECKER_DARK
                }
            } else {
                color
            };
            rgba.extend_from_slice(&out);
        }
    }
    Some(rgba)
}

pub fn palette_rgba(card: &StyleCard) -> Vec<[u8; 4]> {
    card.palette
        .iter()
        .enumerate()
        .map(|(i, color)| match i {
            0 => [0, 0, 0, 0],
            _ => color.rgb().map_or(MISSING, |[r, g, b]| [r, g, b, 255]),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use conjure_core::style::{Dimensions, Grid, Outline, PaletteColor, Shading, Style};
    use conjure_core::{Asset, StyleCard};

    use super::*;

    fn card() -> StyleCard {
        StyleCard {
            id: "card".into(),
            name: "card".into(),
            palette: vec![
                PaletteColor {
                    name: "bg".into(),
                    hex: "#000000".into(),
                },
                PaletteColor {
                    name: "red".into(),
                    hex: "#ff0000".into(),
                },
                PaletteColor {
                    name: "green".into(),
                    hex: "#00ff00".into(),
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
                proportions: "1:1".into(),
                era: "modern".into(),
                theme: "test".into(),
                notes: None,
            },
        }
    }

    fn asset(pixels: &[u8]) -> Asset {
        Asset {
            style_card_id: "card".into(),
            width: 3,
            height: 2,
            pixels: pixels.to_vec(),
        }
    }

    #[test]
    fn exact_rgba_for_a_3x2_grid() {
        let rgba = compose_rgba(&asset(&[0, 1, 2, 2, 1, 0]), &card(), 1).unwrap();
        let expected: Vec<u8> = [
            CHECKER_LIGHT,
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 255, 0, 255],
            [255, 0, 0, 255],
            CHECKER_DARK,
        ]
        .concat();
        assert_eq!(rgba, expected);
    }

    #[test]
    fn index_zero_is_transparent() {
        let palette = palette_rgba(&card());
        assert_eq!(palette[0], [0, 0, 0, 0]);
        let rgba = compose_rgba(&asset(&[0, 0, 0, 0, 0, 0]), &card(), 1).unwrap();
        let expected: Vec<u8> = [
            CHECKER_LIGHT,
            CHECKER_DARK,
            CHECKER_LIGHT,
            CHECKER_DARK,
            CHECKER_LIGHT,
            CHECKER_DARK,
        ]
        .concat();
        assert_eq!(rgba, expected);
    }

    #[test]
    fn zoom_two_repeats_each_pixel_as_a_block() {
        let rgba = compose_rgba(&asset(&[1, 0, 0, 0, 0, 0]), &card(), 2).unwrap();
        assert_eq!(rgba.len(), 96);
        let l = CHECKER_LIGHT;
        let d = CHECKER_DARK;
        let r = [255u8, 0, 0, 255];
        let expected: Vec<u8> = [
            r, r, l, d, l, d, r, r, d, l, d, l, l, d, l, d, l, d, d, l, d, l, d, l,
        ]
        .concat();
        assert_eq!(rgba, expected);
    }

    #[test]
    fn palette_order_is_preserved_and_dims_report_the_zoomed_size() {
        let preview = compose(&asset(&[0, 1, 2, 2, 1, 0]), &card(), 1).unwrap();
        assert_eq!(
            preview.palette,
            vec![[0, 0, 0, 0], [255, 0, 0, 255], [0, 255, 0, 255]]
        );
        assert_eq!(preview.w, 3);
        assert_eq!(preview.h, 2);
        assert_eq!(preview.zoom, 1);
        assert_eq!(preview.pixels.size(), (3, 2));
    }

    #[test]
    fn invalid_palette_hex_falls_back_to_magenta() {
        let mut bad = card();
        bad.palette[1].hex = "#zzzzzz".into();
        let palette = palette_rgba(&bad);
        assert_eq!(palette[1], [255, 0, 255, 255]);
        let rgba = compose_rgba(&asset(&[1, 1, 1, 1, 1, 1]), &bad, 1).unwrap();
        let expected: Vec<u8> = [[255u8, 0, 255, 255]; 6].concat();
        assert_eq!(rgba, expected);
    }

    /// Deterministic xorshift32 noise over the card's three palette slots, so
    /// the big-buffer tests exercise real index lookups without randomness.
    fn xorshift_fill(len: usize) -> Vec<u8> {
        let mut state = 0x9e37_79b9u32;
        (0..len)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                (state % 3) as u8
            })
            .collect()
    }

    #[test]
    fn a_2048_square_sprite_composes_at_zoom_one_but_refuses_zoom_eight() {
        let big = Asset {
            style_card_id: "card".into(),
            width: 2048,
            height: 2048,
            pixels: xorshift_fill(2048 * 2048),
        };
        // 4,194,304 composed px is under the cap; only check Some + dims, not
        // the full 16 MiB buffer.
        let preview = compose(&big, &card(), 1).unwrap();
        assert_eq!((preview.w, preview.h, preview.zoom), (2048, 2048, 1));
        // 16,384x16,384 = 268,435,456 px: over the cap, refused.
        assert!(compose(&big, &card(), 8).is_none());
    }

    #[test]
    fn the_cap_boundary_composes_exactly_and_refuses_one_step_over() {
        let at_cap = Asset {
            style_card_id: "card".into(),
            width: 4096,
            height: 4096,
            pixels: vec![0u8; 4096 * 4096],
        };
        assert_eq!(
            (at_cap.width as u64) * at_cap.height as u64,
            MAX_PREVIEW_PIXELS
        );
        let preview = compose(&at_cap, &card(), 1).unwrap();
        assert_eq!((preview.w, preview.h, preview.zoom), (4096, 4096, 1));

        let one_over = Asset {
            style_card_id: "card".into(),
            width: 4097,
            height: 4096,
            pixels: vec![0u8; 4097 * 4096],
        };
        assert!(compose(&one_over, &card(), 1).is_none());
    }

    #[test]
    fn overflowing_dimensions_return_none_without_panicking() {
        let wide = Asset {
            style_card_id: "card".into(),
            width: u32::MAX,
            height: 1,
            pixels: Vec::new(),
        };
        assert!(compose(&wide, &card(), 2).is_none());
        assert!(compose_rgba(&wide, &card(), 2).is_none());
        assert!(compose(&wide, &card(), 1).is_none());

        let tall = Asset {
            style_card_id: "card".into(),
            width: 1,
            height: u32::MAX,
            pixels: Vec::new(),
        };
        assert!(compose(&tall, &card(), 2).is_none());
        assert!(compose_rgba(&tall, &card(), 2).is_none());
        assert!(compose(&tall, &card(), 1).is_none());
    }
}
