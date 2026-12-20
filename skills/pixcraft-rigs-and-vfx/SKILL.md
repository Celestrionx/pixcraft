---
name: pixcraft-rigs-and-vfx
description: Render 4/8-direction and isometric CPU voxel turnarounds, split paper-doll layers, keyframed clips, and 10 procedural 2D VFX strips with Godot SpriteFrames export.
---

# Pixcraft Voxel Rigs & 2D VFX Strips

## 1. 3D Box-Rig Turnarounds (`render_turnaround`)
- **Directions**: `"four_dir"` (south, east, north, west), `"eight_dir"`, or `"isometric_four"` (`45°/135°/225°/315°` at 2:1 dimetric pitch `26.565°`).
- **Named Animation Clips (`clips`)**: Prefer `clips` with `keyframes`, `steps_between`, and `easing` (`linear`, `ease_in`, `ease_out`, `ease_in_out`), using per-part `pivot` + `offset`, `rot_deg`, and squash-and-stretch `scale` (`[0.05..=4.0]`).
- **Paper-Doll Customization (`split_layers: true`)**: Assign `layer` tags on `VoxelBox` parts (`body`, `head`, `gear`). `render_turnaround` computes full-body Z-occlusion first, then splits per-layer PNGs + silhouette outlines (plus per-layer `.tres` sidecars) so game engines can tint hair/skin/armor independently without outline bleed.

## 2. Procedural 2D VFX Strips (`build_fx_sheet`)
- 10 archetypes: `slash_arc`, `spin_ring`, `shockwave`, `hit_sparks`, `projectile_bolt`, `explosion_burst`, `flame_jet`, `poison_cloud`, `frost_shatter`, `portal_pulse`.
- Control swing trajectory cleanly with `direction_deg`, `arc_deg`, `frame_count`, `fps`, and `seed`.
- Pass `tres_path` + `texture_res_path` for instant Godot 4 `SpriteFrames` import.
