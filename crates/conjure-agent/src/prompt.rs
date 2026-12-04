use conjure_core::{Asset, AssetKind, AssetRequest, StyleCardRequest, index_to_char};

#[allow(dead_code)]
pub(crate) fn system_prompt(request: &AssetRequest) -> String {
    system_prompt_with_exemplars(request, &[])
}

pub(crate) fn system_prompt_with_exemplars(
    request: &AssetRequest,
    exemplars: &[conjure_core::ReferenceExemplar],
) -> String {
    let mut prompt = String::new();
    prompt.push_str("you are a pixel artist generating tile assets for a game.\n\n");

    prompt.push_str("palette chart:\n");
    for (i, color) in request.style_card.palette.iter().enumerate() {
        prompt.push_str(&format!(
            "'{}' -> index {i}: {} ({})\n",
            index_to_char(i as u8),
            color.name,
            color.hex
        ));
    }
    prompt.push_str("char '0' is the transparent background\n\n");

    append_schema(&mut prompt, request);

    prompt.push_str(&format!(
        "allowed row chars: '0'-'9' and 'a'-'v' only; a char for any index >= {} is invalid.\n\n",
        request.style_card.palette.len()
    ));

    let style = &request.style_card.style;
    let outline = format!("{:?}", style.outline).to_lowercase();
    let shading = format!("{:?}", style.shading).to_lowercase();
    prompt.push_str(&format!(
        "style tokens: outline: {outline}, outline color: {}, shading: {shading}, proportions: {}, era: {}, theme: {}.\n",
        style.outline_color, style.proportions, style.era, style.theme
    ));
    if let Some(notes) = style
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        prompt.push_str(&format!("style notes: {notes}\n"));
    }
    prompt.push_str(&format!(
        "draw something plausible for the theme '{}'.\n\n",
        style.theme
    ));

    match request.kind {
        AssetKind::Sprite { size } => prompt.push_str(&format!(
            "composition guidance (sprite): center the subject within the {}x{} grid, keep a readable silhouette against transparent '0' background pixels, and honor the palette, outline, shading, proportions, era, theme, and style notes.\n\n",
            size.w, size.h
        )),
        AssetKind::Tileset {
            tile_size,
            count,
            autotile,
        } => {
            prompt.push_str(&format!(
                "composition guidance (tileset): draw {} cohesive, distinct {}x{} tiles that share the palette, outline, shading, era, theme, and style notes.\n",
                count, tile_size.w, tile_size.h
            ));
            match autotile {
                Some(conjure_core::AutotileLayout::Seamless) => {
                    prompt.push_str(
                        "autotile guidance (seamless): each tile's top edge must wrap seamlessly into its bottom edge, and its left edge must wrap seamlessly into its right edge.\n\n",
                    );
                }
                Some(conjure_core::AutotileLayout::Grid3x3) => {
                    prompt.push_str(
                        "autotile guidance (grid3x3 9-slice): produce 9 tiles in order: 0=top-left, 1=top, 2=top-right, 3=left, 4=center, 5=right, 6=bottom-left, 7=bottom, 8=bottom-right, with matching adjacent inner seams.\n\n",
                    );
                }
                None => prompt.push('\n'),
            }
        }
        AssetKind::Animation {
            size,
            frames,
            fps,
            looping,
        } => prompt.push_str(&format!(
            "composition guidance (animation): draw {} cohesive {}x{} animation frames at {} fps (looping: {}), maintaining consistent proportions, palette, and silhouette across frames.\n\n",
            frames, size.w, size.h, fps, looping
        )),
    }

    if !exemplars.is_empty() {
        prompt.push_str(
            "reference exemplars (match this visual style, proportions, and palette usage):\n",
        );
        for ex in exemplars {
            prompt.push_str(&format!(
                "- {} ({}x{}):\n{}\n",
                ex.name,
                ex.width,
                ex.height,
                ex.rows.join("\n")
            ));
        }
        prompt.push('\n');
    }

    prompt.push_str(&format!(
        "hard requirement: every row is EXACTLY the right char count ({} chars), no spaces, no padding.\n",
        kind_width(request)
    ));
    prompt
}

pub(crate) fn refine_user_prompt(instruction: &str) -> String {
    format!(
        "refine the previous asset according to this instruction: {instruction}. preserve everything not asked to change and respond with ONLY the updated JSON spec, no code fences, no commentary."
    )
}

