# ADR-0007: Deterministic Pixel Bitmap Font & Text Badges

- **Status**: Accepted (`feat/bitmap-font`)
- **Date**: 2026-12-19

## Context
Diegetic keycap prompts (`[E]`, `[Q]`, `[F]`), item badges (`+1`, `HP`), and small pixel-art labels often blur when rendered via OS/engine vector fonts onto low-resolution UI textures. Existing `DrawOp` primitives lacked fixed-grid monochrome bitmap glyph rendering.

## Decision
1. Add `pixcraft_core::font` (`PixelFont::Compact3x5`, `PixelFont::Standard5x7`, `glyph_dimensions`, `measure_text`, `draw_text`):
   - Embedded deterministic bitmaps for `A-Z`, `0-9`, and common RPG UI symbols (`+`, `-`, `/`, `:`, `!`, `?`, `[`, `]`, `(`, `)`, `%`, `.`, `,`, `_`, `=`, `*`, `#`), mapping lowercase ASCII uppercase for `Compact3x5` legibility.
   - Supports multi-line text, integer pixel scaling (`1..=4`), configurable character spacing (`0..=8`), and scaled 1px drop shadows with zero anti-aliasing.
2. Add `DrawOp::Text` to `SpriteRecipe` (defaulting `mirror_x = false` even when `SpriteRecipe.mirror_x = true` so labels never mirror backwards) and exclude `DrawOp::Text` from silhouette layer contact-shadow casting.

## Consequences
- **Positive**: Crisp, palette-locked keycaps, badges, and signs baked straight into `compose_sprite` and `pack_sprite_sheet` outputs without external font files or crates.
- **Negative**: Coverage is ASCII uppercase/digits/common UI punctuation (non-Latin glyphs fall back to `?`).
