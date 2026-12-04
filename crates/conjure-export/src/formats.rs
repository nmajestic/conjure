use std::fmt::Write as _;

use crate::{ExportError, ExportFile, ExportFormat, Manifest, ManifestFrame};

pub fn format_sidecars(
    format: ExportFormat,
    stem: &str,
    manifest: &Manifest,
    _png: &[u8],
    extrude: u32,
    padding: u32,
) -> Result<Vec<ExportFile>, ExportError> {
    match format {
        ExportFormat::Conjure => {
            let content = serde_json::to_string_pretty(manifest)
                .map_err(|e| ExportError::Invalid(format!("failed to serialize manifest: {e}")))?;
            Ok(vec![ExportFile {
                name: format!("{stem}.json"),
                content,
            }])
        }
        ExportFormat::Godot => Ok(format_godot(stem, manifest, extrude, padding)),
        ExportFormat::Aseprite => Ok(vec![ExportFile {
            name: format!("{stem}.json"),
            content: format_aseprite(stem, manifest),
        }]),
        ExportFormat::Unity => Ok(vec![ExportFile {
            name: format!("{stem}.png.meta"),
            content: format_unity(stem, manifest),
        }]),
    }
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn godot_uid(tag: &str) -> String {
    let digest = sha256(tag.as_bytes());
    format!("uid://conjure_{}", hex_lower(&digest[..8]))
}

fn unity_hex32(tag: &str) -> String {
    let digest = sha256(tag.as_bytes());
    hex_lower(&digest[..16])
}

fn escape_godot_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn escape_yaml_scalar(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn format_godot(stem: &str, manifest: &Manifest, extrude: u32, padding: u32) -> Vec<ExportFile> {
    let png_res_path = format!("res://{stem}.png");
    let import_uid = godot_uid(&format!("import:{stem}.png"));
    let import_content = format!(
        "[remap]\n\n\
         importer=\"texture\"\n\
         type=\"CompressedTexture2D\"\n\
         uid={uid}\n\
         path=\"res://.godot/imported/{stem}.png-{hash}.ctex\"\n\n\
         [deps]\n\n\
         source_file={src}\n\n\
         [params]\n\n\
         compress/mode=0\n\
         mipmaps/generate=false\n\
         process/fix_alpha_border=false\n\
         detect_3d/compress_to=0\n",
        uid = escape_godot_string(&import_uid),
        hash = &unity_hex32(&format!("ctex:{stem}.png"))[..8],
        src = escape_godot_string(&png_res_path),
    );

    let tres_content = if manifest.animation.is_some() || has_mixed_sizes(&manifest.frames) {
        format_godot_sprite_frames(stem, manifest)
    } else if manifest.frames.len() == 1 {
        format_godot_atlas_texture(stem, manifest)
    } else {
        format_godot_tileset(stem, manifest, extrude, padding)
    };

    vec![
        ExportFile {
            name: format!("{stem}.png.import"),
            content: import_content,
        },
        ExportFile {
            name: format!("{stem}.tres"),
            content: tres_content,
        },
    ]
}

fn has_mixed_sizes(frames: &[ManifestFrame]) -> bool {
    let Some(first) = frames.first() else {
        return false;
    };
    frames.iter().any(|f| f.w != first.w || f.h != first.h)
}

fn format_godot_sprite_frames(stem: &str, manifest: &Manifest) -> String {
    let s = manifest.image.scale;
    let tres_uid = godot_uid(&format!("tres:{stem}"));
    let tex_uid = godot_uid(&format!("import:{stem}.png"));
    let png_res_path = format!("res://{stem}.png");

    let mut out = String::new();
    let _ = writeln!(
        out,
        "[gd_resource type=\"SpriteFrames\" load_steps={} format=3 uid={}]\n",
        manifest.frames.len() + 2,
        escape_godot_string(&tres_uid)
    );
    let _ = writeln!(
        out,
        "[ext_resource type=\"Texture2D\" uid={} path={} id=\"1_tex\"]\n",
        escape_godot_string(&tex_uid),
        escape_godot_string(&png_res_path)
    );

    for (i, f) in manifest.frames.iter().enumerate() {
        let _ = writeln!(
            out,
            "[sub_resource type=\"AtlasTexture\" id=\"AtlasTexture_{i}\"]"
        );
        let _ = writeln!(out, "atlas = ExtResource(\"1_tex\")");
        let _ = writeln!(
            out,
            "region = Rect2({}, {}, {}, {})\n",
            f.x * s,
            f.y * s,
            f.w * s,
            f.h * s
        );
    }

    let (fps, looping) = match manifest.animation {
        Some(anim) => (anim.fps, anim.looping),
        None => (10, false),
    };

    let _ = writeln!(out, "[resource]");
    let _ = writeln!(out, "animations = [{{");
    let _ = writeln!(out, "\"frames\": [");
    for i in 0..manifest.frames.len() {
        let comma = if i + 1 < manifest.frames.len() {
            ","
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "{{\"duration\": 1.0, \"texture\": SubResource(\"AtlasTexture_{i}\")}}{comma}"
        );
    }
    let _ = writeln!(out, "],");
    let _ = writeln!(out, "\"loop\": {looping},");
    let _ = writeln!(out, "\"name\": {},", escape_godot_string("default"));
    let _ = writeln!(out, "\"speed\": {fps}.0");
    let _ = writeln!(out, "}}]");

    if manifest
        .frames
        .iter()
        .any(|f| f.origin.x != 0 || f.origin.y != 0)
    {
        let _ = write!(out, "metadata/pivots = [");
        for (i, f) in manifest.frames.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "Vector2i({}, {})", f.origin.x * s, f.origin.y * s);
        }
        let _ = writeln!(out, "]");
    }

    out
}

