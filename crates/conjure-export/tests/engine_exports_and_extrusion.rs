use conjure_core::{
    Asset, Dimensions, Grid, Outline, PaletteColor, Pivot, Shading, Style, StyleCard,
};
use conjure_export::{
    ExportBundleOpts, ExportError, ExportFormat, ExportOpts, ManifestAnimation, SheetLayout,
    decode_indexed_png, export_bundle, export_manifest, export_png,
};

fn test_card() -> StyleCard {
    StyleCard {
        id: "test-card".to_string(),
        name: "test-card".to_string(),
        palette: vec![
            PaletteColor {
                name: "transparent".to_string(),
                hex: "#000000".to_string(),
            },
            PaletteColor {
                name: "red".to_string(),
                hex: "#ff0000".to_string(),
            },
            PaletteColor {
                name: "green".to_string(),
                hex: "#00ff00".to_string(),
            },
            PaletteColor {
                name: "blue".to_string(),
                hex: "#0000ff".to_string(),
            },
            PaletteColor {
                name: "yellow".to_string(),
                hex: "#ffff00".to_string(),
            },
        ],
        grid: Grid {
            tile_size: Dimensions { w: 8, h: 8 },
            unit_scale: 1,
        },
        style: Style {
            outline: Outline::None,
            outline_color: "#000000".to_string(),
            shading: Shading::Flat,
            proportions: "1:1".to_string(),
            era: "modern".to_string(),
            theme: "pixel".to_string(),
            notes: None,
        },
        swaps: Default::default(),
    }
}

fn make_asset(w: usize, h: usize, fill: u8) -> Asset {
    Asset {
        style_card_id: "test-card".to_string(),
        width: w as u32,
        height: h as u32,
        pixels: vec![fill; w * h],
    }
}

fn make_distinct_edge_asset(base: u8) -> Asset {
    // 8x8 asset with distinct non-zero corner & edge indices (1..=4).
    let mut pixels = vec![base; 64];
    for x in 0..8 {
        pixels[x] = 1;
        pixels[7 * 8 + x] = 2;
    }
    for y in 0..8 {
        pixels[y * 8] = 3;
        pixels[y * 8 + 7] = 4;
    }
    pixels[0] = 1;
    pixels[7] = 2;
    pixels[7 * 8] = 3;
    pixels[7 * 8 + 7] = 4;
    Asset {
        style_card_id: "test-card".to_string(),
        width: 8,
        height: 8,
        pixels,
    }
}

