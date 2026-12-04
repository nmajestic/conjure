use conjure_core::{
    Asset, AssetKind, AssetRequest, CompactSpec, DiagnosticCode, Dimensions, DrawCanvas, DrawOp,
    Grid, Outline, PaletteColor, Shading, Style, StyleCard, expand, generate, starter_card,
    verify_quality, verify_request,
};

fn sprite_request(style_card: StyleCard, w: u32, h: u32) -> AssetRequest {
    AssetRequest {
        name: "test-sprite".to_string(),
        prompt: Some("test sprite".to_string()),
        kind: AssetKind::Sprite {
            size: Dimensions { w, h },
        },
        style_card,
    }
}

fn tileset_request(style_card: StyleCard, w: u32, h: u32, count: usize) -> AssetRequest {
    AssetRequest {
        name: "test-tileset".to_string(),
        prompt: Some("test tileset".to_string()),
        kind: AssetKind::Tileset {
            tile_size: Dimensions { w, h },
            count,
            autotile: None,
        },
        style_card,
    }
}

fn custom_card(palette: Vec<PaletteColor>, outline: Outline, outline_color: &str) -> StyleCard {
    StyleCard {
        id: "test-card".to_string(),
        name: "Test Card".to_string(),
        palette,
        grid: Grid {
            tile_size: Dimensions { w: 16, h: 16 },
            unit_scale: 1,
        },
        style: Style {
            outline,
            outline_color: outline_color.to_string(),
            shading: Shading::TwoTone,
            proportions: "1:1".to_string(),
            era: "16bit".to_string(),
            theme: "test".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn dungeon_card() -> StyleCard {
    starter_card("dungeon-16bit").expect("dungeon-16bit starter card should exist")
}

#[test]
fn ac1_sprite_draw_all_ops_mirror_shade_outline_and_overlay() {
    let card = dungeon_card();
    let req = sprite_request(card, 16, 16);

    let spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![
                DrawOp::Rect {
                    x: 3,
                    y: 4,
                    w: 5,
                    h: 6,
                    color: 2,
                    filled: true,
                },
                DrawOp::Ellipse {
                    cx: 5,
                    cy: 7,
                    rx: 2,
                    ry: 3,
                    color: 3,
                    filled: true,
                },
                DrawOp::Line {
                    x0: 2,
                    y0: 10,
                    x1: 6,
                    y1: 12,
                    color: 4,
                },
                DrawOp::Polygon {
                    points: vec![[4, 2], [6, 4], [3, 5]],
                    color: 5,
                },
                DrawOp::FloodFill {
                    x: 4,
                    y: 4,
                    color: 2,
                },
                DrawOp::Pixel {
                    x: 5,
                    y: 6,
                    color: 7,
                },
                DrawOp::Patch {
                    x: 3,
                    y: 8,
                    rows: vec!["45".to_string(), "5.".to_string()],
                },
            ],
            mirror_x: true,
            mirror_y: false,
            auto_outline: true,
            auto_shade: true,
            overlay: vec![DrawOp::Pixel {
                x: 14,
                y: 2,
                color: 6,
            }],
        },
    };

    let assets = expand(&req, &spec).expect("SpriteDraw should expand");
    assert_eq!(assets.len(), 1);
    let asset = &assets[0];
    assert_eq!(asset.width, 16);
    assert_eq!(asset.height, 16);
    assert_eq!(asset.pixels[2 * 16 + 14], 6);
    assert_ne!(asset.pixels[2 * 16 + 1], 6);
    assert!(
        asset.pixels.contains(&1),
        "auto_outline should draw outline color index 1"
    );

    assert!(verify_request(&req, &assets).passed);
    assert!(verify_quality(&req, &assets).passed);

    let sym_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![
                DrawOp::Rect {
                    x: 2,
                    y: 3,
                    w: 4,
                    h: 5,
                    color: 2,
                    filled: true,
                },
                DrawOp::Pixel {
                    x: 3,
                    y: 9,
                    color: 5,
                },
            ],
            mirror_x: true,
            mirror_y: false,
            auto_outline: false,
            auto_shade: false,
            overlay: Vec::new(),
        },
    };

    let sym_assets = expand(&req, &sym_spec).expect("symmetric SpriteDraw should expand");
    let sym = &sym_assets[0];
    for y in 0..16usize {
        for x in 0..16usize {
            assert_eq!(
                sym.pixels[y * 16 + x],
                sym.pixels[y * 16 + (15 - x)],
                "expected horizontal symmetry at ({x}, {y})"
            );
        }
    }
}

