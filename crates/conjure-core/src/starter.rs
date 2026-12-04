use crate::{Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard};

fn color(name: &str, hex: &str) -> PaletteColor {
    PaletteColor {
        name: name.to_string(),
        hex: hex.to_string(),
    }
}

fn dungeon_16bit() -> StyleCard {
    StyleCard {
        id: "dungeon-16bit".to_string(),
        name: "Dungeon 16-bit".to_string(),
        palette: vec![
            color("transparent", "#08080a"),
            color("outline", "#141013"),
            color("stone_dark", "#3b323d"),
            color("stone_mid", "#6e6170"),
            color("stone_light", "#a89ca8"),
            color("torch_amber", "#e08b36"),
            color("torch_gold", "#f5d76e"),
            color("moss_green", "#4b7c54"),
        ],
        grid: Grid {
            tile_size: Dimensions { w: 16, h: 16 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::One,
            outline_color: "#141013".to_string(),
            shading: Shading::TwoTone,
            proportions: "chibi".to_string(),
            era: "16-bit".to_string(),
            theme: "dungeon".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn gameboy_4color() -> StyleCard {
    StyleCard {
        id: "gameboy-4color".to_string(),
        name: "Game Boy 4-color".to_string(),
        palette: vec![
            color("transparent", "#000000"),
            color("lightest", "#e0f8d0"),
            color("light", "#88c070"),
            color("dark", "#346856"),
            color("darkest", "#0f380f"),
        ],
        grid: Grid {
            tile_size: Dimensions { w: 8, h: 8 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::One,
            outline_color: "#0f380f".to_string(),
            shading: Shading::Dither,
            proportions: "retro".to_string(),
            era: "8-bit".to_string(),
            theme: "handheld".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn cozy_pastel() -> StyleCard {
    StyleCard {
        id: "cozy-pastel".to_string(),
        name: "Cozy Pastel".to_string(),
        palette: vec![
            color("transparent", "#1d1720"),
            color("outline", "#3d2f3a"),
            color("cream", "#f7ead9"),
            color("blush", "#f2b5c4"),
            color("lavender", "#c3b1e1"),
            color("mint", "#a8e0c8"),
            color("butter", "#f5de8e"),
            color("sky", "#9ecae8"),
        ],
        grid: Grid {
            tile_size: Dimensions { w: 16, h: 16 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::One,
            outline_color: "#3d2f3a".to_string(),
            shading: Shading::TwoTone,
            proportions: "chibi".to_string(),
            era: "32-bit".to_string(),
            theme: "cozy".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

pub fn starter_cards() -> Vec<StyleCard> {
    vec![dungeon_16bit(), gameboy_4color(), cozy_pastel()]
}

pub fn starter_card(id: &str) -> Option<StyleCard> {
    starter_cards().into_iter().find(|card| card.id == id)
}
