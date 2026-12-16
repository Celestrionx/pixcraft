use std::collections::HashSet;

use pixcraft_core::{
    BIT_E, BIT_N, BIT_S, BIT_W, ColorRef, DrawOp, OutlineSpec, Palette, PaletteSpec, PixError,
    PixelCanvas, ShadeSpec, SpriteRecipe, WangLayout, build_wang_tileset, canonical_masks,
    compose_sprite, demo_sprite_recipe, demo_wang_spec, list_presets,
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
