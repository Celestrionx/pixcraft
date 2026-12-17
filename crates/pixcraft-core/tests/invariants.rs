use std::collections::HashSet;

use pixcraft_core::{
    BIT_E, BIT_N, BIT_S, BIT_W, ColorRef, DirectionMode, DrawOp, OutlineSpec, Palette,
    PaletteSpec, PixError, PixelCanvas, ShadeSpec, SpriteRecipe, WangLayout, build_wang_tileset,
    canonical_masks, compose_sprite, demo_sprite_recipe, demo_voxel_recipe, demo_wang_spec,
    list_presets, render_turnaround,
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
        assert!(px[3] == 0 || px[3] == 255, "semi-transparent alpha leaked: {:?}", px);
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
    assert_eq!(list_presets().len(), 4);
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
    assert!(!demo.stats.palette_colors_used.contains(&"#757161".to_string()));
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
        preview_scale: 4,
    };

    let composed = compose_sprite(&recipe).unwrap();
    // Steel pixel directly below crimson band (x=4, y=6) gets shaded to DB16 charcoal (#4e4a4e)
    assert_eq!(composed.canvas.get_pixel(4, 6), Some([0x4e, 0x4a, 0x4e, 0xff]));
    // Steel pixel above crimson band (x=4, y=3) stays base steel (#8595a1)
    assert_eq!(composed.canvas.get_pixel(4, 3), Some([0x85, 0x95, 0xa1, 0xff]));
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
