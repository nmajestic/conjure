use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::asset::Asset;
use crate::spec::{AssetKind, AssetRequest, AutotileLayout, GRID_3X3_ROLES, MAX_ANIMATION_FRAMES};
use crate::style::{Dimensions, Outline, StyleCard, parse_hex_rgb};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    DimensionsMismatch,
    PixelCountMismatch,
    PaletteIndexOutOfBounds,
    CountMismatch,
    EmptyAsset,
    MonochromeAsset,
    DuplicateTile,
    MissingOutline,
    SeamMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub passed: bool,
    pub errors: Vec<Diagnostic>,
}

pub fn verify_quality(request: &AssetRequest, assets: &[Asset]) -> ValidationReport {
    let mut errors = verify_request(request, assets).errors;
    let card = &request.style_card;
    let palette = &card.palette;
    let is_tileset = matches!(request.kind, AssetKind::Tileset { .. });
    let is_sprite = matches!(request.kind, AssetKind::Sprite { .. });
    let is_animation = matches!(request.kind, AssetKind::Animation { .. });

    let outline_index = if (is_sprite || is_animation) && card.style.outline != Outline::None {
        parse_hex_rgb(&card.style.outline_color)
            .ok()
            .and_then(|outline_rgb| {
                palette
                    .iter()
                    .enumerate()
                    .skip(1)
                    .find(|(_, c)| parse_hex_rgb(&c.hex).ok() == Some(outline_rgb))
                    .and_then(|(idx, _)| u8::try_from(idx).ok())
            })
    } else {
        None
    };

    for (i, asset) in assets.iter().enumerate() {
        let prefix = if is_tileset {
            format!("tile {i}: ")
        } else if is_animation {
            format!("frame {i}: ")
        } else {
            String::new()
        };

        let is_all_zero = !asset.pixels.is_empty() && asset.pixels.iter().all(|&p| p == 0);
        if is_all_zero {
            errors.push(Diagnostic {
                code: DiagnosticCode::EmptyAsset,
                message: format!("{prefix}asset is completely transparent (all pixels are 0)"),
            });
        } else if !asset.pixels.is_empty() && asset.pixels.len() >= 16 && palette.len() >= 3 {
            let mut seen = [false; 256];
            let mut distinct_count = 0usize;
            for &p in &asset.pixels {
                if p != 0 && (p as usize) < palette.len() && !seen[usize::from(p)] {
                    seen[usize::from(p)] = true;
                    distinct_count += 1;
                }
            }
            if distinct_count < 2 {
                errors.push(Diagnostic {
                    code: DiagnosticCode::MonochromeAsset,
                    message: format!(
                        "{prefix}asset uses only {distinct_count} distinct opaque palette color(s)"
                    ),
                });
            }
        }

        if let Some(oid) = outline_index {
            let has_opaque = asset.pixels.iter().any(|&p| p != 0);
            if has_opaque && !asset.pixels.contains(&oid) {
                errors.push(Diagnostic {
                    code: DiagnosticCode::MissingOutline,
                    message: format!(
                        "{prefix}sprite has outline {:?} ({}) but no pixels use outline index {oid}",
                        card.style.outline, card.style.outline_color
                    ),
                });
            }
        }
    }

    if is_tileset {
        let mut seen: HashMap<&[u8], usize> = HashMap::new();
        for (i, tile) in assets.iter().enumerate() {
            if let Some(&first) = seen.get(tile.pixels.as_slice()) {
                errors.push(Diagnostic {
                    code: DiagnosticCode::DuplicateTile,
                    message: format!("tile {i} is identical to tile {first}"),
                });
            } else {
                seen.insert(tile.pixels.as_slice(), i);
            }
        }
    }

    if let AssetKind::Tileset {
        autotile: Some(layout),
        ..
    } = request.kind
    {
        verify_autotile_seams(layout, assets, &mut errors);
    }

    ValidationReport {
        passed: errors.is_empty(),
        errors,
    }
}

