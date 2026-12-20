use std::collections::HashSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    CanvasStats, ColorRef, DrawOp, OutlineSpec, PaletteSpec, PixError, PixelCanvas, SpriteRecipe,
    compose_sprite,
};

/// Named sprite entry included in a packed sprite atlas.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct AtlasEntry {
    pub name: String,
    pub recipe: SpriteRecipe,
}

/// Declarative multi-sprite / icon atlas synthesis specification.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct AtlasSpec {
    pub entries: Vec<AtlasEntry>,
    /// Optional fixed column count (defaults to balanced square-ish grid).
    #[serde(default)]
    pub columns: Option<u32>,
    /// Transparent pixel spacing inserted between packed frames (`0..=16`, default `1`).
    #[serde(default = "default_padding")]
    pub padding: u32,
    /// Crop each frame tightly to its opaque bounding box while preserving source dimensions.
    #[serde(default)]
    pub trim_to_content: bool,
    /// Nearest-neighbor zoom factor for the inspection preview (default `4`).
    #[serde(default = "default_atlas_preview_scale")]
    pub preview_scale: u32,
}

/// Per-frame coordinates and trim margins for Godot `AtlasTexture` / sprite sheets.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct AtlasFrameMeta {
    pub name: String,
    pub index: usize,
    pub col: u32,
    pub row: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub source_width: u32,
    pub source_height: u32,
    pub offset_x: u32,
    pub offset_y: u32,
}

/// Packed multi-sprite atlas metadata.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct AtlasMeta {
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    pub padding: u32,
    pub trimmed: bool,
    pub frame_count: usize,
    pub frames: Vec<AtlasFrameMeta>,
}

/// Deterministic packed atlas synthesis output.
#[derive(Debug, Clone)]
pub struct PackedAtlas {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub meta: AtlasMeta,
}

struct RenderedEntry {
    name: String,
    canvas: PixelCanvas,
    src_x: u32,
    src_y: u32,
    width: u32,
    height: u32,
    source_width: u32,
    source_height: u32,
}

