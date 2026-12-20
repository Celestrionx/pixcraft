use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::PixError;

/// Built-in preset name (`"db16"`, `"db32"`, `"pico8"`, `"gb"`, `"sweetie16"`, `"endesga32"`, `"apollo"`, `"endesga64"`) or explicit hex colors.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(untagged)]
pub enum PaletteSpec {
    /// Preset name: `"db16"`, `"db32"`, `"pico8"`, `"gb"`, `"sweetie16"`, `"endesga32"`, `"apollo"`, or `"endesga64"`.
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
                    return Err(PixError::InvalidPalette(
                        "custom palette cannot be empty".into(),
                    ));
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
    [
        "db16",
        "db32",
        "pico8",
        "gb",
        "sweetie16",
        "endesga32",
        "apollo",
        "endesga64",
    ]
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

/// Detected external palette file syntax.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PaletteFormat {
    Gpl,
    Hex,
    Pal,
}

/// Normalized result of parsing a GIMP `.gpl`, Lospec `.hex`, or JASC `.pal` text palette.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ParsedPalette {
    pub name: Option<String>,
    pub format: PaletteFormat,
    pub count: usize,
    pub colors: Vec<String>,
}

/// Parses palette text in GIMP `.gpl`, Lospec `.hex`, or JASC `.pal` format without filesystem IO.
pub fn parse_palette_text(raw: &str) -> Result<ParsedPalette, PixError> {
    let lines: Vec<&str> = raw.lines().map(str::trim).collect();
    let first_non_empty = lines
        .iter()
        .copied()
        .find(|l| !l.is_empty())
        .ok_or_else(|| PixError::InvalidPalette("palette text cannot be empty".into()))?;

    if first_non_empty.eq_ignore_ascii_case("GIMP Palette") {
        parse_gpl(&lines)
    } else if first_non_empty.eq_ignore_ascii_case("JASC-PAL") {
        parse_jasc_pal(&lines)
    } else {
        parse_hex_lines(&lines)
    }
}

fn parse_gpl(lines: &[&str]) -> Result<ParsedPalette, PixError> {
    let mut name = None;
    let mut colors = Vec::new();
    for &line in lines.iter().skip(1) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("Name:") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                name = Some(trimmed.to_string());
            }
            continue;
        }
        if line.starts_with("Columns:") {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(r), Some(g), Some(b)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(PixError::InvalidPalette(format!(
                "invalid GPL entry '{line}'"
            )));
        };
        let rgb = [
            parse_u8_dec(r, line)?,
            parse_u8_dec(g, line)?,
            parse_u8_dec(b, line)?,
        ];
        colors.push(format_hex_rgb(rgb));
    }
    if colors.is_empty() {
        return Err(PixError::InvalidPalette(
            "GPL palette contains no colors".into(),
        ));
    }
    Ok(ParsedPalette {
        name,
        format: PaletteFormat::Gpl,
        count: colors.len(),
        colors,
    })
}

fn parse_jasc_pal(lines: &[&str]) -> Result<ParsedPalette, PixError> {
    let non_empty: Vec<&str> = lines.iter().copied().filter(|l| !l.is_empty()).collect();
    if non_empty.len() < 4 {
        return Err(PixError::InvalidPalette(
            "incomplete JASC-PAL header".into(),
        ));
    }
    let mut colors = Vec::new();
    for &line in &non_empty[3..] {
        let mut parts = line.split_whitespace();
        let (Some(r), Some(g), Some(b)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(PixError::InvalidPalette(format!(
                "invalid PAL entry '{line}'"
            )));
        };
        let rgb = [
            parse_u8_dec(r, line)?,
            parse_u8_dec(g, line)?,
            parse_u8_dec(b, line)?,
        ];
        colors.push(format_hex_rgb(rgb));
    }
    if colors.is_empty() {
        return Err(PixError::InvalidPalette(
            "PAL palette contains no colors".into(),
        ));
    }
    Ok(ParsedPalette {
        name: None,
        format: PaletteFormat::Pal,
        count: colors.len(),
        colors,
    })
}

