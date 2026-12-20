use std::f32::consts::PI;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{CanvasStats, ColorRef, Palette, PaletteSpec, PixError, PixelCanvas};

/// Visual archetype for procedural 2D pixel-art VFX sprite strips.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum FxStyle {
    #[default]
    SlashArc,
    SpinRing,
    Shockwave,
    HitSparks,
    ProjectileBolt,
    ExplosionBurst,
    FlameJet,
    PoisonCloud,
    FrostShatter,
    PortalPulse,
}

/// Declarative multi-frame 2D pixel-art VFX sprite-strip specification.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct FxSpec {
    #[serde(default = "default_fx_dim")]
    pub width: u32,
    #[serde(default = "default_fx_dim")]
    pub height: u32,
    #[serde(default = "default_fx_frames")]
    pub frame_count: u32,
    #[serde(default = "default_fx_fps")]
    pub fps: f32,
    #[serde(default)]
    pub looping: bool,
    #[serde(default)]
    pub style: FxStyle,
    #[serde(default)]
    pub direction_deg: f32,
    #[serde(default = "default_arc_deg")]
    pub arc_deg: f32,
    #[serde(default)]
    pub palette: PaletteSpec,
    pub primary_color: ColorRef,
    #[serde(default)]
    pub core_color: Option<ColorRef>,
    #[serde(default)]
    pub outline_color: Option<ColorRef>,
    #[serde(default)]
    pub seed: u32,
    #[serde(default = "default_fx_preview_scale")]
    pub preview_scale: u32,
}

/// Per-frame coordinates for an FX strip.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct FxFrameMeta {
    pub index: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Packed VFX sprite-strip metadata for Godot `SpriteFrames` / `AnimatedSprite2D`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct FxSheetMeta {
    pub style: FxStyle,
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    pub fps: f32,
    pub looping: bool,
    pub columns: u32,
    pub rows: u32,
    pub frames: Vec<FxFrameMeta>,
}

/// Deterministic VFX strip synthesis output.
#[derive(Debug, Clone)]
pub struct FxOutput {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub meta: FxSheetMeta,
}

/// Synthesizes a multi-frame horizontal 2D pixel VFX sprite strip.
pub fn build_fx_sheet(spec: &FxSpec) -> Result<FxOutput, PixError> {
    if spec.width < 8 || spec.height < 8 || spec.width > 128 || spec.height > 128 {
        return Err(PixError::InvalidDimensions {
            width: spec.width,
            height: spec.height,
        });
    }
    if !(2..=16).contains(&spec.frame_count) {
        return Err(PixError::InvalidRecipe(
            "fx frame_count must be in 2..=16".into(),
        ));
    }
    if !(spec.fps.is_finite() && spec.fps > 0.0 && spec.fps <= 60.0) {
        return Err(PixError::InvalidRecipe("fx fps must be in (0, 60]".into()));
    }

    let palette = Palette::resolve(&spec.palette)?;
    let primary = resolve_snapped(&spec.primary_color, &palette)?;
    let primary_lo = palette.shade_rgb(primary, -1);
    let core = match &spec.core_color {
        Some(c) => resolve_snapped(c, &palette)?,
        None => palette.shade_rgb(primary, 1),
    };
    let outline = match &spec.outline_color {
        Some(c) => Some(resolve_snapped(c, &palette)?),
        None => None,
    };

    let sheet_w = spec.width * spec.frame_count;
    let sheet_h = spec.height;
    let mut sheet = PixelCanvas::new_sheet(sheet_w, sheet_h)?;
    let mut frames_meta = Vec::with_capacity(spec.frame_count as usize);

    for idx in 0..spec.frame_count {
        let mut frame = PixelCanvas::new(spec.width, spec.height)?;
        let t = idx as f32 / (spec.frame_count - 1) as f32;
        render_fx_frame(
            &mut frame,
            spec,
            idx,
            t,
            rgba(primary_lo),
            rgba(primary),
            rgba(core),
        );
        frame.quantize_and_binarize(&palette, 128);
        if let Some(out_rgb) = outline {
            frame.apply_outline(rgba(out_rgb), false);
        }

        let dst_x = idx * spec.width;
        sheet.blit(&frame, dst_x, 0);
        frames_meta.push(FxFrameMeta {
            index: idx,
            x: dst_x,
            y: 0,
            width: spec.width,
            height: spec.height,
        });
    }

    sheet.quantize_and_binarize(&palette, 128);
    let png_bytes = sheet.encode_png()?;
    let preview_png_bytes = sheet
        .upscale_nearest_with_grid(spec.preview_scale, true)?
        .encode_png()?;
    let stats = sheet.stats();

    Ok(FxOutput {
        canvas: sheet,
        png_bytes,
        preview_png_bytes,
        stats,
        meta: FxSheetMeta {
            style: spec.style,
            width: spec.width,
            height: spec.height,
            frame_count: spec.frame_count,
            fps: spec.fps,
            looping: spec.looping,
            columns: spec.frame_count,
            rows: 1,
            frames: frames_meta,
        },
    })
}

