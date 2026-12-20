use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{CanvasStats, ColorRef, Palette, PaletteSpec, PixError, PixelCanvas};

/// Visual archetype for pixel-art 9-slice UI panels and widgets.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiStyle {
    #[default]
    ObsidianGold,
    CarvedStone,
    CrimsonBoss,
    ParchmentMap,
    RecessedSlot,
    BevelButton,
    GaugeFrame,
}

/// Interactive visual state for buttons, slots, and frames.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum UiState {
    #[default]
    Normal,
    Hover,
    Pressed,
    Disabled,
}

/// Corner ornament carved strictly within the non-stretched 9-slice corner patches.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CornerMotif {
    None,
    #[default]
    Rivet,
    Gem,
    Skull,
    Fang,
}

/// Declarative 9-slice pixel-art UI synthesis specification.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct UiPanelSpec {
    #[serde(default = "default_panel_dim")]
    pub width: u32,
    #[serde(default = "default_panel_dim")]
    pub height: u32,
    #[serde(default = "default_border")]
    pub border: u32,
    #[serde(default)]
    pub style: UiStyle,
    #[serde(default)]
    pub state: UiState,
    #[serde(default)]
    pub corner_motif: CornerMotif,
    #[serde(default)]
    pub palette: PaletteSpec,
    pub frame_color: ColorRef,
    #[serde(default)]
    pub trim_color: Option<ColorRef>,
    #[serde(default)]
    pub fill_color: Option<ColorRef>,
    #[serde(default)]
    pub outline_color: Option<ColorRef>,
    #[serde(default)]
    pub seed: u32,
    #[serde(default = "default_ui_preview_scale")]
    pub preview_scale: u32,
}

/// Godot `NinePatchRect` / `StyleBoxTexture` 9-slice margin metadata.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct NineSliceMeta {
    pub style: UiStyle,
    pub state: UiState,
    pub width: u32,
    pub height: u32,
    pub patch_margin_left: u32,
    pub patch_margin_top: u32,
    pub patch_margin_right: u32,
    pub patch_margin_bottom: u32,
    pub content_margin_left: u32,
    pub content_margin_top: u32,
    pub content_margin_right: u32,
    pub content_margin_bottom: u32,
}

/// Deterministic 9-slice UI widget synthesis result.
#[derive(Debug, Clone)]
pub struct UiPanelOutput {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub meta: NineSliceMeta,
}

