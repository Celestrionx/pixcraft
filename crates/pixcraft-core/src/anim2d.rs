use std::f32::consts::PI;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    CanvasStats, ColorRef, Palette, PixError, PixelCanvas, SpriteRecipe, compose_sprite,
    demo_sprite_recipe,
};

/// Procedural 2D pixel-locked motion archetype applied to a `SpriteRecipe`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SpriteMotion {
    /// Vertical pixel-locked idle bobbing cycle.
    #[default]
    Bob,
    /// Ground-anchored nearest-neighbor squash-and-stretch pulse.
    SquashStretch,
    /// Retro combat hit-flash alternating normal frames with solid palette flash silhouettes.
    HitFlash,
    /// Nearest-neighbor stepped rotation around sprite center (zero mixels).
    RotateSnap,
    /// Exterior 1px outline pulse leaving interior silhouette pixels untouched.
    PulseOutline,
    /// Horizontal combat tremor / charge shake.
    Shiver,
}

/// Declarative 2D sprite flipbook animation specification.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct SpriteAnimSpec {
    pub recipe: SpriteRecipe,
    #[serde(default)]
    pub motion: SpriteMotion,
    #[serde(default = "default_anim_frames")]
    pub frame_count: u32,
    #[serde(default = "default_anim_fps")]
    pub fps: f32,
    #[serde(default = "default_true")]
    pub looping: bool,
    #[serde(default = "default_amplitude")]
    pub amplitude: f32,
    #[serde(default)]
    pub flash_color: Option<ColorRef>,
    #[serde(default = "default_anim_preview_scale")]
    pub preview_scale: u32,
}

/// Per-frame coordinates in an animated 2D sprite strip.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SpriteAnimFrameMeta {
    pub index: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Packed 2D sprite animation strip metadata for Godot `SpriteFrames`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct SpriteAnimMeta {
    pub name: String,
    pub motion: SpriteMotion,
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    pub fps: f32,
    pub looping: bool,
    pub columns: u32,
    pub rows: u32,
    pub frames: Vec<SpriteAnimFrameMeta>,
}

/// Deterministic 2D sprite animation synthesis output.
#[derive(Debug, Clone)]
pub struct SpriteAnimOutput {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub meta: SpriteAnimMeta,
}

