use std::collections::{BTreeMap, HashMap};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    CanvasStats, ColorRef, Palette, PaletteSpec, PixError, PixelCanvas, canvas::MAX_SHEET_DIM,
};

/// Single explicit color substitution from a source color to a replacement color.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct PaletteSwapEntry {
    pub from: ColorRef,
    pub to: ColorRef,
}

/// Deterministic palette-swap and cross-palette recolor specification.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct PaletteSwapSpec {
    /// Optional palette used to resolve `ColorRef::Index` entries in `from` and `remap_indices`.
    #[serde(default)]
    pub source_palette: Option<PaletteSpec>,
    /// Optional destination palette enforcing final palette purity across all opaque pixels.
    #[serde(default)]
    pub target_palette: Option<PaletteSpec>,
    /// Explicit `from -> to` color replacements (applied after `remap_indices` if both are set).
    #[serde(default)]
    pub swaps: Vec<PaletteSwapEntry>,
    /// Automatically remap `source_palette[i]` to `target_palette[i % target.len()]`.
    #[serde(default)]
    pub remap_indices: bool,
    /// Alpha binarization cutoff applied before quantization (default `128`).
    #[serde(default = "default_alpha_threshold")]
    pub alpha_threshold: u8,
}

/// Output of a deterministic palette-swap pass, including native PNG, grid preview, and stats.
#[derive(Debug, Clone)]
pub struct RecoloredSprite {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub replaced_pixels: usize,
    pub swapped_colors: BTreeMap<String, String>,
}

