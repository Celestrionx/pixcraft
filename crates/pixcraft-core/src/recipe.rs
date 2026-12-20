use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    CanvasStats, GradientDirection, MaterialPattern, MaterialRamp, Palette, PaletteSpec,
    PaletteSwapSpec, PixError, PixelCanvas, PixelFont, TextDraw, apply_palette_swap, draw_text,
    palette::parse_hex_rgba, sample_material_pixel,
};

/// Color reference either by palette index or explicit hex string.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(untagged)]
pub enum ColorRef {
    Index(usize),
    Hex(String),
}

impl ColorRef {
    pub(crate) fn resolve(&self, palette: &Palette) -> Result<[u8; 4], PixError> {
        match self {
            Self::Index(idx) => {
                let [r, g, b] = palette.get(*idx)?;
                Ok([r, g, b, 255])
            }
            Self::Hex(hex) => parse_hex_rgba(hex),
        }
    }
}

/// Declarative drawing primitive executed sequentially onto the sprite buffer.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DrawOp {
    Rect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: ColorRef,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    Ellipse {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: ColorRef,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    Capsule {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius: f32,
        color: ColorRef,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    Line {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        color: ColorRef,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    Points {
        coords: Vec<[i32; 2]>,
        color: ColorRef,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    FloodFill {
        x: i32,
        y: i32,
        color: ColorRef,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    MaterialRect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: ColorRef,
        #[serde(default)]
        accent: Option<ColorRef>,
        #[serde(default)]
        pattern: MaterialPattern,
        #[serde(default)]
        seed: u32,
        #[serde(default)]
        tile_size: Option<u32>,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    Text {
        x: i32,
        y: i32,
        text: String,
        color: ColorRef,
        #[serde(default)]
        shadow: Option<ColorRef>,
        #[serde(default)]
        font: PixelFont,
        #[serde(default = "default_text_scale")]
        scale: u32,
        #[serde(default = "default_text_spacing")]
        spacing: u32,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    Polygon {
        points: Vec<[i32; 2]>,
        color: ColorRef,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
    DitherGradient {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        from: ColorRef,
        to: ColorRef,
        #[serde(default)]
        direction: GradientDirection,
        #[serde(default)]
        mirror_x: Option<bool>,
    },
}

/// Optional directional shading, Bayer dithering, and inter-layer contact shadows.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ShadeSpec {
    #[serde(default = "default_shade_strength")]
    pub strength: f32,
    #[serde(default)]
    pub dither: bool,
    #[serde(default)]
    pub contact_shadows: bool,
}

/// Optional 1px exterior outline step.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct OutlineSpec {
    pub color: ColorRef,
    #[serde(default)]
    pub eight_way: bool,
}

/// Declarative sprite synthesis recipe.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct SpriteRecipe {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub palette: PaletteSpec,
    #[serde(default)]
    pub mirror_x: bool,
    pub layers: Vec<DrawOp>,
    #[serde(default)]
    pub shade: Option<ShadeSpec>,
    #[serde(default)]
    pub outline: Option<OutlineSpec>,
    #[serde(default)]
    pub palette_swap: Option<PaletteSwapSpec>,
    #[serde(default = "default_preview_scale")]
    pub preview_scale: u32,
}

/// Deterministic synthesis output containing native PNG, 8x preview PNG, and invariants telemetry.
#[derive(Debug, Clone)]
pub struct ComposedSprite {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
}

/// Executes the full deterministic sprite pipeline: draw -> shade -> quantize -> outline -> encode.
pub fn compose_sprite(recipe: &SpriteRecipe) -> Result<ComposedSprite, PixError> {
    if recipe.layers.is_empty() {
        return Err(PixError::InvalidRecipe("layers cannot be empty".into()));
    }
    let palette = Palette::resolve(&recipe.palette)?;
    let mut canvas = PixelCanvas::new(recipe.width, recipe.height)?;

    let contact_shadows = recipe.shade.as_ref().is_some_and(|s| s.contact_shadows);

    for op in &recipe.layers {
        if contact_shadows {
            let mut layer_buf = PixelCanvas::new(recipe.width, recipe.height)?;
            apply_op(&mut layer_buf, op, &palette, recipe.mirror_x)?;
            let casts_shadow = !matches!(op, DrawOp::Points { .. } | DrawOp::Text { .. });
            canvas.composite_layer(&layer_buf, &palette, casts_shadow);
        } else {
            apply_op(&mut canvas, op, &palette, recipe.mirror_x)?;
        }
    }

    if let Some(shade) = &recipe.shade {
        canvas.apply_directional_shading(&palette, shade.strength, shade.dither);
    }

    canvas.quantize_and_binarize(&palette, 128);

    if let Some(outline) = &recipe.outline {
        let raw = outline.color.resolve(&palette)?;
        let snapped = palette.nearest_rgb([raw[0], raw[1], raw[2]]);
        canvas.apply_outline([snapped[0], snapped[1], snapped[2], 255], outline.eight_way);
    }

    if let Some(swap) = &recipe.palette_swap {
        apply_palette_swap(&mut canvas, swap)?;
    }

    let png_bytes = canvas.encode_png()?;
    let preview = canvas.upscale_nearest_with_grid(recipe.preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = canvas.stats();

    Ok(ComposedSprite {
        canvas,
        png_bytes,
        preview_png_bytes,
        stats,
    })
}

/// Built-in 16x16 knight-helm demo recipe for quick CLI/test verification.
pub fn demo_sprite_recipe() -> SpriteRecipe {
    SpriteRecipe {
        width: 16,
        height: 16,
        palette: PaletteSpec::Preset("db16".to_string()),
        mirror_x: true,
        layers: vec![
            // Plume (starts at y=1 so 1px top outline sits cleanly at y=0)
            DrawOp::Capsule {
                x0: 7,
                y0: 2,
                x1: 7,
                y1: 4,
                radius: 1.1,
                color: ColorRef::Index(6),
                mirror_x: None,
            },
            // Helmet dome
            DrawOp::Ellipse {
                x: 3,
                y: 4,
                w: 10,
                h: 9,
                color: ColorRef::Index(10),
                mirror_x: None,
            },
            // Visor slit
            DrawOp::Rect {
                x: 5,
                y: 8,
                w: 3,
                h: 2,
                color: ColorRef::Index(0),
                mirror_x: None,
            },
            // Gold trim
            DrawOp::Rect {
                x: 4,
                y: 12,
                w: 4,
                h: 2,
                color: ColorRef::Index(14),
                mirror_x: None,
            },
        ],
        shade: Some(ShadeSpec {
            strength: 0.7,
            dither: false,
            contact_shadows: true,
        }),
        outline: Some(OutlineSpec {
            color: ColorRef::Index(0),
            eight_way: false,
        }),
        palette_swap: None,
        preview_scale: 8,
    }
}

fn apply_op(
    canvas: &mut PixelCanvas,
    op: &DrawOp,
    palette: &Palette,
    default_mirror: bool,
) -> Result<(), PixError> {
    match op {
        DrawOp::Rect {
            x,
            y,
            w,
            h,
            color,
            mirror_x,
        } => {
            let rgba = color.resolve(palette)?;
            canvas.fill_rect(*x, *y, *w, *h, rgba, mirror_x.unwrap_or(default_mirror));
        }
        DrawOp::Ellipse {
            x,
            y,
            w,
            h,
            color,
            mirror_x,
        } => {
            let rgba = color.resolve(palette)?;
            canvas.draw_ellipse(*x, *y, *w, *h, rgba, mirror_x.unwrap_or(default_mirror));
        }
        DrawOp::Capsule {
            x0,
            y0,
            x1,
            y1,
            radius,
            color,
            mirror_x,
        } => {
            let rgba = color.resolve(palette)?;
            canvas.draw_capsule(
                *x0,
                *y0,
                *x1,
                *y1,
                *radius,
                rgba,
                mirror_x.unwrap_or(default_mirror),
            );
        }
        DrawOp::Line {
            x0,
            y0,
            x1,
            y1,
            color,
            mirror_x,
        } => {
            let rgba = color.resolve(palette)?;
            canvas.draw_line(*x0, *y0, *x1, *y1, rgba, mirror_x.unwrap_or(default_mirror));
        }
        DrawOp::Points {
            coords,
            color,
            mirror_x,
        } => {
            let rgba = color.resolve(palette)?;
            let m = mirror_x.unwrap_or(default_mirror);
            for &[x, y] in coords {
                canvas.set_pixel(x, y, rgba, m);
            }
        }
        DrawOp::FloodFill {
            x,
            y,
            color,
            mirror_x,
        } => {
            let rgba = color.resolve(palette)?;
            canvas.flood_fill(*x, *y, rgba, mirror_x.unwrap_or(default_mirror));
        }
        DrawOp::MaterialRect {
            x,
            y,
            w,
            h,
            color,
            accent,
            pattern,
            seed,
            tile_size,
            mirror_x,
        } => {
            if *w <= 0 || *h <= 0 {
                return Ok(());
            }
            let base_rgba = color.resolve(palette)?;
            let accent_rgb = match accent {
                Some(a) => {
                    let c = a.resolve(palette)?;
                    Some([c[0], c[1], c[2]])
                }
                None => None,
            };
            let ramp = MaterialRamp::from_palette(
                palette,
                [base_rgba[0], base_rgba[1], base_rgba[2]],
                accent_rgb,
            );
            let period = tile_size.unwrap_or(16);
            let mirror = mirror_x.unwrap_or(default_mirror);
            for ry in *y..(*y + *h) {
                for rx in *x..(*x + *w) {
                    let rgb = sample_material_pixel(*pattern, rx, ry, period, *seed, &ramp);
                    canvas.set_pixel(rx, ry, [rgb[0], rgb[1], rgb[2], 255], mirror);
                }
            }
        }
        DrawOp::Text {
            x,
            y,
            text,
            color,
            shadow,
            font,
            scale,
            spacing,
            mirror_x,
        } => {
            let fg = color.resolve(palette)?;
            let sh = shadow.as_ref().map(|c| c.resolve(palette)).transpose()?;
            draw_text(
                canvas,
                &TextDraw {
                    text,
                    x: *x,
                    y: *y,
                    font: *font,
                    color: fg,
                    shadow: sh,
                    scale: *scale,
                    spacing: *spacing,
                    mirror_x: mirror_x.unwrap_or(false),
                },
            )?;
        }
        DrawOp::Polygon {
            points,
            color,
            mirror_x,
        } => {
            let rgba = color.resolve(palette)?;
            canvas.draw_polygon(points, rgba, mirror_x.unwrap_or(default_mirror))?;
        }
        DrawOp::DitherGradient {
            x,
            y,
            w,
            h,
            from,
            to,
            direction,
            mirror_x,
        } => {
            let from_rgba = from.resolve(palette)?;
            let to_rgba = to.resolve(palette)?;
            canvas.draw_dither_gradient(
                *x,
                *y,
                *w,
                *h,
                from_rgba,
                to_rgba,
                *direction,
                mirror_x.unwrap_or(default_mirror),
            );
        }
    }
    Ok(())
}

fn default_text_scale() -> u32 {
    1
}

fn default_text_spacing() -> u32 {
    1
}

fn default_shade_strength() -> f32 {
    0.6
}

fn default_preview_scale() -> u32 {
    8
}
