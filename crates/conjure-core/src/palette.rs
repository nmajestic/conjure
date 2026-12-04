use std::collections::HashSet;

use crate::{Asset, PaletteColor, StyleCard};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteFormat {
    Hex,
    Gpl,
    Pal,
}

pub fn detect_palette_format(filename: Option<&str>, content: &str) -> PaletteFormat {
    if let Some(name) = filename {
        let lower = name.trim().to_ascii_lowercase();
        if lower.ends_with(".hex") {
            return PaletteFormat::Hex;
        }
        if lower.ends_with(".gpl") {
            return PaletteFormat::Gpl;
        }
        if lower.ends_with(".pal") {
            return PaletteFormat::Pal;
        }
    }

    let trimmed = content.trim_start();
    if trimmed.starts_with("GIMP Palette") {
        PaletteFormat::Gpl
    } else if trimmed.starts_with("JASC-PAL") {
        PaletteFormat::Pal
    } else {
        PaletteFormat::Hex
    }
}

pub fn parse_palette(
    text: &str,
    format: Option<PaletteFormat>,
) -> Result<Vec<PaletteColor>, String> {
    let fmt = format.unwrap_or_else(|| detect_palette_format(None, text));
    let raw_entries = match fmt {
        PaletteFormat::Hex => parse_hex_lines(text)?,
        PaletteFormat::Gpl => parse_gpl_lines(text)?,
        PaletteFormat::Pal => parse_pal_lines(text)?,
    };

    if raw_entries.is_empty() {
        return Err("palette file contains no colors".to_string());
    }

    let mut seen = HashSet::new();
    let mut unique: Vec<(Option<String>, String)> = Vec::new();
    for (name, hex) in raw_entries {
        let key = hex.to_ascii_lowercase();
        if seen.insert(key) {
            unique.push((name, hex));
        }
    }

    let max_imported = StyleCard::MAX_PALETTE - 1;
    if unique.len() > max_imported {
        return Err(format!(
            "palette has {} unique colors, maximum imported colors is {} (plus 1 transparent)",
            unique.len(),
            max_imported
        ));
    }

    let transparent_hex = pick_transparent_hex(&seen);
    let mut out = Vec::with_capacity(unique.len() + 1);
    out.push(PaletteColor {
        name: "transparent".to_string(),
        hex: transparent_hex,
    });

    for (idx, (name, hex)) in unique.into_iter().enumerate() {
        let final_name = match name {
            Some(n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => format!("color_{}", idx + 1),
        };
        out.push(PaletteColor {
            name: final_name,
            hex,
        });
    }

    Ok(out)
}

pub fn parse_palette_with_filename(
    text: &str,
    filename: Option<&str>,
) -> Result<Vec<PaletteColor>, String> {
    let fmt = detect_palette_format(filename, text);
    parse_palette(text, Some(fmt))
}

fn pick_transparent_hex(seen: &HashSet<String>) -> String {
    if !seen.contains("#000000") {
        return "#000000".to_string();
    }
    let mut candidate: u32 = 0x010001;
    loop {
        let hex = format!("#{candidate:06x}");
        if !seen.contains(&hex) {
            return hex;
        }
        candidate = candidate.wrapping_add(1);
    }
}

fn parse_hex_lines(text: &str) -> Result<Vec<(Option<String>, String)>, String> {
    let mut entries = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed == "#" {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('#')
            && rest.starts_with(char::is_whitespace)
        {
            continue;
        }
        let raw = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if raw.len() != 6 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!(
                "line {}: invalid 6-digit hex color '{trimmed}'",
                idx + 1
            ));
        }
        entries.push((None, format!("#{}", raw.to_ascii_lowercase())));
    }
    Ok(entries)
}

