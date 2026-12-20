---
name: pixcraft-sprites
description: Craft crisp, palette-locked 2D sprites, badges, recolors, flipbooks, and sprite atlases using compose_sprite, animate_sprite, recolor_sprite, pack_sprite_sheet, and list_palettes/import_palette.
---

# Pixcraft 2D Sprites, Fonts & Recolors

## 1. Non-Negotiable Invariants
- **Zero Mixels**: Never rescale sprites externally with bilinear/bicubic filtering; use `preview_scale` (`4`–`8`) or `preview_png` to inspect pixel boundaries on an `8x` grid.
- **Hard Alpha**: Every output pixel has `alpha = 0` or `alpha = 255`.
- **Palette Purity**: Always resolve colors against a palette (`db16`, `db32`, `pico8`, `gb`, `sweetie16`, `endesga32`, `apollo`, `endesga64`, or `Custom` via `import_palette`).
- **1px Outline Room**: Leave at least a 1px margin from canvas borders before primitives if enabling `outline` so outlines do not clip at `y=0` or `x=0`.

## 2. Picking the Right Tool
| Need | Tool | Notes |
| :--- | :--- | :--- |
| Single sprite / item / prop | `compose_sprite` | Supports `rect`, `ellipse`, `capsule`, `line`, `points`, `flood_fill`, `material_rect`, `text`, `polygon`, `dither_gradient` |
| Idle bob, squash, hit-flash, rotation, outline pulse | `animate_sprite` | Emits horizontal strip + Godot `SpriteFrames` `.tres` (`bob`, `squash_stretch`, `hit_flash`, `rotate_snap`, `pulse_outline`, `shiver`) |
| Elite / elemental color variant | `recolor_sprite` | Deterministic swap or cross-palette remap on sprites (`<=256`) or packed sheets (`<=1024`) |
| Batch multiple icons cleanly | `pack_sprite_sheet` | Packs N named `SpriteRecipe` items into 1 atlas + `AtlasMeta` + trimmed Godot `SpriteFrames` `.tres` |

## 3. Authoring Tips
- Use `DrawOp::Polygon` for blades, roofs, kites, horns, and capes instead of staircase `Rect` approximations.
- Use `DrawOp::DitherGradient` (`vertical`, `horizontal`, `diagonal`, `radial`) for crisp Bayer 4x4 skies/glows.
- Use `DrawOp::Text` (`compact3x5` / `standard5x7`) for keycaps (`[E]`, `[Q]`, `+1`); it intentionally keeps `mirror_x = false` even on mirrored sprites.
