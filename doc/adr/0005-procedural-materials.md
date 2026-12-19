# ADR-0005: Deterministic Seamless Procedural Materials

- **Status**: Accepted (`feat/procedural-materials`)
- **Date**: 2026-12-19

## Context
Wang autotileset tiles previously only rendered uniform fills with random single-pixel speckle (`tile_noise`), and `SpriteRecipe` only exposed flat solid primitives (`Rect`, `Ellipse`, `Capsule`). Producing stone bricks, cobblestones, wooden surfaces, moss, or stylized water required verbose per-pixel `Points` ops and risked breaking seamless tile boundaries across connected autotile edges.

## Decision
1. Add `pixcraft_core::materials` (`MaterialPattern`, `MaterialRamp`, `sample_material_pixel`):
   - Implements `7` deterministic, toroidal-periodic (`rem_euclid(period)`) surface algorithms: `Speckle` (default), `Brick`, `Cobble`, `Wood`, `Moss`, `Water`, and `Stone`.
   - Builds a 4-stop hue-safe `MaterialRamp` (`hi`, `base`, `lo`, `mortar`) strictly quantized to the active `Palette`.
2. Integrate `material: MaterialPattern` into `WangSpec` (shared periodic seed across masks so connected tile edges continue brick courses, planks, and cobble cells without visible tile-border seams) and expose `--material` on `pixcraft-cli wang`.
3. Add `DrawOp::MaterialRect` to `SpriteRecipe` so sprites, shields, walls, and UI decorations can fill clipped rectangular regions with any periodic material pattern.

## Consequences
- **Positive**: Rich architectural and terrain surfaces in both autotiles and sprites with zero mixels, strict palette purity, and zero seam artifacts between connected Wang tiles.
- **Negative**: Very small periods (`< 8px`) simplify cobble and brick grain details to preserve mortar legibility.
