# ADR-0004: Deterministic Palette-Swap & Recolor Variants

- **Status**: Accepted (`feat/palette-swap`)
- **Date**: 2026-12-19

## Context
Producing enemy/tier/elemental variants or cross-palette conversions (e.g., `db16` -> `gb` or crimson -> frost armor) previously required duplicating whole `SpriteRecipe` or `VoxelRecipe` manifests and re-synthesizing from scratch. Running external image-editing scripts risks introducing alpha halos or off-palette pixels that violate [`DESIGN.md`](../../DESIGN.md) invariants.

## Decision
1. Add `pixcraft_core::recolor` (`PaletteSwapSpec`, `PaletteSwapEntry`, `RecoloredSprite`, `apply_palette_swap`, `recolor_canvas`, `recolor_png_bytes`):
   - Supports explicit `from -> to` color mappings (`ColorRef::Index` or `ColorRef::Hex`), index-for-index cross-palette remapping (`remap_indices`), and optional `target_palette` nearest-color snapping.
   - Binarizes semi-transparent input pixels via `alpha_threshold` (default `128`) and emits strict `alpha = 0 | 255` output.
   - Accepts both individual sprites (`<= 256x256`) and packed sprite sheets (`<= MAX_SHEET_DIM = 1024`).
2. Add optional `palette_swap: Option<PaletteSwapSpec>` on `SpriteRecipe` so recipes can declare base geometry once and emit variants directly.
3. Expose via `pixcraft-cli recolor` and MCP tool `recolor_sprite` with nearest-neighbor grid previews.

## Consequences
- **Positive**: Zero-re-raycast mob/item variants, guaranteed Hard Alpha and Target Palette Purity, and zero new crate dependencies.
- **Negative**: Exact RGB matching assumes input PNGs use crisp flat palette tones unless `target_palette` snapping is enabled.
