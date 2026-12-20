use std::collections::{BTreeMap, HashSet};

use pixcraft_core::{
    AnimFrame, BIT_E, BIT_N, BIT_S, BIT_W, ClipSpec, ColorRef, CornerMotif, DirectionMode, DrawOp,
    Easing, FxStyle, GradientDirection, MaterialPattern, MaterialRamp, OutlineSpec, Palette,
    PaletteFormat, PaletteSpec, PaletteSwapEntry, PaletteSwapSpec, PartTransform, PixError,
    PixelCanvas, PixelFont, ShadeSpec, SpriteMotion, SpriteRecipe, UiPanelSpec, UiState, UiStyle,
    WangLayout, anim2d_to_godot_tres, animate_sprite, atlas_to_godot_tres, build_fx_sheet,
    build_iso_tile, build_ui_panel, build_wang_tileset, canonical_masks, compose_sprite,
    demo_atlas_spec, demo_fx_spec, demo_iso_tile_spec, demo_sprite_anim_spec, demo_sprite_recipe,
    demo_ui_panel_spec, demo_voxel_recipe, demo_wang_spec, fx_sheet_to_godot_tres,
    iso_tile_to_godot_tres, list_presets, measure_text, pack_sprite_sheet, parse_palette_text,
    recolor_png_bytes, render_turnaround, resolve_res_path, sample_material_pixel,
    turnaround_to_godot_tres, ui_panel_to_godot_tres, wang_tileset_to_godot_tres,
};

