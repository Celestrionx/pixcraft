use std::{fs, path::PathBuf};

use anyhow::Context;
use clap::{Parser, Subcommand, ValueEnum};
use pixcraft_core::{
    DirectionMode, SpriteRecipe, VoxelRecipe, WangLayout, WangSpec, build_wang_tileset,
    compose_sprite, demo_sprite_recipe, demo_voxel_recipe, demo_wang_spec, list_presets,
    render_turnaround,
};

#[derive(Parser)]
#[command(name = "pixcraft-cli", about = "Local snapshot runner for pixcraft-core")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliWangLayout {
    Cardinal16,
    Blob47,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliDirMode {
    Four,
    Eight,
}

#[derive(Subcommand)]
enum Command {
    /// Render the built-in 16x16 knight helm demo sprite.
    Demo {
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
    },
    /// Render a SpriteRecipe JSON file to PNG.
    Render {
        #[arg(long)]
        recipe: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
    },
    /// Build a Wang 16-tile or 47-tile blob autotileset atlas + Godot metadata.
    Wang {
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long, value_enum)]
        layout: Option<CliWangLayout>,
        #[arg(long)]
        tile_size: Option<u32>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
    },
    /// Render a 4- or 8-direction animated voxel turnaround sprite sheet.
    Turnaround {
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long, value_enum)]
        dirs: Option<CliDirMode>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
    },
    /// Print built-in palette presets as JSON.
    Palettes,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Demo { out, preview } => {
            let recipe = demo_sprite_recipe();
            write_composed(&recipe, &out, preview.as_deref())?;
        }
        Command::Render {
            recipe,
            out,
            preview,
        } => {
            let raw = fs::read_to_string(&recipe)
                .with_context(|| format!("failed reading recipe {}", recipe.display()))?;
            let parsed: SpriteRecipe =
                serde_json::from_str(&raw).context("failed parsing SpriteRecipe JSON")?;
            write_composed(&parsed, &out, preview.as_deref())?;
        }
        Command::Wang {
            spec,
            layout,
            tile_size,
            out,
            preview,
            meta,
        } => {
            let mut wang_spec: WangSpec = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path)
                        .with_context(|| format!("failed reading wang spec {}", path.display()))?;
                    serde_json::from_str(&raw).context("failed parsing WangSpec JSON")?
                }
                None => demo_wang_spec(),
            };
            if let Some(l) = layout {
                wang_spec.layout = match l {
                    CliWangLayout::Cardinal16 => WangLayout::Cardinal16,
                    CliWangLayout::Blob47 => WangLayout::Blob47,
                };
            }
            if let Some(ts) = tile_size {
                wang_spec.tile_size = ts;
            }
            let tileset = build_wang_tileset(&wang_spec)?;
            write_bytes(&out, &tileset.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &tileset.preview_png_bytes)?;
            }
            let meta_json = serde_json::to_string_pretty(&tileset.meta)?;
            if let Some(meta_path) = meta {
                write_bytes(&meta_path, meta_json.as_bytes())?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": tileset.stats,
                    "tile_count": tileset.meta.tile_count,
                    "columns": tileset.meta.columns,
                    "rows": tileset.meta.rows,
                }))?
            );
        }
        Command::Turnaround {
            spec,
            dirs,
            out,
            preview,
            meta,
        } => {
            let mut voxel_recipe: VoxelRecipe = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path)
                        .with_context(|| format!("failed reading voxel recipe {}", path.display()))?;
                    serde_json::from_str(&raw).context("failed parsing VoxelRecipe JSON")?
                }
                None => demo_voxel_recipe(),
            };
            if let Some(d) = dirs {
                voxel_recipe.directions = match d {
                    CliDirMode::Four => DirectionMode::FourDir,
                    CliDirMode::Eight => DirectionMode::EightDir,
                };
            }
            let sheet = render_turnaround(&voxel_recipe)?;
            write_bytes(&out, &sheet.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &sheet.preview_png_bytes)?;
            }
            let meta_json = serde_json::to_string_pretty(&sheet.meta)?;
            if let Some(meta_path) = meta {
                write_bytes(&meta_path, meta_json.as_bytes())?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": sheet.stats,
                    "columns": sheet.meta.columns,
                    "rows": sheet.meta.rows,
                    "frame_count": sheet.meta.frames.len(),
                }))?
            );
        }
        Command::Palettes => {
            println!("{}", serde_json::to_string_pretty(&list_presets())?);
        }
    }
    Ok(())
}

fn write_composed(
    recipe: &SpriteRecipe,
    out: &std::path::Path,
    preview: Option<&std::path::Path>,
) -> anyhow::Result<()> {
    let composed = compose_sprite(recipe)?;
    write_bytes(out, &composed.png_bytes)?;
    if let Some(preview_path) = preview {
        write_bytes(preview_path, &composed.preview_png_bytes)?;
    }
    println!("{}", serde_json::to_string_pretty(&composed.stats)?);
    Ok(())
}

fn write_bytes(path: &std::path::Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)?;
    Ok(())
}