fn parse_hex_lines(lines: &[&str]) -> Result<ParsedPalette, PixError> {
    let mut colors = Vec::new();
    for &line in lines {
        if line.is_empty() || line.starts_with("//") || line.starts_with(';') {
            continue;
        }
        let token = line.split_whitespace().next().unwrap_or(line);
        let bare = token.strip_prefix('#').unwrap_or(token);
        if (bare.len() == 6 || bare.len() == 8) && bare.bytes().all(|b| b.is_ascii_hexdigit()) {
            let [r, g, b, _] = parse_hex_rgba(token)?;
            colors.push(format_hex_rgb([r, g, b]));
        } else if line.starts_with('#') {
            // Treat non-hex `# ...` banner lines in `.hex`/`.txt` exports as comments.
            continue;
        } else {
            return Err(PixError::InvalidHexColor(line.to_string()));
        }
    }
    if colors.is_empty() {
        return Err(PixError::InvalidPalette("no valid hex colors found".into()));
    }
    Ok(ParsedPalette {
        name: None,
        format: PaletteFormat::Hex,
        count: colors.len(),
        colors,
    })
}

fn parse_u8_dec(raw: &str, full_line: &str) -> Result<u8, PixError> {
    raw.parse::<u8>()
        .map_err(|_| PixError::InvalidPalette(format!("invalid RGB byte '{raw}' in '{full_line}'")))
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
        "sweetie16" => Some(&SWEETIE16),
        "endesga32" => Some(&ENDESGA32),
        "apollo" => Some(&APOLLO),
        "endesga64" => Some(&ENDESGA64),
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

const SWEETIE16: [&str; 16] = [
    "#1a1c2c", "#5d275d", "#b13e53", "#ef7d57", "#ffcd75", "#a7f070", "#38b764", "#257179",
    "#29366f", "#3b5dc9", "#41a6f6", "#73eff7", "#f4f4f4", "#94b0c2", "#566c86", "#333c57",
];

const ENDESGA32: [&str; 32] = [
    "#be4a2f", "#d77643", "#ead4aa", "#e4a672", "#b86f50", "#733e39", "#3e2731", "#a22633",
    "#e43b44", "#f77622", "#feae34", "#fee761", "#63c74d", "#3e8948", "#265c42", "#193c3e",
    "#124e89", "#0099db", "#2ce8f5", "#ffffff", "#c0cbdc", "#8b9bb4", "#5a6988", "#3a4466",
    "#262b44", "#181425", "#ff0044", "#68386c", "#b55088", "#f6757a", "#e8b796", "#c28569",
];

const APOLLO: [&str; 46] = [
    "#172038", "#253a5e", "#3c5e8b", "#4f8fba", "#73bed3", "#a4dddb", "#19332d", "#25562e",
    "#468232", "#75a743", "#a8ca58", "#d0da91", "#4d2b32", "#7a4841", "#ad7757", "#c09473",
    "#d7b594", "#e7d5b3", "#341c27", "#602c2c", "#884b2b", "#be772b", "#de9e41", "#e8c170",
    "#241527", "#411d31", "#752438", "#a53030", "#cf573c", "#da863e", "#1e1d39", "#402751",
    "#7a367b", "#a23e8c", "#c65197", "#df84a5", "#090a14", "#10141f", "#151d28", "#202e37",
    "#394a50", "#577277", "#819796", "#a8b5b2", "#c7cfcc", "#ebede9",
];

const ENDESGA64: [&str; 64] = [
    "#ff0040", "#131313", "#1b1b1b", "#272727", "#3d3d3d", "#5d5d5d", "#858585", "#b4b4b4",
    "#ffffff", "#c7cfdd", "#92a1b9", "#657392", "#424c6e", "#2a2f4e", "#1a1932", "#0e071b",
    "#1c121c", "#391f21", "#5d2c28", "#8a4836", "#bf6f4a", "#e69c69", "#f6ca9f", "#f9e6cf",
    "#edab50", "#e07438", "#c64524", "#8e251d", "#ff5000", "#ed7614", "#ffa214", "#ffc825",
    "#ffeb57", "#d3fc7e", "#99e65f", "#5ac54f", "#33984b", "#1e6f50", "#134c4c", "#0c2e44",
    "#00396d", "#0069aa", "#0098dc", "#00cdf9", "#0cf1ff", "#94fdff", "#fdd2ed", "#f389f5",
    "#db3ffd", "#7a09fa", "#3003d9", "#0c0293", "#03193f", "#3b1443", "#622461", "#93388f",
    "#ca52c9", "#c85086", "#f68187", "#f5555d", "#ea323c", "#c42430", "#891e2b", "#571c27",
];
