use std::collections::BTreeMap;

use crate::{
    AtlasMeta, FxSheetMeta, IsoTileMeta, NineSliceMeta, SpriteAnimMeta, SpriteSheetMeta,
    WangAtlasMeta, WangLayout,
};

struct FrameRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    margin: Option<(u32, u32, u32, u32)>,
}

struct AnimClip {
    name: String,
    fps: f32,
    looping: bool,
    frame_indices: Vec<usize>,
}

/// Derives a safe `res://...` texture path when the caller does not pass an explicit `res_path`.
pub fn resolve_res_path(
    explicit: Option<&str>,
    png_path: Option<&str>,
    fallback_name: &str,
) -> String {
    if let Some(raw) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        if raw.starts_with("res://") {
            return raw.to_string();
        }
        return format!("res://{}", raw.trim_start_matches(['/', '\\']));
    }

    if let Some(path) = png_path.map(str::trim).filter(|s| !s.is_empty()) {
        let normalized = path.replace('\\', "/");
        if let Some(idx) = normalized.find("assets/") {
            return format!("res://{}", &normalized[idx..]);
        }
        if let Some(file_name) = normalized.rsplit('/').next().filter(|s| !s.is_empty()) {
            return format!("res://{file_name}");
        }
    }

    format!("res://{fallback_name}")
}

/// Exports a `NineSliceMeta` 9-slice UI widget as a Godot 4 `StyleBoxTexture` `.tres` resource.
pub fn ui_panel_to_godot_tres(meta: &NineSliceMeta, texture_res_path: &str) -> String {
    let escaped = escape_tres_str(texture_res_path);
    format!(
        "[gd_resource type=\"StyleBoxTexture\" load_steps=2 format=3]\n\n\
         [ext_resource type=\"Texture2D\" path=\"{}\" id=\"1_tex\"]\n\n\
         [resource]\n\
         content_margin_left = {:.1}\n\
         content_margin_top = {:.1}\n\
         content_margin_right = {:.1}\n\
         content_margin_bottom = {:.1}\n\
         texture = ExtResource(\"1_tex\")\n\
         texture_margin_left = {:.1}\n\
         texture_margin_top = {:.1}\n\
         texture_margin_right = {:.1}\n\
         texture_margin_bottom = {:.1}\n\
         axis_stretch_horizontal = 1\n\
         axis_stretch_vertical = 1\n",
        escaped,
        meta.content_margin_left as f32,
        meta.content_margin_top as f32,
        meta.content_margin_right as f32,
        meta.content_margin_bottom as f32,
        meta.patch_margin_left as f32,
        meta.patch_margin_top as f32,
        meta.patch_margin_right as f32,
        meta.patch_margin_bottom as f32,
    )
}

/// Exports a `WangAtlasMeta` tileset as a Godot 4 `TileSet` `.tres` with terrain peering bits.
pub fn wang_tileset_to_godot_tres(meta: &WangAtlasMeta, texture_res_path: &str) -> String {
    let escaped = escape_tres_str(texture_res_path);
    let terrain_mode = match meta.layout {
        WangLayout::Cardinal16 => 2, // Match Sides
        WangLayout::Blob47 => 0,     // Match Corners and Sides
    };

    let mut out = String::new();
    out.push_str("[gd_resource type=\"TileSet\" load_steps=3 format=3]\n\n");
    out.push_str(&format!(
        "[ext_resource type=\"Texture2D\" path=\"{escaped}\" id=\"1_tex\"]\n\n"
    ));
    out.push_str("[sub_resource type=\"TileSetAtlasSource\" id=\"TileSetAtlasSource_0\"]\n");
    out.push_str("texture = ExtResource(\"1_tex\")\n");
    out.push_str(&format!(
        "texture_region_size = Vector2i({}, {})\n",
        meta.tile_size, meta.tile_size
    ));

    for tile in &meta.tiles {
        let prefix = format!("{}:{}/0", tile.col, tile.row);
        out.push_str(&format!("{prefix} = 0\n"));
        out.push_str(&format!("{prefix}/terrain_set = 0\n"));
        out.push_str(&format!("{prefix}/terrain = 0\n"));
        let p = &tile.peering_bits;
        if p.top {
            out.push_str(&format!("{prefix}/terrains_peering_bit/top_side = 0\n"));
        }
        if p.top_right {
            out.push_str(&format!(
                "{prefix}/terrains_peering_bit/top_right_corner = 0\n"
            ));
        }
        if p.right {
            out.push_str(&format!("{prefix}/terrains_peering_bit/right_side = 0\n"));
        }
        if p.bottom_right {
            out.push_str(&format!(
                "{prefix}/terrains_peering_bit/bottom_right_corner = 0\n"
            ));
        }
        if p.bottom {
            out.push_str(&format!("{prefix}/terrains_peering_bit/bottom_side = 0\n"));
        }
        if p.bottom_left {
            out.push_str(&format!(
                "{prefix}/terrains_peering_bit/bottom_left_corner = 0\n"
            ));
        }
        if p.left {
            out.push_str(&format!("{prefix}/terrains_peering_bit/left_side = 0\n"));
        }
        if p.top_left {
            out.push_str(&format!(
                "{prefix}/terrains_peering_bit/top_left_corner = 0\n"
            ));
        }
    }

    out.push_str("\n[resource]\n");
    out.push_str(&format!(
        "tile_size = Vector2i({}, {})\n",
        meta.tile_size, meta.tile_size
    ));
    out.push_str(&format!("terrain_set_0/mode = {terrain_mode}\n"));
    out.push_str("terrain_set_0/terrain_0/name = \"terrain\"\n");
    out.push_str("terrain_set_0/terrain_0/color = Color(0.5, 0.34, 0.25, 1)\n");
    out.push_str("sources/0 = SubResource(\"TileSetAtlasSource_0\")\n");
    out
}

