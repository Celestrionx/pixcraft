# ADR-0011: Curated Lospec Presets & Palette Text Parsers

- **Status**: Accepted (`feat/palette-presets-and-import`)
- **Date**: 2026-12-19

## Context
`pixcraft` previously included only 4 built-in presets (`db16`, `db32`, `pico8`, `gb`), and users wanting palettes downloaded from Lospec or exported from GIMP/Aseprite (`.gpl`, `.hex`, `.pal`) had to manually reformat colors into `PaletteSpec::Custom` JSON arrays.

## Decision
1. Expand built-in presets in `pixcraft_core::palette` from 4 to 8 by adding `sweetie16` (16), `endesga32` (32), `apollo` (46), and `endesga64` (64).
2. Add pure-CPU `parse_palette_text(&str) -> Result<ParsedPalette, PixError>` supporting GIMP `.gpl`, Lospec `.hex`, and JASC `.pal` formats without introducing filesystem assumptions into `pixcraft-core` (`wasm32`-ready invariant preserved).
3. Expose via `pixcraft-cli parse-palette --input <FILE>` and MCP tool `import_palette` (accepting either `path` or inline `content`).

## Consequences
- **Positive**: Broad out-of-the-box palette variety and 1-step conversion from external `.gpl`/`.hex`/`.pal` palettes into `PaletteSpec::Custom` JSON arrays.
- **Negative**: Built-in `curated_ramp_step` shading tables cover DB16/PICO-8 specifically while newer presets rely on `Palette::shade_rgb`'s hue-angle-guarded perceptual search.
