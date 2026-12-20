use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{CanvasStats, ColorRef, OutlineSpec, Palette, PaletteSpec, PixError, PixelCanvas};

/// Camera turnaround direction count.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DirectionMode {
    /// 4 cardinal views: south, east, north, west.
    #[default]
    FourDir,
    /// 8 views: south, south_east, east, north_east, north, north_west, west, south_west.
    EightDir,
    /// 4 dimetric/isometric diagonal corner views: south_east, north_east, north_west, south_west.
    IsometricFour,
}

/// Oriented 3D box part in pixel-unit model space (`+X` viewer right, `+Y` up, `+Z` toward front).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct VoxelBox {
    pub name: String,
    #[serde(default)]
    pub layer: Option<String>,
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub color: ColorRef,
    #[serde(default)]
    pub pivot: Option<[f32; 3]>,
    #[serde(default)]
    pub rot_deg: [f32; 3],
}

/// Easing curve applied when interpolating between keyframes in a `ClipSpec`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl Easing {
    fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(2) * 0.5
                }
            }
        }
    }
}

/// Per-part offset, Euler rotation, and optional squash-and-stretch scale applied during an animation keyframe.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Default)]
pub struct PartTransform {
    #[serde(default)]
    pub offset: [f32; 3],
    #[serde(default)]
    pub rot_deg: [f32; 3],
    #[serde(default)]
    pub scale: Option<[f32; 3]>,
}

/// Named animation pose mapping part names to local transforms.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct AnimFrame {
    pub name: String,
    #[serde(default)]
    pub transforms: BTreeMap<String, PartTransform>,
}

/// Named multi-frame animation clip with keyframe interpolation and Godot playback metadata.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ClipSpec {
    pub name: String,
    #[serde(default = "default_clip_fps")]
    pub fps: f32,
    #[serde(default = "default_true")]
    pub looping: bool,
    pub keyframes: Vec<AnimFrame>,
    #[serde(default)]
    pub steps_between: u32,
    #[serde(default)]
    pub easing: Easing,
}

/// Playback metadata for a packed clip strip inside `SpriteSheetMeta`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct ClipMeta {
    pub name: String,
    pub fps: f32,
    pub looping: bool,
    pub start_col: u32,
    pub frame_count: u32,
}

/// Declarative 3D box-rig turnaround & animation sheet recipe.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct VoxelRecipe {
    #[serde(default = "default_frame_dim")]
    pub frame_width: u32,
    #[serde(default = "default_frame_dim")]
    pub frame_height: u32,
    #[serde(default)]
    pub directions: DirectionMode,
    #[serde(default = "default_pitch_deg")]
    pub pitch_deg: f32,
    #[serde(default)]
    pub palette: PaletteSpec,
    pub parts: Vec<VoxelBox>,
    #[serde(default)]
    pub frames: Vec<AnimFrame>,
    #[serde(default)]
    pub clips: Vec<ClipSpec>,
    #[serde(default)]
    pub outline: Option<OutlineSpec>,
    #[serde(default)]
    pub split_layers: bool,
    #[serde(default = "default_turnaround_preview_scale")]
    pub preview_scale: u32,
}

/// Per-cell sprite-sheet frame coordinates (Godot SpriteFrames / AtlasTexture compatible).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct SheetFrameMeta {
    pub direction: String,
    pub yaw_deg: f32,
    pub frame_name: String,
    pub col: u32,
    pub row: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Packed turnaround sprite-sheet metadata.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct SpriteSheetMeta {
    pub directions: DirectionMode,
    pub frame_width: u32,
    pub frame_height: u32,
    pub columns: u32,
    pub rows: u32,
    pub frames: Vec<SheetFrameMeta>,
    #[serde(default)]
    pub clips: Vec<ClipMeta>,
}

/// Per-layer occluded sprite-sheet export for runtime paper-doll tinting.
#[derive(Debug, Clone)]
pub struct TurnaroundLayerSheet {
    pub layer: String,
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
}