pub(crate) fn critique_user_prompt(
    request: &AssetRequest,
    assets: &[Asset],
) -> Result<String, String> {
    let mut prompt = String::new();
    prompt.push_str(
        "review the rendered pixel grid(s) you just produced against the request, style tokens, silhouette readability, and proportions.\n\n",
    );

    prompt.push_str("palette legend:\n");
    for (i, color) in request.style_card.palette.iter().enumerate() {
        prompt.push_str(&format!(
            "{} = {} ({})\n",
            index_to_char(i as u8),
            color.name,
            color.hex
        ));
    }
    prompt.push('\n');

    match request.kind {
        AssetKind::Sprite { .. } => {
            if let Some(asset) = assets.first() {
                let rows = conjure_core::asset_to_rows(asset)?;
                prompt.push_str("Sprite:\n");
                prompt.push_str(&rows.join("\n"));
                prompt.push_str("\n\n");
            }
        }
        AssetKind::Tileset { .. } => {
            for (idx, asset) in assets.iter().enumerate() {
                let rows = conjure_core::asset_to_rows(asset)?;
                prompt.push_str(&format!("Tile {idx}:\n"));
                prompt.push_str(&rows.join("\n"));
                prompt.push_str("\n\n");
            }
        }
        AssetKind::Animation { .. } => {
            for (idx, asset) in assets.iter().enumerate() {
                let rows = conjure_core::asset_to_rows(asset)?;
                prompt.push_str(&format!("Frame {idx}:\n"));
                prompt.push_str(&rows.join("\n"));
                prompt.push_str("\n\n");
            }
        }
    }

    prompt.push_str(
        "if the asset looks good as-is, respond with ONLY {\"approved\": true}. \
         otherwise, respond with ONLY an improved CompactSpec JSON object matching the required schema (no code fences, no commentary).",
    );
    Ok(prompt)
}

pub(crate) fn user_prompt(request: &AssetRequest) -> String {
    let subject = match request.effective_prompt() {
        Some(desc) => format!(" subject prompt: {desc}."),
        None => String::new(),
    };
    match request.kind {
        AssetKind::Sprite { size } => format!(
            "draw the sprite '{}' as a {}x{} pixel grid.{subject} respond with ONLY the JSON spec, no code fences, no commentary.",
            request.name, size.w, size.h
        ),
        AssetKind::Tileset {
            tile_size, count, ..
        } => format!(
            "draw the tileset '{}' as {} tiles, each {}x{}.{subject} respond with ONLY the JSON spec, no code fences, no commentary.",
            request.name, count, tile_size.w, tile_size.h
        ),
        AssetKind::Animation { size, frames, .. } => format!(
            "draw the animation '{}' as {} frames, each {}x{}.{subject} respond with ONLY the JSON spec, no code fences, no commentary.",
            request.name, frames, size.w, size.h
        ),
    }
}

pub(crate) fn animation_frame_user_prompt(
    request: &AssetRequest,
    frame_idx: u32,
    frames: u32,
) -> String {
    let subject = match request.effective_prompt() {
        Some(desc) => format!(" subject prompt: {desc}."),
        None => String::new(),
    };
    let size = match request.kind {
        AssetKind::Animation { size, .. } | AssetKind::Sprite { size } => size,
        AssetKind::Tileset { tile_size, .. } => tile_size,
    };
    format!(
        "draw frame {} of {} (0-indexed: {}) for animation '{}' as a {}x{} pixel grid.{subject} keep the character/subject consistent with the anchor reference frame(s). respond with ONLY the JSON spec, no code fences, no commentary.",
        frame_idx + 1,
        frames,
        frame_idx,
        request.name,
        size.w,
        size.h
    )
}

