use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::PixError;

/// Named preset or explicit hex palette specification.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(untagged)]
pub enum PaletteSpec {
    /// Preset name: `"db16"`, `"db32"`, `"pico8"`, or `"gb"`.
    Preset(String),
    /// Explicit hex colors (`#RRGGBB` or `RRGGBB`).
    Custom(Vec<String>),
}

impl Default for PaletteSpec {
    fn default() -> Self {
        Self::Preset("db16".to_string())
    }
}

/// Summary metadata for a built-in palette preset.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct PaletteInfo {
    pub name: &'static str,
    pub count: usize,
    pub colors: Vec<String>,
}

/// Resolved RGB palette enforcing strict color quantization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    colors: Vec<[u8; 3]>,
}

impl Palette {
    /// Resolves a preset name or custom hex list into a validated palette.
    pub fn resolve(spec: &PaletteSpec) -> Result<Self, PixError> {
        let hexes: Vec<&str> = match spec {
            PaletteSpec::Preset(name) => preset_hexes(name)
                .ok_or_else(|| PixError::InvalidPalette(format!("unknown preset '{name}'")))?
                .to_vec(),
            PaletteSpec::Custom(list) => {
                if list.is_empty() {
                    return Err(PixError::InvalidPalette("custom palette cannot be empty".into()));
                }
                list.iter().map(String::as_str).collect()
            }
        };

        let mut colors = Vec::with_capacity(hexes.len());
        for raw in hexes {
            let [r, g, b, _] = parse_hex_rgba(raw)?;
            colors.push([r, g, b]);
        }
        Ok(Self { colors })
    }

    /// Returns the number of colors in the palette.
    pub fn len(&self) -> usize {
        self.colors.len()
    }

    /// Returns true if the palette is empty (always false for validated palettes).
    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    /// Returns all resolved RGB entries in palette index order.
    pub fn colors(&self) -> &[[u8; 3]] {
        &self.colors
    }

    /// Returns RGB by palette index.
    pub fn get(&self, index: usize) -> Result<[u8; 3], PixError> {
        self.colors
            .get(index)
            .copied()
            .ok_or(PixError::PaletteIndexOutOfRange {
                index,
                len: self.colors.len(),
            })
    }

    /// Snaps an arbitrary RGB color to the closest palette entry using perceptual weighting.
    pub fn nearest_rgb(&self, rgb: [u8; 3]) -> [u8; 3] {
        let mut best = self.colors[0];
        let mut best_dist = u64::MAX;

        for &candidate in &self.colors {
            let dist = weighted_rgb_dist(rgb, candidate);
            if dist < best_dist {
                best_dist = dist;
                best = candidate;
            }
        }
        best
    }

    /// Steps a color along a hue-safe highlight (`step > 0`) or shadow (`step < 0`) ramp
    /// strictly within the active palette.
    pub fn shade_rgb(&self, rgb: [u8; 3], step: i8) -> [u8; 3] {
        let base = self.nearest_rgb(rgb);
        if step == 0 {
            return base;
        }

        if let Some(curated) = curated_ramp_step(base, step)
            && self.colors.contains(&curated)
        {
            return curated;
        }

        let base_luma = luma(base);
        let mut best = None;
        let mut best_score = u64::MAX;

        for &candidate in &self.colors {
            if candidate == base {
                continue;
            }
            let cand_luma = luma(candidate);
            let valid_dir = if step > 0 {
                cand_luma > base_luma + 10_000
            } else {
                cand_luma + 10_000 < base_luma
            };
            if !valid_dir || !hue_compatible(base, candidate) {
                continue;
            }

            let dist = weighted_rgb_dist(base, candidate);
            if dist < best_score {
                best_score = dist;
                best = Some(candidate);
            }
        }

        // Guard against wildly clashing jumps in tiny custom palettes.
        match best {
            Some(c) if best_score <= 160_000 => c,
            _ => base,
        }
    }
}

fn chroma(rgb: [u8; 3]) -> u8 {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    max - min
}

