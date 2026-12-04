use conjure_core::{
    Asset, AssetKind, AssetRequest, AutotileLayout, DiagnosticCode, Dimensions, Grid, Outline,
    PaletteColor, Shading, Style, StyleCard, verify_quality, verify_request,
};

fn test_card() -> StyleCard {
    StyleCard {
        id: "autotile-test".to_string(),
        name: "Autotile Test".to_string(),
        palette: vec![
            PaletteColor {
                name: "bg".to_string(),
                hex: "#000000".to_string(),
            },
            PaletteColor {
                name: "grass".to_string(),
                hex: "#228833".to_string(),
            },
            PaletteColor {
                name: "stone".to_string(),
                hex: "#888888".to_string(),
            },
            PaletteColor {
                name: "trim".to_string(),
                hex: "#cccccc".to_string(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w: 4, h: 4 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#000000".to_string(),
            shading: Shading::Flat,
            proportions: "1:1".to_string(),
            era: "16bit".to_string(),
            theme: "test".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn tileset_request(
    card: StyleCard,
    w: u32,
    h: u32,
    count: usize,
    autotile: Option<AutotileLayout>,
) -> AssetRequest {
    AssetRequest {
        name: "test-autotile".to_string(),
        prompt: Some("test autotile".to_string()),
        kind: AssetKind::Tileset {
            tile_size: Dimensions { w, h },
            count,
            autotile,
        },
        style_card: card,
    }
}

fn make_tile(w: u32, h: u32, fill: u8, center_accent: u8) -> Asset {
    let mut pixels = vec![fill; (w * h) as usize];
    if w >= 3 && h >= 3 {
        pixels[(1 * w + 1) as usize] = center_accent;
    }
    Asset {
        style_card_id: "autotile-test".to_string(),
        width: w,
        height: h,
        pixels,
    }
}

#[test]
fn autotile_seamless_and_grid3x3_verify_seams_and_skip_plain_tilesets() {
    let card = test_card();

    // 1. Seamless 2-tile tileset with matching opposite edges passes.
    let seamless_req = tileset_request(card.clone(), 4, 4, 2, Some(AutotileLayout::Seamless));
    assert!(seamless_req.validate().is_ok());
    let seamless_tiles = vec![make_tile(4, 4, 1, 2), make_tile(4, 4, 1, 3)];
    let req_report = verify_request(&seamless_req, &seamless_tiles);
    assert!(
        req_report.passed,
        "unexpected errors: {:?}",
        req_report.errors
    );
    let qual_report = verify_quality(&seamless_req, &seamless_tiles);
    assert!(
        !qual_report
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::SeamMismatch),
        "expected no SeamMismatch for matching seamless tiles, got: {:?}",
        qual_report.errors
    );

    // 2. Grid3x3 9-tile tileset with matching opposite edges passes.
    let grid_req = tileset_request(card.clone(), 4, 4, 9, Some(AutotileLayout::Grid3x3));
    assert!(grid_req.validate().is_ok());
    let grid_tiles: Vec<Asset> = (0..9)
        .map(|i| make_tile(4, 4, 1, if i % 2 == 0 { 2 } else { 3 }))
        .collect();
    let grid_req_report = verify_request(&grid_req, &grid_tiles);
    assert!(
        grid_req_report.passed,
        "unexpected errors: {:?}",
        grid_req_report.errors
    );
    let grid_qual_report = verify_quality(&grid_req, &grid_tiles);
    assert!(
        !grid_qual_report
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::SeamMismatch),
        "expected no SeamMismatch for matching grid_3x3 tiles, got: {:?}",
        grid_qual_report.errors
    );

    // 3. Plain tileset (autotile: None) skips seam checks even when edges differ.
    let plain_req = tileset_request(card, 4, 4, 2, None);
    let mismatched_tiles = vec![make_tile(4, 4, 1, 2), make_tile(4, 4, 2, 3)];
    let plain_qual_report = verify_quality(&plain_req, &mismatched_tiles);
    assert!(
        !plain_qual_report
            .errors
            .iter()
            .any(|d| d.code == DiagnosticCode::SeamMismatch),
        "expected plain tileset to skip seam checks, got: {:?}",
        plain_qual_report.errors
    );
}

#[test]
fn grid3x3_autotile_with_non_nine_count_rejected() {
    let card = test_card();

    let req_4 = tileset_request(card.clone(), 4, 4, 4, Some(AutotileLayout::Grid3x3));
    let err_4 = req_4
        .validate()
        .expect_err("grid_3x3 with count 4 must be rejected");
    assert!(
        err_4.contains('9'),
        "validation error should mention requiring 9 tiles, got: {err_4}"
    );

    let req_10 = tileset_request(card, 4, 4, 10, Some(AutotileLayout::Grid3x3));
    let err_10 = req_10
        .validate()
        .expect_err("grid_3x3 with count 10 must be rejected");
    assert!(
        err_10.contains('9'),
        "validation error should mention requiring 9 tiles, got: {err_10}"
    );
}

#[test]
fn seam_mismatch_flags_seamless_wrap_and_grid3x3_inner_pairs() {
    let card = test_card();

    // 1. Seamless 1-tile wrapping: top edge != bottom edge.
    let seamless_req = tileset_request(card.clone(), 4, 4, 1, Some(AutotileLayout::Seamless));
    let mut wrap_tile = make_tile(4, 4, 1, 2);
    // Overwrite entire top row (y = 0) with index 3 while bottom row (y = 3) remains index 1.
    for p in wrap_tile.pixels.iter_mut().take(4) {
        *p = 3;
    }
    let wrap_report = verify_quality(&seamless_req, &[wrap_tile]);
    let wrap_seams: Vec<_> = wrap_report
        .errors
        .iter()
        .filter(|d| d.code == DiagnosticCode::SeamMismatch)
        .collect();
    assert!(
        !wrap_seams.is_empty(),
        "expected SeamMismatch for seamless top vs bottom mismatch, got: {:?}",
        wrap_report.errors
    );
    assert!(
        wrap_seams.iter().any(|d| {
            let msg = d.message.to_lowercase();
            msg.contains('0') && msg.contains("top") && msg.contains("bottom")
        }),
        "expected SeamMismatch naming tile 0 and top/bottom edges, got: {:?}",
        wrap_seams
    );

    // 2. Grid3x3 adjacent inner pairs: center (index 4) right edge != e (index 5) left edge,
    //    and center (index 4) bottom edge != s (index 7) top edge.
    let grid_req = tileset_request(card, 4, 4, 9, Some(AutotileLayout::Grid3x3));
    let mut grid_tiles: Vec<Asset> = (0..9).map(|_| make_tile(4, 4, 1, 2)).collect();
    // Break center (4) right edge (x = 3) so it differs from e (5) left edge (x = 0).
    for y in 0..4 {
        grid_tiles[4].pixels[y * 4 + 3] = 3;
    }
    // Break center (4) bottom edge (y = 3) so it differs from s (7) top edge (y = 0).
    for p in grid_tiles[4].pixels[3 * 4..3 * 4 + 4].iter_mut() {
        *p = 3;
    }

    let grid_report = verify_quality(&grid_req, &grid_tiles);
    let grid_seams: Vec<_> = grid_report
        .errors
        .iter()
        .filter(|d| d.code == DiagnosticCode::SeamMismatch)
        .collect();
    assert!(
        grid_seams.iter().any(|d| {
            let msg = d.message.to_lowercase();
            msg.contains('4') && msg.contains('5') && msg.contains("right") && msg.contains("left")
        }),
        "expected SeamMismatch naming tiles 4 & 5 and right/left edges, got: {:?}",
        grid_seams
    );
    assert!(
        grid_seams.iter().any(|d| {
            let msg = d.message.to_lowercase();
            msg.contains('4') && msg.contains('7') && msg.contains("bottom") && msg.contains("top")
        }),
        "expected SeamMismatch naming tiles 4 & 7 and bottom/top edges, got: {:?}",
        grid_seams
    );
}