fn append_schema(prompt: &mut String, request: &AssetRequest) {
    match request.kind {
        AssetKind::Sprite { size } => {
            prompt.push_str(&format!(
                "respond with exactly this JSON schema: {{\"type\":\"sprite\",\"rows\":[\"{} chars per row, {} rows\"]}}\n\n",
                size.w, size.h
            ));
            prompt.push_str(
                "recommended (especially for grids >= 12x12): you may instead respond with a layered DrawSpec:\n\
                 {\"type\":\"sprite_draw\",\"ops\":[...],\"mirror_x\":false,\"mirror_y\":false,\"auto_shade\":false,\"auto_outline\":false,\"overlay\":[]}\n\
                 available ops: fill, rect, ellipse, line, polygon, flood_fill, pixel, patch.\n\
                 optional post-processing: symmetry (mirror_x, mirror_y), auto_shade, auto_outline, and overlay.\n\n",
            );
        }
        AssetKind::Tileset {
            tile_size, count, ..
        } => {
            prompt.push_str(&format!(
                "respond with exactly this JSON schema: {{\"type\":\"tileset\",\"tiles\":[[\"...row...\"],...]}}, with exactly {} tiles, each {} rows of {} chars.\n\n",
                count, tile_size.h, tile_size.w
            ));
            prompt.push_str(&format!(
                "recommended (especially for grids >= 12x12): you may instead respond with a layered DrawSpec:\n\
                 {{\"type\":\"tileset_draw\",\"tiles\":[{{\"ops\":[...],\"mirror_x\":false,\"mirror_y\":false,\"auto_shade\":false,\"auto_outline\":false,\"overlay\":[]}},...]}} with {} tiles.\n\
                 available ops: fill, rect, ellipse, line, polygon, flood_fill, pixel, patch.\n\
                 optional post-processing: symmetry (mirror_x, mirror_y), auto_shade, auto_outline, and overlay.\n\n",
                count
            ));
        }
        AssetKind::Animation { size, frames, .. } => {
            prompt.push_str(&format!(
                "respond with exactly this JSON schema: {{\"type\":\"animation\",\"frames\":[[\"...row...\"],...]}}, with exactly {} frames, each {} rows of {} chars.\n\n",
                frames, size.h, size.w
            ));
            prompt.push_str(&format!(
                "recommended (especially for grids >= 12x12): you may instead respond with a layered DrawSpec:\n\
                 {{\"type\":\"animation_draw\",\"frames\":[{{\"ops\":[...],\"mirror_x\":false,\"mirror_y\":false,\"auto_shade\":false,\"auto_outline\":false,\"overlay\":[]}},...]}} with {} frames.\n\
                 available ops: fill, rect, ellipse, line, polygon, flood_fill, pixel, patch.\n\
                 optional post-processing: symmetry (mirror_x, mirror_y), auto_shade, auto_outline, and overlay.\n\n",
                frames
            ));
        }
    }
}

fn kind_width(request: &AssetRequest) -> u32 {
    match request.kind {
        AssetKind::Sprite { size } => size.w,
        AssetKind::Tileset { tile_size, .. } => tile_size.w,
        AssetKind::Animation { size, .. } => size.w,
    }
}

pub(crate) fn card_system_prompt(request: &StyleCardRequest) -> String {
    let palette_size = request.palette_size.unwrap_or(8);
    let tile_size = request
        .tile_size
        .unwrap_or(conjure_core::Dimensions { w: 16, h: 16 });
    format!(
        "you are a pixel-art style director. generate a single StyleCard JSON object.\n\n\
        schema:\n\
        {{\n\
          \"id\": \"<slug-safe non-empty identifier>\",\n\
          \"name\": \"<human-readable non-empty name>\",\n\
          \"palette\": [\n\
            {{\"name\": \"transparent\", \"hex\": \"#00000000\"}},\n\
            ... ({palette_size} unique valid #RRGGBB or #RRGGBBAA hex colors total, index 0 MUST be transparent) ...\n\
          ],\n\
          \"grid\": {{\"tile_size\": {{\"w\": {}, \"h\": {}}}, \"unit_scale\": 1}},\n\
          \"style\": {{\n\
            \"outline\": \"none\" | \"one\" | \"two\" | \"heavy\",\n\
            \"outline_color\": \"#RRGGBB\",\n\
            \"shading\": \"flat\" | \"two_tone\" | \"dither\",\n\
            \"proportions\": \"<short description>\",\n\
            \"era\": \"<short era/console feel>\",\n\
            \"theme\": \"<short theme>\",\n\
            \"notes\": \"<concise art direction notes>\"\n\
          }}\n\
        }}\n\n\
        requirements:\n\
        - palette must have {palette_size} entries, each with a non-empty name and unique hex.\n\
        - grid.tile_size must be {}x{} and grid.unit_scale > 0.\n\
        - respond with ONLY the JSON object, no code fences, no commentary.",
        tile_size.w, tile_size.h, tile_size.w, tile_size.h
    )
}

pub(crate) fn card_user_prompt(request: &StyleCardRequest) -> String {
    let palette_note = request
        .palette_size
        .map(|n| format!(" with {n} palette colors"))
        .unwrap_or_default();
    let tile_note = request
        .tile_size
        .map(|d| format!(" and {}x{} tile_size", d.w, d.h))
        .unwrap_or_default();
    format!(
        "create a StyleCard for: \"{}\"{palette_note}{tile_note}. respond with ONLY the JSON object.",
        request.prompt.trim()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use conjure_core::{Dimensions, starter_card};

    #[test]
    fn critique_user_prompt_propagates_asset_to_rows_error() {
        let req = AssetRequest {
            name: "bad".to_string(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions { w: 2, h: 2 },
            },
            style_card: starter_card("dungeon-16bit").expect("starter card"),
        };
        let bad_asset = Asset {
            style_card_id: "dungeon-16bit".to_string(),
            width: 2,
            height: 2,
            pixels: vec![0, 1, 2, 32],
        };
        let err = critique_user_prompt(&req, &[bad_asset])
            .expect_err("pixel index >= 32 must return Err");
        assert!(!err.is_empty());
    }
}