fn hue_deg(rgb: [u8; 3]) -> f32 {
    let r = f32::from(rgb[0]);
    let g = f32::from(rgb[1]);
    let b = f32::from(rgb[2]);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta <= f32::EPSILON {
        return 0.0;
    }
    let mut h = if (max - r).abs() <= f32::EPSILON {
        ((g - b) / delta).rem_euclid(6.0)
    } else if (max - g).abs() <= f32::EPSILON {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    h *= 60.0;
    if h < 0.0 {
        h += 360.0;
    }
    h
}

fn hue_diff_deg(a: [u8; 3], b: [u8; 3]) -> f32 {
    let diff = (hue_deg(a) - hue_deg(b)).abs();
    diff.min(360.0 - diff)
}

/// Prevents nearest-color shading from jumping across hues or tinting neutral greys.
fn hue_compatible(base: [u8; 3], candidate: [u8; 3]) -> bool {
    const CHROMA_THRESHOLD: u8 = 32;
    const NEUTRAL_MAX_CAND_CHROMA: u8 = 48;
    const MAX_HUE_DRIFT_DEG: f32 = 40.0;

    let base_chroma = chroma(base);
    let cand_chroma = chroma(candidate);

    if base_chroma >= CHROMA_THRESHOLD {
        if cand_chroma < CHROMA_THRESHOLD {
            return true;
        }
        return hue_diff_deg(base, candidate) <= MAX_HUE_DRIFT_DEG;
    }

    if cand_chroma < CHROMA_THRESHOLD {
        return true;
    }

    cand_chroma <= NEUTRAL_MAX_CAND_CHROMA
        && (base_chroma < 12 || hue_diff_deg(base, candidate) <= MAX_HUE_DRIFT_DEG)
}

fn weighted_rgb_dist(a: [u8; 3], b: [u8; 3]) -> u64 {
    let dr = i64::from(a[0]) - i64::from(b[0]);
    let dg = i64::from(a[1]) - i64::from(b[1]);
    let db = i64::from(a[2]) - i64::from(b[2]);
    // Weighted green emphasis preserves hue/luminance perception better than raw Euclidean.
    (2 * dr * dr + 4 * dg * dg + 3 * db * db) as u64
}

fn luma(rgb: [u8; 3]) -> i64 {
    299 * i64::from(rgb[0]) + 587 * i64::from(rgb[1]) + 114 * i64::from(rgb[2])
}

/// Curated hue-shifted ramps `[shadow, base, highlight]` for built-in palettes.
fn curated_ramp_step(base: [u8; 3], step: i8) -> Option<[u8; 3]> {
    const RAMPS: &[([u8; 3], [u8; 3], [u8; 3])] = &[
        // DB16
        ([0x14, 0x0c, 0x1c], [0x14, 0x0c, 0x1c], [0x44, 0x24, 0x34]),
        ([0x14, 0x0c, 0x1c], [0x44, 0x24, 0x34], [0x85, 0x4c, 0x30]),
        ([0x14, 0x0c, 0x1c], [0x30, 0x34, 0x6d], [0x59, 0x7d, 0xce]),
        ([0x14, 0x0c, 0x1c], [0x4e, 0x4a, 0x4e], [0x85, 0x95, 0xa1]),
        ([0x44, 0x24, 0x34], [0x85, 0x4c, 0x30], [0xd2, 0x7d, 0x2c]),
        ([0x14, 0x0c, 0x1c], [0x34, 0x65, 0x24], [0x6d, 0xaa, 0x2c]),
        ([0x44, 0x24, 0x34], [0xd0, 0x46, 0x48], [0xd2, 0x7d, 0x2c]),
        ([0x4e, 0x4a, 0x4e], [0x75, 0x71, 0x61], [0xd2, 0xaa, 0x99]),
        ([0x30, 0x34, 0x6d], [0x59, 0x7d, 0xce], [0x6d, 0xc2, 0xca]),
        ([0x85, 0x4c, 0x30], [0xd2, 0x7d, 0x2c], [0xda, 0xd4, 0x5e]),
        ([0x4e, 0x4a, 0x4e], [0x85, 0x95, 0xa1], [0xde, 0xee, 0xd6]),
        ([0x34, 0x65, 0x24], [0x6d, 0xaa, 0x2c], [0xda, 0xd4, 0x5e]),
        ([0x85, 0x4c, 0x30], [0xd2, 0xaa, 0x99], [0xde, 0xee, 0xd6]),
        ([0x59, 0x7d, 0xce], [0x6d, 0xc2, 0xca], [0xde, 0xee, 0xd6]),
        ([0xd2, 0x7d, 0x2c], [0xda, 0xd4, 0x5e], [0xde, 0xee, 0xd6]),
        ([0x85, 0x95, 0xa1], [0xde, 0xee, 0xd6], [0xde, 0xee, 0xd6]),
        // PICO-8 key tones
        ([0x1d, 0x2b, 0x53], [0x29, 0xad, 0xff], [0xff, 0xf1, 0xe8]),
        ([0x7e, 0x25, 0x53], [0xff, 0x00, 0x4d], [0xff, 0xa3, 0x00]),
        ([0x00, 0x87, 0x51], [0x00, 0xe4, 0x36], [0xff, 0xec, 0x27]),
        ([0x5f, 0x57, 0x4f], [0xc2, 0xc3, 0xc7], [0xff, 0xf1, 0xe8]),
        ([0xab, 0x52, 0x36], [0xff, 0xcc, 0xaa], [0xff, 0xf1, 0xe8]),
        ([0x5f, 0x57, 0x4f], [0x83, 0x76, 0x9c], [0xc2, 0xc3, 0xc7]),
    ];

    RAMPS
        .iter()
        .find(|(_, b, _)| *b == base)
        .map(|(shadow, _, highlight)| if step > 0 { *highlight } else { *shadow })
}

/// Lists all built-in palette presets with their hex definitions.
pub fn list_presets() -> Vec<PaletteInfo> {
    ["db16", "db32", "pico8", "gb"]
        .into_iter()
        .map(|name| {
            let hexes = preset_hexes(name).expect("hardcoded preset exists");
            PaletteInfo {
                name,
                count: hexes.len(),
                colors: hexes.iter().map(|s| (*s).to_string()).collect(),
            }
        })
        .collect()
}

/// Parses `#RRGGBB`, `RRGGBB`, `#RRGGBBAA`, or `RRGGBBAA` into `[r, g, b, a]`.
pub fn parse_hex_rgba(raw: &str) -> Result<[u8; 4], PixError> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    match hex.len() {
        6 => {
            let r = parse_byte(&hex[0..2], raw)?;
            let g = parse_byte(&hex[2..4], raw)?;
            let b = parse_byte(&hex[4..6], raw)?;
            Ok([r, g, b, 255])
        }
        8 => {
            let r = parse_byte(&hex[0..2], raw)?;
            let g = parse_byte(&hex[2..4], raw)?;
            let b = parse_byte(&hex[4..6], raw)?;
            let a = parse_byte(&hex[6..8], raw)?;
            Ok([r, g, b, a])
        }
        _ => Err(PixError::InvalidHexColor(raw.to_string())),
    }
}

