# ADR-0006: Deterministic Multi-Sprite & Icon Atlas Packer

- **Status**: Accepted (`feat/sprite-atlas-packer`)
- **Date**: 2026-12-19

## Context
Generating icon libraries, equipment badges, or multiple item sprites previously produced one individual PNG per `compose_sprite` call, requiring manual external packing for Godot `AtlasTexture` resources and complicating batch inspection.

## Decision
1. Add `pixcraft_core::atlas` (`AtlasSpec`, `AtlasEntry`, `AtlasFrameMeta`, `AtlasMeta`, `PackedAtlas`, `pack_sprite_sheet`, `demo_atlas_spec`):
   - Synthesizes each named `SpriteRecipe` entry via `compose_sprite`, enforcing all per-sprite palette and hard-alpha invariants.
   - Optionally crops frames tightly to `bounding_box` (`trim_to_content = true`) while recording `source_width`, `source_height`, `offset_x`, and `offset_y`.
   - Packs cells cleanly into a bounded sheet (`<= MAX_SHEET_DIM = 1024`) with configurable `columns` and inter-cell `padding` (`0..=16`).
2. Expose via `pixcraft-cli atlas` and MCP tool `pack_sprite_sheet` returning native atlas PNG, nearest-neighbor grid preview, and Godot-ready frame metadata JSON.

## Consequences
- **Positive**: Consolidates dozens of loose sprites/icons into one atlas + coordinate map with zero mixels or semi-transparent halos.
- **Negative**: Multi-entry atlases share one PNG across potentially distinct entry palettes (each entry remains true to its own palette).
