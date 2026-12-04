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

pub fn compose_rgba_with_onion_skin(
    asset: &Asset,
    prev_frame: Option<&Asset>,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    backdrop: PreviewBackdrop,
    pixel_grid: bool,
    tile_3x3: bool,
) -> Option<(u32, u32, u32, Vec<u8>)> {
    if zoom == 0 || asset.width == 0 || asset.height == 0 {
        return None;
    }
    let expected_len = (asset.width as usize).checked_mul(asset.height as usize)?;
    if asset.pixels.len() < expected_len {
        return None;
    }
    let pal = palette_entries_rgba(palette);
    let prev = prev_frame.filter(|pf| {
        pf.width == asset.width && pf.height == asset.height && pf.pixels.len() >= expected_len
    });

    let (w, h, eff_zoom, total) = if tile_3x3 {
        let base_w = asset.width.checked_mul(3)?;
        let base_h = asset.height.checked_mul(3)?;
        (1..=zoom).rev().find_map(|z| {
            let w = base_w.checked_mul(z)?;
            let h = base_h.checked_mul(z)?;
            let total = (w as u64).checked_mul(h as u64)?;
            (total <= MAX_PREVIEW_PIXELS).then_some((w, h, z, total))
        })?
    } else {
        let w = asset.width.checked_mul(zoom)?;
        let h = asset.height.checked_mul(zoom)?;
        let total = (w as u64).checked_mul(h as u64)?;
        if total > MAX_PREVIEW_PIXELS {
            return None;
        }
        (w, h, zoom, total)
    };

    let mut rgba = Vec::with_capacity((total as usize) * 4);
    let draw_grid = pixel_grid && eff_zoom >= GRID_MIN_ZOOM;

    for py in 0..h {
        let ty = (py / eff_zoom) % asset.height;
        for px in 0..w {
            if draw_grid && ((px > 0 && px % eff_zoom == 0) || (py > 0 && py % eff_zoom == 0)) {
                rgba.extend_from_slice(&GRID_LINE);
                continue;
            }
            let tx = (px / eff_zoom) % asset.width;
            let pidx = (ty as usize) * asset.width as usize + tx as usize;
            let index = asset.pixels[pidx] as usize;
            let color = pal.get(index).copied().unwrap_or(MISSING);
            let out = if color[3] == 0 {
                let bg = match backdrop {
                    PreviewBackdrop::Checker => {
                        if (px + py) % 2 == 0 {
                            CHECKER_LIGHT
                        } else {
                            CHECKER_DARK
                        }
                    }
                    PreviewBackdrop::Dark => BACKDROP_DARK,
                    PreviewBackdrop::Light => BACKDROP_LIGHT,
                    PreviewBackdrop::Magenta => BACKDROP_MAGENTA,
                };
                if let Some(pf) = prev {
                    let prev_idx = pf.pixels[pidx] as usize;
                    let prev_color = pal.get(prev_idx).copied().unwrap_or(MISSING);
                    if prev_color[3] > 0 {
                        [
                            ((prev_color[0] as u32 * 35 + bg[0] as u32 * 65) / 100) as u8,
                            ((prev_color[1] as u32 * 35 + bg[1] as u32 * 65) / 100) as u8,
                            ((prev_color[2] as u32 * 35 + bg[2] as u32 * 65) / 100) as u8,
                            255,
                        ]
                    } else {
                        bg
                    }
                } else {
                    bg
                }
            } else {
                color
            };
            rgba.extend_from_slice(&out);
        }
    }

    Some((w, h, eff_zoom, rgba))
}

pub fn compose_with_onion_skin(
    asset: &Asset,
    prev_frame: Option<&Asset>,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    backdrop: PreviewBackdrop,
    pixel_grid: bool,
    tile_3x3: bool,
) -> Option<Preview> {
    let (w, h, eff_zoom, rgba) = compose_rgba_with_onion_skin(
        asset,
        prev_frame,
        palette,
        zoom,
        backdrop,
        pixel_grid,
        tile_3x3,
    )?;
    let pal = palette_entries_rgba(palette);
    let pixels = rune::Pixels::new();
    pixels.set(w, h, rgba);
    Some(Preview {
        pixels,
        w,
        h,
        zoom: eff_zoom,
        palette: pal,
    })
}

