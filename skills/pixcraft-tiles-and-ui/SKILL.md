---
name: pixcraft-tiles-and-ui
description: Generate seamless 16/47-tile Wang terrain, 2:1 isometric tiles, procedural materials, and forged 9-slice Godot UI widgets with native .tres export.
---

# Pixcraft Autotiles, Isometric Terrain & 9-Slice UI

## 1. Terrain & Tilesets
- **Top-Down Autotiles (`build_wang_tileset`)**:
  - Pick `layout: "blob47"` (`8x6` grid, 47 canonical masks) for full Godot corner+side autotiling or `"cardinal16"` (`4x4`) for 4-way walls/paths.
  - Set `material` (`speckle`, `brick`, `cobble`, `wood`, `moss`, `water`, `stone`) so connected tile edges continue brick courses, planks, and cobble cells seamlessly across boundaries.
  - Pass `tres_path` + `texture_res_path` (`res://assets/tiles/...png`) to emit a ready-to-load Godot 4 `TileSet` `.tres`.
- **2:1 Dimetric Isometric (`build_iso_tile`)**:
  - Pick an even `tile_width` (`16..=128`, e.g., `32` -> `32x16` floor diamond) and `elevation` (`0` for floor slabs, `8..=16` for extruded cliffs).
  - Top face samples `material` along rotated isometric axes (`u, v`); `tres_path` emits a `tile_shape = 1` isometric `TileSet`.

## 2. Forged 9-Slice Pixel UI (`build_ui_panel`)
- Styles: `obsidian_gold`, `carved_stone`, `crimson_boss`, `parchment_map`, `recessed_slot`, `bevel_button`, `gauge_frame`.
- Interactive states: `normal`, `hover`, `pressed` (inverts bevel highlight/shadow polarity), `disabled`.
- Corner ornaments (`rivet`, `gem`, `skull`, `fang`) stay strictly inside `[0, border)` non-stretched margins, matching emitted `NineSliceMeta` and Godot 4 `StyleBoxTexture` `.tres`.
- Leave `fill_color: null` on `gauge_frame` so health/XP fills remain transparent inside the border.
