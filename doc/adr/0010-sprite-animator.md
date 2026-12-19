# ADR-0010: Deterministic 2D Sprite Flipbook Animator

- **Status**: Accepted (`feat/sprite-animator`)
- **Date**: 2026-12-19

## Context
Animating props, loot drops, HUD icons, weapons, or 2D sprites in `pixcraft` previously required authoring a full 3D `VoxelBox` rig for `render_turnaround` or falling back to `FxStyle` VFX strips. `SpriteRecipe` had no way to emit multi-frame idle bobbing, squash-and-stretch, hit flashes, stepped rotation, outline pulses, or combat tremors.

## Decision
1. Add `pixcraft_core::anim2d` (`SpriteMotion`, `SpriteAnimSpec`, `SpriteAnimMeta`, `SpriteAnimFrameMeta`, `SpriteAnimOutput`, `animate_sprite`, `demo_sprite_anim_spec`):
   - Supports `6` deterministic pixel-locked motion archetypes (`bob`, `squash_stretch`, `hit_flash`, `rotate_snap`, `pulse_outline`, `shiver`) across `2..=32` frames packed into a single horizontal strip (`<= MAX_SHEET_DIM = 1024`).
   - Uses strictly nearest-neighbor / integer sampling and active palette colors (`flash_color` defaults to the brightest color in `recipe.palette`), preserving Hard Alpha and Palette Purity.
2. Add `anim2d_to_godot_tres` in `pixcraft_core::godot` to emit Godot 4 `SpriteFrames` `.tres`.
3. Expose via `pixcraft-cli animate` and MCP tool `animate_sprite`.

## Consequences
- **Positive**: Any 2D `SpriteRecipe` animates in one call with zero 3D rig boilerplate, strict zero-mixels sampling, and ready-to-load Godot `SpriteFrames`.
- **Negative**: Rigid integer/nearest-neighbor resampling at very tiny (`< 12px`) sizes produces coarse rotation steps for intermediate non-90° angles.