impl PreviewBackdrop {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Checker => "checker",
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Magenta => "magenta",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "checker" => Some(Self::Checker),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            "magenta" => Some(Self::Magenta),
            _ => None,
        }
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
    asset: &Asset,
    card: &StyleCard,
    zoom: u32,
    opts: PreviewOpts,
) -> Option<(u32, u32, u32, Vec<u8>)> {
    let palette = palette_rgba(card);
    compose_rgba_from_entries(asset, &palette, zoom, opts)
}

fn compose_rgba_from_entries(
    asset: &Asset,
    palette: &[[u8; 4]],
    zoom: u32,
    opts: PreviewOpts,
) -> Option<(u32, u32, u32, Vec<u8>)> {
    if zoom == 0 || asset.width == 0 || asset.height == 0 {
        return None;
    }
    let expected_len = (asset.width as usize).checked_mul(asset.height as usize)?;
    if asset.pixels.len() < expected_len {
        return None;
    }

    let (w, h, eff_zoom, total) = if opts.tile_3x3 {
        let base_w = asset.width.checked_mul(3)?;
        let base_h = asset.height.checked_mul(3)?;
        (1..=zoom).rev().find_map(|z| {
            let w = base_w.checked_mul(z)?;
            let h = base_h.checked_mul(z)?;
            let total = (w as u64).checked_mul(h as u64)?;
            (total <= MAX_PREVIEW_PIXELS).then_some((w, h, z, total))
        })?
    } else {
        let w = asset.width.checked_mul(zoom)?;
        let h = asset.height.checked_mul(zoom)?;
        let total = (w as u64).checked_mul(h as u64)?;
        if total > MAX_PREVIEW_PIXELS {
            return None;
        }
        (w, h, zoom, total)
    };

    let mut rgba = Vec::with_capacity((total as usize) * 4);
    let draw_grid = opts.pixel_grid && eff_zoom >= GRID_MIN_ZOOM;

    for py in 0..h {
        let ty = (py / eff_zoom) % asset.height;
        for px in 0..w {
            if draw_grid && ((px > 0 && px % eff_zoom == 0) || (py > 0 && py % eff_zoom == 0)) {
                rgba.extend_from_slice(&GRID_LINE);
                continue;
            }
            let tx = (px / eff_zoom) % asset.width;
            let index = asset.pixels[(ty as usize) * asset.width as usize + tx as usize] as usize;
            let color = palette.get(index).copied().unwrap_or(MISSING);
            let out = if color[3] == 0 {
                match opts.backdrop {
                    PreviewBackdrop::Checker => {
                        if (px + py) % 2 == 0 {
                            CHECKER_LIGHT
                        } else {
                            CHECKER_DARK
                        }
                    }
                    PreviewBackdrop::Dark => BACKDROP_DARK,
                    PreviewBackdrop::Light => BACKDROP_LIGHT,
                    PreviewBackdrop::Magenta => BACKDROP_MAGENTA,
                }
            } else {
                color
            };
            rgba.extend_from_slice(&out);
        }
    }

    Some((w, h, eff_zoom, rgba))
}

pub fn compose_with_opts(
    asset: &Asset,
    card: &StyleCard,
    zoom: u32,
    opts: PreviewOpts,
) -> Option<Preview> {
    let (w, h, eff_zoom, rgba) = compose_rgba_with_opts(asset, card, zoom, opts)?;
    let palette = palette_rgba(card);
    let pixels = rune::Pixels::new();
    pixels.set(w, h, rgba);
    Some(Preview {
        pixels,
        w,
        h,
        zoom: eff_zoom,
        palette,
    })
}