/// Exports an `IsoTileMeta` block/diamond as a Godot 4 isometric `TileSet` `.tres` resource.
pub fn iso_tile_to_godot_tres(meta: &IsoTileMeta, texture_res_path: &str) -> String {
    let escaped = escape_tres_str(texture_res_path);
    let mut out = String::new();
    out.push_str("[gd_resource type=\"TileSet\" load_steps=3 format=3]\n\n");
    out.push_str(&format!(
        "[ext_resource type=\"Texture2D\" path=\"{escaped}\" id=\"1_tex\"]\n\n"
    ));
    out.push_str("[sub_resource type=\"TileSetAtlasSource\" id=\"TileSetAtlasSource_0\"]\n");
    out.push_str("texture = ExtResource(\"1_tex\")\n");
    out.push_str(&format!(
        "texture_region_size = Vector2i({}, {})\n",
        meta.canvas_width, meta.canvas_height
    ));
    out.push_str("0:0/0 = 0\n");
    if meta.elevation > 0 {
        out.push_str(&format!(
            "0:0/0/texture_origin = Vector2i(0, -{})\n",
            meta.elevation / 2
        ));
    }
    out.push_str("\n[resource]\n");
    out.push_str("tile_shape = 1\n");
    out.push_str(&format!(
        "tile_size = Vector2i({}, {})\n",
        meta.tile_width, meta.tile_height
    ));
    out.push_str("sources/0 = SubResource(\"TileSetAtlasSource_0\")\n");
    out
}

/// Exports an `FxSheetMeta` VFX strip as a Godot 4 `SpriteFrames` `.tres` resource.
pub fn fx_sheet_to_godot_tres(meta: &FxSheetMeta, texture_res_path: &str) -> String {
    let rects = meta.frames.iter().map(|f| (f.x, f.y, f.width, f.height));
    strip_frames_to_tres(texture_res_path, "fx", meta.fps, meta.looping, rects)
}

/// Exports a `SpriteAnimMeta` 2D animation strip as a Godot 4 `SpriteFrames` `.tres` resource.
pub fn anim2d_to_godot_tres(meta: &SpriteAnimMeta, texture_res_path: &str) -> String {
    let rects = meta.frames.iter().map(|f| (f.x, f.y, f.width, f.height));
    strip_frames_to_tres(texture_res_path, &meta.name, meta.fps, meta.looping, rects)
}

fn strip_frames_to_tres(
    texture_res_path: &str,
    clip_name: &str,
    fps: f32,
    looping: bool,
    coords: impl Iterator<Item = (u32, u32, u32, u32)>,
) -> String {
    let rects: Vec<FrameRect> = coords
        .map(|(x, y, width, height)| FrameRect {
            x,
            y,
            width,
            height,
            margin: None,
        })
        .collect();
    let clips = vec![AnimClip {
        name: clip_name.into(),
        fps: fps.max(0.1),
        looping,
        frame_indices: (0..rects.len()).collect(),
    }];
    render_sprite_frames_tres(texture_res_path, &rects, &clips)
}