#[test]
fn ac2_extrude_and_padding_duplicate_edges_and_keep_zero_byte_identical() {
    let card = test_card();
    let a0 = make_distinct_edge_asset(1);
    let a1 = make_distinct_edge_asset(2);
    let assets = [a0, a1];
    let names = vec!["tile#0".to_string(), "tile#1".to_string()];

    for layout in [
        SheetLayout::StripHorizontal,
        SheetLayout::Grid { columns: 2 },
    ] {
        let opts = ExportBundleOpts {
            layout,
            scale: 1,
            extrude: 1,
            padding: 2,
            format: ExportFormat::Conjure,
            ..Default::default()
        };
        let bundle = export_bundle(&card, &assets, &names, &opts).expect("extruded export");
        let decoded = decode_indexed_png(&bundle.png).expect("decode png");
        assert_eq!(decoded.width, 22);
        assert_eq!(decoded.height, 10);
        assert_eq!(bundle.manifest.image.extrude, Some(1));
        assert_eq!(bundle.manifest.image.padding, Some(2));
        assert_eq!(bundle.manifest.frames.len(), 2);
        assert_eq!(
            (
                bundle.manifest.frames[0].x,
                bundle.manifest.frames[0].y,
                bundle.manifest.frames[0].w,
                bundle.manifest.frames[0].h
            ),
            (1, 1, 8, 8)
        );
        assert_eq!(
            (
                bundle.manifest.frames[1].x,
                bundle.manifest.frames[1].y,
                bundle.manifest.frames[1].w,
                bundle.manifest.frames[1].h
            ),
            (13, 1, 8, 8)
        );

        let px = |x: usize, y: usize| decoded.indices[y * decoded.width as usize + x];
        // Frame 0 corners & edges extruded.
        assert_eq!(px(0, 0), px(1, 1));
        assert_eq!(px(9, 0), px(8, 1));
        assert_eq!(px(0, 9), px(1, 8));
        assert_eq!(px(9, 9), px(8, 8));
        assert_eq!(px(4, 0), px(4, 1));
        assert_eq!(px(4, 9), px(4, 8));
        assert_eq!(px(0, 4), px(1, 4));
        assert_eq!(px(9, 4), px(8, 4));
        // 2px transparent gutter (x = 10, 11) is index 0.
        for y in 0..10 {
            assert_eq!(px(10, y), 0);
            assert_eq!(px(11, y), 0);
        }
    }

    // Zero extrude & padding omits fields in JSON and is byte-identical to export_png/export_manifest.
    let zero_bundle = export_bundle(
        &card,
        &assets,
        &names,
        &ExportBundleOpts {
            layout: SheetLayout::StripHorizontal,
            scale: 1,
            extrude: 0,
            padding: 0,
            format: ExportFormat::Conjure,
            ..Default::default()
        },
    )
    .expect("zero extrude/padding bundle");
    let legacy_opts = ExportOpts {
        layout: SheetLayout::StripHorizontal,
        scale: 1,
    };
    let legacy_png = export_png(&card, &assets, &legacy_opts).expect("legacy png");
    let legacy_manifest =
        export_manifest(&card, &assets, &names, &legacy_opts).expect("legacy manifest");
    assert_eq!(zero_bundle.png, legacy_png);
    assert_eq!(zero_bundle.manifest, legacy_manifest);
    let manifest_json = serde_json::to_string(&zero_bundle.manifest).expect("serialize manifest");
    assert!(!manifest_json.contains("\"extrude\""));
    assert!(!manifest_json.contains("\"padding\""));

    // E-2: out-of-range extrude, padding, unknown format, and > 2^26 pixel cap.
    assert!(matches!(
        export_bundle(
            &card,
            &assets,
            &names,
            &ExportBundleOpts {
                extrude: 5,
                ..Default::default()
            }
        ),
        Err(ExportError::Invalid(_))
    ));
    assert!(matches!(
        export_bundle(
            &card,
            &assets,
            &names,
            &ExportBundleOpts {
                padding: 17,
                ..Default::default()
            }
        ),
        Err(ExportError::Invalid(_))
    ));
    assert!(matches!(
        ExportFormat::parse("bogus"),
        Err(ExportError::Invalid(_))
    ));
    let huge = [make_asset(4096, 4096, 1)];
    assert!(matches!(
        export_bundle(
            &card,
            &huge,
            &["huge".to_string()],
            &ExportBundleOpts {
                scale: 4,
                ..Default::default()
            }
        ),
        Err(ExportError::Invalid(_))
    ));
}

