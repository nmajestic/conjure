use conjure_core::{
    Asset, AssetKind, AssetRequest, CompactSpec, Dimensions, Grid, Outline, PaletteColor, Shading,
    Style, StyleCard, compact_from_assets, exemplar_from_asset, expand,
};

fn test_style_card() -> StyleCard {
    StyleCard {
        id: "style-test".to_string(),
        name: "Test Style".to_string(),
        palette: vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#00000000".to_string(),
            },
            PaletteColor {
                name: "white".to_string(),
                hex: "#ffffffff".to_string(),
            },
        ],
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
fn ac1_compact_from_assets_round_trips_sprite_and_tileset() {
    let style_card = test_style_card();
    let sprite = sprite_asset(
        4,
        4,
        vec![
            0, 1, 2, 3, //
            4, 5, 6, 7, //
            8, 9, 10, 11, //
            12, 13, 14, 15, //
        ],
    );
    let sprite_kind = AssetKind::Sprite {
        size: Dimensions { w: 4, h: 4 },
    };
    let sprite_spec = compact_from_assets(sprite_kind, std::slice::from_ref(&sprite))
        .expect("sprite should compact");
    assert!(matches!(sprite_spec, CompactSpec::Sprite { .. }));

    let sprite_req = AssetRequest {
        name: "hero".to_string(),
        prompt: None,
        kind: sprite_kind,
        style_card: style_card.clone(),
    };
    let expanded_sprite = expand(&sprite_req, &sprite_spec).expect("sprite should expand");
    assert_eq!(expanded_sprite, vec![sprite.clone()]);

    let tile_a = sprite_asset(4, 4, (0..16).collect());
    let tile_b = sprite_asset(4, 4, (16..32).collect());
    let tileset_kind = AssetKind::Tileset {
        tile_size: Dimensions { w: 4, h: 4 },
        count: 2,
    };
    let tileset_assets = vec![tile_a, tile_b];
    let tileset_spec =
        compact_from_assets(tileset_kind, &tileset_assets).expect("tileset should compact");
    assert!(matches!(tileset_spec, CompactSpec::Tileset { .. }));

    let tileset_req = AssetRequest {
        name: "tiles".to_string(),
        prompt: None,
        kind: tileset_kind,
        style_card,
    };
    let expanded_tileset = expand(&tileset_req, &tileset_spec).expect("tileset should expand");
    assert_eq!(expanded_tileset, tileset_assets);

    let bad_len = sprite_asset(4, 4, vec![0; 15]);
    assert!(compact_from_assets(sprite_kind, &[bad_len]).is_err());

    assert!(compact_from_assets(tileset_kind, std::slice::from_ref(&sprite)).is_err());

    let bad_index = sprite_asset(4, 4, vec![32; 16]);
    assert!(compact_from_assets(sprite_kind, &[bad_index]).is_err());
}

#[test]
fn ac1_exemplar_from_asset_preserves_rows_and_rejects_oversized() {
    let asset = sprite_asset(4, 2, vec![0, 1, 9, 10, 11, 30, 31, 2]);
    let exemplar = exemplar_from_asset("hero", &asset).expect("4x2 exemplar should succeed");
    assert_eq!(exemplar.name, "hero");
    assert_eq!(exemplar.width, 4);
    assert_eq!(exemplar.height, 2);
    assert_eq!(exemplar.rows, vec!["019a", "buv2"]);

    let max_ok = sprite_asset(32, 32, vec![0; 32 * 32]);
    assert!(exemplar_from_asset("max", &max_ok).is_ok());

    let wide = sprite_asset(33, 16, vec![0; 33 * 16]);
    assert!(exemplar_from_asset("wide", &wide).is_err());

    let tall = sprite_asset(16, 33, vec![0; 16 * 33]);
    assert!(exemplar_from_asset("tall", &tall).is_err());

    assert!(exemplar_from_asset("   ", &asset).is_err());

    let bad_len = sprite_asset(4, 2, vec![0; 7]);
    assert!(exemplar_from_asset("bad_len", &bad_len).is_err());
}