fn parse_gpl_lines(text: &str) -> Result<Vec<(Option<String>, String)>, String> {
    let mut lines = text.lines().enumerate();
    let Some((_, first)) = lines.next() else {
        return Err("empty GPL palette file".to_string());
    };
    if first.trim() != "GIMP Palette" {
        return Err("missing 'GIMP Palette' header".to_string());
    }

    let mut entries = Vec::new();
    for (idx, line) in lines {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("Name:")
            || trimmed.starts_with("Columns:")
        {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let (Some(r_str), Some(g_str), Some(b_str)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(format!(
                "line {}: expected 'R G B [name]', found '{trimmed}'",
                idx + 1
            ));
        };
        let r: u8 = r_str
            .parse()
            .map_err(|_| format!("line {}: invalid red value '{r_str}'", idx + 1))?;
        let g: u8 = g_str
            .parse()
            .map_err(|_| format!("line {}: invalid green value '{g_str}'", idx + 1))?;
        let b: u8 = b_str
            .parse()
            .map_err(|_| format!("line {}: invalid blue value '{b_str}'", idx + 1))?;

        let name = parts.collect::<Vec<_>>().join(" ");
        let opt_name = if name.is_empty() { None } else { Some(name) };
        entries.push((opt_name, format!("#{r:02x}{g:02x}{b:02x}")));
    }

    Ok(entries)
}

fn parse_pal_lines(text: &str) -> Result<Vec<(Option<String>, String)>, String> {
    let mut lines = text.lines().enumerate();
    let Some((_, magic)) = lines.next() else {
        return Err("empty PAL palette file".to_string());
    };
    if magic.trim() != "JASC-PAL" {
        return Err("missing 'JASC-PAL' header".to_string());
    }
    let Some((_, version)) = lines.next() else {
        return Err("missing JASC-PAL version line".to_string());
    };
    if version.trim() != "0100" {
        return Err(format!(
            "unsupported JASC-PAL version '{}', expected '0100'",
            version.trim()
        ));
    }
    let Some((count_idx, count_line)) = lines.next() else {
        return Err("missing JASC-PAL color count line".to_string());
    };
    let expected_count: usize = count_line.trim().parse().map_err(|_| {
        format!(
            "line {}: invalid JASC-PAL color count '{}'",
            count_idx + 1,
            count_line.trim()
        )
    })?;

    let mut entries = Vec::new();
    for (idx, line) in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() != 3 {
            return Err(format!(
                "line {}: expected 'R G B', found '{trimmed}'",
                idx + 1
            ));
        }
        let r: u8 = parts[0]
            .parse()
            .map_err(|_| format!("line {}: invalid red value '{}'", idx + 1, parts[0]))?;
        let g: u8 = parts[1]
            .parse()
            .map_err(|_| format!("line {}: invalid green value '{}'", idx + 1, parts[1]))?;
        let b: u8 = parts[2]
            .parse()
            .map_err(|_| format!("line {}: invalid blue value '{}'", idx + 1, parts[2]))?;
        entries.push((None, format!("#{r:02x}{g:02x}{b:02x}")));
    }

    if entries.len() != expected_count {
        return Err(format!(
            "JASC-PAL header declared {} colors, but found {}",
            expected_count,
            entries.len()
        ));
    }

    Ok(entries)
}

pub fn validate_palette_entries(palette: &[PaletteColor]) -> Result<(), String> {
    let len = palette.len();
    if len < StyleCard::MIN_PALETTE {
        return Err(format!(
            "palette must contain at least {} colors, found {}",
            StyleCard::MIN_PALETTE,
            len
        ));
    }
    if len > StyleCard::MAX_PALETTE {
        return Err(format!(
            "palette exceeds max {} colors, found {}",
            StyleCard::MAX_PALETTE,
            len
        ));
    }
    let mut seen = HashSet::new();
    for (i, color) in palette.iter().enumerate() {
        if color.name.trim().is_empty() {
            return Err(format!(
                "palette color at index {i} must have a non-empty name"
            ));
        }
        color.rgb()?;
        let key = color.hex.trim_start_matches('#').to_ascii_lowercase();
        if !seen.insert(key) {
            return Err(format!("duplicate palette color {}", color.hex));
        }
    }
    Ok(())
}

pub fn max_palette_index(assets: &[Asset]) -> Option<u8> {
    assets.iter().flat_map(|a| a.pixels.iter().copied()).max()
}

pub fn validate_palette_for_assets(
    palette: &[PaletteColor],
    assets: &[Asset],
) -> Result<(), String> {
    validate_palette_entries(palette)?;
    if let Some(max_idx) = max_palette_index(assets)
        && usize::from(max_idx) >= palette.len()
    {
        return Err(format!(
            "palette has {} colors, but asset uses palette index {}",
            palette.len(),
            max_idx
        ));
    }
    Ok(())
}