/// Synthesizes a multi-frame 2D pixel-locked animation strip from a `SpriteRecipe`.
pub fn animate_sprite(spec: &SpriteAnimSpec) -> Result<SpriteAnimOutput, PixError> {
    if spec.frame_count < 2 || spec.frame_count > 32 {
        return Err(PixError::InvalidRecipe(format!(
            "sprite animation frame_count must be 2..=32 (got {})",
            spec.frame_count
        )));
    }
    if spec.fps <= 0.0 || !spec.fps.is_finite() {
        return Err(PixError::InvalidRecipe(
            "sprite animation fps must be > 0".into(),
        ));
    }

    let base = compose_sprite(&spec.recipe)?;
    let palette = Palette::resolve(&spec.recipe.palette)?;
    let flash_rgb = match &spec.flash_color {
        Some(c) => {
            let rgba = c.resolve(&palette)?;
            palette.nearest_rgb([rgba[0], rgba[1], rgba[2]])
        }
        None => brightest_color(&palette),
    };

    let fw = base.canvas.width();
    let fh = base.canvas.height();
    let sheet_w = fw * spec.frame_count;
    let mut sheet = PixelCanvas::new_sheet(sheet_w, fh)?;
    let mut frames = Vec::with_capacity(spec.frame_count as usize);

    let (cx, cy, bottom_y) = match base.stats.bounding_box {
        Some([min_x, min_y, max_x, max_y]) => (
            (min_x as f32 + max_x as f32) * 0.5,
            (min_y as f32 + max_y as f32) * 0.5,
            max_y as f32 + 0.5,
        ),
        None => (fw as f32 * 0.5, fh as f32 * 0.5, fh as f32),
    };

    let amp = spec.amplitude.clamp(0.1, 4.0);
    for idx in 0..spec.frame_count {
        let t = idx as f32 / spec.frame_count as f32;
        let frame_canvas = match spec.motion {
            SpriteMotion::Bob => {
                let dy = (-(t * 2.0 * PI).sin() * amp).round() as i32;
                shift_canvas(&base.canvas, 0, dy)?
            }
            SpriteMotion::Shiver => {
                let step = amp.round().max(1.0) as i32;
                let dx = match idx % 4 {
                    1 => step,
                    3 => -step,
                    _ => 0,
                };
                shift_canvas(&base.canvas, dx, 0)?
            }
            SpriteMotion::SquashStretch => {
                let wave = (t * 2.0 * PI).sin();
                let sy = (1.0 + wave * 0.18 * amp).clamp(0.6, 1.5);
                let sx = (1.0 / sy).clamp(0.6, 1.5);
                squash_canvas(&base.canvas, cx, bottom_y, sx, sy)?
            }
            SpriteMotion::HitFlash => {
                if idx % 2 == 1 {
                    solid_flash_canvas(&base.canvas, flash_rgb)?
                } else {
                    base.canvas.clone()
                }
            }
            SpriteMotion::RotateSnap => {
                let angle = t * 2.0 * PI * amp;
                rotate_nearest_canvas(&base.canvas, cx, cy, angle)?
            }
            SpriteMotion::PulseOutline => {
                if idx % 2 == 1 {
                    pulse_outline_canvas(&base.canvas, flash_rgb)?
                } else {
                    base.canvas.clone()
                }
            }
        };

        let ox = idx * fw;
        sheet.blit(&frame_canvas, ox, 0);
        frames.push(SpriteAnimFrameMeta {
            index: idx,
            x: ox,
            y: 0,
            width: fw,
            height: fh,
        });
    }

    let png_bytes = sheet.encode_png()?;
    let preview = sheet.upscale_nearest_with_grid(spec.preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = sheet.stats();

    let name = match spec.motion {
        SpriteMotion::Bob => "bob",
        SpriteMotion::SquashStretch => "squash_stretch",
        SpriteMotion::HitFlash => "hit_flash",
        SpriteMotion::RotateSnap => "rotate_snap",
        SpriteMotion::PulseOutline => "pulse_outline",
        SpriteMotion::Shiver => "shiver",
    }
    .to_string();

    Ok(SpriteAnimOutput {
        canvas: sheet,
        png_bytes,
        preview_png_bytes,
        stats,
        meta: SpriteAnimMeta {
            name,
            motion: spec.motion,
            width: fw,
            height: fh,
            frame_count: spec.frame_count,
            fps: spec.fps,
            looping: spec.looping,
            columns: spec.frame_count,
            rows: 1,
            frames,
        },
    })
}

/// Built-in 4-frame bobbing knight helm animation spec for quick CLI/test runs.
pub fn demo_sprite_anim_spec() -> SpriteAnimSpec {
    SpriteAnimSpec {
        recipe: demo_sprite_recipe(),
        motion: SpriteMotion::Bob,
        frame_count: 4,
        fps: 8.0,
        looping: true,
        amplitude: 1.0,
        flash_color: None,
        preview_scale: 4,
    }
}

fn brightest_color(palette: &Palette) -> [u8; 3] {
    palette
        .colors()
        .iter()
        .copied()
        .max_by_key(|c| 299 * u32::from(c[0]) + 587 * u32::from(c[1]) + 114 * u32::from(c[2]))
        .unwrap_or([255, 255, 255])
}

fn shift_canvas(src: &PixelCanvas, dx: i32, dy: i32) -> Result<PixelCanvas, PixError> {
    let mut out = PixelCanvas::new(src.width(), src.height())?;
    for y in 0..src.height() as i32 {
        for x in 0..src.width() as i32 {
            if let Some(px) = src.get_pixel(x, y)
                && px[3] > 0
            {
                out.set_pixel(x + dx, y + dy, px, false);
            }
        }
    }
    Ok(out)
}

fn squash_canvas(
    src: &PixelCanvas,
    anchor_x: f32,
    anchor_y: f32,
    sx: f32,
    sy: f32,
) -> Result<PixelCanvas, PixError> {
    let mut out = PixelCanvas::new(src.width(), src.height())?;
    for y in 0..src.height() as i32 {
        for x in 0..src.width() as i32 {
            let src_x = ((x as f32 - anchor_x) / sx + anchor_x).round() as i32;
            let src_y = ((y as f32 + 0.5 - anchor_y) / sy + anchor_y - 0.5).round() as i32;
            if let Some(px) = src.get_pixel(src_x, src_y)
                && px[3] > 0
            {
                out.set_pixel(x, y, px, false);
            }
        }
    }
    Ok(out)
}

fn rotate_nearest_canvas(
    src: &PixelCanvas,
    cx: f32,
    cy: f32,
    angle: f32,
) -> Result<PixelCanvas, PixError> {
    let mut out = PixelCanvas::new(src.width(), src.height())?;
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    for y in 0..src.height() as i32 {
        for x in 0..src.width() as i32 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let src_x = (dx * cos_a + dy * sin_a + cx).round() as i32;
            let src_y = (-dx * sin_a + dy * cos_a + cy).round() as i32;
            if let Some(px) = src.get_pixel(src_x, src_y)
                && px[3] > 0
            {
                out.set_pixel(x, y, px, false);
            }
        }
    }
    Ok(out)
}

fn solid_flash_canvas(src: &PixelCanvas, flash_rgb: [u8; 3]) -> Result<PixelCanvas, PixError> {
    let mut out = PixelCanvas::new(src.width(), src.height())?;
    let flash_rgba = [flash_rgb[0], flash_rgb[1], flash_rgb[2], 255];
    for y in 0..src.height() as i32 {
        for x in 0..src.width() as i32 {
            if let Some(px) = src.get_pixel(x, y)
                && px[3] > 0
            {
                out.set_pixel(x, y, flash_rgba, false);
            }
        }
    }
    Ok(out)
}

fn pulse_outline_canvas(src: &PixelCanvas, flash_rgb: [u8; 3]) -> Result<PixelCanvas, PixError> {
    let mut out = src.clone();
    let flash_rgba = [flash_rgb[0], flash_rgb[1], flash_rgb[2], 255];
    let offsets = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    for y in 0..src.height() as i32 {
        for x in 0..src.width() as i32 {
            let Some(px) = src.get_pixel(x, y) else {
                continue;
            };
            if px[3] == 0 {
                continue;
            }
            let touches_empty = offsets
                .iter()
                .any(|&(ox, oy)| src.get_pixel(x + ox, y + oy).is_none_or(|p| p[3] == 0));
            if touches_empty {
                out.set_pixel(x, y, flash_rgba, false);
            }
        }
    }
    Ok(out)
}

fn default_anim_frames() -> u32 {
    4
}

fn default_anim_fps() -> f32 {
    8.0
}

fn default_true() -> bool {
    true
}

fn default_amplitude() -> f32 {
    1.0
}

fn default_anim_preview_scale() -> u32 {
    4
}
