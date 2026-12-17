# ADR 0003 — Procedural Animation Clips & 2D Pixel VFX Engine

- **Status**: Accepted (`feat/animation-and-fx`)
- **Date**: 2026-12-17

## Context
`render_turnaround` previously supported only flat discrete `frames` with rigid `offset` + `rot_deg`, without squash-and-stretch scale, keyframe interpolation, named clip metadata, or multi-frame 2D VFX strips (`compose_sprite` only emitted 1 static frame).

## Decision
1. **Voxel Rig Upgrade (`voxel.rs`)**:
   - Added `scale: Option<[f32; 3]>` (clamped `[0.05, 4.0]`) to `PartTransform`, applied around each box's `pivot` so squash-and-stretch anchors cleanly onto ground/limbs.
   - Added `Easing` (`linear`, `ease_in`, `ease_out`, `ease_in_out`), `ClipSpec`, and `ClipMeta` to `VoxelRecipe` and `SpriteSheetMeta`, deterministically expanding keyframe intervals (`steps_between`) into named clip strips (`idle`, `walk`, `attack`, `hit`, etc.) with FPS & loop metadata while remaining 100% backward compatible with `frames`.
2. **2D VFX Sprite-Strip Synthesizer (`fx.rs`)**:
   - Added `build_fx_sheet(&FxSpec)` covering `10` gameplay VFX archetypes (`slash_arc`, `spin_ring`, `shockwave`, `hit_sparks`, `projectile_bolt`, `explosion_burst`, `flame_jet`, `poison_cloud`, `frost_shatter`, `portal_pulse`).
   - Enforces palette purity, binary alpha (`0`/`255`), optional 1px exterior outlines, and Godot `FxSheetMeta` coordinates + FPS.
   - Exposed via `pixcraft-cli fx` and MCP tool `build_fx_sheet`.
