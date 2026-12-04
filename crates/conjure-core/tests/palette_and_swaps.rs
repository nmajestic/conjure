use std::collections::BTreeMap;

use conjure_core::{
    Dimensions, Grid, Outline, PaletteColor, PaletteFormat, Shading, Style, StyleCard,
    parse_palette, parse_palette_with_filename,
};

fn base_card(palette: Vec<PaletteColor>) -> StyleCard {
    StyleCard {
        id: "test-card".to_string(),
        name: "Test Card".to_string(),
        palette,
        grid: Grid {
            tile_size: Dimensions { w: 16, h: 16 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::One,
            outline_color: "#000000".to_string(),
            shading: Shading::TwoTone,
            proportions: "chibi".to_string(),
            era: "16bit".to_string(),
            theme: "fantasy".to_string(),
            notes: None,
        },
        swaps: BTreeMap::new(),
    }
}

#[test]
fn parse_palette_imports_hex_gpl_pal_with_non_colliding_transparent_and_dedup() {
    // AC-1 + E-2: .hex with #000000, #ff0000, duplicate #FF0000, #00ff00
    let hex_input = "\n#000000\n#ff0000\n#FF0000\n#00ff00\n";
    let hex_palette = parse_palette_with_filename(hex_input, Some("lospec.hex"))
        .expect("valid .hex palette should parse");
    assert_eq!(hex_palette.len(), 4, "index 0 + 3 unique opaque colors");
    assert_eq!(hex_palette[0].name, "transparent");
    assert_ne!(
        hex_palette[0].hex.to_ascii_lowercase(),
        "#000000",
        "index 0 must pick a non-colliding hex when #000000 is imported"
    );
    let hexes: Vec<String> = hex_palette
        .iter()
        .map(|c| c.hex.to_ascii_lowercase())
        .collect();
    assert_eq!(&hexes[1..], &["#000000", "#ff0000", "#00ff00"]);
    base_card(hex_palette)
        .validate()
        .expect("StyleCard::with_palette / validate should succeed for .hex");

    // .gpl with named RGB entries
    let gpl_input = "\
GIMP Palette
Name: Retro
Columns: 2
# comment
255 0 0 Crimson
0 255 0 Emerald
0 0 255
";
    let gpl_palette =
        parse_palette(gpl_input, Some(PaletteFormat::Gpl)).expect("valid .gpl should parse");
    assert_eq!(gpl_palette.len(), 4);
    assert_eq!(gpl_palette[0].name, "transparent");
    assert_eq!(gpl_palette[1].name, "Crimson");
    assert_eq!(gpl_palette[1].hex.to_ascii_lowercase(), "#ff0000");
    assert_eq!(gpl_palette[2].name, "Emerald");
    assert_eq!(gpl_palette[2].hex.to_ascii_lowercase(), "#00ff00");
    assert!(!gpl_palette[3].name.trim().is_empty());
    assert_eq!(gpl_palette[3].hex.to_ascii_lowercase(), "#0000ff");

    // .pal JASC-PAL with 3 RGB entries
    let pal_input = "\
JASC-PAL
0100
3
10 20 30
40 50 60
70 80 90
";
    let pal_palette =
        parse_palette_with_filename(pal_input, Some("game.pal")).expect("valid .pal should parse");
    assert_eq!(pal_palette.len(), 4);
    assert_eq!(pal_palette[0].name, "transparent");
    assert_eq!(pal_palette[1].hex.to_ascii_lowercase(), "#0a141e");
    assert_eq!(pal_palette[2].hex.to_ascii_lowercase(), "#28323c");
    assert_eq!(pal_palette[3].hex.to_ascii_lowercase(), "#46505a");

    let base = base_card(vec![
        PaletteColor {
            name: "transparent".to_string(),
            hex: "#000000".to_string(),
        },
        PaletteColor {
            name: "white".to_string(),
            hex: "#ffffff".to_string(),
        },
    ]);
    let updated = base.with_palette(pal_palette);
    updated
        .validate()
        .expect("StyleCard::with_palette should produce a valid card");
}

#[test]
fn parse_palette_rejects_empty_malformed_and_oversized_files() {
    // E-1: empty input
    assert!(parse_palette("", Some(PaletteFormat::Hex)).is_err());
    assert!(parse_palette("   \n\n  ", None).is_err());

    // Malformed .hex
    assert!(parse_palette("#zzzzzz\n", Some(PaletteFormat::Hex)).is_err());

    // Bad .gpl header or RGB > 255
    assert!(
        parse_palette(
            "Not a GIMP palette\n255 0 0 Red\n",
            Some(PaletteFormat::Gpl)
        )
        .is_err()
    );
    assert!(
        parse_palette(
            "GIMP Palette\n256 0 0 TooBright\n",
            Some(PaletteFormat::Gpl)
        )
        .is_err()
    );

    // Wrong JASC-PAL count
    let bad_jasc = "\
JASC-PAL
0100
3
10 20 30
40 50 60
";
    assert!(parse_palette(bad_jasc, Some(PaletteFormat::Pal)).is_err());

    // 32 unique colors > 31 opaque cap
    let thirty_two: String = (0..32).map(|i| format!("#{:02x}0000\n", i)).collect();
    assert!(parse_palette(&thirty_two, Some(PaletteFormat::Hex)).is_err());
}

#[test]
fn style_card_swaps_preserve_empty_json_and_validate_named_swaps() {
    let base_palette = vec![
        PaletteColor {
            name: "transparent".to_string(),
            hex: "#000000".to_string(),
        },
        PaletteColor {
            name: "body".to_string(),
            hex: "#ff0000".to_string(),
        },
        PaletteColor {
            name: "highlight".to_string(),
            hex: "#ffffff".to_string(),
        },
    ];
    let card_c = base_card(base_palette.clone());
    card_c.validate().expect("base card should validate");

    // AC-2: empty swaps omits "swaps" from JSON
    let json_c = serde_json::to_string(&card_c).expect("serialize C");
    assert!(
        !json_c.contains("\"swaps\""),
        "empty swaps must be omitted from serialized JSON: {json_c}"
    );

    // Valid named swap "night"
    let night_palette = vec![
        PaletteColor {
            name: "transparent".to_string(),
            hex: "#000000".to_string(),
        },
        PaletteColor {
            name: "body".to_string(),
            hex: "#2233aa".to_string(),
        },
        PaletteColor {
            name: "highlight".to_string(),
            hex: "#8899ff".to_string(),
        },
    ];
    let mut card_swaps = card_c.clone();
    card_swaps
        .swaps
        .insert("night".to_string(), night_palette.clone());
    card_swaps.validate().expect("C_swaps should validate");

    let json_swaps = serde_json::to_string(&card_swaps).expect("serialize C_swaps");
    let roundtrip: StyleCard = serde_json::from_str(&json_swaps).expect("deserialize C_swaps");
    assert_eq!(roundtrip, card_swaps);
    assert_eq!(roundtrip.swaps.get("night"), Some(&night_palette));

    // E-3: wrong-length swap
    let mut wrong_len = card_c.clone();
    wrong_len
        .swaps
        .insert("short".to_string(), base_palette[..2].to_vec());
    assert!(wrong_len.validate().is_err());

    // E-3: empty swap name
    let mut empty_name = card_c.clone();
    empty_name
        .swaps
        .insert("   ".to_string(), night_palette.clone());
    assert!(empty_name.validate().is_err());

    // E-3: invalid hex in swap
    let mut bad_hex = card_c.clone();
    let mut bad_hex_pal = night_palette.clone();
    bad_hex_pal[1].hex = "#zzzzzz".to_string();
    bad_hex.swaps.insert("bad".to_string(), bad_hex_pal);
    assert!(bad_hex.validate().is_err());

    // E-3: duplicate hexes in swap
    let mut dup_hex = card_c;
    let mut dup_hex_pal = night_palette;
    dup_hex_pal[2].hex = dup_hex_pal[1].hex.clone();
    dup_hex.swaps.insert("dup".to_string(), dup_hex_pal);
    assert!(dup_hex.validate().is_err());
}
