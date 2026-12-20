use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{PixError, PixelCanvas};

/// Built-in fixed-grid monochrome pixel bitmap fonts (zero anti-aliasing).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PixelFont {
    /// 3x5 ultra-compact glyph grid for 16x16 keycaps, HUD counters, and badges.
    #[default]
    Compact3x5,
    /// 5x7 crisp pixel font for item cards, labels, and UI headers.
    Standard5x7,
}

/// Parameters for drawing deterministic bitmap text onto a `PixelCanvas`.
#[derive(Debug, Clone, Copy)]
pub struct TextDraw<'a> {
    pub text: &'a str,
    pub x: i32,
    pub y: i32,
    pub font: PixelFont,
    pub color: [u8; 4],
    pub shadow: Option<[u8; 4]>,
    pub scale: u32,
    pub spacing: u32,
    pub mirror_x: bool,
}

/// Returns `(glyph_width, glyph_height)` in base pixels for `font`.
pub fn glyph_dimensions(font: PixelFont) -> (u32, u32) {
    match font {
        PixelFont::Compact3x5 => (3, 5),
        PixelFont::Standard5x7 => (5, 7),
    }
}

/// Measures the exact bounding `(width, height)` in pixels of `text` for integer `scale` and `spacing`.
pub fn measure_text(
    text: &str,
    font: PixelFont,
    scale: u32,
    spacing: u32,
) -> Result<(u32, u32), PixError> {
    validate_text_params(text, scale, spacing)?;
    let (gw, gh) = glyph_dimensions(font);
    let mut max_w = 0u32;
    let lines: Vec<&str> = text.split('\n').collect();

    for line in &lines {
        let chars = line.chars().count() as u32;
        if chars == 0 {
            continue;
        }
        let line_w = chars * gw * scale + (chars - 1) * spacing * scale;
        max_w = max_w.max(line_w);
    }

    let line_count = lines.len() as u32;
    let height = line_count * gh * scale + (line_count - 1) * scale;
    Ok((max_w, height))
}

/// Renders crisp, pixel-locked bitmap text onto `canvas` with optional scaled 1px drop shadow.
pub fn draw_text(canvas: &mut PixelCanvas, opts: &TextDraw<'_>) -> Result<(), PixError> {
    validate_text_params(opts.text, opts.scale, opts.spacing)?;

    if let Some(shadow_color) = opts.shadow {
        let off = opts.scale as i32;
        rasterize_lines(
            canvas,
            opts.text,
            opts.x + off,
            opts.y + off,
            opts.font,
            shadow_color,
            opts.scale,
            opts.spacing,
            opts.mirror_x,
        );
    }

    rasterize_lines(
        canvas,
        opts.text,
        opts.x,
        opts.y,
        opts.font,
        opts.color,
        opts.scale,
        opts.spacing,
        opts.mirror_x,
    );

    Ok(())
}

