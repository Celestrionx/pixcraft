# AGENTS.md

Deterministic pixel-art synthesis engine and MCP server in Rust.

## Workspace Map
- `crates/pixcraft-core/` — Pure CPU pixel engine (indexed/RGBA buffers, palettes, SDF/primitives, 1px outline, 8x preview). Zero async or MCP dependencies; WASM-compatible.
- `crates/pixcraft-cli/` — Local snapshot runner (`pixcraft-cli`) for rapid `<50ms` PNG iteration.
- `crates/pixcraft-mcp/` — Stdio MCP server (`rmcp`) exposing `pixcraft-core` tools to AI coding agents.
- `doc/adr/` — Architecture Decision Records.
- `DESIGN.md` — System invariants, pixel-grid guarantees, and non-goals.

## Exact Commands
- Build: `cargo build --workspace`
- Test: `cargo test`
- Lint: `cargo clippy --all-targets`
- Format check: `cargo fmt --all -- --check`
- Snapshot CLI: `cargo run -p pixcraft-cli -- --help`

## Git Workflow
- Protected branches: `main`, `master`, `dev`, `production` (never commit directly).
- Work branches: `feat/<slug>` or `fix/<slug>`.
- Never force-push or rewrite shared history.

## Boundaries
- **Always**: Run `cargo test && cargo clippy --all-targets` (exit code 0) before declaring work complete; record architectural changes in `doc/adr/`.
- **Ask First**: Adding new crates/dependencies, changing MCP tool JSON schemas, modifying scaffolding, pushing to remote.
- **Never**: Commit secrets, use `rm -rf` or `git push --force`, introduce bilinear/bicubic filtering on sprite buffers, or couple `pixcraft-core` to `tokio`/`rmcp`.