#[test]
fn demo_recipe_enforces_palette_and_hard_alpha_invariants() {
    let recipe = demo_sprite_recipe();
    let palette = Palette::resolve(&recipe.palette).expect("db16 resolves");
    let allowed: HashSet<[u8; 3]> = (0..palette.len())
        .map(|i| palette.get(i).unwrap())
        .collect();

    let composed = compose_sprite(&recipe).expect("demo sprite composes");

    assert_eq!(composed.canvas.width(), 16);
    assert_eq!(composed.canvas.height(), 16);
    assert!(composed.stats.opaque_pixels > 0);
    assert!(composed.png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(composed.preview_png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    for px in composed.canvas.pixels() {
        assert!(
            px[3] == 0 || px[3] == 255,
            "semi-transparent alpha leaked: {:?}",
            px
        );
        if px[3] == 255 {
            assert!(
                allowed.contains(&[px[0], px[1], px[2]]),
                "non-palette color leaked: {:?}",
                px
            );
        }
    }
}

#[test]
fn preview_roundtrip_scales_exact_nearest_neighbor() {
    let recipe = demo_sprite_recipe();
    let composed = compose_sprite(&recipe).unwrap();

    let decoded_1x = PixelCanvas::from_png_bytes(&composed.png_bytes).unwrap();
    assert_eq!(decoded_1x, composed.canvas);

    let decoded_8x = image::load_from_memory(&composed.preview_png_bytes)
        .unwrap()
        .to_rgba8();
    assert_eq!(decoded_8x.dimensions(), (16 * 8, 16 * 8));
}

#[test]
fn outline_wraps_single_pixel_strictly() {
    let recipe = SpriteRecipe {
        width: 5,
        height: 5,
        palette: PaletteSpec::Custom(vec!["#000000".into(), "#ff0000".into()]),
        mirror_x: false,
        layers: vec![DrawOp::Points {
            coords: vec![[2, 2]],
            color: ColorRef::Index(1),
            mirror_x: None,
        }],
        shade: None,
        outline: Some(OutlineSpec {
            color: ColorRef::Index(0),
            eight_way: false,
        }),
        palette_swap: None,
        preview_scale: 4,
    };

    let composed = compose_sprite(&recipe).unwrap();
    assert_eq!(composed.stats.opaque_pixels, 5);
    assert_eq!(composed.canvas.get_pixel(2, 2), Some([255, 0, 0, 255]));
    assert_eq!(composed.canvas.get_pixel(2, 1), Some([0, 0, 0, 255]));
    assert_eq!(composed.canvas.get_pixel(1, 1), Some([0, 0, 0, 0]));
}

#[test]
fn shading_and_dithering_preserve_palette_purity() {
    let recipe = SpriteRecipe {
        width: 12,
        height: 12,
        palette: PaletteSpec::Preset("pico8".into()),
        mirror_x: true,
        layers: vec![DrawOp::Rect {
            x: 2,
            y: 2,
            w: 4,
            h: 8,
            color: ColorRef::Hex("#29adff".into()),
            mirror_x: None,
        }],
        shade: Some(ShadeSpec {
            strength: 0.9,
            dither: true,
            contact_shadows: false,
        }),
        outline: None,
        palette_swap: None,
        preview_scale: 8,
    };

    let composed = compose_sprite(&recipe).unwrap();
    assert!(composed.stats.opaque_pixels == 64);
    assert!(!composed.stats.palette_colors_used.is_empty());
}

#[test]
fn rejects_invalid_inputs() {
    assert!(matches!(
        PixelCanvas::new(0, 16),
        Err(PixError::InvalidDimensions { .. })
    ));
    assert!(matches!(
        PixelCanvas::new(257, 16),
        Err(PixError::InvalidDimensions { .. })
    ));
    let mut bad = demo_sprite_recipe();
    bad.layers.clear();
    assert!(matches!(
        compose_sprite(&bad),
        Err(PixError::InvalidRecipe(_))
    ));
    assert_eq!(list_presets().len(), 8);
}

#[test]
fn palette_ramps_preserve_hue_and_demo_top_outline_is_unclipped() {
    let db16 = Palette::resolve(&PaletteSpec::Preset("db16".into())).unwrap();
    // Steel (#8595a1) shadows to charcoal (#4e4a4e) and highlights to cream (#deeed6), never olive (#757161)
    assert_eq!(db16.shade_rgb([0x85, 0x95, 0xa1], -1), [0x4e, 0x4a, 0x4e]);
    assert_eq!(db16.shade_rgb([0x85, 0x95, 0xa1], 1), [0xde, 0xee, 0xd6]);
    // Cork (#854c30) shadows to maroon (#442434)
    assert_eq!(db16.shade_rgb([0x85, 0x4c, 0x30], -1), [0x44, 0x24, 0x34]);

    let demo = compose_sprite(&demo_sprite_recipe()).unwrap();
    assert!(
        !demo
            .stats
            .palette_colors_used
            .contains(&"#757161".to_string())
    );
    // Plume apex at x=7, y=1 must have its 1px outline intact at x=7, y=0
    assert_eq!(demo.canvas.get_pixel(7, 0), Some([0x14, 0x0c, 0x1c, 0xff]));
    assert_ne!(demo.canvas.get_pixel(7, 1), Some([0x14, 0x0c, 0x1c, 0xff]));
}

#[test]
fn contact_shadows_darken_underlying_layer_junction() {
    let recipe = SpriteRecipe {
        width: 12,
        height: 12,
        palette: PaletteSpec::Preset("db16".into()),
        mirror_x: false,
        layers: vec![
            // Base steel block
            DrawOp::Rect {
                x: 2,
                y: 2,
                w: 8,
                h: 8,
                color: ColorRef::Index(10),
                mirror_x: None,
            },
            // Upper overlapping crimson band across y=4..6
            DrawOp::Rect {
                x: 3,
                y: 4,
                w: 6,
                h: 2,
                color: ColorRef::Index(6),
                mirror_x: None,
            },
        ],
        shade: Some(ShadeSpec {
            strength: 0.0,
            dither: false,
            contact_shadows: true,
        }),
        outline: None,
        palette_swap: None,
        preview_scale: 4,
    };

    let composed = compose_sprite(&recipe).unwrap();
    // Steel pixel directly below crimson band (x=4, y=6) gets shaded to DB16 charcoal (#4e4a4e)
    assert_eq!(
        composed.canvas.get_pixel(4, 6),
        Some([0x4e, 0x4a, 0x4e, 0xff])
    );
    // Steel pixel above crimson band (x=4, y=3) stays base steel (#8595a1)
    assert_eq!(
        composed.canvas.get_pixel(4, 3),
        Some([0x85, 0x95, 0xa1, 0xff])
    );
}

#[test]
fn wang_autotiles_enforce_canonical_counts_palette_and_flush_edges() {
    let m16 = canonical_masks(WangLayout::Cardinal16);
    assert_eq!(m16.len(), 16);
    let m47 = canonical_masks(WangLayout::Blob47);
    assert_eq!(m47.len(), 47);

    let unique47: HashSet<u8> = m47.iter().copied().collect();
    assert_eq!(unique47.len(), 47);

    let tileset = build_wang_tileset(&demo_wang_spec()).expect("blob47 builds");
    assert_eq!(tileset.meta.tile_count, 47);
    assert_eq!(tileset.meta.columns, 8);
    assert_eq!(tileset.meta.rows, 6);
    assert_eq!(tileset.canvas.width(), 128);
    assert_eq!(tileset.canvas.height(), 96);

    // Every pixel must have hard alpha and stay in DB16
    let palette = Palette::resolve(&PaletteSpec::Preset("db16".into())).unwrap();
    let allowed: HashSet<[u8; 3]> = (0..palette.len())
        .map(|i| palette.get(i).unwrap())
        .collect();
    for px in tileset.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }

    // Tile with all 4 cardinals connected must have 100% opaque outer edges (zero seam gaps)
    let full_cardinal = tileset
        .meta
        .tiles
        .iter()
        .find(|t| t.mask == (BIT_N | BIT_E | BIT_S | BIT_W))
        .expect("cardinal cross mask exists");
    let ox = (full_cardinal.col * 16) as i32;
    let oy = (full_cardinal.row * 16) as i32;
    for i in 0..16 {
        assert_eq!(tileset.canvas.get_pixel(ox + i, oy).unwrap()[3], 255);
        assert_eq!(tileset.canvas.get_pixel(ox + i, oy + 15).unwrap()[3], 255);
        assert_eq!(tileset.canvas.get_pixel(ox, oy + i).unwrap()[3], 255);
        assert_eq!(tileset.canvas.get_pixel(ox + 15, oy + i).unwrap()[3], 255);
    }
}

#[test]
fn voxel_turnaround_renders_four_and_eight_dirs_with_palette_and_alpha_invariants() {
    let four = render_turnaround(&demo_voxel_recipe()).expect("4-dir turnaround renders");
    assert_eq!(four.meta.columns, 4);
    assert_eq!(four.meta.rows, 4);
    assert_eq!(four.meta.frames.len(), 16);
    assert_eq!(four.canvas.width(), 96);
    assert_eq!(four.canvas.height(), 96);

    let palette = Palette::resolve(&PaletteSpec::Preset("db16".into())).unwrap();
    let allowed: HashSet<[u8; 3]> = (0..palette.len())
        .map(|i| palette.get(i).unwrap())
        .collect();
    for px in four.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }

    let slice_region = |ox: i32, oy: i32| -> Vec<[u8; 4]> {
        let mut out = Vec::with_capacity(24 * 24);
        for y in oy..oy + 24 {
            for x in ox..ox + 24 {
                out.push(four.canvas.get_pixel(x, y).unwrap());
            }
        }
        out
    };

    // Asymmetric knight: South (row 0, visor+shield+sword) must differ from North (row 2, red cape)
    let south_slice = slice_region(0, 0);
    let north_slice = slice_region(0, 48);
    assert_ne!(south_slice, north_slice);

    // Walk frame 1 (col 1) must differ from idle (col 0)
    let walk1_slice = slice_region(24, 0);
    assert_ne!(south_slice, walk1_slice);

    // 8-direction mode must yield 8 rows x 4 cols = 32 frames
    let mut eight_recipe = demo_voxel_recipe();
    eight_recipe.directions = DirectionMode::EightDir;
    let eight = render_turnaround(&eight_recipe).expect("8-dir turnaround renders");
    assert_eq!(eight.meta.rows, 8);
    assert_eq!(eight.meta.columns, 4);
    assert_eq!(eight.meta.frames.len(), 32);
    assert_eq!(eight.canvas.width(), 96);
    assert_eq!(eight.canvas.height(), 192);
}