#[test]
fn ac2_tileset_draw_and_legacy_raw_rows_compatibility() {
    let card = dungeon_card();
    let req = tileset_request(card.clone(), 8, 8, 2);

    let draw_spec = CompactSpec::TilesetDraw {
        tiles: vec![
            DrawCanvas {
                ops: vec![
                    DrawOp::Fill { color: 2 },
                    DrawOp::Rect {
                        x: 1,
                        y: 1,
                        w: 6,
                        h: 6,
                        color: 3,
                        filled: false,
                    },
                ],
                ..Default::default()
            },
            DrawCanvas {
                ops: vec![
                    DrawOp::Fill { color: 4 },
                    DrawOp::Line {
                        x0: 0,
                        y0: 0,
                        x1: 7,
                        y1: 7,
                        color: 5,
                    },
                    DrawOp::Patch {
                        x: 2,
                        y: 2,
                        rows: vec!["67".to_string(), "76".to_string()],
                    },
                ],
                ..Default::default()
            },
        ],
    };

    let draw_assets = expand(&req, &draw_spec).expect("TilesetDraw should expand");
    assert_eq!(draw_assets.len(), 2);
    assert_eq!(draw_assets[0].width, 8);
    assert_eq!(draw_assets[0].height, 8);
    assert_eq!(draw_assets[1].width, 8);
    assert_eq!(draw_assets[1].height, 8);
    assert_ne!(draw_assets[0].pixels, draw_assets[1].pixels);
    assert!(verify_request(&req, &draw_assets).passed);
    assert!(verify_quality(&req, &draw_assets).passed);

    let sprite_req = sprite_request(card, 4, 4);
    let legacy_sprite = CompactSpec::Sprite {
        rows: vec![
            "0110".to_string(),
            "1221".to_string(),
            "1221".to_string(),
            "0110".to_string(),
        ],
    };
    let legacy_sprite_assets = expand(&sprite_req, &legacy_sprite).expect("legacy Sprite");
    assert_eq!(legacy_sprite_assets.len(), 1);
    assert_eq!(
        legacy_sprite_assets[0].pixels,
        vec![0, 1, 1, 0, 1, 2, 2, 1, 1, 2, 2, 1, 0, 1, 1, 0]
    );

    let legacy_tileset = CompactSpec::Tileset {
        tiles: vec![vec!["1".repeat(8); 8], vec!["2".repeat(8); 8]],
    };
    let legacy_tile_assets = expand(&req, &legacy_tileset).expect("legacy Tileset");
    assert_eq!(legacy_tile_assets.len(), 2);
    assert_eq!(legacy_tile_assets[0].pixels, vec![1; 64]);
    assert_eq!(legacy_tile_assets[1].pixels, vec![2; 64]);
}

#[test]
fn ac3_draw_spec_collects_multiple_validation_defects() {
    let card = dungeon_card();
    let req = sprite_request(card.clone(), 8, 8);

    let empty_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas::default(),
    };
    assert!(expand(&req, &empty_spec).is_err());

    let multi_defect_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![
                DrawOp::Pixel {
                    x: 1,
                    y: 1,
                    color: 99,
                },
                DrawOp::Polygon {
                    points: vec![[0, 0], [2, 2]],
                    color: 2,
                },
                DrawOp::Patch {
                    x: 0,
                    y: 0,
                    rows: vec!["w".to_string()],
                },
            ],
            ..Default::default()
        },
    };
    let err = expand(&req, &multi_defect_spec).expect_err("should fail with 3 defects");
    assert!(err.contains("99"), "expected color 99 defect in: {err}");
    assert!(
        err.to_lowercase().contains("polygon") || err.contains("3"),
        "expected polygon defect in: {err}"
    );
    assert!(
        err.contains("'w'") || err.contains("w"),
        "expected patch char 'w' defect in: {err}"
    );

    let ts_req = tileset_request(card, 8, 8, 2);
    let ts_bad = CompactSpec::TilesetDraw {
        tiles: vec![DrawCanvas {
            ops: vec![DrawOp::Pixel {
                x: 0,
                y: 0,
                color: 99,
            }],
            ..Default::default()
        }],
    };
    let ts_err = expand(&ts_req, &ts_bad).expect_err("should report count + tile 0 defect");
    assert!(
        ts_err.contains("2") && ts_err.contains("1"),
        "expected tile count mismatch in: {ts_err}"
    );
    assert!(ts_err.contains("99"), "expected tile 0 defect in: {ts_err}");

    let many_ops = (0..25)
        .map(|i| DrawOp::Pixel {
            x: i % 8,
            y: i / 8,
            color: 99,
        })
        .collect();
    let many_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: many_ops,
            ..Default::default()
        },
    };
    let many_err = expand(&req, &many_spec).expect_err("should cap at 20 defects");
    assert!(
        many_err.contains("... and 5 more error(s)"),
        "expected truncation summary in: {many_err}"
    );
}

