use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Palette;

/// Seamless procedural surface patterns for autotiles and sprite fills.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MaterialPattern {
    /// Scattered 1px highlight/shadow grain (legacy default).
    #[default]
    Speckle,
    /// Running-bond masonry bricks with mortar courses and upper bevel highlights.
    Brick,
    /// Seamless toroidal cobblestone cells with beveled faces and mortar seams.
    Cobble,
    /// Horizontal wood planks with staggered joints and flowing grain streaks.
    Wood,
    /// Clustered cellular moss tufts with damp shadow recesses and leaf tips.
    Moss,
    /// Stylized looping pixel-art water ripples with specular crest highlights.
    Water,
    /// Cracked dungeon flagstones with strata bands and chiseled highlights.
    Stone,
}

/// Four-stop hue-safe tone ramp derived from an active palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialRamp {
    pub hi: [u8; 3],
    pub base: [u8; 3],
    pub lo: [u8; 3],
    pub mortar: [u8; 3],
}

impl MaterialRamp {
    /// Builds a 4-stop ramp strictly within `palette`.
    pub fn from_palette(palette: &Palette, base: [u8; 3], accent: Option<[u8; 3]>) -> Self {
        let base = palette.nearest_rgb(base);
        let hi = palette.shade_rgb(base, 1);
        let lo = palette.shade_rgb(base, -1);
        let mortar = match accent {
            Some(c) => palette.nearest_rgb(c),
            None => {
                let deeper = palette.shade_rgb(lo, -1);
                if deeper != lo { deeper } else { lo }
            }
        };
        Self {
            hi,
            base,
            lo,
            mortar,
        }
    }
}

/// Deterministically samples a tileable pixel-art material pattern at `(x, y)` over period `period`.
pub fn sample_material_pixel(
    pattern: MaterialPattern,
    x: i32,
    y: i32,
    period: u32,
    seed: u32,
    ramp: &MaterialRamp,
) -> [u8; 3] {
    let p = period.max(4) as i32;
    let tx = x.rem_euclid(p) as u32;
    let ty = y.rem_euclid(p) as u32;
    let p_u = p as u32;

    match pattern {
        MaterialPattern::Speckle => sample_speckle(tx, ty, seed, ramp),
        MaterialPattern::Brick => sample_brick(tx, ty, p_u, seed, ramp),
        MaterialPattern::Cobble => sample_cobble(tx, ty, p_u, seed, ramp),
        MaterialPattern::Wood => sample_wood(tx, ty, p_u, seed, ramp),
        MaterialPattern::Moss => sample_moss(tx, ty, p_u, seed, ramp),
        MaterialPattern::Water => sample_water(tx, ty, p_u, seed, ramp),
        MaterialPattern::Stone => sample_stone(tx, ty, p_u, seed, ramp),
    }
}

fn sample_speckle(tx: u32, ty: u32, seed: u32, ramp: &MaterialRamp) -> [u8; 3] {
    let h = hash2d(tx, ty, seed);
    if h < 14 {
        ramp.hi
    } else if h > 240 {
        ramp.lo
    } else {
        ramp.base
    }
}

fn sample_brick(tx: u32, ty: u32, p: u32, seed: u32, ramp: &MaterialRamp) -> [u8; 3] {
    let course_h = (p / 4).clamp(4, 6);
    let brick_w = (p / 2).clamp(6, 10);
    let row = ty / course_h;
    let local_y = ty % course_h;
    let stagger = if row & 1 == 1 { brick_w / 2 } else { 0 };
    let sx = (tx + stagger) % p;
    let col = sx / brick_w;
    let local_x = sx % brick_w;

    if local_y == 0 || local_x == 0 {
        return ramp.mortar;
    }

    let brick_id_hash = hash2d(col, row, seed);
    if local_y == 1 && brick_id_hash > 48 {
        ramp.hi
    } else if local_y + 1 == course_h || brick_id_hash < 45 {
        ramp.lo
    } else if brick_id_hash > 228 && local_x == brick_w / 2 {
        ramp.hi
    } else {
        ramp.base
    }
}