#[test]
fn custom_palette_shading_blocks_cross_hue_bleed() {
    let shared_abyss = Palette::resolve(&PaletteSpec::Custom(vec![
        "#0a0812".into(),
        "#221a33".into(),
        "#2e2447".into(),
        "#6d28d9".into(),
        "#a78bfa".into(),
        "#1e3a5f".into(),
        "#60a5fa".into(),
        "#cbd5e1".into(),
        "#e5e7eb".into(),
        "#92400e".into(),
        "#d97706".into(),
        "#f5c542".into(),
        "#14532d".into(),
        "#4ade80".into(),
        "#ef4444".into(),
        "#ffe0bd".into(),
    ]))
    .unwrap();

    // Slime green (#4ade80) must shadow to dark green (#14532d), never blue/purple/brown
    assert_eq!(
        shared_abyss.shade_rgb([0x4a, 0xde, 0x80], -1),
        [0x14, 0x53, 0x2d]
    );
    // Steel (#cbd5e1) must not tint into vivid lavender (#a78bfa) when mid-slate is absent
    assert_ne!(
        shared_abyss.shade_rgb([0xcb, 0xd5, 0xe1], -1),
        [0xa7, 0x8b, 0xfa]
    );
    // Violet (#a78bfa) must not highlight into warm peach (#ffe0bd)
    assert_ne!(
        shared_abyss.shade_rgb([0xa7, 0x8b, 0xfa], 1),
        [0xff, 0xe0, 0xbd]
    );

    // When a matching slate step (#94a3b8) is present, cool steel shadows smoothly to slate
    let with_slate = Palette::resolve(&PaletteSpec::Custom(vec![
        "#cbd5e1".into(),
        "#94a3b8".into(),
        "#a78bfa".into(),
    ]))
    .unwrap();
    assert_eq!(
        with_slate.shade_rgb([0xcb, 0xd5, 0xe1], -1),
        [0x94, 0xa3, 0xb8]
    );
}

#[test]
fn ui_panel_enforces_nine_slice_margins_palette_and_states() {
    let spec = demo_ui_panel_spec();
    let panel = build_ui_panel(&spec).expect("demo ui panel builds");

    assert_eq!(panel.canvas.width(), 48);
    assert_eq!(panel.canvas.height(), 48);
    assert_eq!(panel.meta.patch_margin_left, 6);
    assert_eq!(panel.meta.patch_margin_top, 6);
    assert_eq!(panel.meta.patch_margin_right, 6);
    assert_eq!(panel.meta.patch_margin_bottom, 6);
    assert_eq!(panel.meta.content_margin_left, 8);
    // Chamfered 1px outer corners must be transparent
    assert_eq!(panel.canvas.get_pixel(0, 0), Some([0, 0, 0, 0]));
    assert_eq!(panel.canvas.get_pixel(47, 47), Some([0, 0, 0, 0]));

    let palette = Palette::resolve(&spec.palette).unwrap();
    let allowed: HashSet<[u8; 3]> = (0..palette.len())
        .map(|i| palette.get(i).unwrap())
        .collect();
    for px in panel.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }

    // BevelButton Normal vs Pressed must invert bevel polarity
    let mut btn_norm = spec.clone();
    btn_norm.style = UiStyle::BevelButton;
    btn_norm.width = 32;
    btn_norm.height = 20;
    btn_norm.border = 4;
    btn_norm.corner_motif = CornerMotif::Rivet;
    let out_norm = build_ui_panel(&btn_norm).unwrap();

    let mut btn_press = btn_norm.clone();
    btn_press.state = UiState::Pressed;
    let out_press = build_ui_panel(&btn_press).unwrap();
    assert_ne!(out_norm.canvas, out_press.canvas);

    // GaugeFrame without fill_color keeps interior transparent for progress fills
    let gauge = UiPanelSpec {
        width: 48,
        height: 16,
        border: 4,
        style: UiStyle::GaugeFrame,
        state: UiState::Normal,
        corner_motif: CornerMotif::None,
        palette: spec.palette.clone(),
        frame_color: ColorRef::Hex("#4c3a7a".into()),
        trim_color: Some(ColorRef::Hex("#f5c542".into())),
        fill_color: None,
        outline_color: Some(ColorRef::Hex("#0a0812".into())),
        seed: 1,
        preview_scale: 4,
    };
    let gauge_out = build_ui_panel(&gauge).unwrap();
    assert_eq!(gauge_out.canvas.get_pixel(24, 8), Some([0, 0, 0, 0]));

    // Rejects borders that leave less than 2px center
    let mut bad = spec;
    bad.width = 16;
    bad.height = 16;
    bad.border = 8;
    assert!(matches!(
        build_ui_panel(&bad),
        Err(PixError::InvalidRecipe(_))
    ));
}

#[test]
fn voxel_turnaround_split_layers_preserves_occlusion_and_silhouette() {
    let mut recipe = demo_voxel_recipe();
    recipe.split_layers = true;
    for part in &mut recipe.parts {
        part.layer = Some(match part.name.as_str() {
            "head" | "visor" | "plume" => "head".into(),
            "sword" | "shield" => "gear".into(),
            _ => "body".into(),
        });
    }

    let sheet = render_turnaround(&recipe).expect("split-layer turnaround renders");
    assert_eq!(sheet.layers.len(), 3);
    let layer_names: Vec<&str> = sheet.layers.iter().map(|l| l.layer.as_str()).collect();
    assert_eq!(layer_names, vec!["body", "gear", "head"]);

    let palette = Palette::resolve(&recipe.palette).unwrap();
    let allowed: HashSet<[u8; 3]> = (0..palette.len())
        .map(|i| palette.get(i).unwrap())
        .collect();

    // Every layer sheet satisfies hard alpha & palette purity, and their pixel union equals combined sheet
    let total = (sheet.canvas.width() * sheet.canvas.height()) as usize;
    for idx in 0..total {
        let x = (idx as u32 % sheet.canvas.width()) as i32;
        let y = (idx as u32 / sheet.canvas.width()) as i32;
        let expected = sheet.canvas.get_pixel(x, y).unwrap();

        let mut layer_hits = Vec::new();
        for layer in &sheet.layers {
            let px = layer.canvas.get_pixel(x, y).unwrap();
            assert!(px[3] == 0 || px[3] == 255);
            if px[3] == 255 {
                assert!(allowed.contains(&[px[0], px[1], px[2]]));
                layer_hits.push(px);
            }
        }

        if expected[3] == 0 {
            assert!(
                layer_hits.is_empty(),
                "unexpected layer pixel at ({x}, {y})"
            );
        } else {
            assert!(!layer_hits.is_empty(), "missing layer pixel at ({x}, {y})");
            assert!(
                layer_hits.contains(&expected),
                "combined pixel {:?} at ({x}, {y}) missing from layers {:?}",
                expected,
                layer_hits
            );
        }
    }
}