/// Deterministic turnaround synthesis output.
#[derive(Debug, Clone)]
pub struct TurnaroundSheet {
    pub canvas: PixelCanvas,
    pub png_bytes: Vec<u8>,
    pub preview_png_bytes: Vec<u8>,
    pub stats: CanvasStats,
    pub meta: SpriteSheetMeta,
    pub layers: Vec<TurnaroundLayerSheet>,
}

/// Renders a 4- or 8-direction animated turnaround sprite sheet via CPU OBB raycasting.
pub fn render_turnaround(recipe: &VoxelRecipe) -> Result<TurnaroundSheet, PixError> {
    if recipe.parts.is_empty() {
        return Err(PixError::InvalidRecipe(
            "voxel parts cannot be empty".into(),
        ));
    }
    if recipe.frame_width < 8
        || recipe.frame_width > 64
        || recipe.frame_height < 8
        || recipe.frame_height > 64
    {
        return Err(PixError::InvalidDimensions {
            width: recipe.frame_width,
            height: recipe.frame_height,
        });
    }

    let palette = Palette::resolve(&recipe.palette)?;
    let outline_rgb = match &recipe.outline {
        Some(o) => {
            let raw = o.color.resolve(&palette)?;
            Some((palette.nearest_rgb([raw[0], raw[1], raw[2]]), o.eight_way))
        }
        None => None,
    };

    let mut layer_names: Vec<String> = Vec::new();
    let mut resolved_parts = Vec::with_capacity(recipe.parts.len());
    for p in &recipe.parts {
        let raw = p.color.resolve(&palette)?;
        let layer_key = p.layer.clone().unwrap_or_else(|| p.name.clone());
        let layer_idx = if let Some(idx) = layer_names.iter().position(|n| n == &layer_key) {
            idx
        } else {
            layer_names.push(layer_key);
            layer_names.len() - 1
        };
        resolved_parts.push(ResolvedPart {
            box_def: p,
            base_rgb: palette.nearest_rgb([raw[0], raw[1], raw[2]]),
            layer_idx,
        });
    }

    let (expanded_frames, clip_metas) = expand_clips_and_frames(recipe)?;
    let frames = &expanded_frames;

    let dirs = direction_angles(recipe.directions);
    let cols = frames.len() as u32;
    let rows = dirs.len() as u32;
    let sheet_w = cols * recipe.frame_width;
    let sheet_h = rows * recipe.frame_height;
    let mut sheet = PixelCanvas::new_sheet(sheet_w, sheet_h)?;
    let mut layer_sheets: Vec<PixelCanvas> = if recipe.split_layers {
        (0..layer_names.len())
            .map(|_| PixelCanvas::new_sheet(sheet_w, sheet_h))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    let mut meta_frames = Vec::with_capacity((cols * rows) as usize);

    let effective_pitch = if matches!(recipe.directions, DirectionMode::IsometricFour)
        && (recipe.pitch_deg - 20.0).abs() < 0.01
    {
        26.565
    } else {
        recipe.pitch_deg
    };

    for (row, &(dir_name, yaw_deg)) in dirs.iter().enumerate() {
        for (col, anim) in frames.iter().enumerate() {
            let rendered = render_single_frame(
                recipe.frame_width,
                recipe.frame_height,
                yaw_deg,
                effective_pitch,
                &resolved_parts,
                anim,
                &palette,
                outline_rgb,
                if recipe.split_layers {
                    layer_names.len()
                } else {
                    0
                },
            )?;

            let dst_x = col as u32 * recipe.frame_width;
            let dst_y = row as u32 * recipe.frame_height;
            sheet.blit(&rendered.combined, dst_x, dst_y);
            for (li, lcanvas) in rendered.layers.iter().enumerate() {
                layer_sheets[li].blit(lcanvas, dst_x, dst_y);
            }

            meta_frames.push(SheetFrameMeta {
                direction: dir_name.to_string(),
                yaw_deg,
                frame_name: anim.name.clone(),
                col: col as u32,
                row: row as u32,
                x: dst_x,
                y: dst_y,
                width: recipe.frame_width,
                height: recipe.frame_height,
            });
        }
    }

    sheet.quantize_and_binarize(&palette, 128);
    let png_bytes = sheet.encode_png()?;
    let preview = sheet.upscale_nearest_with_grid(recipe.preview_scale, true)?;
    let preview_png_bytes = preview.encode_png()?;
    let stats = sheet.stats();

    let mut layers_out = Vec::with_capacity(layer_sheets.len());
    for (name, mut lsheet) in layer_names.into_iter().zip(layer_sheets) {
        lsheet.quantize_and_binarize(&palette, 128);
        let lpng = lsheet.encode_png()?;
        let lprev = lsheet
            .upscale_nearest_with_grid(recipe.preview_scale, true)?
            .encode_png()?;
        let lstats = lsheet.stats();
        layers_out.push(TurnaroundLayerSheet {
            layer: name,
            canvas: lsheet,
            png_bytes: lpng,
            preview_png_bytes: lprev,
            stats: lstats,
        });
    }

    Ok(TurnaroundSheet {
        canvas: sheet,
        png_bytes,
        preview_png_bytes,
        stats,
        meta: SpriteSheetMeta {
            directions: recipe.directions,
            frame_width: recipe.frame_width,
            frame_height: recipe.frame_height,
            columns: cols,
            rows,
            frames: meta_frames,
            clips: clip_metas,
        },
        layers: layers_out,
    })
}

/// Built-in 24x24 rigged RPG knight 4-direction walking turnaround demo.
pub fn demo_voxel_recipe() -> VoxelRecipe {
    let walk_stride = |leg_angle: f32, arm_angle: f32, bob: f32, name: &str| {
        let pt = |y_off: f32, rx: f32| PartTransform {
            offset: [0.0, y_off, 0.0],
            rot_deg: [rx, 0.0, 0.0],
            scale: None,
        };
        let mut transforms = BTreeMap::new();
        transforms.insert("leg_l".into(), pt(bob.max(0.0), leg_angle));
        transforms.insert("leg_r".into(), pt(bob.max(0.0), -leg_angle));
        transforms.insert("arm_l".into(), pt(bob, -arm_angle));
        transforms.insert("shield".into(), pt(bob, -arm_angle));
        transforms.insert("arm_r".into(), pt(bob, arm_angle));
        transforms.insert("sword".into(), pt(bob, arm_angle));
        for part in ["torso", "head", "visor", "plume"] {
            transforms.insert(part.into(), pt(bob, 0.0));
        }
        transforms.insert("cape".into(), pt(bob, leg_angle.abs() * 0.25));
        AnimFrame {
            name: name.to_string(),
            transforms,
        }
    };

    VoxelRecipe {
        frame_width: 24,
        frame_height: 24,
        directions: DirectionMode::FourDir,
        pitch_deg: 20.0,
        palette: PaletteSpec::Preset("db16".to_string()),
        parts: vec![
            VoxelBox {
                name: "leg_l".into(),
                layer: None,
                center: [-2.0, -5.0, 0.0],
                size: [2.4, 5.0, 2.6],
                color: ColorRef::Index(4),
                pivot: Some([-2.0, -2.5, 0.0]),
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "leg_r".into(),
                layer: None,
                center: [2.0, -5.0, 0.0],
                size: [2.4, 5.0, 2.6],
                color: ColorRef::Index(4),
                pivot: Some([2.0, -2.5, 0.0]),
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "cape".into(),
                layer: None,
                center: [0.0, -1.5, -2.8],
                size: [7.2, 8.2, 1.4],
                color: ColorRef::Index(6),
                pivot: Some([0.0, 2.5, -2.2]),
                rot_deg: [8.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "torso".into(),
                layer: None,
                center: [0.0, 0.0, 0.0],
                size: [7.2, 6.2, 4.2],
                color: ColorRef::Index(10),
                pivot: None,
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "belt".into(),
                layer: None,
                center: [0.0, -2.1, 0.1],
                size: [7.5, 1.6, 4.5],
                color: ColorRef::Index(14),
                pivot: None,
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "arm_l".into(),
                layer: None,
                center: [-4.8, 0.2, 0.0],
                size: [2.4, 5.2, 2.6],
                color: ColorRef::Index(10),
                pivot: Some([-4.8, 2.4, 0.0]),
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "shield".into(),
                layer: None,
                center: [-6.4, -0.3, 1.2],
                size: [1.4, 6.4, 4.8],
                color: ColorRef::Index(8),
                pivot: Some([-4.8, 2.4, 0.0]),
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "arm_r".into(),
                layer: None,
                center: [4.8, 0.2, 0.0],
                size: [2.4, 5.2, 2.6],
                color: ColorRef::Index(10),
                pivot: Some([4.8, 2.4, 0.0]),
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "sword".into(),
                layer: None,
                center: [5.8, 1.4, 3.6],
                size: [1.2, 1.4, 7.6],
                color: ColorRef::Index(15),
                pivot: Some([4.8, 2.4, 0.0]),
                rot_deg: [-22.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "head".into(),
                layer: None,
                center: [0.0, 5.6, 0.2],
                size: [7.6, 6.0, 6.8],
                color: ColorRef::Index(10),
                pivot: None,
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "visor".into(),
                layer: None,
                center: [0.0, 5.2, 3.3],
                size: [5.4, 1.8, 1.2],
                color: ColorRef::Index(0),
                pivot: None,
                rot_deg: [0.0, 0.0, 0.0],
            },
            VoxelBox {
                name: "plume".into(),
                layer: None,
                center: [0.0, 9.2, -0.4],
                size: [2.4, 2.4, 4.2],
                color: ColorRef::Index(6),
                pivot: None,
                rot_deg: [0.0, 0.0, 0.0],
            },
        ],
        frames: vec![
            walk_stride(0.0, 0.0, 0.0, "idle"),
            walk_stride(28.0, 22.0, 0.6, "walk_1"),
            walk_stride(0.0, 0.0, 0.0, "walk_2"),
            walk_stride(-28.0, -22.0, 0.6, "walk_3"),
        ],
        clips: Vec::new(),
        outline: Some(OutlineSpec {
            color: ColorRef::Index(0),
            eight_way: false,
        }),
        split_layers: false,
        preview_scale: 4,
    }
}

struct ResolvedPart<'a> {
    box_def: &'a VoxelBox,
    base_rgb: [u8; 3],
    layer_idx: usize,
}

struct RenderedFrame {
    combined: PixelCanvas,
    layers: Vec<PixelCanvas>,
}

struct ViewBox {
    part_index: usize,
    center: [f32; 3],
    half_extents: [f32; 3],
    rot: Mat3,
    base_rgb: [u8; 3],
}

#[derive(Clone, Copy)]
struct PixelHit {
    part_index: usize,
    depth: f32,
    normal: [f32; 3],
    base_rgb: [u8; 3],
}

#[allow(clippy::too_many_arguments)]
fn render_single_frame(
    width: u32,
    height: u32,
    yaw_deg: f32,
    pitch_deg: f32,
    parts: &[ResolvedPart<'_>],
    anim: &AnimFrame,
    palette: &Palette,
    outline: Option<([u8; 3], bool)>,
    layer_count: usize,
) -> Result<RenderedFrame, PixError> {
    let cam_rot = Mat3::rot_x(pitch_deg.to_radians()).mul(&Mat3::rot_y(yaw_deg.to_radians()));
    let mut view_boxes = Vec::with_capacity(parts.len());

    for (idx, part) in parts.iter().enumerate() {
        let def = part.box_def;
        let base_rot = Mat3::from_euler_deg(def.rot_deg);
        let tr = anim.transforms.get(&def.name).cloned().unwrap_or_default();
        let anim_rot = Mat3::from_euler_deg(tr.rot_deg);
        let pivot = def.pivot.unwrap_or(def.center);

        let s = tr.scale.unwrap_or([1.0, 1.0, 1.0]);
        let sx = s[0].clamp(0.05, 4.0);
        let sy = s[1].clamp(0.05, 4.0);
        let sz = s[2].clamp(0.05, 4.0);

        let rel = sub3(def.center, pivot);
        let scaled_rel = [rel[0] * sx, rel[1] * sy, rel[2] * sz];
        let model_center = add3(add3(pivot, anim_rot.mul_vec(scaled_rel)), tr.offset);
        let model_rot = anim_rot.mul(&base_rot);

        view_boxes.push(ViewBox {
            part_index: idx,
            center: cam_rot.mul_vec(model_center),
            half_extents: [
                def.size[0] * 0.5 * sx,
                def.size[1] * 0.5 * sy,
                def.size[2] * 0.5 * sz,
            ],
            rot: cam_rot.mul(&model_rot),
            base_rgb: part.base_rgb,
        });
    }

    let w = width as usize;
    let h = height as usize;
    let mut hits: Vec<Option<PixelHit>> = vec![None; w * h];
    let light_dir = normalize3([-0.28, 0.82, 0.50]);

    for py in 0..h {
        for px in 0..w {
            let vx = (px as f32 + 0.5) - (width as f32 * 0.5);
            let vy = (height as f32 * 0.5) - (py as f32 + 0.5);
            let ray_origin = [vx, vy, 128.0];
            let ray_dir = [0.0, 0.0, -1.0];

            let mut best: Option<PixelHit> = None;
            for vb in &view_boxes {
                if let Some((t, local_n)) = intersect_obb(ray_origin, ray_dir, vb) {
                    let replace = best.is_none_or(|b| t < b.depth);
                    if replace {
                        best = Some(PixelHit {
                            part_index: vb.part_index,
                            depth: t,
                            normal: vb.rot.mul_vec(local_n),
                            base_rgb: vb.base_rgb,
                        });
                    }
                }
            }
            hits[py * w + px] = best;
        }
    }

    let mut canvas = PixelCanvas::new(width, height)?;
    let mut layer_canvases = (0..layer_count)
        .map(|_| PixelCanvas::new(width, height))
        .collect::<Result<Vec<_>, _>>()?;

    for py in 0..h {
        for px in 0..w {
            let Some(hit) = hits[py * w + px] else {
                continue;
            };
            let ndotl = dot3(hit.normal, light_dir);
            let mut step = if ndotl > 0.58 {
                1i8
            } else if ndotl < 0.18 {
                -1i8
            } else {
                0i8
            };

            // Depth-jump part separation: darken pixels immediately tucked behind another part.
            let left_occludes = px > 0
                && hits[py * w + (px - 1)]
                    .is_some_and(|n| n.part_index != hit.part_index && hit.depth - n.depth > 0.85);
            let top_occludes = py > 0
                && hits[(py - 1) * w + px]
                    .is_some_and(|n| n.part_index != hit.part_index && hit.depth - n.depth > 0.85);
            if left_occludes || top_occludes {
                step = -1;
            }

            let rgb = palette.shade_rgb(hit.base_rgb, step);
            let rgba = [rgb[0], rgb[1], rgb[2], 255];
            canvas.set_pixel(px as i32, py as i32, rgba, false);
            if !layer_canvases.is_empty() {
                let li = parts[hit.part_index].layer_idx;
                layer_canvases[li].set_pixel(px as i32, py as i32, rgba, false);
            }
        }
    }

    if let Some((out_rgb, eight_way)) = outline {
        let out_rgba = [out_rgb[0], out_rgb[1], out_rgb[2], 255];
        canvas.apply_outline(out_rgba, eight_way);
        if !layer_canvases.is_empty() {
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
            let wi = w as i32;
            let hi = h as i32;
            for py in 0..hi {
                for px in 0..wi {
                    if hits[(py as usize) * w + (px as usize)].is_some() {
                        continue;
                    }
                    for (li, lcanvas) in layer_canvases.iter_mut().enumerate() {
                        let touches_layer = offsets.iter().any(|&(ox, oy)| {
                            let nx = px + ox;
                            let ny = py + oy;
                            nx >= 0
                                && ny >= 0
                                && nx < wi
                                && ny < hi
                                && hits[(ny as usize) * w + (nx as usize)]
                                    .is_some_and(|nh| parts[nh.part_index].layer_idx == li)
                        });
                        if touches_layer {
                            lcanvas.set_pixel(px, py, out_rgba, false);
                        }
                    }
                }
            }
        }
    }

    Ok(RenderedFrame {
        combined: canvas,
        layers: layer_canvases,
    })
}

fn intersect_obb(ray_origin: [f32; 3], ray_dir: [f32; 3], vb: &ViewBox) -> Option<(f32, [f32; 3])> {
    let delta = sub3(ray_origin, vb.center);
    let ro = vb.rot.mul_transpose_vec(delta);
    let rd = vb.rot.mul_transpose_vec(ray_dir);

    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;
    let mut hit_normal = [0.0_f32; 3];

    for axis in 0..3 {
        let half = vb.half_extents[axis];
        if half <= 0.0 {
            return None;
        }
        if rd[axis].abs() < 1e-6 {
            if ro[axis] < -half || ro[axis] > half {
                return None;
            }
        } else {
            let inv = 1.0 / rd[axis];
            let mut t1 = (-half - ro[axis]) * inv;
            let mut t2 = (half - ro[axis]) * inv;
            let mut sign = -1.0_f32;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                sign = 1.0;
            }
            if t1 > t_min {
                t_min = t1;
                hit_normal = [0.0; 3];
                hit_normal[axis] = sign;
            }
            if t2 < t_max {
                t_max = t2;
            }
            if t_min > t_max {
                return None;
            }
        }
    }

    if t_max < 0.0 {
        return None;
    }
    Some((t_min, hit_normal))
}

fn direction_angles(mode: DirectionMode) -> &'static [(&'static str, f32)] {
    match mode {
        DirectionMode::FourDir => &[
            ("south", 0.0),
            ("east", 90.0),
            ("north", 180.0),
            ("west", 270.0),
        ],
        DirectionMode::EightDir => &[
            ("south", 0.0),
            ("south_east", 45.0),
            ("east", 90.0),
            ("north_east", 135.0),
            ("north", 180.0),
            ("north_west", 225.0),
            ("west", 270.0),
            ("south_west", 315.0),
        ],
        DirectionMode::IsometricFour => &[
            ("south_east", 45.0),
            ("north_east", 135.0),
            ("north_west", 225.0),
            ("south_west", 315.0),
        ],
    }
}

