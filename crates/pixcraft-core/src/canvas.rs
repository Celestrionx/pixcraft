use std::collections::{BTreeSet, VecDeque};

use image::{ImageEncoder, codecs::png::PngEncoder};

use crate::{Palette, PixError, palette::format_hex_rgb};

/// Maximum single-sprite dimension permitted in v0.1+ to enforce pixel-art scale discipline.
pub const MAX_CANVAS_DIM: u32 = 256;
/// Maximum packed sprite-sheet dimension permitted across multi-dir/multi-frame atlases.
pub const MAX_SHEET_DIM: u32 = 1024;

/// Axis/pattern direction for Bayer 4x4 ordered-dither gradients.
#[derive(
    Debug,
    Clone,
    Copy,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    PartialEq,
    Eq,
    Default,
)]
#[serde(rename_all = "snake_case")]
pub enum GradientDirection {
    #[default]
    Vertical,
    Horizontal,
    Diagonal,
    Radial,
}

const BAYER_4X4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Deterministic RGBA8 pixel buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelCanvas {
    width: u32,
    height: u32,
    pixels: Vec<[u8; 4]>,
}

impl PixelCanvas {
    /// Creates a transparent canvas of `width x height` (capped at `MAX_CANVAS_DIM`).
    pub fn new(width: u32, height: u32) -> Result<Self, PixError> {
        Self::new_bounded(width, height, MAX_CANVAS_DIM)
    }

    /// Creates a transparent packed sprite-sheet canvas up to `MAX_SHEET_DIM`.
    pub fn new_sheet(width: u32, height: u32) -> Result<Self, PixError> {
        Self::new_bounded(width, height, MAX_SHEET_DIM)
    }

    fn new_bounded(width: u32, height: u32, max_dim: u32) -> Result<Self, PixError> {
        if width == 0 || height == 0 || width > max_dim || height > max_dim {
            return Err(PixError::InvalidDimensions { width, height });
        }
        Ok(Self {
            width,
            height,
            pixels: vec![[0, 0, 0, 0]; (width * height) as usize],
        })
    }

    /// Blits all pixels from `src` into `self` starting at `(dst_x, dst_y)`.
    pub fn blit(&mut self, src: &Self, dst_x: u32, dst_y: u32) {
        for sy in 0..src.height {
            for sx in 0..src.width {
                let px = src.pixels[(sy * src.width + sx) as usize];
                if px[3] > 0 {
                    self.write_raw((dst_x + sx) as i32, (dst_y + sy) as i32, px);
                }
            }
        }
    }

