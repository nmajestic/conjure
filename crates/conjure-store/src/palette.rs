use crate::{Store, StoreError};

pub const MAX_PALETTE_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPaletteSwap {
    pub name: String,
    pub palette: Vec<conjure_core::PaletteColor>,
}

pub fn read_palette_file(
    _path: &std::path::Path,
) -> Result<Vec<conjure_core::PaletteColor>, StoreError> {
    todo!()
}

impl Store {
    pub fn resolve_palette_swap(
        &self,
        _card: &conjure_core::StyleCard,
        _spec: &str,
        _base_dir: &std::path::Path,
    ) -> Result<ResolvedPaletteSwap, StoreError> {
        todo!()
    }
}
