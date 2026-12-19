# ADR-0008: Native Godot 4 `.tres` Resource Export

- **Status**: Accepted (`feat/godot-tres-export`)
- **Date**: 2026-12-19

## Context
Downstream Godot 4 projects (such as `abyss-blade`) previously had to parse `pixcraft` JSON sidecars at runtime (`asset_cache.gd`) to reconstruct `StyleBoxTexture` margins, Blob47/Cardinal16 terrain masks, and `SpriteFrames` animations.

## Decision
1. Add `pixcraft_core::godot` emitting deterministic Godot 4 `format=3` text resources (`.tres`) from existing metadata structs:
   - `ui_panel_to_godot_tres` -> `StyleBoxTexture` (9-slice `texture_margin_*`, `content_margin_*`, tile axis stretch).
   - `wang_tileset_to_godot_tres` -> `TileSet` + `TileSetAtlasSource` with `terrain_set_0` mode (`0` for Blob47, `2` for Cardinal16) and per-tile `terrains_peering_bit/*`.
   - `turnaround_to_godot_tres` & `fx_sheet_to_godot_tres` -> `SpriteFrames` with `AtlasTexture` sub-resources, animation FPS, and loop flags (plus per-layer `.tres` sidecars when `split_layers = true`).
   - `atlas_to_godot_tres` -> `SpriteFrames` keyed by entry name with trimmed `AtlasTexture` `margin` rects when `trim_to_content = true`.
2. Wire optional `--tres` and `--res-path` flags on `pixcraft-cli` (`wang`, `turnaround`, `ui-panel`, `fx`, `atlas`) and optional `tres_path` / `texture_res_path` parameters on the corresponding 5 MCP tools (`pixcraft-mcp`).

## Consequences
- **Positive**: Drop-in `load("res://...tres")` support in Godot 4 without runtime JSON parsers, while preserving 100% backward compatibility with JSON metadata exports.
- **Negative**: `.tres` files reference external PNG paths (`res://...`), so callers must place PNGs where `texture_res_path` resolves.