    /// Creates an unconstrained internal buffer for nearest-neighbor preview upscaling.
    fn new_unbounded(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0, 0, 0, 0]; (width * height) as usize],
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[[u8; 4]] {
        &self.pixels
    }

    /// Returns the pixel at `(x, y)` if inside bounds.
    pub fn get_pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        let idx = self.index(x, y)?;
        Some(self.pixels[idx])
    }

    /// Sets a pixel if inside bounds; optionally mirrors across the vertical center axis.
    pub fn set_pixel(&mut self, x: i32, y: i32, color: [u8; 4], mirror_x: bool) {
        self.write_raw(x, y, color);
        if mirror_x {
            let mx = self.width as i32 - 1 - x;
            self.write_raw(mx, y, color);
        }
    }

    /// Draws an axis-aligned filled rectangle.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 4], mirror_x: bool) {
        for py in y..y.saturating_add(h) {
            for px in x..x.saturating_add(w) {
                self.set_pixel(px, py, color, mirror_x);
            }
        }
    }

    /// Draws a filled pixel-locked ellipse inside the bounding box `[x, x+w) x [y, y+h)`.
    pub fn draw_ellipse(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 4], mirror_x: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        let rx = w as f32 / 2.0;
        let ry = h as f32 / 2.0;
        let cx = x as f32 + rx;
        let cy = y as f32 + ry;

        for py in y..y.saturating_add(h) {
            for px in x..x.saturating_add(w) {
                let dx = (px as f32 + 0.5 - cx) / rx;
                let dy = (py as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set_pixel(px, py, color, mirror_x);
                }
            }
        }
    }

    /// Draws a 1px integer Bresenham line between `(x0, y0)` and `(x1, y1)`.
    pub fn draw_line(
        &mut self,
        mut x0: i32,
        mut y0: i32,
        x1: i32,
        y1: i32,
        color: [u8; 4],
        mirror_x: bool,
    ) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            self.set_pixel(x0, y0, color, mirror_x);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Draws a rounded segment (capsule) of integer radius `radius`, ideal for limbs and props.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_capsule(
        &mut self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        radius: f32,
        color: [u8; 4],
        mirror_x: bool,
    ) {
        let r = radius.max(0.5);
        let pad = r.ceil() as i32;
        let min_x = x0.min(x1) - pad;
        let max_x = x0.max(x1) + pad;
        let min_y = y0.min(y1) - pad;
        let max_y = y0.max(y1) + pad;

        let ax = x0 as f32;
        let ay = y0 as f32;
        let bx = x1 as f32;
        let by = y1 as f32;
        let abx = bx - ax;
        let aby = by - ay;
        let ab_len_sq = abx * abx + aby * aby;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let apx = px as f32 - ax;
                let apy = py as f32 - ay;
                let t = if ab_len_sq <= f32::EPSILON {
                    0.0
                } else {
                    ((apx * abx + apy * aby) / ab_len_sq).clamp(0.0, 1.0)
                };
                let cx = ax + abx * t;
                let cy = ay + aby * t;
                let dist_sq = (px as f32 - cx).powi(2) + (py as f32 - cy).powi(2);
                if dist_sq <= r * r {
                    self.set_pixel(px, py, color, mirror_x);
                }
            }
        }
    }

    /// Draws a filled pixel-locked N-vertex polygon with crisp Bresenham perimeter edges.
    pub fn draw_polygon(
        &mut self,
        points: &[[i32; 2]],
        color: [u8; 4],
        mirror_x: bool,
    ) -> Result<(), PixError> {
        if points.len() < 3 {
            return Err(PixError::InvalidRecipe(
                "polygon requires at least 3 vertices".into(),
            ));
        }

        let mut min_y = i32::MAX;
        let mut max_y = i32::MIN;
        for &[_, y] in points {
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }

        let n = points.len();
        let mut intersections = Vec::with_capacity(n);
        for py in min_y..=max_y {
            intersections.clear();
            let scan_y = py as f32 + 0.5;
            for i in 0..n {
                let a = points[i];
                let b = points[(i + 1) % n];
                let ay = a[1] as f32 + 0.5;
                let by = b[1] as f32 + 0.5;
                if (ay <= scan_y && by > scan_y) || (by <= scan_y && ay > scan_y) {
                    let ax = a[0] as f32 + 0.5;
                    let bx = b[0] as f32 + 0.5;
                    let x = ax + (scan_y - ay) * (bx - ax) / (by - ay);
                    intersections.push(x);
                }
            }
            intersections.sort_by(f32::total_cmp);
            for pair in intersections.as_chunks::<2>().0 {
                let x0 = (pair[0] - 0.5).round() as i32;
                let x1 = (pair[1] - 0.5).round() as i32;
                for px in x0..=x1 {
                    self.set_pixel(px, py, color, mirror_x);
                }
            }
        }

        for i in 0..n {
            let a = points[i];
            let b = points[(i + 1) % n];
            self.draw_line(a[0], a[1], b[0], b[1], color, mirror_x);
        }
        Ok(())
    }

    /// Fills `[x, x+w) x [y, y+h)` with a crisp 2-color Bayer 4x4 ordered-dither gradient.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_dither_gradient(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        from: [u8; 4],
        to: [u8; 4],
        direction: GradientDirection,
        mirror_x: bool,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let cx = x as f32 + (w as f32 - 1.0) * 0.5;
        let cy = y as f32 + (h as f32 - 1.0) * 0.5;
        let radius = ((w.min(h) as f32) * 0.5).max(1.0);
        let max_dx = (w - 1).max(1) as f32;
        let max_dy = (h - 1).max(1) as f32;

        for py in y..y.saturating_add(h) {
            for px in x..x.saturating_add(w) {
                let t = match direction {
                    GradientDirection::Vertical => (py - y) as f32 / max_dy,
                    GradientDirection::Horizontal => (px - x) as f32 / max_dx,
                    GradientDirection::Diagonal => {
                        0.5 * ((px - x) as f32 / max_dx + (py - y) as f32 / max_dy)
                    }
                    GradientDirection::Radial => {
                        let dx = px as f32 - cx;
                        let dy = py as f32 - cy;
                        let dist = (dx * dx + dy * dy).sqrt();
                        ((dist - 0.75).max(0.0) / (radius - 0.75).max(1.0)).clamp(0.0, 1.0)
                    }
                };
                let threshold =
                    f32::from(BAYER_4X4[py.rem_euclid(4) as usize][px.rem_euclid(4) as usize])
                        + 0.5;
                let color = if t * 16.0 >= threshold { to } else { from };
                self.set_pixel(px, py, color, mirror_x);
            }
        }
    }

    /// Contiguous 4-way flood fill starting at `(x, y)`.
    pub fn flood_fill(&mut self, x: i32, y: i32, replacement: [u8; 4], mirror_x: bool) {
        self.flood_fill_single(x, y, replacement);
        if mirror_x {
            let mx = self.width as i32 - 1 - x;
            self.flood_fill_single(mx, y, replacement);
        }
    }

    fn flood_fill_single(&mut self, x: i32, y: i32, replacement: [u8; 4]) {
        let Some(target) = self.get_pixel(x, y) else {
            return;
        };
        if target == replacement {
            return;
        }
        let mut queue = VecDeque::from([(x, y)]);
        while let Some((cx, cy)) = queue.pop_front() {
            if self.get_pixel(cx, cy) != Some(target) {
                continue;
            }
            self.write_raw(cx, cy, replacement);
            queue.push_back((cx + 1, cy));
            queue.push_back((cx - 1, cy));
            queue.push_back((cx, cy + 1));
            queue.push_back((cx, cy - 1));
        }
    }

    /// Composites `layer` onto `self`, optionally casting a 1px top-left contact shadow
    /// onto underlying opaque pixels immediately below or right of the new layer.
    pub fn composite_layer(&mut self, layer: &Self, palette: &Palette, cast_contact_shadow: bool) {
        if self.width != layer.width || self.height != layer.height {
            return;
        }
        let w = self.width as i32;
        let h = self.height as i32;

        if cast_contact_shadow {
            let shadow_mask = |sx: i32, sy: i32| -> bool {
                sx >= 0
                    && sy >= 0
                    && sx < w
                    && sy < h
                    && layer.pixels[(sy * w + sx) as usize][3] > 0
            };

            for y in 0..h {
                for x in 0..w {
                    let idx = (y * w + x) as usize;
                    if self.pixels[idx][3] == 0 || layer.pixels[idx][3] > 0 {
                        continue;
                    }
                    if shadow_mask(x, y - 1) || shadow_mask(x - 1, y) {
                        let base = palette.nearest_rgb([
                            self.pixels[idx][0],
                            self.pixels[idx][1],
                            self.pixels[idx][2],
                        ]);
                        let shaded = palette.shade_rgb(base, -1);
                        self.pixels[idx] = [shaded[0], shaded[1], shaded[2], self.pixels[idx][3]];
                    }
                }
            }
        }

        for (dst, &src) in self.pixels.iter_mut().zip(layer.pixels.iter()) {
            if src[3] > 0 {
                *dst = src;
            }
        }
    }

    /// Applies palette-ramp directional lighting and optional Bayer 4x4 shadow dithering.
    pub fn apply_directional_shading(&mut self, palette: &Palette, strength: f32, dither: bool) {
        if strength <= 0.0 {
            return;
        }
        let s = strength.clamp(0.0, 1.0);
        let copy = self.pixels.clone();
        let w = self.width as i32;
        let h = self.height as i32;
        let is_empty = |px: i32, py: i32| -> bool {
            px < 0 || py < 0 || px >= w || py >= h || copy[(py * w + px) as usize][3] == 0
        };

        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                let px = copy[idx];
                if px[3] == 0 {
                    continue;
                }

                let top_left = is_empty(x, y - 1) || is_empty(x - 1, y);
                let bottom_right = is_empty(x, y + 1) || is_empty(x + 1, y);
                let inner_shadow_band = dither && (is_empty(x, y + 2) || is_empty(x + 2, y));

                let dither_shadow = inner_shadow_band
                    && BAYER_4X4[(y as usize) & 3][(x as usize) & 3] < (s * 10.0).round() as u8;

                let step = if top_left && !bottom_right && s >= 0.25 {
                    1
                } else if (bottom_right && !top_left && s >= 0.25) || dither_shadow {
                    -1
                } else {
                    0
                };

                let base = palette.nearest_rgb([px[0], px[1], px[2]]);
                let shaded = palette.shade_rgb(base, step);
                self.pixels[idx] = [shaded[0], shaded[1], shaded[2], px[3]];
            }
        }
    }

    /// Enforces DESIGN.md invariants: hard alpha (`0` or `255`) and strict palette purity.
    pub fn quantize_and_binarize(&mut self, palette: &Palette, alpha_threshold: u8) {
        for px in &mut self.pixels {
            if px[3] < alpha_threshold || px[3] == 0 {
                *px = [0, 0, 0, 0];
            } else {
                let [r, g, b] = palette.nearest_rgb([px[0], px[1], px[2]]);
                *px = [r, g, b, 255];
            }
        }
    }

    /// Adds a deterministic 1px exterior outline around opaque pixels.
    pub fn apply_outline(&mut self, color: [u8; 4], eight_way: bool) {
        let snapshot = self.pixels.clone();
        let w = self.width as i32;
        let h = self.height as i32;
        let offsets: &[(i32, i32)] = if eight_way {
            &[
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ]
        } else {
            &[(0, -1), (-1, 0), (1, 0), (0, 1)]
        };

        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if snapshot[idx][3] > 0 {
                    continue;
                }
                let touches_opaque = offsets.iter().any(|&(ox, oy)| {
                    let nx = x + ox;
                    let ny = y + oy;
                    nx >= 0
                        && ny >= 0
                        && nx < w
                        && ny < h
                        && snapshot[(ny * w + nx) as usize][3] > 0
                });
                if touches_opaque {
                    self.pixels[idx] = [color[0], color[1], color[2], 255];
                }
            }
        }
    }

    /// Upsacles strictly via nearest-neighbor, optionally drawing a checkerboard + 1px grid for vision inspection.
    pub fn upscale_nearest_with_grid(&self, scale: u32, draw_grid: bool) -> Result<Self, PixError> {
        if scale == 0 || scale > 16 {
            return Err(PixError::InvalidRecipe(format!(
                "preview scale must be 1..=16 (got {scale})"
            )));
        }
        let out_w = self.width * scale;
        let out_h = self.height * scale;
        let mut out = Self::new_unbounded(out_w, out_h);

        for sy in 0..self.height {
            for sx in 0..self.width {
                let src = self.pixels[(sy * self.width + sx) as usize];
                let checker = if (sx + sy) % 2 == 0 {
                    [210, 214, 220, 255]
                } else {
                    [184, 190, 198, 255]
                };
                let fill = if src[3] == 0 {
                    if draw_grid { checker } else { [0, 0, 0, 0] }
                } else {
                    src
                };

                for dy in 0..scale {
                    for dx in 0..scale {
                        let ox = sx * scale + dx;
                        let oy = sy * scale + dy;
                        let is_grid_line = draw_grid && scale >= 4 && (dx == 0 || dy == 0);
                        let color = if is_grid_line {
                            blend_grid_line(fill)
                        } else {
                            fill
                        };
                        out.pixels[(oy * out_w + ox) as usize] = color;
                    }
                }
            }
        }
        Ok(out)
    }

    /// Collects opaque pixel count, unique hex colors used, and tight bounding box `[min_x, min_y, max_x, max_y]`.
    pub fn stats(&self) -> CanvasStats {
        let mut opaque_pixels = 0usize;
        let mut colors = BTreeSet::new();
        let mut min_x = u32::MAX;
        let mut min_y = u32::MAX;
        let mut max_x = 0u32;
        let mut max_y = 0u32;

        for y in 0..self.height {
            for x in 0..self.width {
                let px = self.pixels[(y * self.width + x) as usize];
                if px[3] > 0 {
                    opaque_pixels += 1;
                    colors.insert(format_hex_rgb([px[0], px[1], px[2]]));
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }

        let bounding_box = if opaque_pixels == 0 {
            None
        } else {
            Some([min_x, min_y, max_x, max_y])
        };

        CanvasStats {
            width: self.width,
            height: self.height,
            opaque_pixels,
            palette_colors_used: colors.into_iter().collect(),
            bounding_box,
        }
    }

    /// Encodes the canvas into lossless RGBA PNG bytes.
    pub fn encode_png(&self) -> Result<Vec<u8>, PixError> {
        let mut bytes = Vec::new();
        let raw: Vec<u8> = self.pixels.iter().flat_map(|p| *p).collect();
        PngEncoder::new(&mut bytes)
            .write_image(
                &raw,
                self.width,
                self.height,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| PixError::EncodeFailed(e.to_string()))?;
        Ok(bytes)
    }

    /// Decodes lossless PNG bytes into a bounded `PixelCanvas` for inspection or upscaling.
    pub fn from_png_bytes(bytes: &[u8]) -> Result<Self, PixError> {
        let decoded = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|e| PixError::InvalidRecipe(format!("invalid PNG input: {e}")))?
            .to_rgba8();
        let (width, height) = decoded.dimensions();
        let mut canvas = Self::new(width, height)?;
        let (chunks, _) = decoded.as_raw().as_chunks::<4>();
        for (dst, &chunk) in canvas.pixels.iter_mut().zip(chunks) {
            *dst = chunk;
        }
        Ok(canvas)
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        Some((y as u32 * self.width + x as u32) as usize)
    }

    fn write_raw(&mut self, x: i32, y: i32, color: [u8; 4]) {
        if let Some(idx) = self.index(x, y) {
            self.pixels[idx] = color;
        }
    }
}

/// Summary telemetry used by MCP agents and tests.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
pub struct CanvasStats {
    pub width: u32,
    pub height: u32,
    pub opaque_pixels: usize,
    pub palette_colors_used: Vec<String>,
    pub bounding_box: Option<[u32; 4]>,
}

fn blend_grid_line(base: [u8; 4]) -> [u8; 4] {
    if base[3] == 0 {
        return [128, 128, 128, 96];
    }
    [
        ((u16::from(base[0]) * 3 + 96) / 4) as u8,
        ((u16::from(base[1]) * 3 + 96) / 4) as u8,
        ((u16::from(base[2]) * 3 + 96) / 4) as u8,
        255,
    ]
}