fn validate_text_params(text: &str, scale: u32, spacing: u32) -> Result<(), PixError> {
    if text.is_empty() {
        return Err(PixError::InvalidRecipe("text cannot be empty".into()));
    }
    if scale == 0 || scale > 4 {
        return Err(PixError::InvalidRecipe(format!(
            "text scale must be 1..=4 (got {scale})"
        )));
    }
    if spacing > 8 {
        return Err(PixError::InvalidRecipe(format!(
            "text spacing must be 0..=8 (got {spacing})"
        )));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn rasterize_lines(
    canvas: &mut PixelCanvas,
    text: &str,
    origin_x: i32,
    origin_y: i32,
    font: PixelFont,
    color: [u8; 4],
    scale: u32,
    spacing: u32,
    mirror_x: bool,
) {
    let (gw, gh) = glyph_dimensions(font);
    let step_x = ((gw + spacing) * scale) as i32;
    let step_y = ((gh + 1) * scale) as i32;

    for (line_idx, line) in text.split('\n').enumerate() {
        let line_y = origin_y + (line_idx as i32) * step_y;
        for (char_idx, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let glyph_x = origin_x + (char_idx as i32) * step_x;
            draw_glyph(canvas, ch, glyph_x, line_y, font, color, scale, mirror_x);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph(
    canvas: &mut PixelCanvas,
    ch: char,
    gx: i32,
    gy: i32,
    font: PixelFont,
    color: [u8; 4],
    scale: u32,
    mirror_x: bool,
) {
    let upper = ch.to_ascii_uppercase();
    let s = scale as i32;
    match font {
        PixelFont::Compact3x5 => {
            let rows = glyph_3x5(upper);
            for (row_idx, &bits) in rows.iter().enumerate() {
                for col in 0..3u8 {
                    if (bits >> (2 - col)) & 1 != 0 {
                        canvas.fill_rect(
                            gx + i32::from(col) * s,
                            gy + (row_idx as i32) * s,
                            s,
                            s,
                            color,
                            mirror_x,
                        );
                    }
                }
            }
        }
        PixelFont::Standard5x7 => {
            let rows = glyph_5x7(upper);
            for (row_idx, &bits) in rows.iter().enumerate() {
                for col in 0..5u8 {
                    if (bits >> (4 - col)) & 1 != 0 {
                        canvas.fill_rect(
                            gx + i32::from(col) * s,
                            gy + (row_idx as i32) * s,
                            s,
                            s,
                            color,
                            mirror_x,
                        );
                    }
                }
            }
        }
    }
}

fn glyph_3x5(ch: char) -> [u8; 5] {
    match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b111, 0b100, 0b100, 0b100, 0b111],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b111, 0b100, 0b101, 0b101, 0b111],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b111],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b111, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        'P' => [0b111, 0b101, 0b111, 0b100, 0b100],
        'Q' => [0b111, 0b101, 0b101, 0b111, 0b001],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b111, 0b100, 0b111, 0b001, 0b111],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        '-' => [0b000, 0b000, 0b111, 0b000, 0b000],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        ':' => [0b000, 0b010, 0b000, 0b010, 0b000],
        '.' => [0b000, 0b000, 0b000, 0b000, 0b010],
        ',' => [0b000, 0b000, 0b000, 0b010, 0b100],
        '!' => [0b010, 0b010, 0b010, 0b000, 0b010],
        '?' => [0b111, 0b001, 0b010, 0b000, 0b010],
        '[' => [0b110, 0b100, 0b100, 0b100, 0b110],
        ']' => [0b011, 0b001, 0b001, 0b001, 0b011],
        '(' => [0b010, 0b100, 0b100, 0b100, 0b010],
        ')' => [0b010, 0b001, 0b001, 0b001, 0b010],
        '%' => [0b101, 0b001, 0b010, 0b100, 0b101],
        '_' => [0b000, 0b000, 0b000, 0b000, 0b111],
        '=' => [0b000, 0b111, 0b000, 0b111, 0b000],
        '*' => [0b101, 0b010, 0b111, 0b010, 0b101],
        '#' => [0b101, 0b111, 0b101, 0b111, 0b101],
        _ => [0b111, 0b001, 0b010, 0b000, 0b010],
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
        ],
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        ':' => [
            0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100,
        ],
        ',' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000,
        ],
        '!' => [
            0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100,
        ],
        '?' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100,
        ],
        '[' => [
            0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110,
        ],
        ']' => [
            0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110,
        ],
        '(' => [
            0b00110, 0b01000, 0b10000, 0b10000, 0b10000, 0b01000, 0b00110,
        ],
        ')' => [
            0b01100, 0b00010, 0b00001, 0b00001, 0b00001, 0b00010, 0b01100,
        ],
        '%' => [
            0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011,
        ],
        '_' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111,
        ],
        '=' => [
            0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000,
        ],
        '*' => [
            0b00100, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00100,
        ],
        '#' => [
            0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000,
        ],
        _ => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100,
        ],
    }
}