fn sample_cobble(tx: u32, ty: u32, p: u32, seed: u32, ramp: &MaterialRamp) -> [u8; 3] {
    let grid = (p / 5).clamp(2, 4);
    let mut best1 = u32::MAX;
    let mut best2 = u32::MAX;
    let mut best_cell_hash = 0u8;
    let mut best_dy = 0i32;
    let mut best_dx = 0i32;

    let fx = (tx * grid * 16) / p;
    let fy = (ty * grid * 16) / p;
    let cell_x = (tx * grid) / p;
    let cell_y = (ty * grid) / p;

    for oy in -1i32..=1 {
        for ox in -1i32..=1 {
            let nx = (cell_x as i32 + ox).rem_euclid(grid as i32) as u32;
            let ny = (cell_y as i32 + oy).rem_euclid(grid as i32) as u32;
            let h = hash2d(nx, ny, seed);
            let jx = (h & 0x07) as i32 + 4;
            let jy = ((h >> 4) & 0x07) as i32 + 4;

            let site_x = (cell_x as i32 + ox) * 16 + jx;
            let site_y = (cell_y as i32 + oy) * 16 + jy;
            let dx = fx as i32 - site_x;
            let dy = fy as i32 - site_y;
            let dist = (dx * dx + dy * dy) as u32;

            if dist < best1 {
                best2 = best1;
                best1 = dist;
                best_cell_hash = h;
                best_dx = dx;
                best_dy = dy;
            } else if dist < best2 {
                best2 = dist;
            }
        }
    }

    if best2.saturating_sub(best1) <= 34 {
        ramp.mortar
    } else if best_dx + best_dy < -5 {
        ramp.hi
    } else if best_cell_hash < 64 || best_dx + best_dy > 6 {
        ramp.lo
    } else {
        ramp.base
    }
}

fn sample_wood(tx: u32, ty: u32, p: u32, seed: u32, ramp: &MaterialRamp) -> [u8; 3] {
    let plank_h = (p / 4).clamp(4, 6);
    let row = ty / plank_h;
    let ly = ty % plank_h;
    let joint_x = (hash2d(row, 13, seed) as u32 * p / 256) % p;

    if ly == 0 || tx == joint_x {
        return ramp.mortar;
    }

    let grain = hash2d(
        tx / 2,
        ty + (hash2d(row, 7, seed) as u32 & 3),
        seed ^ 0x9e37,
    );
    if ly == 1 && grain > 110 {
        ramp.hi
    } else if ly + 1 == plank_h || grain < 48 {
        ramp.lo
    } else if grain > 232 {
        ramp.hi
    } else {
        ramp.base
    }
}

fn sample_moss(tx: u32, ty: u32, p: u32, seed: u32, ramp: &MaterialRamp) -> [u8; 3] {
    let cx = tx / 2;
    let cy = ty / 2;
    let macro_h = hash2d(cx % (p / 2).max(1), cy % (p / 2).max(1), seed);
    let micro_h = hash2d(tx, ty, seed.wrapping_add(79));

    if macro_h < 34 {
        ramp.mortar
    } else if macro_h < 96 || micro_h > 224 {
        ramp.lo
    } else if macro_h > 198 && (tx + ty) & 1 == 0 {
        ramp.hi
    } else {
        ramp.base
    }
}

fn sample_water(tx: u32, ty: u32, p: u32, seed: u32, ramp: &MaterialRamp) -> [u8; 3] {
    let row = ty / 4;
    let phase = (hash2d(row, 3, seed) as u32 + tx) % p;
    let wave_y = (ty + ((phase / 3) & 1)) % 4;
    let crest_h = hash2d(tx / 3, row, seed ^ 0x517cc1b7);

    if wave_y == 0 && crest_h > 156 {
        ramp.hi
    } else if wave_y == 3 && crest_h < 130 {
        ramp.lo
    } else if crest_h < 18 {
        ramp.mortar
    } else {
        ramp.base
    }
}

fn sample_stone(tx: u32, ty: u32, p: u32, seed: u32, ramp: &MaterialRamp) -> [u8; 3] {
    let half = (p / 2).max(4);
    let qx = tx / half;
    let qy = ty / half;
    let lx = tx % half;
    let ly = ty % half;

    // Staggered flagstone seams with deterministic micro-crack
    let split_x = if qy & 1 == 1 { half / 2 } else { 0 };
    if ly == 0 || tx == split_x {
        return ramp.mortar;
    }

    let h = hash2d(tx, ty, seed);
    let block_h = hash2d(qx, qy, seed ^ 0xa5a5);
    if (lx == 1 || ly == 1) && block_h > 70 {
        ramp.hi
    } else if h < 20 {
        ramp.mortar
    } else if h < 68 || block_h < 50 {
        ramp.lo
    } else if h > 238 {
        ramp.hi
    } else {
        ramp.base
    }
}

pub(crate) fn hash2d(x: u32, y: u32, seed: u32) -> u8 {
    let mut v = x.wrapping_mul(374_761_393)
        ^ y.wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(1_442_695_041);
    v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
    ((v ^ (v >> 16)) & 0xff) as u8
}