pub fn compose_thumbnail_rgba(asset: &Asset, card: &StyleCard) -> Option<(u32, u32, Vec<u8>)> {
    if asset.width == 0 || asset.height == 0 {
        return None;
    }
    let expected_len = (asset.width as usize).checked_mul(asset.height as usize)?;
    if asset.pixels.len() < expected_len {
        return None;
    }

    let (tw, th) = if asset.width <= THUMB_MAX_DIM && asset.height <= THUMB_MAX_DIM {
        (asset.width, asset.height)
    } else if asset.width >= asset.height {
        let th = ((asset.height as u64 * THUMB_MAX_DIM as u64) / asset.width as u64).max(1) as u32;
        (THUMB_MAX_DIM, th)
    } else {
        let tw = ((asset.width as u64 * THUMB_MAX_DIM as u64) / asset.height as u64).max(1) as u32;
        (tw, THUMB_MAX_DIM)
    };

    let palette = palette_rgba(card);
    let mut rgba = Vec::with_capacity((tw as usize) * (th as usize) * 4);
    for py in 0..th {
        let sy =
            (py as u64 * asset.height as u64 / th as u64).min(asset.height as u64 - 1) as usize;
        for px in 0..tw {
            let sx =
                (px as u64 * asset.width as u64 / tw as u64).min(asset.width as u64 - 1) as usize;
            let index = asset.pixels[sy * asset.width as usize + sx] as usize;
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

    Some((tw, th, rgba))
}

pub fn compose_thumbnail(asset: &Asset, card: &StyleCard) -> Option<Thumbnail> {
    let (w, h, rgba) = compose_thumbnail_rgba(asset, card)?;
    let pixels = rune::Pixels::new();
    pixels.set(w, h, rgba.clone());
    Some(Thumbnail { pixels, w, h, rgba })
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
    compose_with_opts(asset, card, zoom, PreviewOpts::default())
}

pub fn compose_rgba(asset: &Asset, card: &StyleCard, zoom: u32) -> Option<Vec<u8>> {
    compose_rgba_with_opts(asset, card, zoom, PreviewOpts::default()).map(|(_, _, _, rgba)| rgba)
}

pub fn palette_rgba(card: &StyleCard) -> Vec<[u8; 4]> {
    palette_entries_rgba(&card.palette)
}

pub fn palette_entries_rgba(palette: &[conjure_core::PaletteColor]) -> Vec<[u8; 4]> {
    palette
        .iter()
        .enumerate()
        .map(|(i, color)| match i {
            0 => [0, 0, 0, 0],
            _ => color.rgb().map_or(MISSING, |[r, g, b]| [r, g, b, 255]),
        })
        .collect()
}

pub fn compose_rgba_with_palette(
    asset: &Asset,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    backdrop: PreviewBackdrop,
    pixel_grid: bool,
    tile_3x3: bool,
) -> (u32, u32, Vec<u8>) {
    let entries = palette_entries_rgba(palette);
    let opts = PreviewOpts {
        backdrop,
        pixel_grid,
        tile_3x3,
    };
    compose_rgba_from_entries(asset, &entries, zoom, opts)
        .map(|(w, h, _, rgba)| (w, h, rgba))
        .unwrap_or_default()
}

pub fn compose_with_palette(
    asset: &Asset,
    palette: &[conjure_core::PaletteColor],
    zoom: u32,
    backdrop: PreviewBackdrop,
    pixel_grid: bool,
    tile_3x3: bool,
) -> Option<Preview> {
    let entries = palette_entries_rgba(palette);
    let opts = PreviewOpts {
        backdrop,
        pixel_grid,
        tile_3x3,
    };
    let (w, h, eff_zoom, rgba) = compose_rgba_from_entries(asset, &entries, zoom, opts)?;
    let pixels = rune::Pixels::new();
    pixels.set(w, h, rgba);
    Some(Preview {
        pixels,
        w,
        h,
        zoom: eff_zoom,
        palette: entries,
    })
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
            swaps: Default::default(),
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