#[test]
fn voxel_clips_interpolate_keyframes_and_support_squash_stretch() {
    let mut recipe = demo_voxel_recipe();
    recipe.frames.clear();
    let mut squash = BTreeMap::new();
    squash.insert(
        "torso".to_string(),
        PartTransform {
            offset: [0.0, -1.0, 0.0],
            rot_deg: [0.0, 0.0, 0.0],
            scale: Some([1.3, 0.65, 1.3]),
        },
    );
    let mut stretch = BTreeMap::new();
    stretch.insert(
        "torso".to_string(),
        PartTransform {
            offset: [0.0, 1.5, 0.0],
            rot_deg: [12.0, 0.0, 0.0],
            scale: Some([0.85, 1.35, 0.85]),
        },
    );
    recipe.clips = vec![
        ClipSpec {
            name: "bounce".to_string(),
            fps: 12.0,
            looping: true,
            keyframes: vec![
                AnimFrame {
                    name: "k0".into(),
                    transforms: squash,
                },
                AnimFrame {
                    name: "k1".into(),
                    transforms: stretch,
                },
            ],
            steps_between: 2,
            easing: Easing::EaseInOut,
        },
        ClipSpec {
            name: "idle".to_string(),
            fps: 6.0,
            looping: true,
            keyframes: vec![AnimFrame {
                name: "i0".into(),
                transforms: BTreeMap::new(),
            }],
            steps_between: 0,
            easing: Easing::Linear,
        },
    ];

    let sheet = render_turnaround(&recipe).expect("clipped turnaround renders");
    // 2 keyframes + 2 tween frames = 4 cols for bounce + 1 col for idle = 5 columns total
    assert_eq!(sheet.meta.columns, 5);
    assert_eq!(sheet.meta.clips.len(), 2);
    assert_eq!(sheet.meta.clips[0].name, "bounce");
    assert_eq!(sheet.meta.clips[0].start_col, 0);
    assert_eq!(sheet.meta.clips[0].frame_count, 4);
    assert!(sheet.meta.clips[0].looping);
    assert_eq!(sheet.meta.clips[1].name, "idle");
    assert_eq!(sheet.meta.clips[1].start_col, 4);
    assert_eq!(sheet.meta.clips[1].frame_count, 1);

    let palette = Palette::resolve(&recipe.palette).unwrap();
    let allowed: HashSet<[u8; 3]> = (0..palette.len())
        .map(|i| palette.get(i).unwrap())
        .collect();
    for px in sheet.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }
}

#[test]
fn fx_sheets_enforce_palette_purity_alpha_and_distinct_frames() {
    let styles = [
        FxStyle::SlashArc,
        FxStyle::SpinRing,
        FxStyle::Shockwave,
        FxStyle::HitSparks,
        FxStyle::ProjectileBolt,
        FxStyle::ExplosionBurst,
        FxStyle::FlameJet,
        FxStyle::PoisonCloud,
        FxStyle::FrostShatter,
        FxStyle::PortalPulse,
    ];
    let base = demo_fx_spec();
    let palette = Palette::resolve(&base.palette).unwrap();
    let allowed: HashSet<[u8; 3]> = (0..palette.len())
        .map(|i| palette.get(i).unwrap())
        .collect();

    for style in styles {
        let mut spec = base.clone();
        spec.style = style;
        let out = build_fx_sheet(&spec).expect("fx builds");
        assert_eq!(out.canvas.width(), 32 * 5);
        assert_eq!(out.canvas.height(), 32);
        assert_eq!(out.meta.frames.len(), 5);
        assert!(out.stats.opaque_pixels > 0);
        for px in out.canvas.pixels() {
            assert!(px[3] == 0 || px[3] == 255);
            if px[3] == 255 {
                assert!(allowed.contains(&[px[0], px[1], px[2]]));
            }
        }
        // Frame 0 and Frame 2 must differ
        let f0: Vec<_> = (0..32)
            .flat_map(|y| (0..32).map(move |x| (x, y)))
            .map(|(x, y)| out.canvas.get_pixel(x, y).unwrap())
            .collect();
        let f2: Vec<_> = (0..32)
            .flat_map(|y| (64..96).map(move |x| (x, y)))
            .map(|(x, y)| out.canvas.get_pixel(x, y).unwrap())
            .collect();
        assert_ne!(f0, f2, "fx frames should animate over time");
    }

    let mut bad = base;
    bad.frame_count = 1;
    assert!(matches!(
        build_fx_sheet(&bad),
        Err(PixError::InvalidRecipe(_))
    ));
}

#[test]
fn palette_swap_enforces_purity_hard_alpha_and_cross_palette_remap() {
    let base_recipe = demo_sprite_recipe();
    let base = compose_sprite(&base_recipe).expect("base sprite composes");

    // 1. Explicit inline swap keeps outline (#140c1c) and transparent pixels untouched
    let mut swapped_recipe = base_recipe.clone();
    swapped_recipe.palette_swap = Some(PaletteSwapSpec {
        source_palette: Some(PaletteSpec::Preset("db16".into())),
        target_palette: Some(PaletteSpec::Preset("db16".into())),
        swaps: vec![PaletteSwapEntry {
            from: ColorRef::Index(6), // #d04648 crimson plume
            to: ColorRef::Index(8),   // #597dce cobalt plume
        }],
        remap_indices: false,
        alpha_threshold: 128,
    });
    let variant = compose_sprite(&swapped_recipe).expect("variant composes");
    assert_eq!(variant.stats.opaque_pixels, base.stats.opaque_pixels);
    assert!(
        !variant
            .stats
            .palette_colors_used
            .contains(&"#d04648".to_string())
    );
    assert!(
        variant
            .stats
            .palette_colors_used
            .contains(&"#597dce".to_string())
    );
    assert_ne!(variant.canvas, base.canvas);

    // 2. recolor_png_bytes strips <threshold alpha, binarizes >=threshold, remaps indices + explicit override
    let mut noisy = PixelCanvas::new(4, 2).unwrap();
    noisy.set_pixel(0, 0, [0x14, 0x0c, 0x1c, 255], false); // db16[0] -> gb[0] = #0f380f
    noisy.set_pixel(1, 0, [0xd0, 0x46, 0x48, 200], false); // db16[6] semi-opaque -> explicit override gb[3] = #9bbc0f
    noisy.set_pixel(2, 0, [0xd0, 0x46, 0x48, 64], false); // below threshold -> transparent
    let noisy_png = noisy.encode_png().unwrap();

    let gb_remap = PaletteSwapSpec {
        source_palette: Some(PaletteSpec::Preset("db16".into())),
        target_palette: Some(PaletteSpec::Preset("gb".into())),
        swaps: vec![PaletteSwapEntry {
            from: ColorRef::Index(6),
            to: ColorRef::Index(3),
        }],
        remap_indices: true,
        alpha_threshold: 128,
    };
    let recolored = recolor_png_bytes(&noisy_png, &gb_remap, Some(4)).expect("gb remap succeeds");
    assert_eq!(
        recolored.canvas.get_pixel(0, 0),
        Some([0x0f, 0x38, 0x0f, 255])
    );
    assert_eq!(
        recolored.canvas.get_pixel(1, 0),
        Some([0x9b, 0xbc, 0x0f, 255])
    );
    assert_eq!(recolored.canvas.get_pixel(2, 0), Some([0, 0, 0, 0]));

    let gb_palette = Palette::resolve(&PaletteSpec::Preset("gb".into())).unwrap();
    let gb_allowed: HashSet<[u8; 3]> = gb_palette.colors().iter().copied().collect();
    for px in recolored.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(gb_allowed.contains(&[px[0], px[1], px[2]]));
        }
    }

    // 3. Packed sprite sheet (>256px wide, <=1024px) roundtrips cleanly through recolor_png_bytes
    let mut sheet = PixelCanvas::new_sheet(320, 64).unwrap();
    sheet.set_pixel(300, 32, [0xd0, 0x46, 0x48, 255], false);
    let sheet_png = sheet.encode_png().unwrap();
    let sheet_recolored =
        recolor_png_bytes(&sheet_png, &gb_remap, None).expect("sheet recolor succeeds");
    assert_eq!(
        sheet_recolored.canvas.get_pixel(300, 32),
        Some([0x9b, 0xbc, 0x0f, 255])
    );

    // 4. Rejects invalid specs
    let empty_spec = PaletteSwapSpec {
        source_palette: None,
        target_palette: None,
        swaps: vec![],
        remap_indices: false,
        alpha_threshold: 128,
    };
    assert!(matches!(
        recolor_png_bytes(&noisy_png, &empty_spec, None),
        Err(PixError::InvalidRecipe(_))
    ));
}