/// Synthesizes a palette-locked pixel-art 9-slice UI panel, button, slot, or gauge frame.
pub fn build_ui_panel(spec: &UiPanelSpec) -> Result<UiPanelOutput, PixError> {
    if spec.width < 16 || spec.height < 16 {
        return Err(PixError::InvalidDimensions {
            width: spec.width,
            height: spec.height,
        });
    }
    if spec.border < 3 || spec.border > 16 {
        return Err(PixError::InvalidRecipe(
            "ui panel border must be in 3..=16".into(),
        ));
    }
    let min_dim = spec.width.min(spec.height);
    if spec.border * 2 + 2 > min_dim {
        return Err(PixError::InvalidRecipe(format!(
            "border {} too thick for {}x{} panel (requires border*2+2 <= min_dim)",
            spec.border, spec.width, spec.height
        )));
    }

    let palette = Palette::resolve(&spec.palette)?;
    let mut canvas = PixelCanvas::new(spec.width, spec.height)?;

    let frame_base = resolve_snapped(&spec.frame_color, &palette)?;
    let frame_hi = palette.shade_rgb(frame_base, 1);
    let frame_lo = palette.shade_rgb(frame_base, -1);

    let trim_base = match &spec.trim_color {
        Some(c) => resolve_snapped(c, &palette)?,
        None => frame_hi,
    };
    let trim_hi = palette.shade_rgb(trim_base, 1);
    let trim_lo = palette.shade_rgb(trim_base, -1);

    let outline_rgb = match &spec.outline_color {
        Some(c) => Some(resolve_snapped(c, &palette)?),
        None => Some(frame_lo),
    };

    let fill_rgb = match &spec.fill_color {
        Some(c) => Some(resolve_snapped(c, &palette)?),
        None if spec.style == UiStyle::GaugeFrame => None,
        None => Some(frame_lo),
    };

    let w = spec.width as i32;
    let h = spec.height as i32;
    let b = spec.border as i32;

    let (eff_frame, eff_hi, eff_lo, eff_trim) = match spec.state {
        UiState::Normal => (frame_base, frame_hi, frame_lo, trim_base),
        UiState::Hover => (frame_hi, frame_hi, frame_base, trim_hi),
        UiState::Pressed => (frame_lo, frame_lo, frame_hi, trim_lo),
        UiState::Disabled => (frame_lo, frame_base, frame_lo, trim_lo),
    };

    // 1. Interior fill (skipped for hollow GaugeFrame when fill_color is None).
    if let Some(fill) = fill_rgb {
        let fill_shade = match spec.state {
            UiState::Hover => palette.shade_rgb(fill, 1),
            UiState::Pressed | UiState::Disabled => palette.shade_rgb(fill, -1),
            UiState::Normal => fill,
        };
        canvas.fill_rect(b, b, w - 2 * b, h - 2 * b, rgba(fill_shade), false);

        // Subtle stone/parchment interior grain strictly outside corners so 9-slice tiles cleanly.
        if matches!(spec.style, UiStyle::CarvedStone | UiStyle::ParchmentMap) {
            let grain_rgb = palette.shade_rgb(fill_shade, -1);
            for py in b..(h - b) {
                for px in b..(w - b) {
                    if hash2d(px, py, spec.seed).is_multiple_of(19) {
                        canvas.set_pixel(px, py, rgba(grain_rgb), false);
                    }
                }
            }
        }
    }

    // 2. Outer frame ring [0..w, 0..h) excluding interior [b..w-b, b..h-b).
    let recessed = matches!(spec.style, UiStyle::RecessedSlot | UiStyle::GaugeFrame)
        || spec.state == UiState::Pressed;
    let (tl_bevel, br_bevel) = if recessed {
        (eff_lo, eff_hi)
    } else {
        (eff_hi, eff_lo)
    };

    for py in 0..h {
        for px in 0..w {
            if px >= b && px < w - b && py >= b && py < h - b {
                continue;
            }
            if is_chamfer_corner(px, py, w, h) {
                continue;
            }

            let d_left = px;
            let d_right = w - 1 - px;
            let d_top = py;
            let d_bottom = h - 1 - py;
            let edge_dist = d_left.min(d_right).min(d_top).min(d_bottom);

            let col = if edge_dist == 0 {
                outline_rgb.unwrap_or(eff_lo)
            } else if edge_dist == 1 {
                if d_top == 1 || d_left == 1 {
                    tl_bevel
                } else {
                    br_bevel
                }
            } else if edge_dist == b - 1 {
                // Innermost lip bordering content area.
                match spec.style {
                    UiStyle::ObsidianGold | UiStyle::CrimsonBoss | UiStyle::ParchmentMap => {
                        eff_trim
                    }
                    UiStyle::GaugeFrame => {
                        if d_top == b - 1 || d_left == b - 1 {
                            eff_lo
                        } else {
                            eff_hi
                        }
                    }
                    _ => {
                        if d_top == b - 1 || d_left == b - 1 {
                            br_bevel
                        } else {
                            tl_bevel
                        }
                    }
                }
            } else if matches!(spec.style, UiStyle::CarvedStone | UiStyle::ObsidianGold)
                && (d_top == edge_dist || d_bottom == edge_dist)
                && (px + (spec.seed as i32)) % 8 == 0
                && px >= b
                && px < w - b
            {
                // Masonry seam ticks along horizontal stone/obsidian bands.
                eff_lo
            } else if matches!(spec.style, UiStyle::CarvedStone | UiStyle::ObsidianGold)
                && (d_left == edge_dist || d_right == edge_dist)
                && (py + (spec.seed as i32)) % 8 == 0
                && py >= b
                && py < h - b
            {
                eff_lo
            } else if spec.style == UiStyle::BevelButton && edge_dist == 2 {
                eff_trim
            } else {
                eff_frame
            };

            canvas.set_pixel(px, py, rgba(col), false);
        }
    }

    // 3. Re-assert inner drop shadow for recessed wells and pressed buttons.
    if matches!(spec.style, UiStyle::RecessedSlot) || spec.state == UiState::Pressed {
        let shadow = fill_rgb.map(|c| palette.shade_rgb(c, -1)).unwrap_or(eff_lo);
        for px in b..(w - b) {
            canvas.set_pixel(px, b, rgba(shadow), false);
        }
        for py in b..(h - b) {
            canvas.set_pixel(b, py, rgba(shadow), false);
        }
    }

    // 4. Gauge tick notches along top inner edge for GaugeFrame.
    if spec.style == UiStyle::GaugeFrame {
        for px in (b + 2)..(w - b - 1) {
            if (px - b) % 6 == 0 {
                canvas.set_pixel(px, b - 1, rgba(eff_trim), false);
            }
        }
    }

    // 5. Stamp corner ornaments strictly inside [1..b-1, 1..b-1] mirrored to all 4 corners.
    if spec.corner_motif != CornerMotif::None && b >= 4 {
        stamp_corners(
            &mut canvas,
            w,
            h,
            b,
            spec.corner_motif,
            eff_trim,
            trim_hi,
            outline_rgb.unwrap_or(eff_lo),
        );
    }

    canvas.quantize_and_binarize(&palette, 128);
    let png_bytes = canvas.encode_png()?;
    let preview = canvas.upscale_nearest_with_grid(spec.preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = canvas.stats();

    let pad = spec.border + 2;
    Ok(UiPanelOutput {
        canvas,
        png_bytes,
        preview_png_bytes,
        stats,
        meta: NineSliceMeta {
            style: spec.style,
            state: spec.state,
            width: spec.width,
            height: spec.height,
            patch_margin_left: spec.border,
            patch_margin_top: spec.border,
            patch_margin_right: spec.border,
            patch_margin_bottom: spec.border,
            content_margin_left: pad,
            content_margin_top: pad,
            content_margin_right: pad,
            content_margin_bottom: pad,
        },
    })
}

/// Built-in 48x48 obsidian-and-gold UI panel recipe for CLI/test verification.
pub fn demo_ui_panel_spec() -> UiPanelSpec {
    UiPanelSpec {
        width: 48,
        height: 48,
        border: 6,
        style: UiStyle::ObsidianGold,
        state: UiState::Normal,
        corner_motif: CornerMotif::Gem,
        palette: PaletteSpec::Custom(vec![
            "#0a0812".into(),
            "#171226".into(),
            "#221a38".into(),
            "#4c3a7a".into(),
            "#78716c".into(),
            "#92400e".into(),
            "#d97706".into(),
            "#f5c542".into(),
            "#ffe27a".into(),
            "#ef4444".into(),
            "#991b1b".into(),
        ]),
        frame_color: ColorRef::Hex("#4c3a7a".into()),
        trim_color: Some(ColorRef::Hex("#f5c542".into())),
        fill_color: Some(ColorRef::Hex("#171226".into())),
        outline_color: Some(ColorRef::Hex("#0a0812".into())),
        seed: 7,
        preview_scale: 8,
    }
}

#[allow(clippy::too_many_arguments)]
fn stamp_corners(
    canvas: &mut PixelCanvas,
    w: i32,
    h: i32,
    b: i32,
    motif: CornerMotif,
    trim: [u8; 3],
    trim_hi: [u8; 3],
    dark: [u8; 3],
) {
    let mut put = |lx: i32, ly: i32, rgb: [u8; 3]| {
        let coords = [
            (lx, ly),
            (w - 1 - lx, ly),
            (lx, h - 1 - ly),
            (w - 1 - lx, h - 1 - ly),
        ];
        for (px, py) in coords {
            if px >= 1 && px < w - 1 && py >= 1 && py < h - 1 {
                canvas.set_pixel(px, py, rgba(rgb), false);
            }
        }
    };

    let cx = (b / 2).max(2).min(b - 2);
    match motif {
        CornerMotif::None => {}
        CornerMotif::Rivet => {
            put(cx, cx, trim_hi);
            put(cx - 1, cx, dark);
            put(cx, cx - 1, trim);
        }
        CornerMotif::Gem => {
            put(cx, cx, trim_hi);
            put(cx - 1, cx, trim);
            put(cx + 1, cx, trim);
            put(cx, cx - 1, trim);
            put(cx, cx + 1, dark);
        }
        CornerMotif::Skull => {
            put(cx, cx - 1, trim_hi);
            put(cx - 1, cx, trim);
            put(cx, cx, dark);
            put(cx + 1, cx, trim);
            put(cx, cx + 1, trim);
        }
        CornerMotif::Fang => {
            put(cx - 1, cx - 1, trim_hi);
            put(cx, cx, trim);
            put(cx + 1, cx + 1, trim_hi);
            put(cx - 1, cx + 1, dark);
        }
    }
}

fn is_chamfer_corner(x: i32, y: i32, w: i32, h: i32) -> bool {
    (x == 0 || x == w - 1) && (y == 0 || y == h - 1)
}

fn resolve_snapped(color: &ColorRef, palette: &Palette) -> Result<[u8; 3], PixError> {
    let raw = color.resolve(palette)?;
    Ok(palette.nearest_rgb([raw[0], raw[1], raw[2]]))
}

fn rgba(rgb: [u8; 3]) -> [u8; 4] {
    [rgb[0], rgb[1], rgb[2], 255]
}

fn hash2d(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn default_panel_dim() -> u32 {
    48
}

fn default_border() -> u32 {
    6
}

fn default_ui_preview_scale() -> u32 {
    8
}