#[test]
fn e1_e2_e5_e6_draw_clipping_outline_fallback_mismatch_and_patch_skip() {
    let card = dungeon_card();
    let req = sprite_request(card.clone(), 8, 8);

    // E-1: out-of-bounds / large coordinates clip safely
    let clip_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![
                DrawOp::Rect {
                    x: -4,
                    y: -2,
                    w: 10,
                    h: 10,
                    color: 2,
                    filled: true,
                },
                DrawOp::Line {
                    x0: -50,
                    y0: -50,
                    x1: 999_999,
                    y1: 500_000,
                    color: 3,
                },
                DrawOp::FloodFill {
                    x: -1,
                    y: 99,
                    color: 4,
                },
            ],
            ..Default::default()
        },
    };
    let clipped = expand(&req, &clip_spec).expect("clipped ops should succeed");
    assert_eq!(clipped[0].pixels.len(), 64);

    // E-2: outline_color out of palette falls back to darkest opaque palette index
    let fallback_card = custom_card(
        vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "bright".to_string(),
                hex: "#ffffff".to_string(),
            },
            PaletteColor {
                name: "darkest".to_string(),
                hex: "#101010".to_string(),
            },
        ],
        Outline::One,
        "#999999",
    );
    let fallback_req = sprite_request(fallback_card, 8, 8);
    let outline_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![DrawOp::Rect {
                x: 2,
                y: 2,
                w: 4,
                h: 4,
                color: 1,
                filled: true,
            }],
            auto_outline: true,
            ..Default::default()
        },
    };
    let outlined = expand(&fallback_req, &outline_spec).expect("outline fallback should work");
    assert!(
        outlined[0].pixels.contains(&2),
        "expected darkest opaque index 2 as fallback outline"
    );

    // E-2: Outline::None draws no outline even when auto_outline is true
    let no_outline_card = custom_card(
        vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "outline".to_string(),
                hex: "#101010".to_string(),
            },
            PaletteColor {
                name: "fill".to_string(),
                hex: "#ffffff".to_string(),
            },
        ],
        Outline::None,
        "#101010",
    );
    let no_outline_req = sprite_request(no_outline_card, 8, 8);
    let no_outline_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![DrawOp::Rect {
                x: 2,
                y: 2,
                w: 4,
                h: 4,
                color: 2,
                filled: true,
            }],
            auto_outline: true,
            ..Default::default()
        },
    };
    let no_outlined = expand(&no_outline_req, &no_outline_spec).expect("Outline::None should work");
    assert!(
        !no_outlined[0].pixels.contains(&1),
        "Outline::None must not draw outline"
    );

    // E-5: kind-mismatch errors
    let ts_on_sprite = CompactSpec::TilesetDraw {
        tiles: vec![DrawCanvas {
            ops: vec![DrawOp::Fill { color: 2 }],
            ..Default::default()
        }],
    };
    assert!(expand(&req, &ts_on_sprite).is_err());

    let ts_req = tileset_request(card, 8, 8, 1);
    let sprite_on_ts = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![DrawOp::Fill { color: 2 }],
            ..Default::default()
        },
    };
    assert!(expand(&ts_req, &sprite_on_ts).is_err());

    // E-6: Patch with '.' leaves underlying pixels unchanged
    let patch_spec = CompactSpec::SpriteDraw {
        canvas: DrawCanvas {
            ops: vec![
                DrawOp::Fill { color: 2 },
                DrawOp::Patch {
                    x: 1,
                    y: 1,
                    rows: vec!["3.".to_string(), ".4".to_string()],
                },
            ],
            ..Default::default()
        },
    };
    let patched = expand(&req, &patch_spec).expect("patch with '.' should succeed");
    assert_eq!(patched[0].pixels[8 + 1], 3);
    assert_eq!(patched[0].pixels[8 + 2], 2);
    assert_eq!(patched[0].pixels[2 * 8 + 1], 2);
    assert_eq!(patched[0].pixels[2 * 8 + 2], 4);
}

