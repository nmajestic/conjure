pub mod asset;
pub mod card_gen;
pub mod compact;
pub mod generate;
pub mod repair;
pub mod spec;
pub mod starter;
pub mod style;
pub mod verify;

pub use asset::Asset;
pub use card_gen::generate_card;
pub use compact::{CompactSpec, char_to_index, expand, index_to_char};
pub use generate::generate;
pub use repair::repair;
pub use spec::{AssetKind, AssetRequest, normalize_prompt, slugify_asset_name};
pub use starter::{starter_card, starter_cards};
pub use style::{
    Dimensions, Grid, Outline, PaletteColor, Shading, Style, StyleCard, StyleCardRequest,
};
pub use verify::{
    Diagnostic, DiagnosticCode, ValidationReport, verify_asset, verify_request, verify_tileset,
};