#[derive(Clone, Copy)]
struct Mat3([[f32; 3]; 3]);

impl Mat3 {
    fn rot_x(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]])
    }

    fn rot_y(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self([[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]])
    }

    fn rot_z(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        Self([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]])
    }

    fn from_euler_deg(deg: [f32; 3]) -> Self {
        Self::rot_z(deg[2].to_radians())
            .mul(&Self::rot_y(deg[1].to_radians()))
            .mul(&Self::rot_x(deg[0].to_radians()))
    }

    fn mul(&self, rhs: &Self) -> Self {
        let mut out = [[0.0; 3]; 3];
        for (r, out_row) in out.iter_mut().enumerate() {
            for (c, cell) in out_row.iter_mut().enumerate() {
                *cell = self.0[r][0] * rhs.0[0][c]
                    + self.0[r][1] * rhs.0[1][c]
                    + self.0[r][2] * rhs.0[2][c];
            }
        }
        Self(out)
    }

    fn mul_vec(&self, v: [f32; 3]) -> [f32; 3] {
        [
            self.0[0][0] * v[0] + self.0[0][1] * v[1] + self.0[0][2] * v[2],
            self.0[1][0] * v[0] + self.0[1][1] * v[1] + self.0[1][2] * v[2],
            self.0[2][0] * v[0] + self.0[2][1] * v[1] + self.0[2][2] * v[2],
        ]
    }

    fn mul_transpose_vec(&self, v: [f32; 3]) -> [f32; 3] {
        [
            self.0[0][0] * v[0] + self.0[1][0] * v[1] + self.0[2][0] * v[2],
            self.0[0][1] * v[0] + self.0[1][1] * v[1] + self.0[2][1] * v[2],
            self.0[0][2] * v[0] + self.0[1][2] * v[1] + self.0[2][2] * v[2],
        ]
    }
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = dot3(v, v).sqrt().max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn default_frame_dim() -> u32 {
    24
}