#[test]
fn ac4_verify_quality_emits_all_four_pixel_art_diagnostics() {
    let card = dungeon_card();

    // 1. EmptyAsset
    let empty_req = sprite_request(card.clone(), 8, 8);
    let empty_asset = Asset {
        style_card_id: card.id.clone(),
        width: 8,
        height: 8,
        pixels: vec![0; 64],
    };
    assert!(verify_request(&empty_req, std::slice::from_ref(&empty_asset)).passed);
    let empty_report = verify_quality(&empty_req, &[empty_asset]);
    assert!(!empty_report.passed);
    assert!(
        empty_report
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::EmptyAsset)
    );

    // 2. MonochromeAsset
    let four_color_card = custom_card(
        vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "outline".to_string(),
                hex: "#101010".to_string(),
            },
            PaletteColor {
                name: "a".to_string(),
                hex: "#ff0000".to_string(),
            },
            PaletteColor {
                name: "b".to_string(),
                hex: "#00ff00".to_string(),
            },
        ],
        Outline::None,
        "#101010",
    );
    let mono_req = sprite_request(four_color_card, 16, 16);
    let mono_asset = Asset {
        style_card_id: "test-card".to_string(),
        width: 16,
        height: 16,
        pixels: vec![2; 256],
    };
    assert!(verify_request(&mono_req, std::slice::from_ref(&mono_asset)).passed);
    let mono_report = verify_quality(&mono_req, &[mono_asset]);
    assert!(!mono_report.passed);
    assert!(
        mono_report
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::MonochromeAsset)
    );

    // 3. DuplicateTile
    let ts_req = tileset_request(card.clone(), 8, 8, 2);
    let tile_pixels: Vec<u8> = (0..64).map(|i| if i % 2 == 0 { 2 } else { 3 }).collect();
    let dup_tiles = vec![
        Asset {
            style_card_id: card.id.clone(),
            width: 8,
            height: 8,
            pixels: tile_pixels.clone(),
        },
        Asset {
            style_card_id: card.id.clone(),
            width: 8,
            height: 8,
            pixels: tile_pixels,
        },
    ];
    assert!(verify_request(&ts_req, &dup_tiles).passed);
    let dup_report = verify_quality(&ts_req, &dup_tiles);
    assert!(!dup_report.passed);
    let dup_diag = dup_report
        .errors
        .iter()
        .find(|d| d.code == DiagnosticCode::DuplicateTile)
        .expect("expected DuplicateTile diagnostic");
    assert!(dup_diag.message.contains('0') && dup_diag.message.contains('1'));

    // 4. MissingOutline
    let outline_req = sprite_request(card.clone(), 8, 8);
    let mut no_outline_pixels = vec![2; 64];
    no_outline_pixels[0] = 3;
    let no_outline_asset = Asset {
        style_card_id: card.id.clone(),
        width: 8,
        height: 8,
        pixels: no_outline_pixels,
    };
    assert!(verify_request(&outline_req, std::slice::from_ref(&no_outline_asset)).passed);
    let outline_report = verify_quality(&outline_req, &[no_outline_asset]);
    assert!(!outline_report.passed);
    assert!(
        outline_report
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingOutline)
    );
}