fn verify_autotile_seams(layout: AutotileLayout, assets: &[Asset], errors: &mut Vec<Diagnostic>) {
    let check_horizontal = |ia: usize,
                            ib: usize,
                            label_a: &str,
                            label_b: &str,
                            errors: &mut Vec<Diagnostic>| {
        let (Some(a), Some(b)) = (assets.get(ia), assets.get(ib)) else {
            return;
        };
        let w = a.width as usize;
        let h = a.height as usize;
        if w == 0 || h == 0 || b.width as usize != w || b.height as usize != h {
            return;
        }
        if a.pixels.len() != w * h || b.pixels.len() != w * h {
            return;
        }
        let mut any_non_zero = false;
        let mut matches = 0usize;
        for y in 0..h {
            let pa = a.pixels[y * w + (w - 1)];
            let pb = b.pixels[y * w];
            if pa != 0 || pb != 0 {
                any_non_zero = true;
            }
            if pa == pb {
                matches += 1;
            }
        }
        if any_non_zero && matches * 4 < h * 3 {
            errors.push(Diagnostic {
                code: DiagnosticCode::SeamMismatch,
                message: format!(
                    "{label_a} right edge vs {label_b} left edge mismatch ({matches}/{h} pixels match)"
                ),
            });
        }
    };

    let check_vertical = |ia: usize,
                          ib: usize,
                          label_a: &str,
                          label_b: &str,
                          errors: &mut Vec<Diagnostic>| {
        let (Some(a), Some(b)) = (assets.get(ia), assets.get(ib)) else {
            return;
        };
        let w = a.width as usize;
        let h = a.height as usize;
        if w == 0 || h == 0 || b.width as usize != w || b.height as usize != h {
            return;
        }
        if a.pixels.len() != w * h || b.pixels.len() != w * h {
            return;
        }
        let mut any_non_zero = false;
        let mut matches = 0usize;
        for x in 0..w {
            let pa = a.pixels[(h - 1) * w + x];
            let pb = b.pixels[x];
            if pa != 0 || pb != 0 {
                any_non_zero = true;
            }
            if pa == pb {
                matches += 1;
            }
        }
        if any_non_zero && matches * 4 < w * 3 {
            errors.push(Diagnostic {
                code: DiagnosticCode::SeamMismatch,
                message: format!(
                    "{label_a} bottom edge vs {label_b} top edge mismatch ({matches}/{w} pixels match)"
                ),
            });
        }
    };

    match layout {
        AutotileLayout::Seamless => {
            for i in 0..assets.len() {
                let label = format!("tile {i}");
                check_horizontal(i, i, &label, &label, errors);
                check_vertical(i, i, &label, &label, errors);
            }
        }
        AutotileLayout::Grid3x3 => {
            if assets.len() != 9 {
                return;
            }
            for &(ia, ib) in &[(0usize, 1usize), (1, 2), (3, 4), (4, 5), (6, 7), (7, 8)] {
                let label_a = format!("tile {ia} ({})", GRID_3X3_ROLES[ia]);
                let label_b = format!("tile {ib} ({})", GRID_3X3_ROLES[ib]);
                check_horizontal(ia, ib, &label_a, &label_b, errors);
            }
            for &(ia, ib) in &[(0usize, 3usize), (1, 4), (2, 5), (3, 6), (4, 7), (5, 8)] {
                let label_a = format!("tile {ia} ({})", GRID_3X3_ROLES[ia]);
                let label_b = format!("tile {ib} ({})", GRID_3X3_ROLES[ib]);
                check_vertical(ia, ib, &label_a, &label_b, errors);
            }
        }
    }
}

impl ValidationReport {
    pub fn ok() -> Self {
        Self {
            passed: true,
            errors: Vec::new(),
        }
    }
}

pub fn verify_asset(card: &StyleCard, expected: Dimensions, asset: &Asset) -> ValidationReport {
    let mut errors = Vec::new();

    if asset.width != expected.w || asset.height != expected.h {
        errors.push(Diagnostic {
            code: DiagnosticCode::DimensionsMismatch,
            message: format!(
                "asset is {}x{}, expected {}x{}",
                asset.width, asset.height, expected.w, expected.h
            ),
        });
    }

    let pixel_count = asset.width as usize * asset.height as usize;
    if asset.pixels.len() != pixel_count {
        errors.push(Diagnostic {
            code: DiagnosticCode::PixelCountMismatch,
            message: format!(
                "asset declares {}x{} ({} pixels) but has {} indices",
                asset.width,
                asset.height,
                pixel_count,
                asset.pixels.len()
            ),
        });
    }

    let width = asset.width.max(1) as usize;
    for (i, &idx) in asset.pixels.iter().enumerate() {
        if idx as usize >= card.palette.len() {
            errors.push(Diagnostic {
                code: DiagnosticCode::PaletteIndexOutOfBounds,
                message: format!(
                    "pixel ({},{}) uses palette index {}, but palette has {} colors",
                    i % width,
                    i / width,
                    idx,
                    card.palette.len()
                ),
            });
        }
    }

    ValidationReport {
        passed: errors.is_empty(),
        errors,
    }
}