fn format_godot_atlas_texture(stem: &str, manifest: &Manifest) -> String {
    let s = manifest.image.scale;
    let f = &manifest.frames[0];
    let tres_uid = godot_uid(&format!("tres:{stem}"));
    let tex_uid = godot_uid(&format!("import:{stem}.png"));
    let png_res_path = format!("res://{stem}.png");

    let mut out = String::new();
    let _ = writeln!(
        out,
        "[gd_resource type=\"AtlasTexture\" load_steps=2 format=3 uid={}]\n",
        escape_godot_string(&tres_uid)
    );
    let _ = writeln!(
        out,
        "[ext_resource type=\"Texture2D\" uid={} path={} id=\"1_tex\"]\n",
        escape_godot_string(&tex_uid),
        escape_godot_string(&png_res_path)
    );
    let _ = writeln!(out, "[resource]");
    let _ = writeln!(out, "atlas = ExtResource(\"1_tex\")");
    let _ = writeln!(
        out,
        "region = Rect2({}, {}, {}, {})",
        f.x * s,
        f.y * s,
        f.w * s,
        f.h * s
    );
    if f.origin.x != 0 || f.origin.y != 0 {
        let _ = writeln!(
            out,
            "metadata/pivot = Vector2({}, {})",
            f.origin.x * s,
            f.origin.y * s
        );
    }
    out
}

fn format_godot_tileset(stem: &str, manifest: &Manifest, extrude: u32, padding: u32) -> String {
    let s = manifest.image.scale;
    let tres_uid = godot_uid(&format!("tres:{stem}"));
    let tex_uid = godot_uid(&format!("import:{stem}.png"));
    let png_res_path = format!("res://{stem}.png");

    let tw = manifest.frames[0].w * s;
    let th = manifest.frames[0].h * s;
    let columns = manifest
        .image
        .columns
        .unwrap_or(manifest.frames.len() as u32)
        .max(1);

    let mut out = String::new();
    let _ = writeln!(
        out,
        "[gd_resource type=\"TileSet\" load_steps=3 format=3 uid={}]\n",
        escape_godot_string(&tres_uid)
    );
    let _ = writeln!(
        out,
        "[ext_resource type=\"Texture2D\" uid={} path={} id=\"1_tex\"]\n",
        escape_godot_string(&tex_uid),
        escape_godot_string(&png_res_path)
    );
    let _ = writeln!(
        out,
        "[sub_resource type=\"TileSetAtlasSource\" id=\"TileSetAtlasSource_0\"]"
    );
    let _ = writeln!(out, "texture = ExtResource(\"1_tex\")");
    let _ = writeln!(out, "texture_region_size = Vector2i({tw}, {th})");
    if extrude > 0 {
        let _ = writeln!(out, "margins = Vector2i({}, {})", extrude * s, extrude * s);
    }
    if extrude > 0 || padding > 0 {
        let sep = (2 * extrude + padding) * s;
        let _ = writeln!(out, "separation = Vector2i({sep}, {sep})");
    }
    for (i, f) in manifest.frames.iter().enumerate() {
        let col = (i as u32) % columns;
        let row = (i as u32) / columns;
        let _ = writeln!(out, "{col}:{row}/0 = 0");
        if f.origin.x != 0 || f.origin.y != 0 {
            let _ = writeln!(
                out,
                "{col}:{row}/0/texture_origin = Vector2i({}, {})",
                f.origin.x * s,
                f.origin.y * s
            );
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "[resource]");
    let _ = writeln!(out, "tile_size = Vector2i({tw}, {th})");
    let _ = writeln!(out, "sources/0 = SubResource(\"TileSetAtlasSource_0\")");
    if manifest
        .frames
        .iter()
        .any(|f| f.origin.x != 0 || f.origin.y != 0)
    {
        let _ = write!(out, "metadata/pivots = [");
        for (i, f) in manifest.frames.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "Vector2i({}, {})", f.origin.x * s, f.origin.y * s);
        }
        let _ = writeln!(out, "]");
    }
    out
}