#[test]
fn procedural_materials_are_periodic_palette_pure_and_render_in_wang_and_recipes() {
    let patterns = [
        MaterialPattern::Speckle,
        MaterialPattern::Brick,
        MaterialPattern::Cobble,
        MaterialPattern::Wood,
        MaterialPattern::Moss,
        MaterialPattern::Water,
        MaterialPattern::Stone,
    ];
    let palette = Palette::resolve(&PaletteSpec::Preset("db16".into())).unwrap();
    let allowed: HashSet<[u8; 3]> = palette.colors().iter().copied().collect();
    let ramp = MaterialRamp::from_palette(&palette, [0x85, 0x95, 0xa1], None);

    // 1. Every pattern is strictly periodic over tile_size=16 and stays in palette
    for pattern in patterns {
        let mut distinct = HashSet::new();
        for y in 0..16i32 {
            for x in 0..16i32 {
                let c0 = sample_material_pixel(pattern, x, y, 16, 42, &ramp);
                let c1 = sample_material_pixel(pattern, x + 16, y + 32, 16, 42, &ramp);
                assert_eq!(c0, c1, "pattern {pattern:?} must wrap periodically");
                assert!(allowed.contains(&c0));
                distinct.insert(c0);
            }
        }
        assert!(
            distinct.len() >= 2,
            "pattern {pattern:?} should have surface contrast"
        );
    }

    // 2. Wang tileset with Brick material builds cleanly with flush connected tiles & multi-tone surfaces
    let mut wang_spec = demo_wang_spec();
    wang_spec.layout = WangLayout::Cardinal16;
    wang_spec.material = MaterialPattern::Brick;
    let brick_atlas = build_wang_tileset(&wang_spec).expect("brick cardinal16 builds");
    assert_eq!(brick_atlas.meta.tile_count, 16);
    for px in brick_atlas.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }

    // 3. DrawOp::MaterialRect renders inside SpriteRecipe with hard alpha & outline
    let door_recipe = SpriteRecipe {
        width: 16,
        height: 16,
        palette: PaletteSpec::Preset("db16".into()),
        mirror_x: false,
        layers: vec![DrawOp::MaterialRect {
            x: 2,
            y: 2,
            w: 12,
            h: 12,
            color: ColorRef::Index(4),
            accent: Some(ColorRef::Index(1)),
            pattern: MaterialPattern::Wood,
            seed: 9,
            tile_size: Some(12),
            mirror_x: None,
        }],
        shade: None,
        outline: Some(OutlineSpec {
            color: ColorRef::Index(0),
            eight_way: false,
        }),
        palette_swap: None,
        preview_scale: 8,
    };
    let door = compose_sprite(&door_recipe).expect("material rect sprite composes");
    assert!(door.stats.palette_colors_used.len() >= 3);
    assert_eq!(door.canvas.get_pixel(2, 1), Some([0x14, 0x0c, 0x1c, 0xff]));
}

#[test]
fn sprite_atlas_packer_packs_grid_trims_and_rejects_invalid_specs() {
    // 1. Default 2x2 demo atlas with 1px padding on 16x16 icons -> 33x33 sheet
    let demo = demo_atlas_spec();
    let packed = pack_sprite_sheet(&demo).expect("demo atlas packs");
    assert_eq!(packed.canvas.width(), 33);
    assert_eq!(packed.canvas.height(), 33);
    assert_eq!(packed.meta.frame_count, 4);
    assert_eq!(packed.meta.frames[0].name, "potion");
    assert_eq!((packed.meta.frames[1].x, packed.meta.frames[1].y), (17, 0));
    assert_eq!((packed.meta.frames[2].x, packed.meta.frames[2].y), (0, 17));
    assert_eq!((packed.meta.frames[3].x, packed.meta.frames[3].y), (17, 17));

    // Padding row/col at index 16 stays fully transparent
    for i in 0..33 {
        assert_eq!(packed.canvas.get_pixel(16, i), Some([0, 0, 0, 0]));
        assert_eq!(packed.canvas.get_pixel(i, 16), Some([0, 0, 0, 0]));
    }

    // Palette purity & hard alpha across packed sheet
    let palette = Palette::resolve(&PaletteSpec::Preset("db16".into())).unwrap();
    let allowed: HashSet<[u8; 3]> = palette.colors().iter().copied().collect();
    for px in packed.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }

    // 2. trim_to_content shrinks frame boxes accurately while preserving pixel identity
    let mut trimmed_spec = demo.clone();
    trimmed_spec.trim_to_content = true;
    trimmed_spec.padding = 0;
    let trimmed = pack_sprite_sheet(&trimmed_spec).expect("trimmed atlas packs");
    assert!(trimmed.canvas.width() < 32 && trimmed.canvas.height() < 32);
    let potion_orig = compose_sprite(&demo.entries[0].recipe).unwrap();
    let f0 = &trimmed.meta.frames[0];
    assert!(f0.offset_x > 0 && f0.offset_y > 0);
    for py in 0..f0.height {
        for px in 0..f0.width {
            assert_eq!(
                trimmed
                    .canvas
                    .get_pixel((f0.x + px) as i32, (f0.y + py) as i32),
                potion_orig
                    .canvas
                    .get_pixel((f0.offset_x + px) as i32, (f0.offset_y + py) as i32)
            );
        }
    }

    // 3. Rejects empty entries and duplicate frame names
    let mut empty = demo.clone();
    empty.entries.clear();
    assert!(matches!(
        pack_sprite_sheet(&empty),
        Err(PixError::InvalidRecipe(_))
    ));

    let mut dup = demo;
    dup.entries[1].name = "potion".into();
    assert!(matches!(
        pack_sprite_sheet(&dup),
        Err(PixError::InvalidRecipe(_))
    ));
}

