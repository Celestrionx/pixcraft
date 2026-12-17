# ADR-0002: 9-Slice Pixel UI Synthesis & Split-Layer Turnarounds

- **Status**: Accepted
- **Date**: 2026-12-17

## Context
Building art-first pixel UI and customizable RPG heroes in Godot requires:
1. Forged 9-slice panels, buttons, slots, and hollow gauge frames that scale cleanly without stretching corner ornaments or blurring edges.
2. Runtime race/skin/hair/outfit/class combinations without pre-baking tens of thousands of combined spritesheets.

## Decision
1. Add `pixcraft_core::ui` (`build_ui_panel`, `UiPanelSpec`, `NineSliceMeta`) exposed via CLI (`ui-panel`) and MCP (`build_ui_panel`) with corner motifs strictly inside non-stretched `[0, border)` margins.
2. Extend `VoxelBox` with optional `layer: Option<String>` and `VoxelRecipe` with `split_layers: bool`. `render_turnaround` raycasts the full 3D model for accurate Z-occlusion, then exports per-layer sprite sheets with silhouette-only outlines so Godot can tint layers independently without outline bleed.

## Consequences
- **Positive**: Direct Godot `NinePatchRect` / `StyleBoxTexture` margin compatibility and runtime paper-doll tinting with zero cross-layer occlusion glitches.
- **Negative**: Multi-layer sheets multiply exported PNG count per rig when `split_layers = true`.
