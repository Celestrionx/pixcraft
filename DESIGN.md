# DESIGN.md — pixcraft Architecture & Invariants

## 1. System Topology
```text
Agent (Claude / Cursor / Codex)
  └─ stdio (JSON-RPC) ─▶ pixcraft-mcp (rmcp + tokio + schemars)
                            └─▶ pixcraft-core (pure Rust, zero IO/async)
                                  ├─ Palette (DB16, DB32, custom hex; nearest-color snap)
                                  ├─ Canvas (RGBA8 buffer, mirror X/Y, hard alpha 0/255)
                                  ├─ Primitives & SDF (rect, ellipse, capsule, line, dither)
                                  ├─ Post-Process (inter-layer contact shadows, 1px outline)
                                  ├─ Wang Autotiler (cardinal16 + blob47 Godot TileSet atlas)
                                  ├─ CPU Voxel Raycaster (4/8-dir turnaround + keyframe packer)
                                  └─ Preview & Export (PNG, nearest-neighbor grid PNG, JSON)
pixcraft-cli (local dev) ─────────┘
```

## 2. Core Invariants
1. **Zero Mixels**: All resizing and preview upscaling MUST use nearest-neighbor sampling; sub-pixel interpolation is forbidden.
2. **Hard Alpha**: Sprite pixels are strictly `alpha = 0` or `alpha = 255` after quantization/export; semi-transparent anti-aliased halos are forbidden.
3. **Palette Purity**: Every opaque pixel in a quantized output belongs strictly to the active palette.
4. **Core Isolation**: `pixcraft-core` stays pure, deterministic, and `wasm32`-compatible (no `tokio`, no filesystem assumptions, no network calls).
5. **Vision-Verifiable Output**: Every MCP synthesis call can return both the native `1x` PNG path/bytes and an `8x` nearest-neighbor annotated grid preview so vision models can spot 1px errors.

## 3. Explicit Non-Goals (Current)
- Diffusion / neural image generation or external LLM API calls.
- Headless OpenGL/Vulkan/WebGL GPU dependencies.
- Web canvas UI, auth, or SaaS billing.