#[test]
fn ac3_godot_exports_animation_sprite_tileset_and_mixed_strip_deterministically() {
    let card = test_card();

    // (a) 4-frame animation (fps: 12, looping: true, custom pivots).
    let anim_assets = vec![
        make_asset(8, 8, 1),
        make_asset(8, 8, 2),
        make_asset(8, 8, 3),
        make_asset(8, 8, 4),
    ];
    let anim_names: Vec<String> = (0..4).map(|i| format!("walk#{i}")).collect();
    let anim_pivots = vec![
        Pivot { x: 4, y: 8 },
        Pivot { x: 4, y: 8 },
        Pivot { x: 3, y: 7 },
        Pivot { x: 4, y: 8 },
    ];
    let anim_opts = ExportBundleOpts {
        layout: SheetLayout::StripHorizontal,
        scale: 2,
        format: ExportFormat::Godot,
        animation: Some(ManifestAnimation {
            fps: 12,
            looping: true,
        }),
        pivots: Some(&anim_pivots),
        ..Default::default()
    };
    let anim_a = export_bundle(&card, &anim_assets, &anim_names, &anim_opts).expect("godot anim");
    let anim_b =
        export_bundle(&card, &anim_assets, &anim_names, &anim_opts).expect("godot anim repeat");
    assert_eq!(anim_a.png, anim_b.png);
    assert_eq!(anim_a.files, anim_b.files);

    let import_file = anim_a
        .files
        .iter()
        .find(|f| f.name == format!("{}.png.import", anim_a.stem))
        .expect(".png.import file");
    assert!(import_file.content.contains("compress/mode=0"));
    assert!(import_file.content.contains("mipmaps/generate=false"));
    assert!(
        import_file
            .content
            .contains(&format!("source_file=\"res://{}.png\"", anim_a.stem))
    );

    let tres_file = anim_a
        .files
        .iter()
        .find(|f| f.name == format!("{}.tres", anim_a.stem))
        .expect(".tres file");
    assert!(tres_file.content.contains("type=\"SpriteFrames\""));
    assert!(tres_file.content.contains("format=3"));
    assert_eq!(
        tres_file.content.matches("type=\"AtlasTexture\"").count(),
        4
    );
    assert!(tres_file.content.contains("Rect2(0, 0, 16, 16)"));
    assert!(tres_file.content.contains("\"speed\": 12.0"));
    assert!(tres_file.content.contains("\"loop\": true"));
    assert!(tres_file.content.contains("metadata/pivots"));

    // (b) Single sprite -> AtlasTexture with scaled Rect2 and metadata/pivot.
    let single_pivot = [Pivot { x: 4, y: 8 }];
    let single = export_bundle(
        &card,
        &[make_asset(8, 8, 1)],
        &["hero".to_string()],
        &ExportBundleOpts {
            scale: 2,
            format: ExportFormat::Godot,
            pivots: Some(&single_pivot),
            ..Default::default()
        },
    )
    .expect("godot single sprite");
    let single_tres = single
        .files
        .iter()
        .find(|f| f.name.ends_with(".tres"))
        .expect("single .tres");
    assert!(single_tres.content.contains("type=\"AtlasTexture\""));
    assert!(single_tres.content.contains("Rect2(0, 0, 16, 16)"));
    assert!(
        single_tres
            .content
            .contains("metadata/pivot = Vector2(8, 16)")
    );

    // (c) Uniform 4-tile grid with extrude: 1, padding: 1, scale: 2 + custom pivot -> TileSet.
    let tile_pivots = vec![
        Pivot { x: 4, y: 8 },
        Pivot { x: 0, y: 0 },
        Pivot { x: 0, y: 0 },
        Pivot { x: 0, y: 0 },
    ];
    let tileset = export_bundle(
        &card,
        &anim_assets,
        &[
            "tile#0".into(),
            "tile#1".into(),
            "tile#2".into(),
            "tile#3".into(),
        ],
        &ExportBundleOpts {
            layout: SheetLayout::Grid { columns: 2 },
            scale: 2,
            extrude: 1,
            padding: 1,
            format: ExportFormat::Godot,
            pivots: Some(&tile_pivots),
            ..Default::default()
        },
    )
    .expect("godot tileset");
    let tileset_tres = tileset
        .files
        .iter()
        .find(|f| f.name.ends_with(".tres"))
        .expect("tileset .tres");
    assert!(tileset_tres.content.contains("type=\"TileSet\""));
    assert!(tileset_tres.content.contains("TileSetAtlasSource"));
    assert!(
        tileset_tres
            .content
            .contains("texture_region_size = Vector2i(16, 16)")
    );
    assert!(tileset_tres.content.contains("margins = Vector2i(2, 2)"));
    assert!(tileset_tres.content.contains("separation = Vector2i(6, 6)"));
    assert!(tileset_tres.content.contains("texture_origin"));

    // (d) E-4: 2 mixed-width non-animation sprites in StripHorizontal -> SpriteFrames.
    let mixed = export_bundle(
        &card,
        &[make_asset(8, 8, 1), make_asset(12, 8, 2)],
        &["small".to_string(), "wide".to_string()],
        &ExportBundleOpts {
            layout: SheetLayout::StripHorizontal,
            scale: 1,
            format: ExportFormat::Godot,
            ..Default::default()
        },
    )
    .expect("godot mixed strip");
    let mixed_tres = mixed
        .files
        .iter()
        .find(|f| f.name.ends_with(".tres"))
        .expect("mixed .tres");
    assert!(mixed_tres.content.contains("type=\"SpriteFrames\""));
    assert!(!mixed_tres.content.contains("TileSetAtlasSource"));
    assert!(mixed_tres.content.contains("Rect2(0, 0, 8, 8)"));
    assert!(mixed_tres.content.contains("Rect2(8, 0, 12, 8)"));
}