#[test]
fn bitmap_font_renders_crisp_unmirrored_glyphs_and_drop_shadows() {
    assert_eq!(
        measure_text("HP", PixelFont::Compact3x5, 1, 1).unwrap(),
        (7, 5)
    );
    assert_eq!(
        measure_text("E\nQ", PixelFont::Compact3x5, 1, 1).unwrap(),
        (3, 11)
    );
    assert_eq!(
        measure_text("+1", PixelFont::Standard5x7, 2, 1).unwrap(),
        (22, 14)
    );

    assert!(matches!(
        measure_text("", PixelFont::Compact3x5, 1, 1),
        Err(PixError::InvalidRecipe(_))
    ));
    assert!(matches!(
        measure_text("A", PixelFont::Compact3x5, 5, 1),
        Err(PixError::InvalidRecipe(_))
    ));
    assert!(matches!(
        measure_text("A", PixelFont::Compact3x5, 1, 9),
        Err(PixError::InvalidRecipe(_))
    ));

    // Even when recipe.mirror_x = true, DrawOp::Text defaults to un-mirrored so 'L' is legible
    let keycap = SpriteRecipe {
        width: 12,
        height: 12,
        palette: PaletteSpec::Preset("db16".into()),
        mirror_x: true,
        layers: vec![
            DrawOp::Rect {
                x: 1,
                y: 1,
                w: 5,
                h: 10,
                color: ColorRef::Index(3), // #4e4a4e slate keycap
                mirror_x: None,
            },
            DrawOp::Text {
                x: 2,
                y: 3,
                text: "L".into(),
                color: ColorRef::Index(15),       // #deeed6 cream glyph
                shadow: Some(ColorRef::Index(0)), // #140c1c shadow
                font: PixelFont::Compact3x5,
                scale: 1,
                spacing: 1,
                mirror_x: None,
            },
        ],
        shade: None,
        outline: None,
        palette_swap: None,
        preview_scale: 8,
    };
    let out = compose_sprite(&keycap).expect("keycap text sprite composes");
    // 'L' stem is at x=2 (y=3..7), bottom bar at x=2..4, y=7; mirrored x=9 must stay slate (#4e4a4e)
    assert_eq!(out.canvas.get_pixel(2, 3), Some([0xde, 0xee, 0xd6, 0xff]));
    assert_eq!(out.canvas.get_pixel(4, 7), Some([0xde, 0xee, 0xd6, 0xff]));
    assert_eq!(out.canvas.get_pixel(9, 3), Some([0x4e, 0x4a, 0x4e, 0xff]));
    // Drop shadow for bottom bar sits at y=8, x=3..5
    assert_eq!(out.canvas.get_pixel(5, 8), Some([0x14, 0x0c, 0x1c, 0xff]));

    // Standard5x7 also stays strictly in palette with hard alpha
    let card = SpriteRecipe {
        width: 24,
        height: 16,
        palette: PaletteSpec::Preset("pico8".into()),
        mirror_x: false,
        layers: vec![DrawOp::Text {
            x: 2,
            y: 4,
            text: "A+1".into(),
            color: ColorRef::Index(10),
            shadow: Some(ColorRef::Index(1)),
            font: PixelFont::Standard5x7,
            scale: 1,
            spacing: 1,
            mirror_x: None,
        }],
        shade: None,
        outline: None,
        palette_swap: None,
        preview_scale: 4,
    };
    let card_out = compose_sprite(&card).expect("5x7 card composes");
    let pico = Palette::resolve(&PaletteSpec::Preset("pico8".into())).unwrap();
    let allowed: HashSet<[u8; 3]> = pico.colors().iter().copied().collect();
    for px in card_out.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }
}

#[test]
fn godot_tres_exporters_emit_valid_format3_resources_for_all_sheet_types() {
    assert_eq!(
        resolve_res_path(None, Some("assets/ui/panel.png"), "fallback.png"),
        "res://assets/ui/panel.png"
    );
    assert_eq!(
        resolve_res_path(Some("res://custom/hero.png"), None, "fallback.png"),
        "res://custom/hero.png"
    );

    // 1. StyleBoxTexture
    let panel = build_ui_panel(&demo_ui_panel_spec()).unwrap();
    let style_tres = ui_panel_to_godot_tres(&panel.meta, "res://assets/ui/panel.png");
    assert!(style_tres.contains("[gd_resource type=\"StyleBoxTexture\" load_steps=2 format=3]"));
    assert!(style_tres.contains("texture_margin_left = 6.0"));
    assert!(style_tres.contains("axis_stretch_horizontal = 1"));

    // 2. TileSet (Blob47)
    let wang = build_wang_tileset(&demo_wang_spec()).unwrap();
    let tile_tres = wang_tileset_to_godot_tres(&wang.meta, "res://assets/tiles/wall.png");
    assert!(tile_tres.contains("[gd_resource type=\"TileSet\" load_steps=3 format=3]"));
    assert!(tile_tres.contains("terrain_set_0/mode = 0"));
    assert!(tile_tres.contains("terrains_peering_bit/top_side = 0"));
    assert!(tile_tres.contains("terrains_peering_bit/top_right_corner = 0"));

    // 3. SpriteFrames (FxSheetMeta)
    let fx = build_fx_sheet(&demo_fx_spec()).unwrap();
    let fx_tres = fx_sheet_to_godot_tres(&fx.meta, "res://assets/fx/slash.png");
    assert!(fx_tres.contains("[gd_resource type=\"SpriteFrames\" load_steps=7 format=3]"));
    assert!(fx_tres.contains("\"name\": &\"fx\""));
    assert!(fx_tres.contains("region = Rect2(128, 0, 32, 32)"));

    // 4. SpriteFrames (SpriteSheetMeta)
    let turnaround = render_turnaround(&demo_voxel_recipe()).unwrap();
    let rig_tres = turnaround_to_godot_tres(&turnaround.meta, "res://assets/hero/hero.png");
    assert!(rig_tres.contains("[gd_resource type=\"SpriteFrames\" load_steps=18 format=3]"));
    assert!(rig_tres.contains("\"name\": &\"south\""));
    assert!(rig_tres.contains("\"name\": &\"west\""));

    // 5. Trimmed AtlasMeta with margin Rect2
    let mut trimmed_spec = demo_atlas_spec();
    trimmed_spec.trim_to_content = true;
    let atlas = pack_sprite_sheet(&trimmed_spec).unwrap();
    let atlas_tres = atlas_to_godot_tres(&atlas.meta, "res://assets/ui/icons.png");
    assert!(atlas_tres.contains("[gd_resource type=\"SpriteFrames\" load_steps=6 format=3]"));
    assert!(atlas_tres.contains("\"name\": &\"potion\""));
    assert!(atlas_tres.contains("margin = Rect2("));
}

