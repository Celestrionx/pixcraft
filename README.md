# pixcraft

Zero-GPU deterministic pixel-art engine and MCP server in Rust.

See [`AGENTS.md`](AGENTS.md) for workspace map, verification commands, and engineering boundaries, and [`DESIGN.md`](DESIGN.md) for pixel-grid invariants.

## Quick Start
```bash
cargo test && cargo clippy --all-targets
cargo run -p pixcraft-cli -- demo --out out/demo.png --preview out/demo_8x.png
```