/// Exports a `SpriteSheetMeta` turnaround sheet as a Godot 4 `SpriteFrames` `.tres` resource.
pub fn turnaround_to_godot_tres(meta: &SpriteSheetMeta, texture_res_path: &str) -> String {
    let rects: Vec<FrameRect> = meta
        .frames
        .iter()
        .map(|f| FrameRect {
            x: f.x,
            y: f.y,
            width: f.width,
            height: f.height,
            margin: None,
        })
        .collect();

    let mut dir_order = Vec::new();
    let mut cell_lookup: BTreeMap<(String, u32), usize> = BTreeMap::new();
    for (idx, frame) in meta.frames.iter().enumerate() {
        if !dir_order.contains(&frame.direction) {
            dir_order.push(frame.direction.clone());
        }
        cell_lookup.insert((frame.direction.clone(), frame.col), idx);
    }

    let mut clips = Vec::new();
    if meta.clips.is_empty() {
        for dir in dir_order {
            let mut indices = Vec::new();
            for col in 0..meta.columns {
                if let Some(&idx) = cell_lookup.get(&(dir.clone(), col)) {
                    indices.push(idx);
                }
            }
            if !indices.is_empty() {
                clips.push(AnimClip {
                    name: dir,
                    fps: 8.0,
                    looping: true,
                    frame_indices: indices,
                });
            }
        }
    } else {
        for clip in &meta.clips {
            for dir in &dir_order {
                let mut indices = Vec::new();
                for col in clip.start_col..(clip.start_col + clip.frame_count) {
                    if let Some(&idx) = cell_lookup.get(&(dir.clone(), col)) {
                        indices.push(idx);
                    }
                }
                if !indices.is_empty() {
                    clips.push(AnimClip {
                        name: format!("{}_{}", clip.name, dir),
                        fps: clip.fps.max(0.1),
                        looping: clip.looping,
                        frame_indices: indices,
                    });
                }
            }
        }
    }

    render_sprite_frames_tres(texture_res_path, &rects, &clips)
}

/// Exports an `AtlasMeta` icon/sprite sheet as a Godot 4 `SpriteFrames` `.tres` keyed by entry name.
pub fn atlas_to_godot_tres(meta: &AtlasMeta, texture_res_path: &str) -> String {
    let rects: Vec<FrameRect> = meta
        .frames
        .iter()
        .map(|f| {
            let trim_w = f.source_width.saturating_sub(f.width);
            let trim_h = f.source_height.saturating_sub(f.height);
            let margin =
                if meta.trimmed && (f.offset_x > 0 || f.offset_y > 0 || trim_w > 0 || trim_h > 0) {
                    Some((f.offset_x, f.offset_y, trim_w, trim_h))
                } else {
                    None
                };
            FrameRect {
                x: f.x,
                y: f.y,
                width: f.width,
                height: f.height,
                margin,
            }
        })
        .collect();

    let clips = meta
        .frames
        .iter()
        .enumerate()
        .map(|(idx, f)| AnimClip {
            name: f.name.clone(),
            fps: 1.0,
            looping: false,
            frame_indices: vec![idx],
        })
        .collect::<Vec<_>>();

    render_sprite_frames_tres(texture_res_path, &rects, &clips)
}

fn render_sprite_frames_tres(
    texture_res_path: &str,
    rects: &[FrameRect],
    clips: &[AnimClip],
) -> String {
    let escaped = escape_tres_str(texture_res_path);
    let load_steps = 2 + rects.len();

    let mut out = String::new();
    out.push_str(&format!(
        "[gd_resource type=\"SpriteFrames\" load_steps={load_steps} format=3]\n\n"
    ));
    out.push_str(&format!(
        "[ext_resource type=\"Texture2D\" path=\"{escaped}\" id=\"1_tex\"]\n\n"
    ));

    for (idx, rect) in rects.iter().enumerate() {
        out.push_str(&format!(
            "[sub_resource type=\"AtlasTexture\" id=\"AtlasTexture_{idx}\"]\n"
        ));
        out.push_str("atlas = ExtResource(\"1_tex\")\n");
        out.push_str(&format!(
            "region = Rect2({}, {}, {}, {})\n",
            rect.x, rect.y, rect.width, rect.height
        ));
        if let Some((mx, my, mw, mh)) = rect.margin {
            out.push_str(&format!("margin = Rect2({mx}, {my}, {mw}, {mh})\n"));
        }
        out.push('\n');
    }

    out.push_str("[resource]\n");
    out.push_str("animations = [");
    for (c_idx, clip) in clips.iter().enumerate() {
        if c_idx > 0 {
            out.push_str(", ");
        }
        out.push_str("{\n\"frames\": [");
        for (f_idx, &rect_idx) in clip.frame_indices.iter().enumerate() {
            if f_idx > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!(
                "{{\n\"duration\": 1.0,\n\"texture\": SubResource(\"AtlasTexture_{rect_idx}\")\n}}"
            ));
        }
        out.push_str("],\n");
        out.push_str(&format!("\"loop\": {},\n", clip.looping));
        out.push_str(&format!(
            "\"name\": &\"{}\",\n",
            escape_tres_str(&clip.name)
        ));
        out.push_str(&format!("\"speed\": {:.1}\n}}", clip.fps));
    }
    out.push_str("]\n");
    out
}

fn escape_tres_str(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}
