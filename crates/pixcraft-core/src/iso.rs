use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    CanvasStats, ColorRef, MaterialPattern, MaterialRamp, Palette, PaletteSpec, PixError,
    PixelCanvas, sample_material_pixel,
};

/// Declarative 2:1 dimetric/isometric pixel-art terrain tile or extruded block spec.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct IsoTileSpec {
    /// Diamond footprint width in pixels (even `16..=128`, default `32`). Height is `tile_width / 2`.
    #[serde(default = "default_iso_width")]
    pub tile_width: u32,
    /// Vertical extrusion height in pixels for cliff/cube thickness (`0..=64`, default `12`).
    #[serde(default = "default_iso_elevation")]
    pub elevation: u32,
    #[serde(default)]
    pub palette: PaletteSpec,
    pub top_color: ColorRef,
    #[serde(default)]
    pub side_color: Option<ColorRef>,
    #[serde(default)]
    pub outline_color: Option<ColorRef>,
    #[serde(default)]
    pub material: MaterialPattern,
    #[serde(default)]
    pub seed: u32,
    #[serde(default = "default_iso_preview_scale")]
    pub preview_scale: u32,
}

/// Godot 4 isometric `TileSet` geometry metadata.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct IsoTileMeta {
    pub tile_width: u32,
    pub tile_height: u32,
    pub elevation: u32,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub material: MaterialPattern,
}

/// Deterministic isometric tile synthesis output.
#[derive(Debug, Clone)]
pub struct IsoTileOutput {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub meta: IsoTileMeta,
}

/// Synthesizes a 2:1 pixel-locked isometric floor diamond or extruded terrain block.
pub fn build_iso_tile(spec: &IsoTileSpec) -> Result<IsoTileOutput, PixError> {
    if spec.tile_width < 16 || spec.tile_width > 128 || !spec.tile_width.is_multiple_of(2) {
        return Err(PixError::InvalidRecipe(format!(
            "iso tile_width must be an even integer in 16..=128 (got {})",
            spec.tile_width
        )));
    }
    if spec.elevation > 64 {
        return Err(PixError::InvalidRecipe(format!(
            "iso elevation must be 0..=64 (got {})",
            spec.elevation
        )));
    }

    let palette = Palette::resolve(&spec.palette)?;
    let top_raw = spec.top_color.resolve(&palette)?;
    let top_rgb = palette.nearest_rgb([top_raw[0], top_raw[1], top_raw[2]]);
    let top_ramp = MaterialRamp::from_palette(&palette, top_rgb, None);

    let side_rgb = match &spec.side_color {
        Some(c) => {
            let raw = c.resolve(&palette)?;
            palette.nearest_rgb([raw[0], raw[1], raw[2]])
        }
        None => top_ramp.lo,
    };
    let side_ramp = MaterialRamp::from_palette(&palette, side_rgb, None);

    let outline_rgb = match &spec.outline_color {
        Some(c) => {
            let raw = c.resolve(&palette)?;
            Some(palette.nearest_rgb([raw[0], raw[1], raw[2]]))
        }
        None => None,
    };

    let tw = spec.tile_width;
    let th = tw / 2;
    let pad = if outline_rgb.is_some() { 2u32 } else { 0u32 };
    let cw = tw + pad;
    let ch = th + spec.elevation + pad;
    let ox = pad / 2;
    let oy = pad / 2;

    let mut canvas = PixelCanvas::new(cw, ch)?;
    let hw = (tw / 2) as i32;
    let hh = (th / 2) as i32;

    let mut bottom_y_per_x = vec![-1i32; tw as usize];

    for py in 0..th as i32 {
        let half_w = if py < hh {
            (py + 1) * 2
        } else {
            (th as i32 - py) * 2
        }
        .min(hw);
        let x0 = hw - half_w;
        let x1 = hw + half_w - 1;

        for px in x0..=x1 {
            bottom_y_per_x[px as usize] = py;
            let iso_u = (px - hw) / 2 + py;
            let iso_v = py - (px - hw) / 2;
            let mut rgb = if spec.material == MaterialPattern::Speckle {
                top_ramp.base
            } else {
                sample_material_pixel(spec.material, iso_u, iso_v, th, spec.seed, &top_ramp)
            };

            // Highlight front-facing diamond rim when extruded into a cliff/block
            if spec.elevation > 0
                && py >= hh - 1
                && (px == x0 || px == x1 || py == th as i32 - 1 || py == hh)
            {
                rgb = top_ramp.hi;
            }
            canvas.set_pixel(
                ox as i32 + px,
                oy as i32 + py,
                [rgb[0], rgb[1], rgb[2], 255],
                false,
            );
        }
    }

    if spec.elevation > 0 {
        for px in 0..tw as i32 {
            let start_y = bottom_y_per_x[px as usize];
            if start_y < 0 {
                continue;
            }
            let right_face = px >= hw;
            for ey in 1..=spec.elevation as i32 {
                let py = start_y + ey;
                let base_tone = if spec.material == MaterialPattern::Speckle {
                    if right_face {
                        side_ramp.lo
                    } else {
                        side_ramp.base
                    }
                } else {
                    let sampled = sample_material_pixel(
                        spec.material,
                        px,
                        py,
                        th.max(8),
                        spec.seed ^ if right_face { 0x5555 } else { 0 },
                        &side_ramp,
                    );
                    if right_face {
                        palette.shade_rgb(sampled, -1)
                    } else {
                        sampled
                    }
                };
                canvas.set_pixel(
                    ox as i32 + px,
                    oy as i32 + py,
                    [base_tone[0], base_tone[1], base_tone[2], 255],
                    false,
                );
            }
        }
    }

    if let Some(ol) = outline_rgb {
        canvas.apply_outline([ol[0], ol[1], ol[2], 255], false);
    }

    canvas.quantize_and_binarize(&palette, 128);
    let png_bytes = canvas.encode_png()?;
    let preview = canvas.upscale_nearest_with_grid(spec.preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = canvas.stats();

    Ok(IsoTileOutput {
        canvas,
        png_bytes,
        preview_png_bytes,
        stats,
        meta: IsoTileMeta {
            tile_width: tw,
            tile_height: th,
            elevation: spec.elevation,
            canvas_width: cw,
            canvas_height: ch,
            material: spec.material,
        },
    })
}

/// Built-in 32x16 DB16 cobblestone isometric block demo spec.
pub fn demo_iso_tile_spec() -> IsoTileSpec {
    IsoTileSpec {
        tile_width: 32,
        elevation: 12,
        palette: PaletteSpec::Preset("db16".into()),
        top_color: ColorRef::Index(11),
        side_color: Some(ColorRef::Index(4)),
        outline_color: Some(ColorRef::Index(0)),
        material: MaterialPattern::Moss,
        seed: 7,
        preview_scale: 4,
    }
}

fn default_iso_width() -> u32 {
    32
}

fn default_iso_elevation() -> u32 {
    12
}

fn default_iso_preview_scale() -> u32 {
    4
}