/// Synthesizes all `AtlasSpec.entries` and packs them deterministically into one sheet + metadata.
pub fn pack_sprite_sheet(spec: &AtlasSpec) -> Result<PackedAtlas, PixError> {
    if spec.entries.is_empty() {
        return Err(PixError::InvalidRecipe(
            "atlas entries cannot be empty".into(),
        ));
    }
    if spec.padding > 16 {
        return Err(PixError::InvalidRecipe(format!(
            "atlas padding must be 0..=16 (got {})",
            spec.padding
        )));
    }
    if matches!(spec.columns, Some(0)) {
        return Err(PixError::InvalidRecipe("atlas columns must be >= 1".into()));
    }

    let mut seen_names = HashSet::with_capacity(spec.entries.len());
    let mut rendered = Vec::with_capacity(spec.entries.len());

    for entry in &spec.entries {
        let name = entry.name.trim();
        if name.is_empty() {
            return Err(PixError::InvalidRecipe(
                "atlas entry name cannot be empty".into(),
            ));
        }
        if !seen_names.insert(name.to_string()) {
            return Err(PixError::InvalidRecipe(format!(
                "duplicate atlas entry name '{name}'"
            )));
        }

        let composed = compose_sprite(&entry.recipe)?;
        let source_width = composed.canvas.width();
        let source_height = composed.canvas.height();
        let (src_x, src_y, width, height) = if spec.trim_to_content {
            match composed.stats.bounding_box {
                Some([min_x, min_y, max_x, max_y]) => {
                    (min_x, min_y, max_x - min_x + 1, max_y - min_y + 1)
                }
                None => (0, 0, 1, 1),
            }
        } else {
            (0, 0, source_width, source_height)
        };

        rendered.push(RenderedEntry {
            name: name.to_string(),
            canvas: composed.canvas,
            src_x,
            src_y,
            width,
            height,
            source_width,
            source_height,
        });
    }

    let count = rendered.len();
    let columns = spec
        .columns
        .unwrap_or_else(|| (count as f64).sqrt().ceil().max(1.0) as u32)
        .min(count as u32);
    let rows = (count as u32).div_ceil(columns);

    let mut col_widths = vec![0u32; columns as usize];
    let mut row_heights = vec![0u32; rows as usize];
    for (idx, item) in rendered.iter().enumerate() {
        let col = (idx as u32 % columns) as usize;
        let row = (idx as u32 / columns) as usize;
        col_widths[col] = col_widths[col].max(item.width);
        row_heights[row] = row_heights[row].max(item.height);
    }

    let mut col_offsets = Vec::with_capacity(columns as usize);
    let mut cursor_x = 0u32;
    for (idx, &w) in col_widths.iter().enumerate() {
        if idx > 0 {
            cursor_x += spec.padding;
        }
        col_offsets.push(cursor_x);
        cursor_x += w;
    }

    let mut row_offsets = Vec::with_capacity(rows as usize);
    let mut cursor_y = 0u32;
    for (idx, &h) in row_heights.iter().enumerate() {
        if idx > 0 {
            cursor_y += spec.padding;
        }
        row_offsets.push(cursor_y);
        cursor_y += h;
    }

    let atlas_w = cursor_x.max(1);
    let atlas_h = cursor_y.max(1);
    let mut canvas = PixelCanvas::new_sheet(atlas_w, atlas_h)?;
    let mut frames = Vec::with_capacity(count);

    for (index, item) in rendered.into_iter().enumerate() {
        let col = index as u32 % columns;
        let row = index as u32 / columns;
        let dst_x = col_offsets[col as usize];
        let dst_y = row_offsets[row as usize];

        for py in 0..item.height {
            for px in 0..item.width {
                if let Some(rgba) = item
                    .canvas
                    .get_pixel((item.src_x + px) as i32, (item.src_y + py) as i32)
                    && rgba[3] > 0
                {
                    canvas.set_pixel((dst_x + px) as i32, (dst_y + py) as i32, rgba, false);
                }
            }
        }

        frames.push(AtlasFrameMeta {
            name: item.name,
            index,
            col,
            row,
            x: dst_x,
            y: dst_y,
            width: item.width,
            height: item.height,
            source_width: item.source_width,
            source_height: item.source_height,
            offset_x: item.src_x,
            offset_y: item.src_y,
        });
    }

    let png_bytes = canvas.encode_png()?;
    let preview = canvas.upscale_nearest_with_grid(spec.preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = canvas.stats();

    Ok(PackedAtlas {
        canvas,
        png_bytes,
        preview_png_bytes,
        stats,
        meta: AtlasMeta {
            width: atlas_w,
            height: atlas_h,
            columns,
            rows,
            padding: spec.padding,
            trimmed: spec.trim_to_content,
            frame_count: frames.len(),
            frames,
        },
    })
}

/// Built-in 4-icon dungeon item pack demo spec (`potion`, `sword`, `shield`, `key`).
pub fn demo_atlas_spec() -> AtlasSpec {
    let icon = |layers: Vec<DrawOp>, mirror_x: bool| SpriteRecipe {
        width: 16,
        height: 16,
        palette: PaletteSpec::Preset("db16".into()),
        mirror_x,
        layers,
        shade: None,
        outline: Some(OutlineSpec {
            color: ColorRef::Index(0),
            eight_way: false,
        }),
        palette_swap: None,
        preview_scale: 8,
    };

    AtlasSpec {
        entries: vec![
            AtlasEntry {
                name: "potion".into(),
                recipe: icon(
                    vec![
                        DrawOp::Rect {
                            x: 6,
                            y: 2,
                            w: 4,
                            h: 3,
                            color: ColorRef::Index(4),
                            mirror_x: None,
                        },
                        DrawOp::Ellipse {
                            x: 4,
                            y: 5,
                            w: 8,
                            h: 8,
                            color: ColorRef::Index(6),
                            mirror_x: None,
                        },
                    ],
                    false,
                ),
            },
            AtlasEntry {
                name: "sword".into(),
                recipe: icon(
                    vec![
                        DrawOp::Line {
                            x0: 3,
                            y0: 12,
                            x1: 12,
                            y1: 3,
                            color: ColorRef::Index(10),
                            mirror_x: None,
                        },
                        DrawOp::Line {
                            x0: 4,
                            y0: 10,
                            x1: 6,
                            y1: 12,
                            color: ColorRef::Index(14),
                            mirror_x: None,
                        },
                    ],
                    false,
                ),
            },
            AtlasEntry {
                name: "shield".into(),
                recipe: icon(
                    vec![
                        DrawOp::Ellipse {
                            x: 3,
                            y: 2,
                            w: 10,
                            h: 11,
                            color: ColorRef::Index(8),
                            mirror_x: None,
                        },
                        DrawOp::Rect {
                            x: 7,
                            y: 4,
                            w: 2,
                            h: 7,
                            color: ColorRef::Index(14),
                            mirror_x: None,
                        },
                    ],
                    false,
                ),
            },
            AtlasEntry {
                name: "key".into(),
                recipe: icon(
                    vec![
                        DrawOp::Ellipse {
                            x: 3,
                            y: 3,
                            w: 6,
                            h: 6,
                            color: ColorRef::Index(14),
                            mirror_x: None,
                        },
                        DrawOp::Rect {
                            x: 8,
                            y: 5,
                            w: 5,
                            h: 2,
                            color: ColorRef::Index(14),
                            mirror_x: None,
                        },
                        DrawOp::Rect {
                            x: 11,
                            y: 7,
                            w: 2,
                            h: 3,
                            color: ColorRef::Index(14),
                            mirror_x: None,
                        },
                    ],
                    false,
                ),
            },
        ],
        columns: Some(2),
        padding: 1,
        trim_to_content: false,
        preview_scale: 4,
    }
}

fn default_padding() -> u32 {
    1
}

fn default_atlas_preview_scale() -> u32 {
    4
}