pub fn verify_tileset(
    card: &StyleCard,
    tile_size: Dimensions,
    count: usize,
    tiles: &[Asset],
) -> ValidationReport {
    let mut errors = Vec::new();

    if tiles.len() != count {
        errors.push(Diagnostic {
            code: DiagnosticCode::CountMismatch,
            message: format!("tileset has {} tiles, expected {}", tiles.len(), count),
        });
    }

    for (i, tile) in tiles.iter().enumerate() {
        for mut diagnostic in verify_asset(card, tile_size, tile).errors {
            diagnostic.message = format!("tile {}: {}", i, diagnostic.message);
            errors.push(diagnostic);
        }
    }

    ValidationReport {
        passed: errors.is_empty(),
        errors,
    }
}

pub fn verify_request(request: &AssetRequest, assets: &[Asset]) -> ValidationReport {
    match request.kind {
        AssetKind::Sprite { size } => {
            if assets.len() != 1 {
                return ValidationReport {
                    passed: false,
                    errors: vec![Diagnostic {
                        code: DiagnosticCode::CountMismatch,
                        message: format!(
                            "sprite request produced {} assets, expected 1",
                            assets.len()
                        ),
                    }],
                };
            }
            verify_asset(&request.style_card, size, &assets[0])
        }
        AssetKind::Tileset {
            tile_size,
            count,
            autotile,
        } => {
            if matches!(autotile, Some(AutotileLayout::Grid3x3)) && count != 9 {
                return ValidationReport {
                    passed: false,
                    errors: vec![Diagnostic {
                        code: DiagnosticCode::CountMismatch,
                        message: format!("grid3x3 autotile requires count == 9, got {count}"),
                    }],
                };
            }
            verify_tileset(&request.style_card, tile_size, count, assets)
        }
        AssetKind::Animation {
            size, frames, fps, ..
        } => {
            if frames == 0
                || frames > MAX_ANIMATION_FRAMES
                || fps == 0
                || size.w == 0
                || size.h == 0
            {
                return ValidationReport {
                    passed: false,
                    errors: vec![Diagnostic {
                        code: DiagnosticCode::CountMismatch,
                        message: format!(
                            "invalid animation parameters: size={}x{}, frames={}, fps={}",
                            size.w, size.h, frames, fps
                        ),
                    }],
                };
            }
            verify_animation(&request.style_card, size, frames, assets)
        }
    }
}