/// Returns a sensible built-in `FxSpec` demo (5-frame crescent slash arc).
pub fn demo_fx_spec() -> FxSpec {
    FxSpec {
        width: 32,
        height: 32,
        frame_count: 5,
        fps: 18.0,
        looping: false,
        style: FxStyle::SlashArc,
        direction_deg: 0.0,
        arc_deg: 140.0,
        palette: PaletteSpec::Preset("db16".into()),
        primary_color: ColorRef::Index(13),
        core_color: Some(ColorRef::Index(15)),
        outline_color: Some(ColorRef::Index(0)),
        seed: 7,
        preview_scale: 6,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_fx_frame(
    canvas: &mut PixelCanvas,
    spec: &FxSpec,
    idx: u32,
    t: f32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let w = canvas.width() as f32;
    let h = canvas.height() as f32;
    let cx = w * 0.5;
    let cy = h * 0.5;
    let r_max = (w.min(h) * 0.5 - 2.0).max(3.0);

    match spec.style {
        FxStyle::SlashArc => render_slash_arc(
            canvas,
            cx,
            cy,
            r_max,
            spec.direction_deg,
            spec.arc_deg,
            t,
            c_lo,
            c_mid,
            c_hi,
        ),
        FxStyle::SpinRing => render_spin_ring(
            canvas,
            cx,
            cy,
            r_max,
            idx,
            spec.frame_count,
            c_lo,
            c_mid,
            c_hi,
        ),
        FxStyle::Shockwave => render_shockwave(canvas, cx, cy, r_max, t, c_lo, c_mid, c_hi),
        FxStyle::HitSparks => {
            render_hit_sparks(canvas, cx, cy, r_max, t, spec.seed, c_lo, c_mid, c_hi)
        }
        FxStyle::ProjectileBolt => render_projectile_bolt(
            canvas,
            cx,
            cy,
            r_max,
            spec.direction_deg,
            idx,
            spec.frame_count,
            c_lo,
            c_mid,
            c_hi,
        ),
        FxStyle::ExplosionBurst => {
            render_explosion(canvas, cx, cy, r_max, t, spec.seed, c_lo, c_mid, c_hi)
        }
        FxStyle::FlameJet => render_flame_jet(
            canvas,
            cx,
            h,
            r_max,
            idx,
            spec.frame_count,
            spec.seed,
            c_lo,
            c_mid,
            c_hi,
        ),
        FxStyle::PoisonCloud => render_poison_cloud(
            canvas,
            cx,
            cy,
            r_max,
            idx,
            spec.frame_count,
            spec.seed,
            c_lo,
            c_mid,
            c_hi,
        ),
        FxStyle::FrostShatter => render_frost_shatter(canvas, cx, cy, r_max, t, c_lo, c_mid, c_hi),
        FxStyle::PortalPulse => render_portal_pulse(
            canvas,
            cx,
            cy,
            r_max,
            idx,
            spec.frame_count,
            c_lo,
            c_mid,
            c_hi,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_slash_arc(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    dir_deg: f32,
    arc_deg: f32,
    t: f32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let base_a = dir_deg.to_radians();
    let half_arc = (arc_deg.clamp(30.0, 270.0) * 0.5).to_radians();
    let total_sweep = 2.0 * half_arc;
    let head = base_a - half_arc + total_sweep * (0.55 + 0.45 * t);
    let tail = base_a - half_arc + total_sweep * (t.powf(2.2) * 0.90);
    let r_outer = r_max * (0.86 + 0.10 * t);
    let thickness = ((1.0 - t * 0.55) * r_max * 0.42).max(2.0);
    let span = (head - tail).max(0.12);

    for py in 0..canvas.height() as i32 {
        for px in 0..canvas.width() as i32 {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < (r_outer - thickness) || dist > r_outer {
                continue;
            }
            let ang = dy.atan2(dx);
            let rel_head = wrap_pi(head - ang);
            if rel_head >= 0.0 && rel_head <= span {
                let u = 1.0 - (rel_head / span);
                let radial = (dist - (r_outer - thickness)) / thickness;
                let min_radial = (1.0 - u).powf(1.6) * 0.92;
                if radial >= min_radial {
                    let col = if u > 0.65 && radial > 0.52 {
                        c_hi
                    } else if u > 0.28 {
                        c_mid
                    } else {
                        c_lo
                    };
                    canvas.set_pixel(px, py, col, false);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_spin_ring(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    idx: u32,
    count: u32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let phase = (idx as f32 / count as f32) * 2.0 * PI;
    let r_outer = r_max * 0.92;
    let r_inner = r_max * 0.56;
    for py in 0..canvas.height() as i32 {
        for px in 0..canvas.width() as i32 {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < r_inner || dist > r_outer {
                continue;
            }
            let ang = dy.atan2(dx) - phase;
            let lobe = ((ang * 2.0).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            if lobe > 0.22 {
                let radial = (dist - r_inner) / (r_outer - r_inner);
                let col = if lobe > 0.78 && radial > 0.5 {
                    c_hi
                } else if lobe > 0.45 {
                    c_mid
                } else {
                    c_lo
                };
                canvas.set_pixel(px, py, col, false);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_shockwave(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    t: f32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let r_outer = 2.0 + (r_max - 2.0) * (1.0 - (1.0 - t) * (1.0 - t));
    let thick = ((1.0 - t * 0.65) * 4.0).max(1.4);
    for py in 0..canvas.height() as i32 {
        for px in 0..canvas.width() as i32 {
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist >= r_outer - thick && dist <= r_outer {
                let col = if t < 0.35 || dist > r_outer - 1.2 {
                    c_hi
                } else if dist > r_outer - thick * 0.6 {
                    c_mid
                } else {
                    c_lo
                };
                canvas.set_pixel(px, py, col, false);
            }
        }
    }
    if t < 0.5 {
        canvas.draw_line(
            (cx - 2.0) as i32,
            cy as i32,
            (cx + 2.0) as i32,
            cy as i32,
            c_hi,
            false,
        );
        canvas.draw_line(
            cx as i32,
            (cy - 2.0) as i32,
            cx as i32,
            (cy + 2.0) as i32,
            c_hi,
            false,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_hit_sparks(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    t: f32,
    seed: u32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    if t < 0.35 {
        let r = (r_max * 0.36 * (1.0 - t)).max(1.5) as i32;
        canvas.draw_ellipse(
            cx as i32 - r,
            cy as i32 - r,
            (r * 2).max(2),
            (r * 2).max(2),
            c_hi,
            false,
        );
    }
    let rays = 8;
    for i in 0..rays {
        let jitter = ((hash_u32(seed ^ i as u32) % 21) as f32 - 10.0).to_radians();
        let ang = (i as f32 / rays as f32) * 2.0 * PI + jitter;
        let start_r = r_max * (0.15 + 0.55 * t);
        let end_r = (start_r + r_max * (0.45 * (1.0 - t * 0.5))).min(r_max);
        let x0 = (cx + ang.cos() * start_r).round() as i32;
        let y0 = (cy + ang.sin() * start_r).round() as i32;
        let x1 = (cx + ang.cos() * end_r).round() as i32;
        let y1 = (cy + ang.sin() * end_r).round() as i32;
        let col = if t < 0.45 {
            c_hi
        } else if i % 2 == 0 {
            c_mid
        } else {
            c_lo
        };
        canvas.draw_line(x0, y0, x1, y1, col, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_projectile_bolt(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    dir_deg: f32,
    idx: u32,
    count: u32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let ang = dir_deg.to_radians();
    let dx = ang.cos();
    let dy = ang.sin();
    let pulse = ((idx as f32 / count as f32) * 2.0 * PI).sin();
    let tip_x = (cx + dx * r_max * 0.55).round() as i32;
    let tip_y = (cy + dy * r_max * 0.55).round() as i32;
    let tail_x = (cx - dx * r_max * (0.55 + 0.15 * pulse)).round() as i32;
    let tail_y = (cy - dy * r_max * (0.55 + 0.15 * pulse)).round() as i32;

    canvas.draw_capsule(tail_x, tail_y, tip_x, tip_y, 2.2, c_lo, false);
    canvas.draw_capsule(
        (cx - dx * 2.0) as i32,
        (cy - dy * 2.0) as i32,
        tip_x,
        tip_y,
        1.5,
        c_mid,
        false,
    );
    let head_r = if idx.is_multiple_of(2) { 2.0 } else { 1.4 };
    canvas.draw_capsule(
        cx.round() as i32,
        cy.round() as i32,
        tip_x,
        tip_y,
        head_r,
        c_hi,
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_explosion(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    t: f32,
    seed: u32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let blobs = 6;
    let spread = r_max * 0.55 * t;
    let blob_r = (r_max * (0.42 * (1.0 - t * 0.45))).max(1.5);
    for i in 0..blobs {
        let ang =
            (i as f32 / blobs as f32) * 2.0 * PI + (hash_u32(seed + i as u32) % 30) as f32 * 0.02;
        let bx = cx + ang.cos() * spread;
        let by = cy + ang.sin() * spread;
        let d = (blob_r * 2.0).round() as i32;
        let col = if t < 0.3 {
            c_hi
        } else if t < 0.7 {
            c_mid
        } else {
            c_lo
        };
        canvas.draw_ellipse((bx - blob_r) as i32, (by - blob_r) as i32, d, d, col, false);
    }
    if t < 0.55 {
        let cr = (r_max * 0.45 * (1.0 - t)).max(1.5);
        let d = (cr * 2.0).round() as i32;
        canvas.draw_ellipse((cx - cr) as i32, (cy - cr) as i32, d, d, c_hi, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_flame_jet(
    canvas: &mut PixelCanvas,
    cx: f32,
    h: f32,
    r_max: f32,
    idx: u32,
    count: u32,
    seed: u32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let phase = (idx as f32 / count as f32) * 2.0 * PI;
    let sway = (phase.sin() * (r_max * 0.18)).round() as i32;
    let base_y = (h - 3.0) as i32;
    let tip_y = (h * 0.18 + phase.cos() * 2.0).round() as i32;
    canvas.draw_capsule(
        cx as i32,
        base_y,
        cx as i32 + sway,
        tip_y,
        r_max * 0.38,
        c_lo,
        false,
    );
    canvas.draw_capsule(
        cx as i32,
        base_y - 1,
        cx as i32 + sway / 2,
        tip_y + 3,
        r_max * 0.25,
        c_mid,
        false,
    );
    canvas.draw_capsule(
        cx as i32,
        base_y - 2,
        cx as i32,
        (tip_y + base_y) / 2,
        r_max * 0.14,
        c_hi,
        false,
    );

    // Rising spark pixel
    let spark_y =
        ((base_y - 4) - ((idx * 3 + (hash_u32(seed) % 5)) as i32 % (base_y - tip_y).max(2))).max(2);
    canvas.set_pixel(cx as i32 - sway, spark_y, c_hi, false);
}

#[allow(clippy::too_many_arguments)]
fn render_poison_cloud(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    idx: u32,
    count: u32,
    seed: u32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let phase = (idx as f32 / count as f32) * 2.0 * PI;
    for i in 0..4 {
        let ang = (i as f32 / 4.0) * 2.0 * PI + phase;
        let bx = cx + ang.cos() * (r_max * 0.30);
        let by = cy + ang.sin() * (r_max * 0.22);
        let r = (r_max * 0.36).round() as i32;
        canvas.draw_ellipse(bx as i32 - r, by as i32 - r, r * 2, r * 2, c_lo, false);
    }
    let cr = (r_max * 0.42).round() as i32;
    canvas.draw_ellipse(cx as i32 - cr, cy as i32 - cr, cr * 2, cr * 2, c_mid, false);
    // Rising bubble highlights
    let b0x = (cx - 2.0 + ((hash_u32(seed + idx) % 5) as f32 - 2.0)) as i32;
    let b0y = (cy + 3.0 - ((idx * 2) % 6) as f32) as i32;
    canvas.draw_ellipse(b0x - 1, b0y - 1, 3, 3, c_hi, false);
}

#[allow(clippy::too_many_arguments)]
fn render_frost_shatter(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    t: f32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let inner = r_max * (0.1 + 0.55 * t);
    let outer = r_max * (0.45 + 0.50 * t);
    for i in 0..6 {
        let ang = (i as f32 / 6.0) * 2.0 * PI;
        let x0 = (cx + ang.cos() * inner).round() as i32;
        let y0 = (cy + ang.sin() * inner).round() as i32;
        let x1 = (cx + ang.cos() * outer).round() as i32;
        let y1 = (cy + ang.sin() * outer).round() as i32;
        canvas.draw_capsule(x0, y0, x1, y1, 1.1, c_lo, false);
        canvas.draw_line(x0, y0, x1, y1, if t < 0.5 { c_hi } else { c_mid }, false);
    }
    if t < 0.5 {
        canvas.draw_ellipse(cx as i32 - 2, cy as i32 - 2, 4, 4, c_hi, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_portal_pulse(
    canvas: &mut PixelCanvas,
    cx: f32,
    cy: f32,
    r_max: f32,
    idx: u32,
    count: u32,
    c_lo: [u8; 4],
    c_mid: [u8; 4],
    c_hi: [u8; 4],
) {
    let phase = idx as f32 / count as f32;
    let r1 = (r_max * (0.35 + 0.55 * phase)).round() as i32;
    let r2 = (r_max * (0.35 + 0.55 * ((phase + 0.5) % 1.0))).round() as i32;
    draw_diamond_ring(canvas, cx as i32, cy as i32, r1, c_mid);
    draw_diamond_ring(canvas, cx as i32, cy as i32, r2, c_lo);
    canvas.draw_ellipse(cx as i32 - 2, cy as i32 - 2, 4, 4, c_hi, false);
}

fn draw_diamond_ring(canvas: &mut PixelCanvas, cx: i32, cy: i32, r: i32, col: [u8; 4]) {
    let r = r.max(2);
    canvas.draw_line(cx, cy - r, cx + r, cy, col, false);
    canvas.draw_line(cx + r, cy, cx, cy + r, col, false);
    canvas.draw_line(cx, cy + r, cx - r, cy, col, false);
    canvas.draw_line(cx - r, cy, cx, cy - r, col, false);
}

fn wrap_pi(mut a: f32) -> f32 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn resolve_snapped(c: &ColorRef, palette: &Palette) -> Result<[u8; 3], PixError> {
    let [r, g, b, _] = c.resolve(palette)?;
    Ok(palette.nearest_rgb([r, g, b]))
}

fn rgba(rgb: [u8; 3]) -> [u8; 4] {
    [rgb[0], rgb[1], rgb[2], 255]
}

fn default_fx_dim() -> u32 {
    32
}

fn default_fx_frames() -> u32 {
    5
}

fn default_fx_fps() -> f32 {
    16.0
}

fn default_arc_deg() -> f32 {
    140.0
}

fn default_fx_preview_scale() -> u32 {
    6
}