#[test]
fn e3_verify_quality_skips_monochrome_for_two_color_or_tiny_assets() {
    let two_color_card = custom_card(
        vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "solid".to_string(),
                hex: "#ff0000".to_string(),
            },
        ],
        Outline::None,
        "#101010",
    );
    let two_color_req = sprite_request(two_color_card, 16, 16);
    let two_color_asset = Asset {
        style_card_id: "test-card".to_string(),
        width: 16,
        height: 16,
        pixels: vec![1; 256],
    };
    let report_two = verify_quality(&two_color_req, &[two_color_asset]);
    assert!(
        !report_two
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::MonochromeAsset)
    );

    let four_color_card = custom_card(
        vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "outline".to_string(),
                hex: "#101010".to_string(),
            },
            PaletteColor {
                name: "a".to_string(),
                hex: "#ff0000".to_string(),
            },
            PaletteColor {
                name: "b".to_string(),
                hex: "#00ff00".to_string(),
            },
        ],
        Outline::None,
        "#101010",
    );
    let tiny_req = sprite_request(four_color_card, 3, 3);
    let tiny_asset = Asset {
        style_card_id: "test-card".to_string(),
        width: 3,
        height: 3,
        pixels: vec![2; 9],
    };
    let report_tiny = verify_quality(&tiny_req, &[tiny_asset]);
    assert!(
        !report_tiny
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::MonochromeAsset)
    );
}

#[test]
fn ac5_procedural_offline_generate_is_deterministic_structured_and_passes_quality() {
    let card = dungeon_card();
    let req = sprite_request(card.clone(), 16, 16);

    let gen_42_a = generate(&req, 42);
    let gen_42_b = generate(&req, 42);
    let gen_43 = generate(&req, 43);

    assert_eq!(gen_42_a, gen_42_b);
    assert_ne!(gen_42_a, gen_43);
    assert_eq!(gen_42_a.len(), 1);

    let sprite = &gen_42_a[0];
    assert_eq!(sprite.width, 16);
    assert_eq!(sprite.height, 16);
    for y in 0..16usize {
        for x in 0..16usize {
            assert_eq!(
                sprite.pixels[y * 16 + x],
                sprite.pixels[y * 16 + (15 - x)],
                "generated sprite should be horizontally symmetric at ({x}, {y})"
            );
        }
    }
    assert!(
        (0..16).any(|i| sprite.pixels[i] == 0),
        "generated sprite should have transparent 0 border pixels"
    );
    assert!(verify_request(&req, &gen_42_a).passed);
    assert!(verify_quality(&req, &gen_42_a).passed);

    let ts_req = tileset_request(card, 8, 8, 3);
    let tiles = generate(&ts_req, 42);
    assert_eq!(tiles.len(), 3);
    assert_ne!(tiles[0].pixels, tiles[1].pixels);
    assert_ne!(tiles[1].pixels, tiles[2].pixels);
    assert_ne!(tiles[0].pixels, tiles[2].pixels);
    assert!(verify_request(&ts_req, &tiles).passed);
    assert!(verify_quality(&ts_req, &tiles).passed);
}

#[test]
fn e4_procedural_offline_generate_handles_tiny_dims_small_palettes_and_extreme_seeds() {
    for palette_len in [0usize, 1, 2] {
        let palette: Vec<PaletteColor> = (0..palette_len)
            .map(|i| PaletteColor {
                name: format!("c{i}"),
                hex: if i == 0 {
                    "#00000000".to_string()
                } else {
                    "#ff0000".to_string()
                },
            })
            .collect();
        let card = custom_card(palette, Outline::None, "#000000");
        for (w, h) in [(1, 1), (2, 2)] {
            let req = sprite_request(card.clone(), w, h);
            for seed in [0u64, u64::MAX] {
                let assets = generate(&req, seed);
                assert_eq!(assets.len(), 1);
                assert_eq!(assets[0].pixels.len(), (w * h) as usize);
                let max_idx = palette_len.saturating_sub(1) as u8;
                assert!(assets[0].pixels.iter().all(|&p| p <= max_idx));
            }
        }
    }

    let three_color_card = custom_card(
        vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "primary".to_string(),
                hex: "#336699".to_string(),
            },
            PaletteColor {
                name: "accent".to_string(),
                hex: "#ffcc00".to_string(),
            },
        ],
        Outline::None,
        "#101010",
    );
    let req_8x8 = sprite_request(three_color_card, 8, 8);
    for seed in [0u64, u64::MAX] {
        let assets = generate(&req_8x8, seed);
        assert!(verify_request(&req_8x8, &assets).passed);
        assert!(verify_quality(&req_8x8, &assets).passed);
    }
}
