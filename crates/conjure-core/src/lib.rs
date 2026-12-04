pub mod asset;
pub mod card_gen;
pub mod compact;
pub mod draw;
pub mod generate;
pub mod palette;
pub mod pivot;
pub mod repair;
pub mod spec;
pub mod starter;
pub mod style;
pub mod verify;

pub use asset::Asset;
pub use card_gen::generate_card;
pub use compact::{
    CompactSpec, MAX_EXEMPLAR_DIM, MAX_EXEMPLARS, ReferenceExemplar, asset_to_rows, char_to_index,
    compact_from_assets, exemplar_from_asset, expand, index_to_char,
};
pub use draw::{DrawCanvas, DrawOp};
pub use generate::generate;
pub use palette::{
    PaletteFormat, detect_palette_format, max_palette_index, parse_palette,
    parse_palette_with_filename, validate_palette_entries, validate_palette_for_assets,
};
pub use pivot::{Pivot, PivotPreset, parse_pivot_spec};
pub use repair::repair;
pub use spec::{
    AssetKind, AssetRequest, AutotileLayout, GRID_3X3_ROLES, MAX_ANIMATION_FRAMES,
    normalize_prompt, slugify_asset_name,
};
pub use starter::{starter_card, starter_cards};
pub use style::{
    Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard, StyleCardRequest,
};
pub use verify::{
    Diagnostic, DiagnosticCode, ValidationReport, verify_animation, verify_asset, verify_quality,
    verify_request, verify_tileset,
};
