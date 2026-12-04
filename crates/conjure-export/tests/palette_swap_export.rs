use conjure_core::{Asset, Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard};
use conjure_export::{
    ExportOpts, PaletteSwapRef, decode_indexed_png, export_manifest_with_palette, export_png,
    export_png_with_palette,
};

fn make_card(palette: Vec<PaletteColor>) -> StyleCard {
    StyleCard {
        id: "card-1".to_string(),
        name: "card".to_string(),
        palette,
        grid: Grid {
            tile_size: Dimensions { w: 4, h: 4 },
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

fn make_asset(pixels: &[u8]) -> Asset {
    Asset {
        style_card_id: "card-1".to_string(),
        width: 4,
        height: 4,
        pixels: pixels.to_vec(),
    }
}

#[test]
fn export_with_palette_swap_preserves_indices_and_records_manifest_swap() {
    let base_palette = vec![
        PaletteColor {
            name: "transparent".to_string(),
            hex: "#000000".to_string(),
        },
        PaletteColor {
            name: "sky".to_string(),
            hex: "#4488ff".to_string(),
        },
        PaletteColor {
            name: "grass".to_string(),
            hex: "#33aa44".to_string(),
        },
        PaletteColor {
            name: "stone".to_string(),
            hex: "#888888".to_string(),
        },
    ];
    let night_palette = vec![
        PaletteColor {
            name: "transparent".to_string(),
            hex: "#000000".to_string(),
        },
        PaletteColor {
            name: "sky".to_string(),
            hex: "#101830".to_string(),
        },
        PaletteColor {
            name: "grass".to_string(),
            hex: "#183828".to_string(),
        },
        PaletteColor {
            name: "stone".to_string(),
            hex: "#384050".to_string(),
        },
    ];

    let card = make_card(base_palette);
    let asset = make_asset(&[
        0, 1, 2, 3, //
        1, 2, 3, 0, //
        2, 3, 0, 1, //
        3, 0, 1, 2, //
    ]);
    let assets = [asset];
    let names = vec!["tile_0".to_string()];
    let opts = ExportOpts::default();

    let base_png = export_png(&card, &assets, &opts).expect("base export_png should succeed");
    let swapped_png = export_png_with_palette(
        &card,
        &assets,
        &opts,
        Some(PaletteSwapRef {
            name: "night",
            palette: &night_palette,
        }),
    )
    .expect("swapped export_png_with_palette should succeed");

    let decoded_base = decode_indexed_png(&base_png).expect("decode base png");
    let decoded_swapped = decode_indexed_png(&swapped_png).expect("decode swapped png");

    assert_eq!(decoded_swapped.indices, decoded_base.indices);
    assert_eq!(
        decoded_swapped.palette,
        vec![
            [0, 0, 0],
            [0x10, 0x18, 0x30],
            [0x18, 0x38, 0x28],
            [0x38, 0x40, 0x50]
        ]
    );
    assert_eq!(decoded_swapped.trns, Some(vec![0u8]));

    let manifest = export_manifest_with_palette(
        &card,
        &assets,
        &names,
        &opts,
        Some(PaletteSwapRef {
            name: "night",
            palette: &night_palette,
        }),
    )
    .expect("swapped export_manifest_with_palette should succeed");

    assert_eq!(manifest.palette_swap, Some("night".to_string()));
    assert_eq!(manifest.style_card.palette.len(), night_palette.len());
    for (entry, expected) in manifest.style_card.palette.iter().zip(night_palette.iter()) {
        assert_eq!(entry.name, expected.name);
        assert_eq!(entry.hex, expected.hex);
    }
}

#[test]
fn export_with_palette_swap_validates_used_pixel_indices() {
    let eight_color_palette: Vec<PaletteColor> = (0..8)
        .map(|i| PaletteColor {
            name: if i == 0 {
                "transparent".to_string()
            } else {
                format!("color_{i}")
            },
            hex: format!("#{i:02x}{i:02x}{i:02x}"),
        })
        .collect();
    let four_color_swap = vec![
        PaletteColor {
            name: "transparent".to_string(),
            hex: "#000000".to_string(),
        },
        PaletteColor {
            name: "c1".to_string(),
            hex: "#ff0000".to_string(),
        },
        PaletteColor {
            name: "c2".to_string(),
            hex: "#00ff00".to_string(),
        },
        PaletteColor {
            name: "c3".to_string(),
            hex: "#0000ff".to_string(),
        },
    ];

    let card = make_card(eight_color_palette);
    let opts = ExportOpts::default();
    let names = vec!["tile".to_string()];
    let swap = Some(PaletteSwapRef {
        name: "four-color",
        palette: &four_color_swap,
    });

    // E-4: asset uses pixel index 5, which is out of range for a 4-color swap.
    let asset_with_idx_5 = make_asset(&[
        0, 1, 2, 3, //
        5, 0, 1, 2, //
        0, 1, 2, 3, //
        0, 0, 0, 0, //
    ]);
    assert!(
        export_png_with_palette(&card, std::slice::from_ref(&asset_with_idx_5), &opts, swap)
            .is_err(),
        "4-color swap must fail when asset uses pixel index 5"
    );
    assert!(
        export_manifest_with_palette(&card, &[asset_with_idx_5], &names, &opts, swap).is_err(),
        "4-color swap manifest must fail when asset uses pixel index 5"
    );

    // E-5: asset only uses indices 0..=3 on an 8-color card, so 4-color swap succeeds.
    let asset_within_4 = make_asset(&[
        0, 1, 2, 3, //
        3, 2, 1, 0, //
        0, 1, 2, 3, //
        1, 2, 3, 0, //
    ]);
    let png = export_png_with_palette(&card, std::slice::from_ref(&asset_within_4), &opts, swap)
        .expect("4-color swap should succeed when pixels only use 0..=3");
    let decoded = decode_indexed_png(&png).expect("decode 4-color swapped png");
    assert_eq!(decoded.palette.len(), 4);
    assert_eq!(
        decoded.palette,
        vec![[0, 0, 0], [0xff, 0, 0], [0, 0xff, 0], [0, 0, 0xff]]
    );
    assert_eq!(decoded.trns, Some(vec![0u8]));

    let manifest = export_manifest_with_palette(&card, &[asset_within_4], &names, &opts, swap)
        .expect("4-color swap manifest should succeed when pixels only use 0..=3");
    assert_eq!(manifest.palette_swap, Some("four-color".to_string()));
    assert_eq!(manifest.style_card.palette.len(), 4);
}