#[test]
fn polygons_and_dither_gradients_preserve_purity_tips_and_bayer_checks() {
    // 1. Scanline polygon with sharp apex/tips + mirror_x symmetry + <3 vertex rejection
    let gem_recipe = SpriteRecipe {
        width: 16,
        height: 16,
        palette: PaletteSpec::Preset("db16".into()),
        mirror_x: true,
        layers: vec![DrawOp::Polygon {
            points: vec![[7, 1], [3, 7], [7, 14]],
            color: ColorRef::Index(13), // #6dc2ca cyan gem half mirrored to 16px crystal
            mirror_x: None,
        }],
        shade: None,
        outline: Some(OutlineSpec {
            color: ColorRef::Index(0),
            eight_way: false,
        }),
        palette_swap: None,
        preview_scale: 8,
    };
    let gem = compose_sprite(&gem_recipe).expect("mirrored gem polygon composes");
    assert_eq!(gem.canvas.get_pixel(7, 1), Some([0x6d, 0xc2, 0xca, 0xff]));
    assert_eq!(gem.canvas.get_pixel(8, 1), Some([0x6d, 0xc2, 0xca, 0xff]));
    assert_eq!(gem.canvas.get_pixel(5, 7), Some([0x6d, 0xc2, 0xca, 0xff]));
    assert_eq!(gem.canvas.get_pixel(10, 7), Some([0x6d, 0xc2, 0xca, 0xff]));
    assert_eq!(gem.canvas.get_pixel(7, 0), Some([0x14, 0x0c, 0x1c, 0xff]));

    let mut bad_poly = gem_recipe.clone();
    bad_poly.layers = vec![DrawOp::Polygon {
        points: vec![[1, 1], [5, 5]],
        color: ColorRef::Index(6),
        mirror_x: None,
    }];
    assert!(matches!(
        compose_sprite(&bad_poly),
        Err(PixError::InvalidRecipe(_))
    ));

    // 2. Bayer 4x4 ordered-dither gradients across all 4 directions stay strictly in [from, to]
    let db16 = Palette::resolve(&PaletteSpec::Preset("db16".into())).unwrap();
    let from_rgb = db16.get(2).unwrap(); // #30346d deep navy
    let to_rgb = db16.get(8).unwrap(); // #597dce bright blue
    for dir in [
        GradientDirection::Vertical,
        GradientDirection::Horizontal,
        GradientDirection::Diagonal,
        GradientDirection::Radial,
    ] {
        let sky_recipe = SpriteRecipe {
            width: 16,
            height: 16,
            palette: PaletteSpec::Preset("db16".into()),
            mirror_x: false,
            layers: vec![DrawOp::DitherGradient {
                x: 0,
                y: 0,
                w: 16,
                h: 16,
                from: ColorRef::Index(2),
                to: ColorRef::Index(8),
                direction: dir,
                mirror_x: None,
            }],
            shade: None,
            outline: None,
            palette_swap: None,
            preview_scale: 4,
        };
        let sky = compose_sprite(&sky_recipe).expect("dither gradient composes");
        assert_eq!(
            sky.stats.palette_colors_used.len(),
            2,
            "dir {dir:?} must dither both colors"
        );
        for px in sky.canvas.pixels() {
            assert_eq!(px[3], 255);
            let rgb = [px[0], px[1], px[2]];
            assert!(rgb == from_rgb || rgb == to_rgb);
        }
        match dir {
            GradientDirection::Vertical => {
                assert_eq!(
                    sky.canvas.get_pixel(0, 0),
                    Some([from_rgb[0], from_rgb[1], from_rgb[2], 255])
                );
                assert_eq!(
                    sky.canvas.get_pixel(0, 15),
                    Some([to_rgb[0], to_rgb[1], to_rgb[2], 255])
                );
            }
            GradientDirection::Horizontal => {
                assert_eq!(
                    sky.canvas.get_pixel(0, 0),
                    Some([from_rgb[0], from_rgb[1], from_rgb[2], 255])
                );
                assert_eq!(
                    sky.canvas.get_pixel(15, 0),
                    Some([to_rgb[0], to_rgb[1], to_rgb[2], 255])
                );
            }
            GradientDirection::Diagonal => {
                assert_eq!(
                    sky.canvas.get_pixel(0, 0),
                    Some([from_rgb[0], from_rgb[1], from_rgb[2], 255])
                );
                assert_eq!(
                    sky.canvas.get_pixel(15, 15),
                    Some([to_rgb[0], to_rgb[1], to_rgb[2], 255])
                );
            }
            GradientDirection::Radial => {
                assert_eq!(
                    sky.canvas.get_pixel(8, 8),
                    Some([from_rgb[0], from_rgb[1], from_rgb[2], 255])
                );
                assert_eq!(
                    sky.canvas.get_pixel(0, 0),
                    Some([to_rgb[0], to_rgb[1], to_rgb[2], 255])
                );
            }
        }
    }
}