/// Decodes a lossless PNG sprite or packed sheet (up to `MAX_SHEET_DIM`) and applies a `PaletteSwapSpec`.
pub fn recolor_png_bytes(
    png_bytes: &[u8],
    spec: &PaletteSwapSpec,
    preview_scale: Option<u32>,
) -> Result<RecoloredSprite, PixError> {
    let mut canvas = decode_bounded_png(png_bytes, MAX_SHEET_DIM)?;
    let (replaced_pixels, swapped_colors) = apply_palette_swap(&mut canvas, spec)?;

    let scale = preview_scale.unwrap_or_else(|| {
        if canvas.width().max(canvas.height()) <= 128 {
            8
        } else {
            4
        }
    });

    let png_bytes = canvas.encode_png()?;
    let preview = canvas.upscale_nearest_with_grid(scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = canvas.stats();

    Ok(RecoloredSprite {
        canvas,
        png_bytes,
        preview_png_bytes,
        stats,
        replaced_pixels,
        swapped_colors,
    })
}

/// Clones `canvas`, applies a `PaletteSwapSpec`, and encodes both `1x` and nearest-neighbor grid PNGs.
pub fn recolor_canvas(
    canvas: &PixelCanvas,
    spec: &PaletteSwapSpec,
    preview_scale: u32,
) -> Result<RecoloredSprite, PixError> {
    let mut out = canvas.clone();
    let (replaced_pixels, swapped_colors) = apply_palette_swap(&mut out, spec)?;
    let png_bytes = out.encode_png()?;
    let preview = out.upscale_nearest_with_grid(preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = out.stats();

    Ok(RecoloredSprite {
        canvas: out,
        png_bytes,
        preview_png_bytes,
        stats,
        replaced_pixels,
        swapped_colors,
    })
}

/// Applies a deterministic palette-swap pass in-place while enforcing Hard Alpha (`0`/`255`)
/// and optional `target_palette` purity.
pub fn apply_palette_swap(
    canvas: &mut PixelCanvas,
    spec: &PaletteSwapSpec,
) -> Result<(usize, BTreeMap<String, String>), PixError> {
    if spec.alpha_threshold == 0 {
        return Err(PixError::InvalidRecipe(
            "alpha_threshold must be 1..=255".into(),
        ));
    }
    if spec.target_palette.is_none() && spec.swaps.is_empty() && !spec.remap_indices {
        return Err(PixError::InvalidRecipe(
            "palette swap spec must define swaps, target_palette, or remap_indices".into(),
        ));
    }

    let source_palette = spec
        .source_palette
        .as_ref()
        .map(Palette::resolve)
        .transpose()?;
    let target_palette = spec
        .target_palette
        .as_ref()
        .map(Palette::resolve)
        .transpose()?;

    if spec.remap_indices && (source_palette.is_none() || target_palette.is_none()) {
        return Err(PixError::InvalidRecipe(
            "remap_indices requires both source_palette and target_palette".into(),
        ));
    }

    let mut color_map: HashMap<[u8; 3], [u8; 3]> = HashMap::new();

    if spec.remap_indices
        && let (Some(src), Some(dst)) = (&source_palette, &target_palette)
    {
        let dst_colors = dst.colors();
        for (idx, &src_rgb) in src.colors().iter().enumerate() {
            color_map.insert(src_rgb, dst_colors[idx % dst_colors.len()]);
        }
    }

    for entry in &spec.swaps {
        let src_rgb = resolve_color_rgb(
            &entry.from,
            source_palette.as_ref().or(target_palette.as_ref()),
            "from",
        )?;
        let mut dst_rgb = resolve_color_rgb(
            &entry.to,
            target_palette.as_ref().or(source_palette.as_ref()),
            "to",
        )?;
        if let Some(dst) = &target_palette {
            dst_rgb = dst.nearest_rgb(dst_rgb);
        }
        color_map.insert(src_rgb, dst_rgb);
    }

    let width = canvas.width() as i32;
    let height = canvas.height() as i32;
    let mut replaced_pixels = 0usize;
    let mut swapped_colors = BTreeMap::new();

    for y in 0..height {
        for x in 0..width {
            let Some(px) = canvas.get_pixel(x, y) else {
                continue;
            };
            if px[3] < spec.alpha_threshold || px[3] == 0 {
                if px != [0, 0, 0, 0] {
                    canvas.set_pixel(x, y, [0, 0, 0, 0], false);
                }
                continue;
            }

            let orig_rgb = [px[0], px[1], px[2]];
            let mut next_rgb = color_map.get(&orig_rgb).copied().unwrap_or(orig_rgb);
            if let Some(dst) = &target_palette {
                next_rgb = dst.nearest_rgb(next_rgb);
            }

            if next_rgb != orig_rgb {
                replaced_pixels += 1;
                swapped_colors
                    .entry(crate::palette::format_hex_rgb(orig_rgb))
                    .or_insert_with(|| crate::palette::format_hex_rgb(next_rgb));
            }

            let next_rgba = [next_rgb[0], next_rgb[1], next_rgb[2], 255];
            if next_rgba != px {
                canvas.set_pixel(x, y, next_rgba, false);
            }
        }
    }

    Ok((replaced_pixels, swapped_colors))
}

fn resolve_color_rgb(
    color: &ColorRef,
    palette: Option<&Palette>,
    side: &str,
) -> Result<[u8; 3], PixError> {
    match color {
        ColorRef::Index(idx) => {
            let pal = palette.ok_or_else(|| {
                PixError::InvalidRecipe(format!(
                    "palette index {idx} in swap '{side}' requires source_palette or target_palette"
                ))
            })?;
            pal.get(*idx)
        }
        ColorRef::Hex(raw) => {
            let [r, g, b, _] = crate::palette::parse_hex_rgba(raw)?;
            Ok([r, g, b])
        }
    }
}

fn decode_bounded_png(bytes: &[u8], max_dim: u32) -> Result<PixelCanvas, PixError> {
    let decoded = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| PixError::InvalidRecipe(format!("invalid PNG input: {e}")))?
        .to_rgba8();
    let (width, height) = decoded.dimensions();
    if width == 0 || height == 0 || width > max_dim || height > max_dim {
        return Err(PixError::InvalidDimensions { width, height });
    }
    let mut canvas = PixelCanvas::new_sheet(width, height)?;
    let (chunks, _) = decoded.as_raw().as_chunks::<4>();
    for y in 0..height {
        for x in 0..width {
            let rgba = chunks[(y * width + x) as usize];
            canvas.set_pixel(x as i32, y as i32, rgba, false);
        }
    }
    Ok(canvas)
}

fn default_alpha_threshold() -> u8 {
    128
}
