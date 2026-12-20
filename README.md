# pixcraft (`v0.4.0`)

Deterministic, zero-GPU pixel-art synthesis engine and stdio MCP server in pure Rust for autonomous AI agents and Godot 4 pipelines.

See [`AGENTS.md`](AGENTS.md) for workspace boundaries and commands, [`DESIGN.md`](DESIGN.md) for pixel-grid invariants (`Zero Mixels`, `Hard Alpha`, `Palette Purity`, `wasm32`-ready core), [`skills/`](skills/) for authoring playbooks, and [`doc/adr/`](doc/adr/) for Architecture Decision Records (`ADR-0001` through `ADR-0012`).

---

## Capabilities (`v0.4.0`)

- **Palette Engine & Importers**: `8` built-in curated presets (`db16`, `db32`, `pico8`, `gb`, `sweetie16`, `endesga32`, `apollo`, `endesga64`), hue-angle-guarded shade ramps, GIMP `.gpl` / Lospec `.hex` / JASC `.pal` parsers, and deterministic `recolor_sprite` palette swaps (`ADR-0004`, `ADR-0011`).
- **Procedural 2D Sprites & Fonts**: `DrawOp` primitives (`rect`, `ellipse`, `capsule`, `line`, `points`, `flood_fill`, `material_rect`, `text`, `polygon`, `dither_gradient`), Bayer 4x4 shading/gradients, inter-layer contact shadows, 1px outline wrapping, and crisp `Compact3x5` / `Standard5x7` bitmap fonts (`ADR-0001`, `ADR-0007`, `ADR-0009`).
- **2D Flipbook Animator & VFX Strips**: Animate any `SpriteRecipe` (`bob`, `squash_stretch`, `hit_flash`, `rotate_snap`, `pulse_outline`, `shiver`) via `animate_sprite`, plus `10` procedural VFX strip styles (`slash_arc`, `spin_ring`, `shockwave`, `hit_sparks`, `projectile_bolt`, `explosion_burst`, `flame_jet`, `poison_cloud`, `frost_shatter`, `portal_pulse`) via `build_fx_sheet` (`ADR-0003`, `ADR-0010`).
- **Autotiles & 2:1 Isometric Tiles**: 16-cardinal / 47-blob Wang autotilesets (`build_wang_tileset`) and 2:1 dimetric/isometric diamonds & extruded blocks (`build_iso_tile`) with `7` seamless periodic surface materials (`speckle`, `brick`, `cobble`, `wood`, `moss`, `water`, `stone`) (`ADR-0005`, `ADR-0012`).
- **CPU 3D Voxel Turnarounds & Paper-Doll Layers**: 4-dir, 8-dir, and `isometric_four` (`26.565°` dimetric) OBB raycaster with keyframed `ClipSpec` easing, squash-and-stretch scales, and `split_layers` occluded layer export (`ADR-0002`, `ADR-0003`, `ADR-0012`).
- **Forged 9-Slice UI & Multi-Sprite Atlas Packer**: Non-stretched 9-slice UI panels/buttons/slots/gauges (`build_ui_panel`) and trimmed sprite/icon sheet packing (`pack_sprite_sheet`) (`ADR-0002`, `ADR-0006`).
- **Native Godot 4 `.tres` Export**: Emit ready-to-load `format=3` `StyleBoxTexture`, `TileSet` (orthogonal Blob47/Cardinal16 & isometric), and `SpriteFrames` `.tres` resources directly via CLI `--tres` or MCP `tres_path` (`ADR-0008`).

---

## MCP Tools (`pixcraft-mcp`, 12 Tools)

| Tool | Purpose | Key Outputs |
| :--- | :--- | :--- |
| `list_palettes` | List all 8 built-in presets & hex colors | JSON palette table |
| `import_palette` | Parse `.gpl`, `.hex`, or `.pal` from path or text | Normalized `PaletteSpec::Custom` hex list |
| `compose_sprite` | Synthesize static 2D `SpriteRecipe` | `1x` PNG, `8x` grid preview, `CanvasStats` |
| `animate_sprite` | Animate `SpriteRecipe` (`6` motions) | Strip PNG, preview, JSON + `SpriteFrames` `.tres` |
| `build_wang_tileset` | Synthesize 16-tile or 47-tile Wang terrain | Atlas PNG, preview, peering JSON + `TileSet` `.tres` |
| `build_iso_tile` | Synthesize 2:1 isometric diamond/cliff tile | Tile PNG, preview, meta JSON + isometric `TileSet` `.tres` |
| `render_turnaround` | Render 4/8-dir or isometric voxel rig sheet | Combined/split-layer PNGs, preview, JSON + `.tres` |
| `build_ui_panel` | Synthesize 9-slice pixel UI panel/button/gauge | UI PNG, preview, margins JSON + `StyleBoxTexture` `.tres` |
| `build_fx_sheet` | Synthesize multi-frame 2D VFX strip (`10` styles) | Strip PNG, preview, JSON + `SpriteFrames` `.tres` |
| `recolor_sprite` | Deterministic palette swap / cross-palette quantize | Recolored PNG (`<=1024`), preview, color map summary |
| `pack_sprite_sheet` | Pack N named `SpriteRecipe` entries cleanly | Atlas PNG, preview, trim meta JSON + `.tres` |
| `preview_png` | Inspect an existing PNG (`<=256`) on `1..=16x` grid | `Nx` preview PNG + `CanvasStats` |

---

## MCP Client Config (Claude / Cursor / Antigravity / OpenCode)

```json
{
  "mcpServers": {
    "pixcraft": {
      "command": "pixcraft-mcp",
      "args": []
    }
  }
}
```

---

## CLI Quick Start (`pixcraft-cli`, 12 Subcommands)

```bash
cargo test && cargo clippy --all-targets -- -D warnings

cargo run -p pixcraft-cli -- demo --out out/demo.png --preview out/demo_8x.png
cargo run -p pixcraft-cli -- wang --layout blob47 --material brick --out out/wall.png --tres out/wall.tres
cargo run -p pixcraft-cli -- iso-tile --tile-width 32 --elevation 12 --material moss --out out/iso.png --tres out/iso.tres
cargo run -p pixcraft-cli -- turnaround --dirs isometric-four --out out/hero.png --tres out/hero.tres
cargo run -p pixcraft-cli -- ui-panel --style obsidian-gold --out out/panel.png --tres out/panel.tres
cargo run -p pixcraft-cli -- fx --style slash-arc --frames 5 --out out/fx.png --tres out/fx.tres
cargo run -p pixcraft-cli -- animate --motion bob --frames 4 --out out/anim.png --tres out/anim.tres
cargo run -p pixcraft-cli -- atlas --trim --out out/icons.png --tres out/icons.tres
cargo run -p pixcraft-cli -- recolor --input out/demo.png --spec swap.json --out out/variant.png
cargo run -p pixcraft-cli -- palettes
cargo run -p pixcraft-cli -- parse-palette --input palette.gpl
cargo run -p pixcraft-cli -- render --recipe sprite.json --out out/sprite.png --preview out/sprite_8x.png
```