fn default_pitch_deg() -> f32 {
    20.0
}

fn default_turnaround_preview_scale() -> u32 {
    4
}

fn default_clip_fps() -> f32 {
    10.0
}

fn default_true() -> bool {
    true
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn lerp_transform(a: &PartTransform, b: &PartTransform, t: f32) -> PartTransform {
    let sa = a.scale.unwrap_or([1.0, 1.0, 1.0]);
    let sb = b.scale.unwrap_or([1.0, 1.0, 1.0]);
    let scale = if a.scale.is_some() || b.scale.is_some() {
        Some(lerp3(sa, sb, t))
    } else {
        None
    };
    PartTransform {
        offset: lerp3(a.offset, b.offset, t),
        rot_deg: lerp3(a.rot_deg, b.rot_deg, t),
        scale,
    }
}

fn interpolate_frame(a: &AnimFrame, b: &AnimFrame, t: f32, name: String) -> AnimFrame {
    let mut transforms = BTreeMap::new();
    let default = PartTransform::default();
    for key in a.transforms.keys().chain(b.transforms.keys()) {
        if transforms.contains_key(key) {
            continue;
        }
        let ta = a.transforms.get(key).unwrap_or(&default);
        let tb = b.transforms.get(key).unwrap_or(&default);
        transforms.insert(key.clone(), lerp_transform(ta, tb, t));
    }
    AnimFrame { name, transforms }
}

fn expand_clips_and_frames(
    recipe: &VoxelRecipe,
) -> Result<(Vec<AnimFrame>, Vec<ClipMeta>), PixError> {
    if recipe.clips.is_empty() {
        let frames = if recipe.frames.is_empty() {
            vec![AnimFrame {
                name: "idle".to_string(),
                transforms: BTreeMap::new(),
            }]
        } else {
            recipe.frames.clone()
        };
        return Ok((frames, Vec::new()));
    }

    let mut out_frames = Vec::new();
    let mut out_clips = Vec::with_capacity(recipe.clips.len());

    for clip in &recipe.clips {
        if clip.name.trim().is_empty() {
            return Err(PixError::InvalidRecipe("clip name cannot be empty".into()));
        }
        if clip.keyframes.is_empty() {
            return Err(PixError::InvalidRecipe(format!(
                "clip '{}' must have at least 1 keyframe",
                clip.name
            )));
        }
        if !(clip.fps.is_finite() && clip.fps > 0.0 && clip.fps <= 60.0) {
            return Err(PixError::InvalidRecipe(format!(
                "clip '{}' fps must be in (0, 60]",
                clip.name
            )));
        }
        if clip.steps_between > 16 {
            return Err(PixError::InvalidRecipe(format!(
                "clip '{}' steps_between {} exceeds max 16",
                clip.name, clip.steps_between
            )));
        }

        let start_col = out_frames.len() as u32;
        let mut local_idx = 0usize;

        for (i, kf) in clip.keyframes.iter().enumerate() {
            out_frames.push(AnimFrame {
                name: format!("{}_{}", clip.name, local_idx),
                transforms: kf.transforms.clone(),
            });
            local_idx += 1;

            if i + 1 < clip.keyframes.len() && clip.steps_between > 0 {
                let next_kf = &clip.keyframes[i + 1];
                let denom = (clip.steps_between + 1) as f32;
                for s in 1..=clip.steps_between {
                    let raw_t = s as f32 / denom;
                    let eased_t = clip.easing.apply(raw_t);
                    out_frames.push(interpolate_frame(
                        kf,
                        next_kf,
                        eased_t,
                        format!("{}_{}", clip.name, local_idx),
                    ));
                    local_idx += 1;
                }
            }
        }

        out_clips.push(ClipMeta {
            name: clip.name.clone(),
            fps: clip.fps,
            looping: clip.looping,
            start_col,
            frame_count: out_frames.len() as u32 - start_col,
        });
    }

    Ok((out_frames, out_clips))
}