pub fn verify_animation(
    card: &StyleCard,
    size: Dimensions,
    frames: usize,
    assets: &[Asset],
) -> ValidationReport {
    if frames == 0 || frames > MAX_ANIMATION_FRAMES {
        return ValidationReport {
            passed: false,
            errors: vec![Diagnostic {
                code: DiagnosticCode::CountMismatch,
                message: format!(
                    "animation frames must be between 1 and {MAX_ANIMATION_FRAMES}, got {frames}"
                ),
            }],
        };
    }
    if assets.len() != frames {
        return ValidationReport {
            passed: false,
            errors: vec![Diagnostic {
                code: DiagnosticCode::CountMismatch,
                message: format!(
                    "animation produced {} frames, expected {}",
                    assets.len(),
                    frames
                ),
            }],
        };
    }
    let mut errors = Vec::new();
    for (i, asset) in assets.iter().enumerate() {
        let report = verify_asset(card, size, asset);
        for err in report.errors {
            errors.push(Diagnostic {
                code: err.code,
                message: format!("frame {i}: {}", err.message),
            });
        }
    }
    ValidationReport {
        passed: errors.is_empty(),
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Grid, Outline, PaletteColor, Shading, Style};

    fn style_card(palette_len: usize) -> StyleCard {
        let palette = (0..palette_len)
            .map(|i| PaletteColor {
                name: format!("c{}", i),
                hex: format!("#{:06x}", i * 0x101010),
            })
            .collect();
        StyleCard {
            id: "card".to_string(),
            name: "card".to_string(),
            palette,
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

    fn asset(width: u32, height: u32, pixels: Vec<u8>) -> Asset {
        Asset {
            style_card_id: "card".to_string(),
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn valid_asset_passes() {
        let card = style_card(4);
        let a = asset(2, 2, vec![0, 1, 2, 3]);
        let report = verify_asset(&card, Dimensions { w: 2, h: 2 }, &a);
        assert!(report.passed);
        assert!(report.errors.is_empty());
    }

    #[test]
    fn wrong_dimensions_flagged() {
        let card = style_card(4);
        let a = asset(2, 2, vec![0; 4]);
        let report = verify_asset(&card, Dimensions { w: 3, h: 2 }, &a);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 1);
        assert_eq!(report.errors[0].code, DiagnosticCode::DimensionsMismatch);
        assert_eq!(report.errors[0].message, "asset is 2x2, expected 3x2");
    }

    #[test]
    fn out_of_bounds_palette_index_flagged() {
        let card = style_card(2);
        let a = asset(2, 2, vec![0, 1, 2, 3]);
        let report = verify_asset(&card, Dimensions { w: 2, h: 2 }, &a);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 2);
        assert_eq!(
            report.errors[0].code,
            DiagnosticCode::PaletteIndexOutOfBounds
        );
        assert_eq!(
            report.errors[0].message,
            "pixel (0,1) uses palette index 2, but palette has 2 colors"
        );
        assert_eq!(
            report.errors[1].message,
            "pixel (1,1) uses palette index 3, but palette has 2 colors"
        );
    }

    #[test]
    fn tileset_count_mismatch_flagged() {
        let card = style_card(4);
        let tiles = vec![asset(2, 2, vec![0; 4])];
        let report = verify_tileset(&card, Dimensions { w: 2, h: 2 }, 3, &tiles);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 1);
        assert_eq!(report.errors[0].code, DiagnosticCode::CountMismatch);
        assert_eq!(report.errors[0].message, "tileset has 1 tiles, expected 3");
    }

    #[test]
    fn verify_request_dispatches_valid_sprite() {
        let card = style_card(4);
        let request = AssetRequest {
            name: "hero".to_string(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions { w: 2, h: 2 },
            },
            style_card: card,
        };
        let assets = vec![asset(2, 2, vec![0, 1, 2, 3])];
        let report = verify_request(&request, &assets);
        assert!(report.passed);
    }

    #[test]
    fn pixel_count_mismatch_flagged() {
        let card = style_card(4);
        let a = asset(2, 2, vec![0, 1, 2]);
        let report = verify_asset(&card, Dimensions { w: 2, h: 2 }, &a);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 1);
        assert_eq!(report.errors[0].code, DiagnosticCode::PixelCountMismatch);
        assert_eq!(
            report.errors[0].message,
            "asset declares 2x2 (4 pixels) but has 3 indices"
        );
    }

    #[test]
    fn oversized_pixels_flagged_and_iterated_safely() {
        let card = style_card(4);
        let a = asset(2, 2, vec![0, 1, 2, 3, 4]);
        let report = verify_asset(&card, Dimensions { w: 2, h: 2 }, &a);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 2);
        assert_eq!(report.errors[0].code, DiagnosticCode::PixelCountMismatch);
        assert_eq!(
            report.errors[1].code,
            DiagnosticCode::PaletteIndexOutOfBounds
        );
        assert_eq!(
            report.errors[1].message,
            "pixel (0,2) uses palette index 4, but palette has 4 colors"
        );
    }

    #[test]
    fn dimension_and_pixel_count_mismatch_both_reported() {
        let card = style_card(4);
        let a = asset(2, 2, vec![0; 3]);
        let report = verify_asset(&card, Dimensions { w: 3, h: 3 }, &a);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 2);
        assert_eq!(report.errors[0].code, DiagnosticCode::DimensionsMismatch);
        assert_eq!(report.errors[1].code, DiagnosticCode::PixelCountMismatch);
    }

    #[test]
    fn zero_width_does_not_panic() {
        let card = style_card(4);
        let a = asset(0, 0, vec![7]);
        let report = verify_asset(&card, Dimensions { w: 1, h: 1 }, &a);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 3);
        assert_eq!(report.errors[0].code, DiagnosticCode::DimensionsMismatch);
        assert_eq!(report.errors[1].code, DiagnosticCode::PixelCountMismatch);
        assert_eq!(
            report.errors[2].code,
            DiagnosticCode::PaletteIndexOutOfBounds
        );
        assert_eq!(
            report.errors[2].message,
            "pixel (0,0) uses palette index 7, but palette has 4 colors"
        );
    }

    #[test]
    fn empty_palette_flags_all_pixels() {
        let card = style_card(0);
        let a = asset(2, 2, vec![0; 4]);
        let report = verify_asset(&card, Dimensions { w: 2, h: 2 }, &a);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 4);
        assert!(
            report
                .errors
                .iter()
                .all(|d| d.code == DiagnosticCode::PaletteIndexOutOfBounds)
        );
    }

    #[test]
    fn verify_request_dispatches_tileset_with_tile_prefix() {
        let card = style_card(2);
        let request = AssetRequest {
            name: "floor".to_string(),
            prompt: None,
            kind: AssetKind::Tileset {
                tile_size: Dimensions { w: 2, h: 2 },
                count: 2,
                autotile: None,
            },
            style_card: card,
        };
        let tiles = vec![asset(2, 2, vec![0, 1, 0, 1]), asset(2, 2, vec![0, 1, 2, 3])];
        let report = verify_request(&request, &tiles);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 2);
        assert_eq!(
            report.errors[0].code,
            DiagnosticCode::PaletteIndexOutOfBounds
        );
        assert!(report.errors[0].message.starts_with("tile 1: "));
    }

    #[test]
    fn verify_request_sprite_count_mismatch() {
        let card = style_card(4);
        let request = AssetRequest {
            name: "hero".to_string(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions { w: 2, h: 2 },
            },
            style_card: card,
        };
        let assets = vec![];
        let report = verify_request(&request, &assets);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 1);
        assert_eq!(report.errors[0].code, DiagnosticCode::CountMismatch);
        assert_eq!(
            report.errors[0].message,
            "sprite request produced 0 assets, expected 1"
        );
    }

    #[test]
    fn verify_quality_detects_empty_asset() {
        let card = style_card(4);
        let request = AssetRequest {
            name: "empty".to_string(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions { w: 4, h: 4 },
            },
            style_card: card,
        };
        let assets = vec![asset(4, 4, vec![0; 16])];
        let report = verify_quality(&request, &assets);
        assert!(!report.passed);
        assert!(
            report
                .errors
                .iter()
                .any(|d| d.code == DiagnosticCode::EmptyAsset)
        );
        assert!(
            !report
                .errors
                .iter()
                .any(|d| d.code == DiagnosticCode::MonochromeAsset)
        );
    }

    #[test]
    fn verify_quality_detects_monochrome_asset() {
        let mut card = style_card(4);
        card.style.outline = Outline::None;
        let request = AssetRequest {
            name: "mono".to_string(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions { w: 4, h: 4 },
            },
            style_card: card,
        };
        let mut pixels = vec![0; 16];
        pixels[0] = 1;
        pixels[1] = 1;
        let report = verify_quality(&request, &[asset(4, 4, pixels)]);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 1);
        assert_eq!(report.errors[0].code, DiagnosticCode::MonochromeAsset);
    }

    #[test]
    fn verify_quality_detects_duplicate_tile() {
        let card = style_card(4);
        let request = AssetRequest {
            name: "tiles".to_string(),
            prompt: None,
            kind: AssetKind::Tileset {
                tile_size: Dimensions { w: 2, h: 2 },
                count: 2,
                autotile: None,
            },
            style_card: card,
        };
        let tiles = vec![asset(2, 2, vec![0, 1, 2, 3]), asset(2, 2, vec![0, 1, 2, 3])];
        let report = verify_quality(&request, &tiles);
        assert!(!report.passed);
        assert!(
            report
                .errors
                .iter()
                .any(|d| d.code == DiagnosticCode::DuplicateTile
                    && d.message == "tile 1 is identical to tile 0")
        );
    }

    #[test]
    fn verify_quality_detects_missing_outline() {
        let mut card = style_card(4);
        card.style.outline = Outline::One;
        card.style.outline_color = "#000000".to_string();
        card.palette[1].hex = "#000000".to_string();
        card.palette[2].hex = "#ff0000".to_string();
        card.palette[3].hex = "#00ff00".to_string();
        let request = AssetRequest {
            name: "no_outline".to_string(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions { w: 4, h: 4 },
            },
            style_card: card,
        };
        let mut pixels = vec![2; 16];
        pixels[0] = 3;
        let report = verify_quality(&request, &[asset(4, 4, pixels)]);
        assert!(!report.passed);
        assert_eq!(report.errors.len(), 1);
        assert_eq!(report.errors[0].code, DiagnosticCode::MissingOutline);
    }

    #[test]
    fn verify_quality_detects_seam_mismatch() {
        let mut card = style_card(4);
        card.style.outline = Outline::None;
        let request = AssetRequest {
            name: "seamless".to_string(),
            prompt: None,
            kind: AssetKind::Tileset {
                tile_size: Dimensions { w: 4, h: 4 },
                count: 1,
                autotile: Some(AutotileLayout::Seamless),
            },
            style_card: card,
        };
        let mut pixels = vec![1; 16];
        for y in 0..4 {
            pixels[y * 4 + 3] = 2;
        }
        let report = verify_quality(&request, &[asset(4, 4, pixels)]);
        assert!(!report.passed);
        assert!(
            report
                .errors
                .iter()
                .any(|d| d.code == DiagnosticCode::SeamMismatch)
        );
    }
}
