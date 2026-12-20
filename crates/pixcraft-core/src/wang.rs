use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    CanvasStats, ColorRef, MaterialPattern, MaterialRamp, Palette, PaletteSpec, PixError,
    PixelCanvas, materials::hash2d, sample_material_pixel,
};

pub const BIT_N: u8 = 1 << 0;
pub const BIT_NE: u8 = 1 << 1;
pub const BIT_E: u8 = 1 << 2;
pub const BIT_SE: u8 = 1 << 3;
pub const BIT_S: u8 = 1 << 4;
pub const BIT_SW: u8 = 1 << 5;
pub const BIT_W: u8 = 1 << 6;
pub const BIT_NW: u8 = 1 << 7;

/// Autotileset layout mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WangLayout {
    /// 16-tile 4-way cardinal autotileset (4x4 grid).
    Cardinal16,
    /// 47-tile 3x3 minimal blob autotileset (8x6 grid, Godot TileSet compatible).
    #[default]
    Blob47,
}

/// Declarative Wang / Blob autotileset synthesis specification.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct WangSpec {
    #[serde(default = "default_tile_size")]
    pub tile_size: u32,
    #[serde(default)]
    pub layout: WangLayout,
    #[serde(default)]
    pub palette: PaletteSpec,
    pub fill_color: ColorRef,
    #[serde(default)]
    pub edge_color: Option<ColorRef>,
    #[serde(default)]
    pub outline_color: Option<ColorRef>,
    #[serde(default)]
    pub material: MaterialPattern,
    #[serde(default)]
    pub seed: u32,
    #[serde(default = "default_wang_preview_scale")]
    pub preview_scale: u32,
}

/// Godot-ready peering bits for a single tile cell.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WangPeeringBits {
    pub top: bool,
    pub top_right: bool,
    pub right: bool,
    pub bottom_right: bool,
    pub bottom: bool,
    pub bottom_left: bool,
    pub left: bool,
    pub top_left: bool,
}

impl WangPeeringBits {
    fn from_mask(mask: u8) -> Self {
        Self {
            top: mask & BIT_N != 0,
            top_right: mask & BIT_NE != 0,
            right: mask & BIT_E != 0,
            bottom_right: mask & BIT_SE != 0,
            bottom: mask & BIT_S != 0,
            bottom_left: mask & BIT_SW != 0,
            left: mask & BIT_W != 0,
            top_left: mask & BIT_NW != 0,
        }
    }
}

/// Per-tile metadata entry in the generated atlas.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WangTileMeta {
    pub index: usize,
    pub col: u32,
    pub row: u32,
    pub mask: u8,
    pub peering_bits: WangPeeringBits,
}

/// Atlas layout and Godot-compatible cell mapping.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WangAtlasMeta {
    pub layout: WangLayout,
    pub tile_size: u32,
    pub columns: u32,
    pub rows: u32,
    pub tile_count: usize,
    pub tiles: Vec<WangTileMeta>,
}

/// Deterministic Wang tileset synthesis result.
#[derive(Debug, Clone)]
pub struct WangTileset {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub meta: WangAtlasMeta,
}

/// Returns all canonical bitmasks for the requested autotile layout.
pub fn canonical_masks(layout: WangLayout) -> Vec<u8> {
    match layout {
        WangLayout::Cardinal16 => (0u8..16)
            .map(|c| {
                let mut m = 0u8;
                if c & 1 != 0 {
                    m |= BIT_N;
                }
                if c & 2 != 0 {
                    m |= BIT_E;
                }
                if c & 4 != 0 {
                    m |= BIT_S;
                }
                if c & 8 != 0 {
                    m |= BIT_W;
                }
                m
            })
            .collect(),
        WangLayout::Blob47 => (0u8..=255).filter(|&m| is_valid_blob_mask(m)).collect(),
    }
}