fn format_aseprite(stem: &str, manifest: &Manifest) -> String {
    let s = manifest.image.scale;
    let duration = match manifest.animation {
        Some(anim) => 1.max((1000 + anim.fps / 2) / anim.fps),
        None => 100,
    };

    let frames: Vec<serde_json::Value> = manifest
        .frames
        .iter()
        .map(|f| {
            let (fx, fy, fw, fh) = (f.x * s, f.y * s, f.w * s, f.h * s);
            serde_json::json!({
                "filename": f.name,
                "frame": { "x": fx, "y": fy, "w": fw, "h": fh },
                "rotated": false,
                "trimmed": false,
                "spriteSourceSize": { "x": 0, "y": 0, "w": fw, "h": fh },
                "sourceSize": { "w": fw, "h": fh },
                "duration": duration
            })
        })
        .collect();

    let mut meta = serde_json::Map::new();
    meta.insert("app".to_string(), serde_json::json!("conjure"));
    meta.insert("version".to_string(), serde_json::json!("1"));
    meta.insert(
        "image".to_string(),
        serde_json::json!(format!("{stem}.png")),
    );
    meta.insert("format".to_string(), serde_json::json!("I8"));
    meta.insert(
        "size".to_string(),
        serde_json::json!({
            "w": manifest.image.png_width,
            "h": manifest.image.png_height
        }),
    );
    meta.insert("scale".to_string(), serde_json::json!("1"));

    if let Some(anim) = manifest.animation {
        let mut tag = serde_json::Map::new();
        tag.insert("name".to_string(), serde_json::json!(stem));
        tag.insert("from".to_string(), serde_json::json!(0));
        tag.insert(
            "to".to_string(),
            serde_json::json!(manifest.frames.len().saturating_sub(1)),
        );
        tag.insert("direction".to_string(), serde_json::json!("forward"));
        if !anim.looping {
            tag.insert("repeat".to_string(), serde_json::json!("1"));
        }
        meta.insert("frameTags".to_string(), serde_json::json!([tag]));
    }

    let slices: Vec<serde_json::Value> = manifest
        .frames
        .iter()
        .filter(|f| f.origin.x != 0 || f.origin.y != 0)
        .map(|f| {
            let (fw, fh) = (f.w * s, f.h * s);
            serde_json::json!({
                "name": f.name,
                "keys": [{
                    "frame": f.index,
                    "bounds": { "x": 0, "y": 0, "w": fw, "h": fh },
                    "pivot": { "x": f.origin.x * s, "y": f.origin.y * s }
                }]
            })
        })
        .collect();
    if !slices.is_empty() {
        meta.insert("slices".to_string(), serde_json::json!(slices));
    }

    let root = serde_json::json!({
        "frames": frames,
        "meta": meta
    });
    serde_json::to_string_pretty(&root).unwrap_or_default()
}

fn format_unity(stem: &str, manifest: &Manifest) -> String {
    let s = manifest.image.scale;
    let guid = unity_hex32(&format!("unity:guid:{stem}.png"));
    let ppu = manifest.frames.first().map_or(16, |f| f.h * s);
    let png_h = manifest.image.png_height;

    let mut out = String::new();
    let _ = writeln!(out, "fileFormatVersion: 2");
    let _ = writeln!(out, "guid: {guid}");
    let _ = writeln!(out, "TextureImporter:");
    let _ = writeln!(out, "  textureType: 8");
    let _ = writeln!(out, "  spriteMode: 2");
    let _ = writeln!(out, "  spritePixelsPerUnit: {ppu}");
    let _ = writeln!(out, "  filterMode: 0");
    let _ = writeln!(out, "  mipmapEnabled: 0");
    let _ = writeln!(out, "  textureCompression: 0");
    let _ = writeln!(out, "  spriteSheet:");
    let _ = writeln!(out, "    sprites:");
    for f in &manifest.frames {
        let sx = f.x * s;
        let sw = f.w * s;
        let sh = f.h * s;
        let sy = png_h.saturating_sub((f.y + f.h) * s);
        let sprite_id = unity_hex32(&format!("unity:sprite:{stem}:{}", f.name));
        let internal_id = i64::from_be_bytes(
            sha256(format!("unity:internal:{stem}:{}", f.name).as_bytes())[..8]
                .try_into()
                .unwrap_or([0; 8]),
        );

        let _ = writeln!(out, "    - serializedVersion: 2");
        let _ = writeln!(out, "      name: {}", escape_yaml_scalar(&f.name));
        let _ = writeln!(out, "      rect:");
        let _ = writeln!(out, "        serializedVersion: 2");
        let _ = writeln!(out, "        x: {sx}");
        let _ = writeln!(out, "        y: {sy}");
        let _ = writeln!(out, "        width: {sw}");
        let _ = writeln!(out, "        height: {sh}");
        let px = f.origin.x as f64 / f.w as f64;
        let py = 1.0 - (f.origin.y as f64 / f.h as f64);
        let _ = writeln!(out, "      alignment: 9");
        let _ = writeln!(out, "      pivot: {{x: {px}, y: {py}}}");
        let _ = writeln!(out, "      spriteID: {sprite_id}");
        let _ = writeln!(out, "      internalID: {internal_id}");
    }
    out
}
