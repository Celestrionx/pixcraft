# ADR-0012: 2:1 Dimetric/Isometric Tiles & Voxel Projection

- **Status**: Accepted (`feat/isometric-projection`)
- **Date**: 2026-12-20

## Context
Top-down orthogonal games use `build_wang_tileset` and 4/8 cardinal turnarounds, whereas tactics, isometric RPG, and builder games require pixel-locked 2:1 diamond floor tiles, extruded cliff blocks, and diagonal corner character views (`45°/135°/225°/315°`).

## Decision
1. Add `pixcraft_core::iso` (`IsoTileSpec`, `IsoTileMeta`, `IsoTileOutput`, `build_iso_tile`, `demo_iso_tile_spec`):
   - Synthesizes crisp 2:1 diamond tiles (`tile_width` even `16..=128`, `tile_height = tile_width / 2`) plus optional vertical cliff extrusion (`0..=64`) with lit top diamond rims, left/right directional cliff shading, and isometric UV sampling into `MaterialPattern`.
2. Add `DirectionMode::IsometricFour` (`south_east`, `north_east`, `north_west`, `south_west` at 2:1 dimetric slope `26.565°`) to `pixcraft_core::voxel`.
3. Add `iso_tile_to_godot_tres` emitting Godot 4 `TileSet` (`tile_shape = 1` isometric), CLI `iso-tile` + `--dirs isometric-four`, and MCP tool `build_iso_tile`.

## Consequences
- **Positive**: Native 2:1 isometric tiles and matching 4-corner voxel character sheets without anti-aliasing or sub-pixel distortion.
- **Negative**: `0:0/0/texture_origin` uses `elevation / 2` default centering, assuming standard Godot diamond ground pivot alignment.
