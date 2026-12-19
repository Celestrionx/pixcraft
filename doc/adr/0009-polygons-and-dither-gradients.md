# ADR-0009: Pixel-Locked Polygons & Ordered-Dither Gradients

- **Status**: Accepted (`feat/polygons-and-dither-gradients`)
- **Date**: 2026-12-19

## Context
`SpriteRecipe` primitives previously covered axis-aligned rectangles, ellipses, capsules, Bresenham lines, points, materials, and bitmap text, making tapered silhouettes (shields, crystals, roofs, capes, wings) and multi-direction Bayer gradients tedious to author manually.

## Decision
1. Add `PixelCanvas::draw_polygon` and `DrawOp::Polygon` in `pixcraft-core`:
   - Uses even-odd pixel-center scanline filling plus Bresenham perimeter edging so sharp vertices and diagonal boundaries render deterministically without sub-pixel dropouts (`>= 3` vertices enforced).
2. Add `GradientDirection` (`Vertical`, `Horizontal`, `Diagonal`, `Radial`), `PixelCanvas::draw_dither_gradient`, and `DrawOp::DitherGradient`:
   - Uses the engine's `BAYER_4X4` ordered-dither matrix across rectangular bounds, guaranteeing strictly binary `[from, to]` palette stops with zero anti-aliasing or alpha halos.

## Consequences
- **Positive**: Organic silhouettes and ordered pixel-art gradients compose natively with `mirror_x`, directional shading, contact shadows, 1px outlines, and sprite atlases.
- **Negative**: Non-convex self-intersecting polygons follow standard even-odd parity fill rules.
