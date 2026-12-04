use crate::{Asset, PaletteColor};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteFormat {
    Hex,
    Gpl,
    Pal,
}

pub fn detect_palette_format(_filename: Option<&str>, _content: &str) -> PaletteFormat {
    todo!()
}

pub fn parse_palette(
    _text: &str,
    _format: Option<PaletteFormat>,
) -> Result<Vec<PaletteColor>, String> {
    todo!()
}

pub fn parse_palette_with_filename(
    _text: &str,
    _filename: Option<&str>,
) -> Result<Vec<PaletteColor>, String> {
    todo!()
}

pub fn validate_palette_entries(_palette: &[PaletteColor]) -> Result<(), String> {
    todo!()
}

pub fn validate_palette_for_assets(
    _palette: &[PaletteColor],
    _assets: &[Asset],
) -> Result<(), String> {
    todo!()
}

pub fn max_palette_index(_assets: &[Asset]) -> Option<u8> {
    todo!()
}
