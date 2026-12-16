use std::{fs, path::PathBuf};

use anyhow::Context;
use clap::{Parser, Subcommand};
use pixcraft_core::{SpriteRecipe, compose_sprite, demo_sprite_recipe, list_presets};

#[derive(Parser)]
#[command(name = "pixcraft-cli", about = "Local snapshot runner for pixcraft-core")]
struct Cli {
    #[command(subcommand)]
    command: Command,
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
        Command::Palettes => {
            println!("{}", serde_json::to_string_pretty(&list_presets())?);
        }
    }
    Ok(())
}

fn write_composed(
    recipe: &SpriteRecipe,
    out: &PathBuf,
    preview: Option<&std::path::Path>,
) -> anyhow::Result<()> {
    let composed = compose_sprite(recipe)?;
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(out, &composed.png_bytes)?;

    if let Some(preview_path) = preview {
        if let Some(parent) = preview_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        fs::write(preview_path, &composed.preview_png_bytes)?;
    }

    println!("{}", serde_json::to_string_pretty(&composed.stats)?);
    Ok(())
}
