use std::{fs, path::PathBuf};

use anyhow::Context;
use clap::{Parser, Subcommand, ValueEnum};
use pixcraft_core::{
    AtlasSpec, DirectionMode, FxSpec, FxStyle, IsoTileSpec, MaterialPattern, PaletteSwapSpec,
    SpriteAnimSpec, SpriteMotion, SpriteRecipe, UiPanelSpec, UiState, UiStyle, VoxelRecipe,
    WangLayout, WangSpec, anim2d_to_godot_tres, animate_sprite, atlas_to_godot_tres,
    build_fx_sheet, build_iso_tile, build_ui_panel, build_wang_tileset, compose_sprite,
    demo_atlas_spec, demo_fx_spec, demo_iso_tile_spec, demo_sprite_anim_spec, demo_sprite_recipe,
    demo_ui_panel_spec, demo_voxel_recipe, demo_wang_spec, fx_sheet_to_godot_tres,
    iso_tile_to_godot_tres, list_presets, pack_sprite_sheet, parse_palette_text, recolor_png_bytes,
    render_turnaround, resolve_res_path, turnaround_to_godot_tres, ui_panel_to_godot_tres,
    wang_tileset_to_godot_tres,
};

#[derive(Parser)]
#[command(
    name = "pixcraft-cli",
    about = "Local snapshot runner for pixcraft-core"
)]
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
enum CliMaterialPattern {
    Speckle,
    Brick,
    Cobble,
    Wood,
    Moss,
    Water,
    Stone,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliDirMode {
    Four,
    Eight,
    IsometricFour,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliUiStyle {
    ObsidianGold,
    CarvedStone,
    CrimsonBoss,
    ParchmentMap,
    RecessedSlot,
    BevelButton,
    GaugeFrame,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliUiState {
    Normal,
    Hover,
    Pressed,
    Disabled,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliFxStyle {
    SlashArc,
    SpinRing,
    Shockwave,
    HitSparks,
    ProjectileBolt,
    ExplosionBurst,
    FlameJet,
    PoisonCloud,
    FrostShatter,
    PortalPulse,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliSpriteMotion {
    Bob,
    SquashStretch,
    HitFlash,
    RotateSnap,
    PulseOutline,
    Shiver,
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
        #[arg(long, value_enum)]
        material: Option<CliMaterialPattern>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
        #[arg(long)]
        tres: Option<PathBuf>,
        #[arg(long)]
        res_path: Option<String>,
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
        #[arg(long)]
        tres: Option<PathBuf>,
        #[arg(long)]
        res_path: Option<String>,
    },
    /// Build a 9-slice pixel-art UI panel, button, slot, or gauge frame + Godot margins.
    UiPanel {
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long, value_enum)]
        style: Option<CliUiStyle>,
        #[arg(long, value_enum)]
        state: Option<CliUiState>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
        #[arg(long)]
        tres: Option<PathBuf>,
        #[arg(long)]
        res_path: Option<String>,
    },
    /// Generate a procedural 2D multi-frame pixel-art VFX sprite strip + Godot metadata.
    Fx {
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long, value_enum)]
        style: Option<CliFxStyle>,
        #[arg(long)]
        frames: Option<u32>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
        #[arg(long)]
        tres: Option<PathBuf>,
        #[arg(long)]
        res_path: Option<String>,
    },
    /// Deterministically recolor an existing PNG sprite or sheet via a PaletteSwapSpec JSON file.
    Recolor {
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        spec: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        scale: Option<u32>,
    },
    /// Pack multiple SpriteRecipe entries into one sprite atlas PNG + Godot frame metadata.
    Atlas {
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long)]
        columns: Option<u32>,
        #[arg(long)]
        padding: Option<u32>,
        #[arg(long)]
        trim: bool,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
        #[arg(long)]
        tres: Option<PathBuf>,
        #[arg(long)]
        res_path: Option<String>,
    },
    /// Animate any 2D SpriteRecipe into a pixel-locked flipbook strip + Godot SpriteFrames.
    Animate {
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long, value_enum)]
        motion: Option<CliSpriteMotion>,
        #[arg(long)]
        frames: Option<u32>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
        #[arg(long)]
        tres: Option<PathBuf>,
        #[arg(long)]
        res_path: Option<String>,
    },
    /// Generate a 2:1 isometric diamond tile or extruded terrain block + Godot TileSet .tres.
    IsoTile {
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long)]
        tile_width: Option<u32>,
        #[arg(long)]
        elevation: Option<u32>,
        #[arg(long, value_enum)]
        material: Option<CliMaterialPattern>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        preview: Option<PathBuf>,
        #[arg(long)]
        meta: Option<PathBuf>,
        #[arg(long)]
        tres: Option<PathBuf>,
        #[arg(long)]
        res_path: Option<String>,
    },
    /// Print built-in palette presets as JSON.
    Palettes,
    /// Parse a GIMP .gpl, Lospec .hex, or JASC .pal palette file into normalized JSON hex colors.
    ParsePalette {
        #[arg(long)]
        input: PathBuf,
    },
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
            material,
            out,
            preview,
            meta,
            tres,
            res_path,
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
            if let Some(mat) = material {
                wang_spec.material = match mat {
                    CliMaterialPattern::Speckle => MaterialPattern::Speckle,
                    CliMaterialPattern::Brick => MaterialPattern::Brick,
                    CliMaterialPattern::Cobble => MaterialPattern::Cobble,
                    CliMaterialPattern::Wood => MaterialPattern::Wood,
                    CliMaterialPattern::Moss => MaterialPattern::Moss,
                    CliMaterialPattern::Water => MaterialPattern::Water,
                    CliMaterialPattern::Stone => MaterialPattern::Stone,
                };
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
            if let Some(tres_path) = tres {
                let res = resolve_res_path(res_path.as_deref(), out.to_str(), "tileset.png");
                write_bytes(
                    &tres_path,
                    wang_tileset_to_godot_tres(&tileset.meta, &res).as_bytes(),
                )?;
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
            tres,
            res_path,
        } => {
            let mut voxel_recipe: VoxelRecipe = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path).with_context(|| {
                        format!("failed reading voxel recipe {}", path.display())
                    })?;
                    serde_json::from_str(&raw).context("failed parsing VoxelRecipe JSON")?
                }
                None => demo_voxel_recipe(),
            };
            if let Some(d) = dirs {
                voxel_recipe.directions = match d {
                    CliDirMode::Four => DirectionMode::FourDir,
                    CliDirMode::Eight => DirectionMode::EightDir,
                    CliDirMode::IsometricFour => DirectionMode::IsometricFour,
                };
            }
            let sheet = render_turnaround(&voxel_recipe)?;
            write_bytes(&out, &sheet.png_bytes)?;
            if let Some(preview_path) = &preview {
                write_bytes(preview_path, &sheet.preview_png_bytes)?;
            }
            if let Some(tres_path) = &tres {
                let res = resolve_res_path(res_path.as_deref(), out.to_str(), "sheet.png");
                write_bytes(
                    tres_path,
                    turnaround_to_godot_tres(&sheet.meta, &res).as_bytes(),
                )?;
            }
            for layer in &sheet.layers {
                let l_out = suffixed_png_path(&out, &layer.layer);
                write_bytes(&l_out, &layer.png_bytes)?;
                if let Some(preview_path) = &preview {
                    let l_prev = suffixed_png_path(preview_path, &layer.layer);
                    write_bytes(&l_prev, &layer.preview_png_bytes)?;
                }
                if let Some(tres_path) = &tres {
                    let l_tres = suffixed_png_path(tres_path, &layer.layer);
                    let l_res = resolve_res_path(None, l_out.to_str(), "layer.png");
                    write_bytes(
                        &l_tres,
                        turnaround_to_godot_tres(&sheet.meta, &l_res).as_bytes(),
                    )?;
                }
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
                    "layer_count": sheet.layers.len(),
                }))?
            );
        }
        Command::UiPanel {
            spec,
            style,
            state,
            out,
            preview,
            meta,
            tres,
            res_path,
        } => {
            let mut ui_spec: UiPanelSpec = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path).with_context(|| {
                        format!("failed reading ui panel spec {}", path.display())
                    })?;
                    serde_json::from_str(&raw).context("failed parsing UiPanelSpec JSON")?
                }
                None => demo_ui_panel_spec(),
            };
            if let Some(s) = style {
                ui_spec.style = match s {
                    CliUiStyle::ObsidianGold => UiStyle::ObsidianGold,
                    CliUiStyle::CarvedStone => UiStyle::CarvedStone,
                    CliUiStyle::CrimsonBoss => UiStyle::CrimsonBoss,
                    CliUiStyle::ParchmentMap => UiStyle::ParchmentMap,
                    CliUiStyle::RecessedSlot => UiStyle::RecessedSlot,
                    CliUiStyle::BevelButton => UiStyle::BevelButton,
                    CliUiStyle::GaugeFrame => UiStyle::GaugeFrame,
                };
            }
            if let Some(st) = state {
                ui_spec.state = match st {
                    CliUiState::Normal => UiState::Normal,
                    CliUiState::Hover => UiState::Hover,
                    CliUiState::Pressed => UiState::Pressed,
                    CliUiState::Disabled => UiState::Disabled,
                };
            }
            let panel = build_ui_panel(&ui_spec)?;
            write_bytes(&out, &panel.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &panel.preview_png_bytes)?;
            }
            let meta_json = serde_json::to_string_pretty(&panel.meta)?;
            if let Some(meta_path) = meta {
                write_bytes(&meta_path, meta_json.as_bytes())?;
            }
            if let Some(tres_path) = tres {
                let res = resolve_res_path(res_path.as_deref(), out.to_str(), "ui_panel.png");
                write_bytes(
                    &tres_path,
                    ui_panel_to_godot_tres(&panel.meta, &res).as_bytes(),
                )?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": panel.stats,
                    "meta": panel.meta,
                }))?
            );
        }
        Command::Fx {
            spec,
            style,
            frames,
            out,
            preview,
            meta,
            tres,
            res_path,
        } => {
            let mut fx_spec: FxSpec = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path)
                        .with_context(|| format!("failed reading fx spec {}", path.display()))?;
                    serde_json::from_str(&raw).context("failed parsing FxSpec JSON")?
                }
                None => demo_fx_spec(),
            };
            if let Some(s) = style {
                fx_spec.style = match s {
                    CliFxStyle::SlashArc => FxStyle::SlashArc,
                    CliFxStyle::SpinRing => FxStyle::SpinRing,
                    CliFxStyle::Shockwave => FxStyle::Shockwave,
                    CliFxStyle::HitSparks => FxStyle::HitSparks,
                    CliFxStyle::ProjectileBolt => FxStyle::ProjectileBolt,
                    CliFxStyle::ExplosionBurst => FxStyle::ExplosionBurst,
                    CliFxStyle::FlameJet => FxStyle::FlameJet,
                    CliFxStyle::PoisonCloud => FxStyle::PoisonCloud,
                    CliFxStyle::FrostShatter => FxStyle::FrostShatter,
                    CliFxStyle::PortalPulse => FxStyle::PortalPulse,
                };
            }
            if let Some(f) = frames {
                fx_spec.frame_count = f;
            }
            let fx_out = build_fx_sheet(&fx_spec)?;
            write_bytes(&out, &fx_out.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &fx_out.preview_png_bytes)?;
            }
            let meta_json = serde_json::to_string_pretty(&fx_out.meta)?;
            if let Some(meta_path) = meta {
                write_bytes(&meta_path, meta_json.as_bytes())?;
            }
            if let Some(tres_path) = tres {
                let res = resolve_res_path(res_path.as_deref(), out.to_str(), "fx_sheet.png");
                write_bytes(
                    &tres_path,
                    fx_sheet_to_godot_tres(&fx_out.meta, &res).as_bytes(),
                )?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": fx_out.stats,
                    "meta": fx_out.meta,
                }))?
            );
        }
        Command::Recolor {
            input,
            spec,
            out,
            preview,
            scale,
        } => {
            let png_bytes = fs::read(&input)
                .with_context(|| format!("failed reading input PNG {}", input.display()))?;
            let raw_spec = fs::read_to_string(&spec)
                .with_context(|| format!("failed reading swap spec {}", spec.display()))?;
            let parsed: PaletteSwapSpec =
                serde_json::from_str(&raw_spec).context("failed parsing PaletteSwapSpec JSON")?;
            let recolored = recolor_png_bytes(&png_bytes, &parsed, scale)?;
            write_bytes(&out, &recolored.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &recolored.preview_png_bytes)?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": recolored.stats,
                    "replaced_pixels": recolored.replaced_pixels,
                    "swapped_colors": recolored.swapped_colors,
                }))?
            );
        }
        Command::Atlas {
            spec,
            columns,
            padding,
            trim,
            out,
            preview,
            meta,
            tres,
            res_path,
        } => {
            let mut atlas_spec: AtlasSpec = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path)
                        .with_context(|| format!("failed reading atlas spec {}", path.display()))?;
                    serde_json::from_str(&raw).context("failed parsing AtlasSpec JSON")?
                }
                None => demo_atlas_spec(),
            };
            if let Some(cols) = columns {
                atlas_spec.columns = Some(cols);
            }
            if let Some(pad) = padding {
                atlas_spec.padding = pad;
            }
            if trim {
                atlas_spec.trim_to_content = true;
            }
            let packed = pack_sprite_sheet(&atlas_spec)?;
            write_bytes(&out, &packed.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &packed.preview_png_bytes)?;
            }
            let meta_json = serde_json::to_string_pretty(&packed.meta)?;
            if let Some(meta_path) = meta {
                write_bytes(&meta_path, meta_json.as_bytes())?;
            }
            if let Some(tres_path) = tres {
                let res = resolve_res_path(res_path.as_deref(), out.to_str(), "atlas.png");
                write_bytes(
                    &tres_path,
                    atlas_to_godot_tres(&packed.meta, &res).as_bytes(),
                )?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": packed.stats,
                    "meta": packed.meta,
                }))?
            );
        }
        Command::Animate {
            spec,
            motion,
            frames,
            out,
            preview,
            meta,
            tres,
            res_path,
        } => {
            let mut anim_spec: SpriteAnimSpec = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path).with_context(|| {
                        format!("failed reading sprite anim spec {}", path.display())
                    })?;
                    serde_json::from_str(&raw).context("failed parsing SpriteAnimSpec JSON")?
                }
                None => demo_sprite_anim_spec(),
            };
            if let Some(m) = motion {
                anim_spec.motion = match m {
                    CliSpriteMotion::Bob => SpriteMotion::Bob,
                    CliSpriteMotion::SquashStretch => SpriteMotion::SquashStretch,
                    CliSpriteMotion::HitFlash => SpriteMotion::HitFlash,
                    CliSpriteMotion::RotateSnap => SpriteMotion::RotateSnap,
                    CliSpriteMotion::PulseOutline => SpriteMotion::PulseOutline,
                    CliSpriteMotion::Shiver => SpriteMotion::Shiver,
                };
            }
            if let Some(f) = frames {
                anim_spec.frame_count = f;
            }
            let anim = animate_sprite(&anim_spec)?;
            write_bytes(&out, &anim.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &anim.preview_png_bytes)?;
            }
            let meta_json = serde_json::to_string_pretty(&anim.meta)?;
            if let Some(meta_path) = meta {
                write_bytes(&meta_path, meta_json.as_bytes())?;
            }
            if let Some(tres_path) = tres {
                let res = resolve_res_path(res_path.as_deref(), out.to_str(), "anim.png");
                write_bytes(
                    &tres_path,
                    anim2d_to_godot_tres(&anim.meta, &res).as_bytes(),
                )?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": anim.stats,
                    "meta": anim.meta,
                }))?
            );
        }
        Command::IsoTile {
            spec,
            tile_width,
            elevation,
            material,
            out,
            preview,
            meta,
            tres,
            res_path,
        } => {
            let mut iso_spec: IsoTileSpec = match spec {
                Some(path) => {
                    let raw = fs::read_to_string(&path)
                        .with_context(|| format!("failed reading iso spec {}", path.display()))?;
                    serde_json::from_str(&raw).context("failed parsing IsoTileSpec JSON")?
                }
                None => demo_iso_tile_spec(),
            };
            if let Some(w) = tile_width {
                iso_spec.tile_width = w;
            }
            if let Some(e) = elevation {
                iso_spec.elevation = e;
            }
            if let Some(mat) = material {
                iso_spec.material = match mat {
                    CliMaterialPattern::Speckle => MaterialPattern::Speckle,
                    CliMaterialPattern::Brick => MaterialPattern::Brick,
                    CliMaterialPattern::Cobble => MaterialPattern::Cobble,
                    CliMaterialPattern::Wood => MaterialPattern::Wood,
                    CliMaterialPattern::Moss => MaterialPattern::Moss,
                    CliMaterialPattern::Water => MaterialPattern::Water,
                    CliMaterialPattern::Stone => MaterialPattern::Stone,
                };
            }
            let iso = build_iso_tile(&iso_spec)?;
            write_bytes(&out, &iso.png_bytes)?;
            if let Some(preview_path) = preview {
                write_bytes(&preview_path, &iso.preview_png_bytes)?;
            }
            let meta_json = serde_json::to_string_pretty(&iso.meta)?;
            if let Some(meta_path) = meta {
                write_bytes(&meta_path, meta_json.as_bytes())?;
            }
            if let Some(tres_path) = tres {
                let res = resolve_res_path(res_path.as_deref(), out.to_str(), "iso_tile.png");
                write_bytes(
                    &tres_path,
                    iso_tile_to_godot_tres(&iso.meta, &res).as_bytes(),
                )?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "stats": iso.stats,
                    "meta": iso.meta,
                }))?
            );
        }
        Command::Palettes => {
            println!("{}", serde_json::to_string_pretty(&list_presets())?);
        }
        Command::ParsePalette { input } => {
            let raw = fs::read_to_string(&input)
                .with_context(|| format!("failed reading palette {}", input.display()))?;
            let parsed = parse_palette_text(&raw)?;
            println!("{}", serde_json::to_string_pretty(&parsed)?);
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

fn suffixed_png_path(base: &std::path::Path, suffix: &str) -> PathBuf {
    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sprite");
    let ext = base.extension().and_then(|e| e.to_str()).unwrap_or("png");
    base.with_file_name(format!("{stem}_{suffix}.{ext}"))
}

fn write_bytes(path: &std::path::Path, bytes: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_all_subcommands_and_suffixed_paths() {
        assert_eq!(
            suffixed_png_path(std::path::Path::new("out/hero.png"), "gear"),
            PathBuf::from("out/hero_gear.png")
        );

        let cases: &[&[&str]] = &[
            &["pixcraft-cli", "demo", "--out", "a.png"],
            &[
                "pixcraft-cli",
                "render",
                "--recipe",
                "r.json",
                "--out",
                "a.png",
            ],
            &[
                "pixcraft-cli",
                "wang",
                "--layout",
                "blob47",
                "--material",
                "brick",
                "--out",
                "w.png",
                "--tres",
                "w.tres",
            ],
            &[
                "pixcraft-cli",
                "iso-tile",
                "--tile-width",
                "32",
                "--elevation",
                "12",
                "--material",
                "moss",
                "--out",
                "i.png",
                "--tres",
                "i.tres",
            ],
            &[
                "pixcraft-cli",
                "turnaround",
                "--dirs",
                "isometric-four",
                "--out",
                "t.png",
                "--tres",
                "t.tres",
            ],
            &[
                "pixcraft-cli",
                "ui-panel",
                "--style",
                "obsidian-gold",
                "--out",
                "u.png",
            ],
            &[
                "pixcraft-cli",
                "fx",
                "--style",
                "slash-arc",
                "--frames",
                "5",
                "--out",
                "f.png",
            ],
            &[
                "pixcraft-cli",
                "recolor",
                "--input",
                "a.png",
                "--spec",
                "s.json",
                "--out",
                "b.png",
            ],
            &[
                "pixcraft-cli",
                "atlas",
                "--trim",
                "--columns",
                "2",
                "--out",
                "at.png",
            ],
            &[
                "pixcraft-cli",
                "animate",
                "--motion",
                "bob",
                "--frames",
                "4",
                "--out",
                "an.png",
            ],
            &["pixcraft-cli", "palettes"],
            &["pixcraft-cli", "parse-palette", "--input", "p.gpl"],
        ];

        for argv in cases {
            assert!(
                Cli::try_parse_from(*argv).is_ok(),
                "failed parsing argv: {argv:?}"
            );
        }
    }
}