/// Formats an RGB triple as `#rrggbb`.
pub fn format_hex_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn parse_byte(slice: &str, full: &str) -> Result<u8, PixError> {
    u8::from_str_radix(slice, 16).map_err(|_| PixError::InvalidHexColor(full.to_string()))
}

fn preset_hexes(name: &str) -> Option<&'static [&'static str]> {
    match name.to_ascii_lowercase().as_str() {
        "db16" => Some(&DB16),
        "db32" => Some(&DB32),
        "pico8" => Some(&PICO8),
        "gb" => Some(&GB),
        _ => None,
    }
}

const DB16: [&str; 16] = [
    "#140c1c", "#442434", "#30346d", "#4e4a4e", "#854c30", "#346524", "#d04648", "#757161",
    "#597dce", "#d27d2c", "#8595a1", "#6daa2c", "#d2aa99", "#6dc2ca", "#dad45e", "#deeed6",
];

const DB32: [&str; 32] = [
    "#000000", "#222034", "#45283c", "#663931", "#8f563b", "#df7126", "#d9a066", "#eec39a",
    "#fbf236", "#99e550", "#6abe30", "#37946e", "#4b692f", "#524b24", "#323c39", "#3f3f74",
    "#306082", "#5b6ee1", "#639bff", "#5fcde4", "#cbdbfc", "#ffffff", "#9badb7", "#847e87",
    "#696a6a", "#595652", "#76428a", "#ac3232", "#d95763", "#d77bba", "#8f974a", "#8a6f30",
];

const PICO8: [&str; 16] = [
    "#000000", "#1d2b53", "#7e2553", "#008751", "#ab5236", "#5f574f", "#c2c3c7", "#fff1e8",
    "#ff004d", "#ffa300", "#ffec27", "#00e436", "#29adff", "#83769c", "#ff77a8", "#ffccaa",
];

const GB: [&str; 4] = ["#0f380f", "#306230", "#8bac0f", "#9bbc0f"];