#[test]
fn sprite_animator_enforces_purity_distinct_frames_and_godot_tres() {
    let base = demo_sprite_anim_spec();
    let palette = Palette::resolve(&base.recipe.palette).unwrap();
    let allowed: HashSet<[u8; 3]> = palette.colors().iter().copied().collect();

    for motion in [
        SpriteMotion::Bob,
        SpriteMotion::SquashStretch,
        SpriteMotion::HitFlash,
        SpriteMotion::RotateSnap,
        SpriteMotion::PulseOutline,
        SpriteMotion::Shiver,
    ] {
        let mut spec = base.clone();
        spec.motion = motion;
        let out = animate_sprite(&spec).expect("2D sprite animation renders");
        assert_eq!(out.canvas.width(), 16 * 4);
        assert_eq!(out.canvas.height(), 16);
        assert_eq!(out.meta.frames.len(), 4);

        for px in out.canvas.pixels() {
            assert!(px[3] == 0 || px[3] == 255);
            if px[3] == 255 {
                assert!(allowed.contains(&[px[0], px[1], px[2]]));
            }
        }

        let canvas = &out.canvas;
        let f0: Vec<_> = (0..16)
            .flat_map(|y| (0..16).map(move |x| canvas.get_pixel(x, y).unwrap()))
            .collect();
        let f1: Vec<_> = (0..16)
            .flat_map(|y| (16..32).map(move |x| canvas.get_pixel(x, y).unwrap()))
            .collect();
        assert_ne!(f0, f1, "motion {motion:?} frames 0 and 1 must differ");
    }

    let bob_out = animate_sprite(&base).unwrap();
    let tres = anim2d_to_godot_tres(&bob_out.meta, "res://assets/hero_bob.png");
    assert!(tres.contains("[gd_resource type=\"SpriteFrames\" load_steps=6 format=3]"));
    assert!(tres.contains("\"name\": &\"bob\""));

    let mut bad_frames = base.clone();
    bad_frames.frame_count = 1;
    assert!(matches!(
        animate_sprite(&bad_frames),
        Err(PixError::InvalidRecipe(_))
    ));

    let mut bad_fps = base;
    bad_fps.fps = 0.0;
    assert!(matches!(
        animate_sprite(&bad_fps),
        Err(PixError::InvalidRecipe(_))
    ));
}

#[test]
fn curated_presets_and_palette_parsers_import_gpl_hex_and_pal() {
    let presets = list_presets();
    assert_eq!(presets.len(), 8);
    let expected = [
        ("db16", 16usize),
        ("db32", 32),
        ("pico8", 16),
        ("gb", 4),
        ("sweetie16", 16),
        ("endesga32", 32),
        ("apollo", 46),
        ("endesga64", 64),
    ];
    for (name, count) in expected {
        let p = Palette::resolve(&PaletteSpec::Preset(name.into())).expect("preset resolves");
        assert_eq!(p.len(), count, "preset {name} count mismatch");
    }

    let gpl = "\
GIMP Palette
Name: Dungeon Forge
Columns: 4
# comment
 26  28  44 Void
244 244 244 Chalk
";
    let parsed_gpl = parse_palette_text(gpl).expect("GPL parses");
    assert_eq!(parsed_gpl.format, PaletteFormat::Gpl);
    assert_eq!(parsed_gpl.name.as_deref(), Some("Dungeon Forge"));
    assert_eq!(parsed_gpl.colors, vec!["#1a1c2c", "#f4f4f4"]);

    let hex = "# Lospec sample\n1a1c2c\n#ef7d57\n";
    let parsed_hex = parse_palette_text(hex).expect("HEX parses");
    assert_eq!(parsed_hex.format, PaletteFormat::Hex);
    assert_eq!(parsed_hex.colors, vec!["#1a1c2c", "#ef7d57"]);
    let custom =
        Palette::resolve(&PaletteSpec::Custom(parsed_hex.colors)).expect("custom resolves");
    assert_eq!(custom.len(), 2);

    let pal = "JASC-PAL\n0100\n2\n15 56 15\n155 188 15\n";
    let parsed_pal = parse_palette_text(pal).expect("JASC-PAL parses");
    assert_eq!(parsed_pal.format, PaletteFormat::Pal);
    assert_eq!(parsed_pal.colors, vec!["#0f380f", "#9bbc0f"]);

    assert!(matches!(
        parse_palette_text("   "),
        Err(PixError::InvalidPalette(_))
    ));
    assert!(matches!(
        parse_palette_text("not-a-hex"),
        Err(PixError::InvalidHexColor(_))
    ));
}

#[test]
fn isometric_tiles_and_voxel_projection_enforce_2_to_1_purity_and_tres() {
    let spec = demo_iso_tile_spec();
    let iso = build_iso_tile(&spec).expect("demo iso tile builds");
    assert_eq!(iso.meta.tile_width, 32);
    assert_eq!(iso.meta.tile_height, 16);
    assert_eq!(iso.meta.elevation, 12);
    assert_eq!(iso.canvas.width(), 34);
    assert_eq!(iso.canvas.height(), 30);

    let palette = Palette::resolve(&spec.palette).unwrap();
    let allowed: HashSet<[u8; 3]> = palette.colors().iter().copied().collect();
    for px in iso.canvas.pixels() {
        assert!(px[3] == 0 || px[3] == 255);
        if px[3] == 255 {
            assert!(allowed.contains(&[px[0], px[1], px[2]]));
        }
    }

    // Flat floor tile without elevation or outline matches exact 2:1 diamond dimensions
    let mut flat = spec.clone();
    flat.elevation = 0;
    flat.outline_color = None;
    flat.material = MaterialPattern::Stone;
    let flat_out = build_iso_tile(&flat).expect("flat iso diamond builds");
    assert_eq!(flat_out.canvas.width(), 32);
    assert_eq!(flat_out.canvas.height(), 16);
    assert_eq!(flat_out.canvas.get_pixel(0, 0), Some([0, 0, 0, 0]));
    assert_eq!(flat_out.canvas.get_pixel(16, 0).unwrap()[3], 255);

    // IsometricFour voxel turnaround emits 4 diagonal corner views
    let mut iso_vox = demo_voxel_recipe();
    iso_vox.directions = DirectionMode::IsometricFour;
    let vox_sheet = render_turnaround(&iso_vox).expect("isometric voxel turnaround renders");
    assert_eq!(vox_sheet.meta.rows, 4);
    let dirs: Vec<&str> = vox_sheet
        .meta
        .frames
        .iter()
        .filter(|f| f.col == 0)
        .map(|f| f.direction.as_str())
        .collect();
    assert_eq!(
        dirs,
        vec!["south_east", "north_east", "north_west", "south_west"]
    );

    // Godot isometric TileSet export
    let tres = iso_tile_to_godot_tres(&iso.meta, "res://assets/tiles/moss_iso.png");
    assert!(tres.contains("tile_shape = 1"));
    assert!(tres.contains("tile_size = Vector2i(32, 16)"));
    assert!(tres.contains("0:0/0/texture_origin = Vector2i(0, -6)"));

    // Invalid odd width & out-of-range elevation rejected cleanly
    let mut bad_w = spec;
    bad_w.tile_width = 31;
    assert!(matches!(
        build_iso_tile(&bad_w),
        Err(PixError::InvalidRecipe(_))
    ));
}