#[test]
fn ac4_aseprite_exports_ordered_frames_durations_tags_and_pivot_slices() {
    let card = test_card();
    let assets = vec![
        make_asset(8, 8, 1),
        make_asset(8, 8, 2),
        make_asset(8, 8, 3),
    ];
    let names = vec!["atk#0".into(), "atk#1".into(), "atk#2".into()];
    let pivots = vec![
        Pivot { x: 4, y: 8 },
        Pivot { x: 0, y: 0 },
        Pivot { x: 0, y: 0 },
    ];

    let bundle = export_bundle(
        &card,
        &assets,
        &names,
        &ExportBundleOpts {
            layout: SheetLayout::StripHorizontal,
            scale: 2,
            extrude: 1,
            format: ExportFormat::Aseprite,
            animation: Some(ManifestAnimation {
                fps: 10,
                looping: false,
            }),
            pivots: Some(&pivots),
            ..Default::default()
        },
    )
    .expect("aseprite export");

    let decoded = decode_indexed_png(&bundle.png).expect("decode aseprite png");
    let json_file = bundle
        .files
        .iter()
        .find(|f| f.name == format!("{}.json", bundle.stem))
        .expect("aseprite .json");
    let val: serde_json::Value = serde_json::from_str(&json_file.content).expect("valid json");

    let frames = val["frames"].as_array().expect("frames array");
    assert_eq!(frames.len(), 3);
    for (i, f) in frames.iter().enumerate() {
        assert_eq!(f["filename"].as_str(), Some(names[i].as_str()));
        assert_eq!(f["duration"].as_u64(), Some(100));
        assert_eq!(f["rotated"].as_bool(), Some(false));
        assert_eq!(f["trimmed"].as_bool(), Some(false));
        assert_eq!(f["frame"]["w"].as_u64(), Some(16));
        assert_eq!(f["frame"]["h"].as_u64(), Some(16));
        assert_eq!(f["frame"]["y"].as_u64(), Some(2));
    }

    assert_eq!(
        val["meta"]["image"].as_str(),
        Some(format!("{}.png", bundle.stem).as_str())
    );
    assert_eq!(
        val["meta"]["size"]["w"].as_u64(),
        Some(decoded.width as u64)
    );
    assert_eq!(
        val["meta"]["size"]["h"].as_u64(),
        Some(decoded.height as u64)
    );

    let tags = val["meta"]["frameTags"].as_array().expect("frameTags");
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0]["from"].as_u64(), Some(0));
    assert_eq!(tags[0]["to"].as_u64(), Some(2));
    assert_eq!(tags[0]["direction"].as_str(), Some("forward"));
    assert_eq!(tags[0]["repeat"].as_str(), Some("1"));

    let slices = val["meta"]["slices"].as_array().expect("slices");
    let has_pivot = slices.iter().any(|s| {
        s["keys"]
            .as_array()
            .map(|keys| {
                keys.iter().any(|k| {
                    k["pivot"]["x"].as_u64() == Some(8) && k["pivot"]["y"].as_u64() == Some(16)
                })
            })
            .unwrap_or(false)
    });
    assert!(has_pivot, "expected frame 0 scaled pivot (8, 16) in slices");
}

#[test]
fn ac5_unity_exports_deterministic_meta_yup_rects_and_normalized_pivots() {
    let card = test_card();
    let assets = vec![make_asset(8, 8, 1), make_asset(8, 8, 2)];
    let names = vec!["hero \"a\":b#0".to_string(), "hero#1".to_string()];
    let pivots = vec![Pivot { x: 4, y: 8 }, Pivot { x: 0, y: 0 }];
    let opts = ExportBundleOpts {
        layout: SheetLayout::Grid { columns: 1 },
        scale: 2,
        format: ExportFormat::Unity,
        pivots: Some(&pivots),
        ..Default::default()
    };

    let a = export_bundle(&card, &assets, &names, &opts).expect("unity export a");
    let b = export_bundle(&card, &assets, &names, &opts).expect("unity export b");
    assert_eq!(a.png, b.png);
    assert_eq!(a.files, b.files);

    let meta = a
        .files
        .iter()
        .find(|f| f.name == format!("{}.png.meta", a.stem))
        .expect(".png.meta");

    assert!(meta.content.contains("fileFormatVersion: 2"));
    let guid_line = meta
        .content
        .lines()
        .find(|l| l.starts_with("guid: "))
        .expect("guid line");
    let guid = guid_line.trim_start_matches("guid: ").trim();
    assert_eq!(guid.len(), 32);
    assert!(
        guid.chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "guid must be 32 lowercase hex chars, got {guid}"
    );

    assert!(meta.content.contains("textureType: 8"));
    assert!(meta.content.contains("spriteMode: 2"));
    assert!(meta.content.contains("filterMode: 0"));
    assert!(meta.content.contains("mipmapEnabled: 0"));
    assert!(meta.content.contains("textureCompression: 0"));
    assert!(meta.content.contains("spritePixelsPerUnit: 16"));

    // Top frame Y-up y: 16 with normalized pivot {x: 0.5, y: 0}.
    assert!(meta.content.contains("y: 16"));
    assert!(meta.content.contains("{x: 0.5, y: 0}"));
    // Bottom frame Y-up y: 0 with normalized pivot {x: 0, y: 1}.
    assert!(meta.content.contains("y: 0"));
    assert!(meta.content.contains("{x: 0, y: 1}"));

    // Special-char frame name is safely escaped/quoted.
    assert!(
        meta.content.contains("hero \\\"a\\\":b#0") || meta.content.contains("'hero \"a\":b#0'")
    );
}
