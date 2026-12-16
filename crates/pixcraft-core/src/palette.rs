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
            let dr = i64::from(rgb[0]) - i64::from(candidate[0]);
            let dg = i64::from(rgb[1]) - i64::from(candidate[1]);
            let db = i64::from(rgb[2]) - i64::from(candidate[2]);
            // Weighted green emphasis preserves hue/luminance perception better than raw Euclidean.
            let dist = (2 * dr * dr + 4 * dg * dg + 3 * db * db) as u64;
            if dist < best_dist {
                best_dist = dist;
                best = candidate;
            }
        }
        best
    }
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
