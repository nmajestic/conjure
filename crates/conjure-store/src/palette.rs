use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{Store, StoreError};

pub const MAX_PALETTE_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPaletteSwap {
    pub name: String,
    pub palette: Vec<conjure_core::PaletteColor>,
}

pub fn read_palette_file(path: &Path) -> Result<Vec<conjure_core::PaletteColor>, StoreError> {
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_PALETTE_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PALETTE_FILE_BYTES {
        return Err(StoreError::Invalid(
            "palette file exceeds 64 KiB limit".into(),
        ));
    }
    let text = String::from_utf8(bytes)
        .map_err(|err| StoreError::Invalid(format!("palette file is not valid UTF-8: {err}")))?;
    let filename = path.file_name().and_then(|n| n.to_str());
    conjure_core::parse_palette_with_filename(&text, filename).map_err(StoreError::Invalid)
}

impl Store {
    pub fn resolve_palette_swap(
        &self,
        card: &conjure_core::StyleCard,
        spec: &str,
        base_dir: &Path,
    ) -> Result<ResolvedPaletteSwap, StoreError> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(StoreError::Invalid(
                "palette swap must not be empty".into(),
            ));
        }

        if let Some(swap) = card.swaps.get(trimmed) {
            return Ok(ResolvedPaletteSwap {
                name: trimmed.to_string(),
                palette: swap.clone(),
            });
        }

        if (8..=64).contains(&trimmed.len()) && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            match self.resolve_card(trimmed) {
                Ok(hash) => {
                    let other = self.load_card(&hash)?;
                    return Ok(ResolvedPaletteSwap {
                        name: other.name,
                        palette: other.palette,
                    });
                }
                Err(StoreError::NotFound(_)) => {}
                Err(err) => return Err(err),
            }
        }

        let path = if Path::new(trimmed).is_absolute() {
            PathBuf::from(trimmed)
        } else {
            base_dir.join(trimmed)
        };

        let is_supported_ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("hex")
                    || ext.eq_ignore_ascii_case("gpl")
                    || ext.eq_ignore_ascii_case("pal")
            });
        if !is_supported_ext {
            return Err(StoreError::Invalid(format!(
                "unknown palette swap {trimmed:?}"
            )));
        }

        let palette = read_palette_file(&path)?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(trimmed)
            .to_string();

        Ok(ResolvedPaletteSwap { name, palette })
    }
}