/// Checks whether an 8-bit neighbor mask obeys 3x3 minimal blob rules
/// (diagonal corners require both adjacent cardinal neighbors).
pub fn is_valid_blob_mask(mask: u8) -> bool {
    let ne_ok = (mask & BIT_NE == 0) || (mask & BIT_N != 0 && mask & BIT_E != 0);
    let se_ok = (mask & BIT_SE == 0) || (mask & BIT_S != 0 && mask & BIT_E != 0);
    let sw_ok = (mask & BIT_SW == 0) || (mask & BIT_S != 0 && mask & BIT_W != 0);
    let nw_ok = (mask & BIT_NW == 0) || (mask & BIT_N != 0 && mask & BIT_W != 0);
    ne_ok && se_ok && sw_ok && nw_ok
}

/// Synthesizes a seamless, palette-locked Wang/Blob tileset atlas and Godot metadata.
pub fn build_wang_tileset(spec: &WangSpec) -> Result<WangTileset, PixError> {
    if spec.tile_size < 8 || spec.tile_size > 32 {
        return Err(PixError::InvalidRecipe(format!(
            "wang tile_size must be 8..=32 (got {})",
            spec.tile_size
        )));
    }
    let palette = Palette::resolve(&spec.palette)?;
    let fill_raw = spec.fill_color.resolve(&palette)?;
    let fill = palette.nearest_rgb([fill_raw[0], fill_raw[1], fill_raw[2]]);
    let fill_hi = palette.shade_rgb(fill, 1);
    let fill_lo = palette.shade_rgb(fill, -1);

    let edge = match &spec.edge_color {
        Some(c) => {
            let raw = c.resolve(&palette)?;
            palette.nearest_rgb([raw[0], raw[1], raw[2]])
        }
        None => fill_lo,
    };
    let edge_lo = palette.shade_rgb(edge, -1);

    let outline = match &spec.outline_color {
        Some(c) => {
            let raw = c.resolve(&palette)?;
            palette.nearest_rgb([raw[0], raw[1], raw[2]])
        }
        None => palette.nearest_rgb([0, 0, 0]),
    };

    let masks = canonical_masks(spec.layout);
    let (columns, rows) = match spec.layout {
        WangLayout::Cardinal16 => (4u32, 4u32),
        WangLayout::Blob47 => (8u32, 6u32),
    };

    let atlas_w = columns * spec.tile_size;
    let atlas_h = rows * spec.tile_size;
    let mut canvas = PixelCanvas::new(atlas_w, atlas_h)?;
    let mut tiles = Vec::with_capacity(masks.len());

    let colors = TileColors {
        fill,
        fill_hi,
        fill_lo,
        edge,
        edge_lo,
        outline,
        ramp: MaterialRamp::from_palette(&palette, fill, spec.edge_color.as_ref().map(|_| edge)),
    };

    for (index, &mask) in masks.iter().enumerate() {
        let col = (index as u32) % columns;
        let row = (index as u32) / columns;
        paint_tile(
            &mut canvas,
            col * spec.tile_size,
            row * spec.tile_size,
            spec.tile_size,
            mask,
            &colors,
            spec.material,
            spec.seed,
        );
        tiles.push(WangTileMeta {
            index,
            col,
            row,
            mask,
            peering_bits: WangPeeringBits::from_mask(mask),
        });
    }

    canvas.quantize_and_binarize(&palette, 128);
    let png_bytes = canvas.encode_png()?;
    let preview = canvas.upscale_nearest_with_grid(spec.preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = canvas.stats();

    Ok(WangTileset {
        canvas,
        png_bytes,
        preview_png_bytes,
        stats,
        meta: WangAtlasMeta {
            layout: spec.layout,
            tile_size: spec.tile_size,
            columns,
            rows,
            tile_count: masks.len(),
            tiles,
        },
    })
}

/// Built-in 16x16 DB16 grassy terrain 47-tile blob demo spec.
pub fn demo_wang_spec() -> WangSpec {
    WangSpec {
        tile_size: 16,
        layout: WangLayout::Blob47,
        palette: PaletteSpec::Preset("db16".to_string()),
        fill_color: ColorRef::Index(11),
        edge_color: Some(ColorRef::Index(4)),
        outline_color: Some(ColorRef::Index(0)),
        material: MaterialPattern::Speckle,
        seed: 7,
        preview_scale: 4,
    }
}

struct TileColors {
    fill: [u8; 3],
    fill_hi: [u8; 3],
    fill_lo: [u8; 3],
    edge: [u8; 3],
    edge_lo: [u8; 3],
    outline: [u8; 3],
    ramp: MaterialRamp,
}

#[allow(clippy::too_many_arguments)]
fn paint_tile(
    canvas: &mut PixelCanvas,
    ox: u32,
    oy: u32,
    ts: u32,
    mask: u8,
    c: &TileColors,
    material: MaterialPattern,
    seed: u32,
) {
    let n = mask & BIT_N != 0;
    let ne = mask & BIT_NE != 0;
    let e = mask & BIT_E != 0;
    let se = mask & BIT_SE != 0;
    let s = mask & BIT_S != 0;
    let sw = mask & BIT_SW != 0;
    let w = mask & BIT_W != 0;
    let nw = mask & BIT_NW != 0;

    let skirt = (ts / 6).max(2);
    let max_c = ts - 1;

    for py in 0..ts {
        for px in 0..ts {
            // Round exposed outer corners by 1px while keeping connected edges 100% flush.
            let clipped_corner = (!n && !w && px == 0 && py == 0)
                || (!n && !e && px == max_c && py == 0)
                || (!s && !w && px == 0 && py == max_c)
                || (!s && !e && px == max_c && py == max_c);
            if clipped_corner {
                continue;
            }

            let is_outer_outline = (!n && py == 0)
                || (!s && py == max_c)
                || (!w && px == 0)
                || (!e && px == max_c)
                || (!n && !w && px + py == 1)
                || (!n && !e && (max_c - px) + py == 1)
                || (!s && !w && px + (max_c - py) == 1)
                || (!s && !e && (max_c - px) + (max_c - py) == 1);

            let is_inner_corner_outline = (n && w && !nw && px == 0 && py == 0)
                || (n && e && !ne && px == max_c && py == 0)
                || (s && w && !sw && px == 0 && py == max_c)
                || (s && e && !se && px == max_c && py == max_c);

            let is_inner_corner_bevel = (n && w && !nw && px <= 1 && py <= 1)
                || (n && e && !ne && px >= max_c - 1 && py <= 1)
                || (s && w && !sw && px <= 1 && py >= max_c - 1)
                || (s && e && !se && px >= max_c - 1 && py >= max_c - 1);

            let rgb = if is_outer_outline || is_inner_corner_outline {
                c.outline
            } else if !s && py >= ts - 1 - skirt {
                if py == ts - 2 { c.edge_lo } else { c.edge }
            } else if (!n && py == 1) || (!w && px == 1) {
                c.fill_hi
            } else if (!e && px == max_c - 1) || is_inner_corner_bevel {
                c.fill_lo
            } else if material == MaterialPattern::Speckle {
                // Keep 2px edge band uniform so connected speckle tiles have zero visible seams.
                let interior = px >= 2 && py >= 2 && px + 2 < ts && py + 2 < ts;
                if interior {
                    let h = hash2d(px, py, seed.wrapping_add(u32::from(mask) * 31));
                    if h < 14 {
                        c.fill_hi
                    } else if h > 240 {
                        c.fill_lo
                    } else {
                        c.fill
                    }
                } else {
                    c.fill
                }
            } else {
                // Sample geometric/organic material patterns with a shared periodic seed so
                // connected tile edges flow seamlessly across tile boundaries.
                sample_material_pixel(material, px as i32, py as i32, ts, seed, &c.ramp)
            };

            canvas.set_pixel(
                (ox + px) as i32,
                (oy + py) as i32,
                [rgb[0], rgb[1], rgb[2], 255],
                false,
            );
        }
    }
}

fn default_tile_size() -> u32 {
    16
}

fn default_wang_preview_scale() -> u32 {
    4
}
