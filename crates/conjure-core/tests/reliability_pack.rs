use conjure_core::{
    Asset, AssetKind, AssetRequest, CompactSpec, Dimensions, Grid, Outline, PaletteColor, Shading,
    Style, StyleCard, expand, repair, starter_card, verify_request,
};

fn style_card_with_palette(palette_len: usize) -> StyleCard {
    StyleCard {
        id: "style-test".to_string(),
        name: "Test Style".to_string(),
        palette: (0..palette_len)
            .map(|i| PaletteColor {
                name: format!("c{i}"),
                hex: format!("#{i:02x}{i:02x}{i:02x}"),
            })
            .collect(),
        grid: Grid {
            tile_size: Dimensions { w: 4, h: 4 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::One,
            outline_color: "#000000".to_string(),
            shading: Shading::Flat,
            proportions: "chibi".to_string(),
            era: "16-bit".to_string(),
            theme: "fantasy".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn sprite_request(w: u32, h: u32, palette_len: usize) -> AssetRequest {
    AssetRequest {
        name: "test_sprite".to_string(),
        style_card: style_card_with_palette(palette_len),
        kind: AssetKind::Sprite {
            size: Dimensions { w, h },
        },
        prompt: Some("test sprite".to_string()),
    }
}

fn tileset_request(tile_w: u32, tile_h: u32, count: usize, palette_len: usize) -> AssetRequest {
    AssetRequest {
        name: "test_tileset".to_string(),
        style_card: style_card_with_palette(palette_len),
        kind: AssetKind::Tileset {
            tile_size: Dimensions {
                w: tile_w,
                h: tile_h,
            },
            count,
            autotile: None,
        },
        prompt: Some("test tileset".to_string()),
    }
}

fn sprite_asset(width: u32, height: u32, pixels: Vec<u8>) -> Asset {
    Asset {
        style_card_id: "style-test".to_string(),
        width,
        height,
        pixels,
    }
}

#[test]
fn ac3_gameboy_4color_has_transparent_slot_and_four_opaque_shades() {
    let card = starter_card("gameboy-4color").expect("gameboy-4color starter card should exist");
    assert_eq!(card.palette.len(), 5);
    assert_eq!(card.palette[0].name, "transparent");

    let shades = ["#e0f8d0", "#88c070", "#346856", "#0f380f"];
    assert!(!shades.contains(&card.palette[0].hex.to_lowercase().as_str()));

    let opaque_hexes: Vec<String> = card.palette[1..=4]
        .iter()
        .map(|c| c.hex.to_lowercase())
        .collect();
    assert_eq!(opaque_hexes, shades);
    assert!(card.validate().is_ok());
}

#[test]
fn ac4_e1_e2_expand_collects_all_defects_and_caps_at_twenty() {
    // Single-defect 4x2 sprite: exact single-line error string.
    let req_4x2 = sprite_request(4, 2, 4);
    let err = expand(
        &req_4x2,
        &CompactSpec::Sprite {
            rows: vec!["0123".to_string(), "123".to_string()],
        },
    )
    .expect_err("single-defect 4x2 sprite should fail");
    assert_eq!(err, "row 1 has 3 chars, expected 4");

    // 3-defect 4x4 sprite: row 0 wrong width, row 1 valid, row 2 invalid char, row 3 out-of-bounds.
    let req_4x4 = sprite_request(4, 4, 4);
    let err = expand(
        &req_4x4,
        &CompactSpec::Sprite {
            rows: vec![
                "012".to_string(),
                "0123".to_string(),
                "01w3".to_string(),
                "0129".to_string(),
            ],
        },
    )
    .expect_err("3-defect 4x4 sprite should fail");
    assert!(err.contains("row 0"), "expected row 0 in: {err}");
    assert!(err.contains("row 2"), "expected row 2 in: {err}");
    assert!(err.contains("row 3"), "expected row 3 in: {err}");

    // Tileset (2 tiles of 2x2) with defects in tile 0 and tile 1.
    let req_ts = tileset_request(2, 2, 2, 4);
    let err = expand(
        &req_ts,
        &CompactSpec::Tileset {
            tiles: vec![
                vec!["0".to_string(), "01".to_string()],
                vec!["01".to_string(), "0w".to_string()],
            ],
        },
    )
    .expect_err("tileset with defects in both tiles should fail");
    assert!(err.contains("tile 0:"), "expected 'tile 0:' in: {err}");
    assert!(err.contains("tile 1:"), "expected 'tile 1:' in: {err}");

    // Wrong row count + wrong row width (E-2): 4x3 sprite with 2 rows where row 1 has 2 chars.
    let req_4x3 = sprite_request(4, 3, 4);
    let err = expand(
        &req_4x3,
        &CompactSpec::Sprite {
            rows: vec!["0123".to_string(), "01".to_string()],
        },
    )
    .expect_err("wrong row count and wrong row width should fail");
    assert!(
        err.contains("expected 3"),
        "expected 'expected 3' in: {err}"
    );
    assert!(
        err.contains("row 1 has 2 chars"),
        "expected 'row 1 has 2 chars' in: {err}"
    );

    // >20 defects (E-1): 5x5 sprite with 25 'w' chars -> 20 defect lines + "... and 5 more error(s)".
    let req_5x5 = sprite_request(5, 5, 4);
    let err = expand(
        &req_5x5,
        &CompactSpec::Sprite {
            rows: vec!["wwwww".to_string(); 5],
        },
    )
    .expect_err("5x5 sprite with 25 invalid chars should fail");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 21, "expected 21 lines, got: {err}");
    assert_eq!(lines[20], "... and 5 more error(s)");
}

#[test]
fn ac5_e4_repair_preserves_2d_coordinates_and_clamps_palette() {
    // Repair 3x2 [1, 2, 3, 2, 1, 5] for 4x2 sprite request (4-color palette).
    let req_4x2 = sprite_request(4, 2, 4);
    let out = repair(&req_4x2, &[sprite_asset(3, 2, vec![1, 2, 3, 2, 1, 5])]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].width, 4);
    assert_eq!(out[0].height, 2);
    assert_eq!(out[0].pixels, vec![1, 2, 3, 0, 2, 1, 3, 0]);
    assert!(verify_request(&req_4x2, &out).passed);
    assert_eq!(repair(&req_4x2, &out), out);

    // Crop 4x4 to 2x2.
    let req_2x2 = sprite_request(2, 2, 4);
    let cropped = repair(
        &req_2x2,
        &[sprite_asset(
            4,
            4,
            vec![
                1, 2, 3, 0, //
                2, 3, 0, 1, //
                3, 0, 1, 2, //
                0, 1, 2, 3, //
            ],
        )],
    );
    assert_eq!(cropped[0].pixels, vec![1, 2, 2, 3]);

    // Pad 2x2 to 3x3.
    let req_3x3 = sprite_request(3, 3, 4);
    let padded = repair(&req_3x3, &[sprite_asset(2, 2, vec![1, 2, 3, 1])]);
    assert_eq!(padded[0].pixels, vec![1, 2, 0, 3, 1, 0, 0, 0, 0]);
}

#[test]
fn e3_repair_handles_malformed_buffer_zero_width_and_empty_palette() {
    // Malformed buffer (width: 3, height: 2, pixels: [1, 4, 2]) repaired to 2x2 (4-color palette).
    let req_2x2 = sprite_request(2, 2, 4);
    let out = repair(&req_2x2, &[sprite_asset(3, 2, vec![1, 4, 2])]);
    assert_eq!(out[0].pixels, vec![1, 3, 2, 0]);
    assert!(verify_request(&req_2x2, &out).passed);

    // Zero-width (width: 0, height: 2, pixels: [4]) repaired to 2x1 (4-color palette).
    let req_2x1 = sprite_request(2, 1, 4);
    let out = repair(&req_2x1, &[sprite_asset(0, 2, vec![4])]);
    assert_eq!(out[0].pixels, vec![3, 0]);
    assert!(verify_request(&req_2x1, &out).passed);

    // Empty palette repaired to 2x1 from [7, 250]: does not panic, pixels unchanged.
    let req_empty = sprite_request(2, 1, 0);
    let out = repair(&req_empty, &[sprite_asset(2, 1, vec![7, 250])]);
    assert_eq!(out[0].pixels, vec![7, 250]);
}
