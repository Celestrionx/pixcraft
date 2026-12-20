use std::{collections::BTreeMap, fs, path::PathBuf};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use pixcraft_core::{
    AtlasMeta, AtlasSpec, FxSheetMeta, FxSpec, IsoTileMeta, IsoTileSpec, NineSliceMeta,
    PaletteSwapSpec, PixelCanvas, SpriteAnimMeta, SpriteAnimSpec, SpriteRecipe, SpriteSheetMeta,
    UiPanelSpec, VoxelRecipe, WangAtlasMeta, WangSpec, anim2d_to_godot_tres, animate_sprite,
    atlas_to_godot_tres, build_fx_sheet, build_iso_tile, build_ui_panel, build_wang_tileset,
    compose_sprite, fx_sheet_to_godot_tres, iso_tile_to_godot_tres, list_presets,
    pack_sprite_sheet, parse_palette_text, recolor_png_bytes, render_turnaround, resolve_res_path,
    turnaround_to_godot_tres, ui_panel_to_godot_tres, wang_tileset_to_godot_tres,
};
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
    transport::stdio,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, JsonSchema)]
struct ComposeSpriteParams {
    #[schemars(description = "Declarative pixel-art recipe")]
    recipe: SpriteRecipe,
    #[schemars(description = "Optional path to write the 1x PNG output")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the nearest-neighbor grid preview PNG")]
    preview_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PreviewPngParams {
    #[schemars(description = "Path to an existing PNG sprite (<= 256x256)")]
    path: String,
    #[schemars(description = "Nearest-neighbor zoom factor (1..=16, default 8)")]
    scale: Option<u32>,
    #[schemars(description = "Overlay checkerboard and 1px grid lines (default true)")]
    draw_grid: Option<bool>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BuildWangParams {
    #[schemars(description = "Wang/Blob autotileset synthesis specification")]
    spec: WangSpec,
    #[schemars(description = "Optional path to write the 1x atlas PNG")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the upscaled grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(description = "Optional path to write Godot-compatible tile metadata JSON")]
    meta_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 4 TileSet .tres resource")]
    tres_path: Option<String>,
    #[schemars(description = "Optional res:// texture path embedded in .tres")]
    texture_res_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct RenderTurnaroundParams {
    #[schemars(description = "3D box-rig turnaround and animation keyframe specification")]
    recipe: VoxelRecipe,
    #[schemars(description = "Optional path to write the 1x packed sprite sheet PNG")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the upscaled grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(description = "Optional path to write Godot SpriteFrames/Atlas JSON metadata")]
    meta_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 4 SpriteFrames .tres resource")]
    tres_path: Option<String>,
    #[schemars(description = "Optional res:// texture path embedded in .tres")]
    texture_res_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BuildUiPanelParams {
    #[schemars(description = "9-slice pixel-art UI panel, button, slot, or gauge frame spec")]
    spec: UiPanelSpec,
    #[schemars(description = "Optional path to write the 1x PNG output")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the upscaled grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 9-slice margin metadata JSON")]
    meta_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 4 StyleBoxTexture .tres resource")]
    tres_path: Option<String>,
    #[schemars(description = "Optional res:// texture path embedded in .tres")]
    texture_res_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BuildFxSheetParams {
    #[schemars(description = "Procedural multi-frame 2D VFX sprite-strip specification")]
    spec: FxSpec,
    #[schemars(description = "Optional path to write the 1x sprite strip PNG")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the upscaled grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(description = "Optional path to write Godot SpriteFrames/FPS metadata JSON")]
    meta_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 4 SpriteFrames .tres resource")]
    tres_path: Option<String>,
    #[schemars(description = "Optional res:// texture path embedded in .tres")]
    texture_res_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct RecolorSpriteParams {
    #[schemars(description = "Path to an existing PNG sprite or packed sheet (<= 1024x1024)")]
    input_path: String,
    #[schemars(
        description = "Deterministic palette-swap or target-palette quantization specification"
    )]
    spec: PaletteSwapSpec,
    #[schemars(description = "Optional path to write the 1x recolored PNG output")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the nearest-neighbor grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(
        description = "Nearest-neighbor zoom factor (1..=16; defaults to 8 for <=128px, 4 otherwise)"
    )]
    preview_scale: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PackSpriteSheetParams {
    #[schemars(description = "Multi-sprite / icon atlas synthesis specification")]
    spec: AtlasSpec,
    #[schemars(description = "Optional path to write the 1x packed atlas PNG")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the nearest-neighbor grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(description = "Optional path to write Godot AtlasTexture frame metadata JSON")]
    meta_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 4 SpriteFrames .tres resource")]
    tres_path: Option<String>,
    #[schemars(description = "Optional res:// texture path embedded in .tres")]
    texture_res_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ImportPaletteParams {
    #[schemars(description = "Optional path to a GIMP .gpl, Lospec .hex, or JASC .pal file")]
    path: Option<String>,
    #[schemars(
        description = "Optional inline .gpl, .hex, or .pal palette text (ignored if path is set)"
    )]
    content: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AnimateSpriteParams {
    #[schemars(description = "Procedural 2D sprite flipbook animation specification")]
    spec: SpriteAnimSpec,
    #[schemars(description = "Optional path to write the 1x flipbook strip PNG")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the nearest-neighbor grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(description = "Optional path to write SpriteFrames JSON metadata")]
    meta_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 4 SpriteFrames .tres resource")]
    tres_path: Option<String>,
    #[schemars(description = "Optional res:// texture path embedded in .tres")]
    texture_res_path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct BuildIsoTileParams {
    #[schemars(description = "2:1 dimetric/isometric tile or extruded cliff block spec")]
    spec: IsoTileSpec,
    #[schemars(description = "Optional path to write the 1x PNG output")]
    output_path: Option<String>,
    #[schemars(description = "Optional path to write the nearest-neighbor grid preview PNG")]
    preview_path: Option<String>,
    #[schemars(description = "Optional path to write isometric tile metadata JSON")]
    meta_path: Option<String>,
    #[schemars(description = "Optional path to write Godot 4 isometric TileSet .tres resource")]
    tres_path: Option<String>,
    #[schemars(description = "Optional res:// texture path embedded in .tres")]
    texture_res_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct ComposeSummary {
    stats: pixcraft_core::CanvasStats,
    output_path: Option<String>,
    preview_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct WangSummary {
    stats: pixcraft_core::CanvasStats,
    meta: WangAtlasMeta,
    output_path: Option<String>,
    preview_path: Option<String>,
    meta_path: Option<String>,
    tres_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct TurnaroundLayerSummary {
    layer: String,
    stats: pixcraft_core::CanvasStats,
    output_path: Option<String>,
    preview_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tres_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct TurnaroundSummary {
    stats: pixcraft_core::CanvasStats,
    meta: SpriteSheetMeta,
    output_path: Option<String>,
    preview_path: Option<String>,
    meta_path: Option<String>,
    tres_path: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    layers: Vec<TurnaroundLayerSummary>,
}

#[derive(Debug, Serialize)]
struct UiPanelSummary {
    stats: pixcraft_core::CanvasStats,
    meta: NineSliceMeta,
    output_path: Option<String>,
    preview_path: Option<String>,
    meta_path: Option<String>,
    tres_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct FxSheetSummary {
    stats: pixcraft_core::CanvasStats,
    meta: FxSheetMeta,
    output_path: Option<String>,
    preview_path: Option<String>,
    meta_path: Option<String>,
    tres_path: Option<String>,
}

#[derive(Clone)]
struct PixcraftServer {
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl PixcraftServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    /// Lists built-in color palette presets (DB16, DB32, PICO-8, GB).
    #[tool(
        name = "list_palettes",
        description = "List built-in pixel-art palette presets and their hex colors"
    )]
    async fn list_palettes(&self) -> Result<CallToolResult, McpError> {
        let json = serde_json::to_string_pretty(&list_presets())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(json)]))
    }

    /// Synthesizes a deterministic, palette-locked sprite from a recipe and returns an 8x vision preview.
    #[tool(
        name = "compose_sprite",
        description = "Compose a palette-locked pixel sprite from geometric ops, apply optional shading and 1px outline, and return an 8x grid preview image"
    )]
    async fn compose_sprite_tool(
        &self,
        Parameters(params): Parameters<ComposeSpriteParams>,
    ) -> Result<CallToolResult, McpError> {
        let composed = match compose_sprite(&params.recipe) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &composed.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &composed.preview_png_bytes)?;
        }

        let summary = ComposeSummary {
            stats: composed.stats,
            output_path: params.output_path,
            preview_path: params.preview_path,
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let preview_b64 = STANDARD.encode(&composed.preview_png_bytes);

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_b64, "image/png"),
        ]))
    }

    /// Loads a sprite PNG and renders an upscaled nearest-neighbor grid preview for vision inspection.
    #[tool(
        name = "preview_png",
        description = "Inspect an existing <=256x256 PNG sprite with nearest-neighbor zoom, grid overlay, and pixel telemetry"
    )]
    async fn preview_png(
        &self,
        Parameters(params): Parameters<PreviewPngParams>,
    ) -> Result<CallToolResult, McpError> {
        let bytes = match fs::read(&params.path) {
            Ok(b) => b,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                    "failed to read {}: {err}",
                    params.path
                ))]));
            }
        };

        let canvas = match PixelCanvas::from_png_bytes(&bytes) {
            Ok(c) => c,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        let scale = params.scale.unwrap_or(8);
        let draw_grid = params.draw_grid.unwrap_or(true);
        let preview = match canvas.upscale_nearest_with_grid(scale, draw_grid) {
            Ok(p) => p,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };
        let preview_png = preview
            .encode_png()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let stats_json = serde_json::to_string_pretty(&canvas.stats())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![
            ContentBlock::text(stats_json),
            ContentBlock::image(preview_png_b64(&preview_png), "image/png"),
        ]))
    }

    /// Synthesizes a 16-tile or 47-tile seamless Wang/Blob autotileset atlas with Godot peering metadata.
    #[tool(
        name = "build_wang_tileset",
        description = "Generate a seamless 16-tile cardinal or 47-tile blob autotileset atlas PNG, Godot peering metadata, and grid preview"
    )]
    async fn build_wang_tileset_tool(
        &self,
        Parameters(params): Parameters<BuildWangParams>,
    ) -> Result<CallToolResult, McpError> {
        let tileset = match build_wang_tileset(&params.spec) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &tileset.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &tileset.preview_png_bytes)?;
        }

        let summary = WangSummary {
            stats: tileset.stats,
            meta: tileset.meta,
            output_path: params.output_path.clone(),
            preview_path: params.preview_path,
            meta_path: params.meta_path.clone(),
            tres_path: params.tres_path.clone(),
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        if let Some(meta_out) = &params.meta_path {
            let meta_json = serde_json::to_string_pretty(&summary.meta)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            write_file_bytes(meta_out, meta_json.as_bytes())?;
        }
        if let Some(tres_out) = &params.tres_path {
            let res = resolve_res_path(
                params.texture_res_path.as_deref(),
                params.output_path.as_deref(),
                "tileset.png",
            );
            write_file_bytes(
                tres_out,
                wang_tileset_to_godot_tres(&summary.meta, &res).as_bytes(),
            )?;
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&tileset.preview_png_bytes), "image/png"),
        ]))
    }

    /// Renders a 4- or 8-direction animated turnaround sprite sheet from a 3D box-rig recipe.
    #[tool(
        name = "render_turnaround",
        description = "Render a 4- or 8-direction animated voxel/box-rig sprite sheet PNG with Godot frame metadata and grid preview"
    )]
    async fn render_turnaround_tool(
        &self,
        Parameters(params): Parameters<RenderTurnaroundParams>,
    ) -> Result<CallToolResult, McpError> {
        let sheet = match render_turnaround(&params.recipe) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &sheet.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &sheet.preview_png_bytes)?;
        }

        let mut layer_summaries = Vec::with_capacity(sheet.layers.len());
        for layer in &sheet.layers {
            let l_out = params
                .output_path
                .as_deref()
                .map(|p| suffixed_path(p, &layer.layer));
            if let Some(path) = &l_out {
                write_file_bytes(path, &layer.png_bytes)?;
            }
            let l_prev = params
                .preview_path
                .as_deref()
                .map(|p| suffixed_path(p, &layer.layer));
            if let Some(path) = &l_prev {
                write_file_bytes(path, &layer.preview_png_bytes)?;
            }
            let l_tres = params
                .tres_path
                .as_deref()
                .map(|p| suffixed_path(p, &layer.layer));
            if let Some(path) = &l_tres {
                let l_res = resolve_res_path(None, l_out.as_deref(), "layer.png");
                write_file_bytes(
                    path,
                    turnaround_to_godot_tres(&sheet.meta, &l_res).as_bytes(),
                )?;
            }
            layer_summaries.push(TurnaroundLayerSummary {
                layer: layer.layer.clone(),
                stats: layer.stats.clone(),
                output_path: l_out,
                preview_path: l_prev,
                tres_path: l_tres,
            });
        }

        let summary = TurnaroundSummary {
            stats: sheet.stats,
            meta: sheet.meta,
            output_path: params.output_path.clone(),
            preview_path: params.preview_path,
            meta_path: params.meta_path.clone(),
            tres_path: params.tres_path.clone(),
            layers: layer_summaries,
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        if let Some(meta_out) = &params.meta_path {
            let meta_json = serde_json::to_string_pretty(&summary.meta)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            write_file_bytes(meta_out, meta_json.as_bytes())?;
        }
        if let Some(tres_out) = &params.tres_path {
            let res = resolve_res_path(
                params.texture_res_path.as_deref(),
                params.output_path.as_deref(),
                "sheet.png",
            );
            write_file_bytes(
                tres_out,
                turnaround_to_godot_tres(&summary.meta, &res).as_bytes(),
            )?;
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&sheet.preview_png_bytes), "image/png"),
        ]))
    }

    /// Synthesizes a 9-slice pixel-art UI panel, button, slot, or gauge frame with Godot patch margins.
    #[tool(
        name = "build_ui_panel",
        description = "Generate a palette-locked 9-slice pixel-art UI panel, beveled button, recessed slot, or gauge frame PNG with Godot NinePatchRect/StyleBoxTexture margins"
    )]
    async fn build_ui_panel_tool(
        &self,
        Parameters(params): Parameters<BuildUiPanelParams>,
    ) -> Result<CallToolResult, McpError> {
        let panel = match build_ui_panel(&params.spec) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &panel.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &panel.preview_png_bytes)?;
        }

        let summary = UiPanelSummary {
            stats: panel.stats,
            meta: panel.meta,
            output_path: params.output_path.clone(),
            preview_path: params.preview_path,
            meta_path: params.meta_path.clone(),
            tres_path: params.tres_path.clone(),
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        if let Some(meta_out) = &params.meta_path {
            let meta_json = serde_json::to_string_pretty(&summary.meta)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            write_file_bytes(meta_out, meta_json.as_bytes())?;
        }
        if let Some(tres_out) = &params.tres_path {
            let res = resolve_res_path(
                params.texture_res_path.as_deref(),
                params.output_path.as_deref(),
                "ui_panel.png",
            );
            write_file_bytes(
                tres_out,
                ui_panel_to_godot_tres(&summary.meta, &res).as_bytes(),
            )?;
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&panel.preview_png_bytes), "image/png"),
        ]))
    }

    /// Synthesizes a multi-frame procedural 2D pixel-art VFX sprite strip with Godot clip metadata.
    #[tool(
        name = "build_fx_sheet",
        description = "Generate a palette-locked multi-frame 2D VFX sprite strip (slash_arc, spin_ring, shockwave, hit_sparks, projectile_bolt, explosion_burst, flame_jet, poison_cloud, frost_shatter, portal_pulse) with frame/FPS metadata"
    )]
    async fn build_fx_sheet_tool(
        &self,
        Parameters(params): Parameters<BuildFxSheetParams>,
    ) -> Result<CallToolResult, McpError> {
        let fx_out = match build_fx_sheet(&params.spec) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &fx_out.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &fx_out.preview_png_bytes)?;
        }

        let summary = FxSheetSummary {
            stats: fx_out.stats,
            meta: fx_out.meta,
            output_path: params.output_path.clone(),
            preview_path: params.preview_path,
            meta_path: params.meta_path.clone(),
            tres_path: params.tres_path.clone(),
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        if let Some(meta_out) = &params.meta_path {
            let meta_json = serde_json::to_string_pretty(&summary.meta)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            write_file_bytes(meta_out, meta_json.as_bytes())?;
        }
        if let Some(tres_out) = &params.tres_path {
            let res = resolve_res_path(
                params.texture_res_path.as_deref(),
                params.output_path.as_deref(),
                "fx_sheet.png",
            );
            write_file_bytes(
                tres_out,
                fx_sheet_to_godot_tres(&summary.meta, &res).as_bytes(),
            )?;
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&fx_out.preview_png_bytes), "image/png"),
        ]))
    }

    /// Deterministically recolors a sprite or packed sheet using a palette-swap spec.
    #[tool(
        name = "recolor_sprite",
        description = "Apply a deterministic palette-swap or target-palette quantization to an existing PNG sprite or packed sheet (<= 1024x1024) and return a grid preview"
    )]
    async fn recolor_sprite_tool(
        &self,
        Parameters(params): Parameters<RecolorSpriteParams>,
    ) -> Result<CallToolResult, McpError> {
        let input_bytes = match fs::read(&params.input_path) {
            Ok(b) => b,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                    "failed to read {}: {err}",
                    params.input_path
                ))]));
            }
        };

        let recolored = match recolor_png_bytes(&input_bytes, &params.spec, params.preview_scale) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &recolored.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &recolored.preview_png_bytes)?;
        }

        #[derive(Serialize)]
        struct RecolorSummary {
            stats: pixcraft_core::CanvasStats,
            replaced_pixels: usize,
            swapped_colors: BTreeMap<String, String>,
            output_path: Option<String>,
            preview_path: Option<String>,
        }

        let summary = RecolorSummary {
            stats: recolored.stats,
            replaced_pixels: recolored.replaced_pixels,
            swapped_colors: recolored.swapped_colors,
            output_path: params.output_path,
            preview_path: params.preview_path,
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&recolored.preview_png_bytes), "image/png"),
        ]))
    }

    /// Synthesizes multiple named SpriteRecipe entries and packs them into one atlas PNG + metadata.
    #[tool(
        name = "pack_sprite_sheet",
        description = "Synthesize multiple named SpriteRecipe entries into one packed atlas PNG with configurable columns, padding, optional trimming, Godot frame metadata, and grid preview"
    )]
    async fn pack_sprite_sheet_tool(
        &self,
        Parameters(params): Parameters<PackSpriteSheetParams>,
    ) -> Result<CallToolResult, McpError> {
        let packed = match pack_sprite_sheet(&params.spec) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &packed.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &packed.preview_png_bytes)?;
        }

        #[derive(Serialize)]
        struct AtlasSummary {
            stats: pixcraft_core::CanvasStats,
            meta: AtlasMeta,
            output_path: Option<String>,
            preview_path: Option<String>,
            meta_path: Option<String>,
            tres_path: Option<String>,
        }

        let summary = AtlasSummary {
            stats: packed.stats,
            meta: packed.meta,
            output_path: params.output_path.clone(),
            preview_path: params.preview_path,
            meta_path: params.meta_path.clone(),
            tres_path: params.tres_path.clone(),
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        if let Some(meta_out) = &params.meta_path {
            let meta_json = serde_json::to_string_pretty(&summary.meta)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            write_file_bytes(meta_out, meta_json.as_bytes())?;
        }
        if let Some(tres_out) = &params.tres_path {
            let res = resolve_res_path(
                params.texture_res_path.as_deref(),
                params.output_path.as_deref(),
                "atlas.png",
            );
            write_file_bytes(
                tres_out,
                atlas_to_godot_tres(&summary.meta, &res).as_bytes(),
            )?;
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&packed.preview_png_bytes), "image/png"),
        ]))
    }

    /// Animates a 2D SpriteRecipe into a pixel-locked flipbook sprite strip + Godot SpriteFrames.
    #[tool(
        name = "animate_sprite",
        description = "Synthesize a multi-frame pixel-locked 2D flipbook animation strip (bob, squash_stretch, hit_flash, rotate_snap, pulse_outline, shiver) from any SpriteRecipe with Godot metadata/.tres export"
    )]
    async fn animate_sprite_tool(
        &self,
        Parameters(params): Parameters<AnimateSpriteParams>,
    ) -> Result<CallToolResult, McpError> {
        let anim = match animate_sprite(&params.spec) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &anim.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &anim.preview_png_bytes)?;
        }

        #[derive(Serialize)]
        struct AnimSummary {
            stats: pixcraft_core::CanvasStats,
            meta: SpriteAnimMeta,
            output_path: Option<String>,
            preview_path: Option<String>,
            meta_path: Option<String>,
            tres_path: Option<String>,
        }

        let summary = AnimSummary {
            stats: anim.stats,
            meta: anim.meta,
            output_path: params.output_path.clone(),
            preview_path: params.preview_path,
            meta_path: params.meta_path.clone(),
            tres_path: params.tres_path.clone(),
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        if let Some(meta_out) = &params.meta_path {
            let meta_json = serde_json::to_string_pretty(&summary.meta)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            write_file_bytes(meta_out, meta_json.as_bytes())?;
        }
        if let Some(tres_out) = &params.tres_path {
            let res = resolve_res_path(
                params.texture_res_path.as_deref(),
                params.output_path.as_deref(),
                "anim.png",
            );
            write_file_bytes(
                tres_out,
                anim2d_to_godot_tres(&summary.meta, &res).as_bytes(),
            )?;
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&anim.preview_png_bytes), "image/png"),
        ]))
    }

    /// Parses a GIMP `.gpl`, Lospec `.hex`, or JASC `.pal` palette into normalized hex colors.
    #[tool(
        name = "import_palette",
        description = "Import and normalize a GIMP .gpl, Lospec .hex, or JASC .pal palette from file path or inline text into PaletteSpec::Custom-compatible hex colors"
    )]
    async fn import_palette_tool(
        &self,
        Parameters(params): Parameters<ImportPaletteParams>,
    ) -> Result<CallToolResult, McpError> {
        let raw = match (&params.path, &params.content) {
            (Some(path), _) => match fs::read_to_string(path) {
                Ok(text) => text,
                Err(err) => {
                    return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                        "failed to read {path}: {err}"
                    ))]));
                }
            },
            (None, Some(text)) => text.clone(),
            (None, None) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    "import_palette requires either path or content",
                )]));
            }
        };

        let parsed = match parse_palette_text(&raw) {
            Ok(p) => p,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };
        let json = serde_json::to_string_pretty(&parsed)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![ContentBlock::text(json)]))
    }

    /// Synthesizes a 2:1 pixel-locked isometric terrain diamond or extruded block + Godot TileSet.
    #[tool(
        name = "build_iso_tile",
        description = "Generate a 2:1 dimetric/isometric terrain diamond or extruded cliff block PNG with procedural material textures, Godot isometric TileSet .tres, and grid preview"
    )]
    async fn build_iso_tile_tool(
        &self,
        Parameters(params): Parameters<BuildIsoTileParams>,
    ) -> Result<CallToolResult, McpError> {
        let iso = match build_iso_tile(&params.spec) {
            Ok(res) => res,
            Err(err) => {
                return Ok(CallToolResult::error(vec![ContentBlock::text(
                    err.to_string(),
                )]));
            }
        };

        if let Some(out) = &params.output_path {
            write_file_bytes(out, &iso.png_bytes)?;
        }
        if let Some(prev) = &params.preview_path {
            write_file_bytes(prev, &iso.preview_png_bytes)?;
        }

        #[derive(Serialize)]
        struct IsoSummary {
            stats: pixcraft_core::CanvasStats,
            meta: IsoTileMeta,
            output_path: Option<String>,
            preview_path: Option<String>,
            meta_path: Option<String>,
            tres_path: Option<String>,
        }

        let summary = IsoSummary {
            stats: iso.stats,
            meta: iso.meta,
            output_path: params.output_path.clone(),
            preview_path: params.preview_path,
            meta_path: params.meta_path.clone(),
            tres_path: params.tres_path.clone(),
        };
        let summary_json = serde_json::to_string_pretty(&summary)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        if let Some(meta_out) = &params.meta_path {
            let meta_json = serde_json::to_string_pretty(&summary.meta)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            write_file_bytes(meta_out, meta_json.as_bytes())?;
        }
        if let Some(tres_out) = &params.tres_path {
            let res = resolve_res_path(
                params.texture_res_path.as_deref(),
                params.output_path.as_deref(),
                "iso_tile.png",
            );
            write_file_bytes(
                tres_out,
                iso_tile_to_godot_tres(&summary.meta, &res).as_bytes(),
            )?;
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary_json),
            ContentBlock::image(preview_png_b64(&iso.preview_png_bytes), "image/png"),
        ]))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for PixcraftServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("pixcraft-mcp", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "Deterministic pixel-art synthesis engine. Use list_palettes, import_palette, compose_sprite, animate_sprite, build_wang_tileset, build_iso_tile, render_turnaround, build_ui_panel, build_fx_sheet, recolor_sprite, pack_sprite_sheet, and preview_png.",
            )
    }
}

fn suffixed_path(base: &str, suffix: &str) -> String {
    let path = PathBuf::from(base);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sprite");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png");
    path.with_file_name(format!("{stem}_{suffix}.{ext}"))
        .to_string_lossy()
        .into_owned()
}

fn preview_png_b64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn write_file_bytes(path_str: &str, bytes: &[u8]) -> Result<(), McpError> {
    let path = PathBuf::from(path_str);
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| McpError::internal_error(format!("create_dir_all failed: {e}"), None))?;
    }
    fs::write(&path, bytes)
        .map_err(|e| McpError::internal_error(format!("write failed: {e}"), None))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let server = PixcraftServer::new();
    let running = server.serve(stdio()).await?;
    running.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_server_registers_all_v01_tools() {
        let server = PixcraftServer::new();
        let info = server.get_info();
        assert!(info.capabilities.tools.is_some());
        let tool_names: Vec<String> = server
            .tool_router
            .list_all()
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        assert!(tool_names.contains(&"list_palettes".to_string()));
        assert!(tool_names.contains(&"import_palette".to_string()));
        assert!(tool_names.contains(&"compose_sprite".to_string()));
        assert!(tool_names.contains(&"build_wang_tileset".to_string()));
        assert!(tool_names.contains(&"build_iso_tile".to_string()));
        assert!(tool_names.contains(&"render_turnaround".to_string()));
        assert!(tool_names.contains(&"build_ui_panel".to_string()));
        assert!(tool_names.contains(&"build_fx_sheet".to_string()));
        assert!(tool_names.contains(&"recolor_sprite".to_string()));
        assert!(tool_names.contains(&"pack_sprite_sheet".to_string()));
        assert!(tool_names.contains(&"animate_sprite".to_string()));
        assert!(tool_names.contains(&"preview_png".to_string()));
        assert_eq!(tool_names.len(), 12);
    }

    #[tokio::test]
    async fn mcp_tool_handlers_execute_cleanly() {
        let server = PixcraftServer::new();

        let pals = server.list_palettes().await.expect("list_palettes");
        assert_ne!(pals.is_error, Some(true));

        let imported = server
            .import_palette_tool(Parameters(ImportPaletteParams {
                path: None,
                content: Some("#1a1c2c\nef7d57\n".into()),
            }))
            .await
            .expect("import_palette");
        assert_ne!(imported.is_error, Some(true));

        let sprite = server
            .compose_sprite_tool(Parameters(ComposeSpriteParams {
                recipe: pixcraft_core::demo_sprite_recipe(),
                output_path: None,
                preview_path: None,
            }))
            .await
            .expect("compose_sprite");
        assert_ne!(sprite.is_error, Some(true));
        assert_eq!(sprite.content.len(), 2);

        let anim = server
            .animate_sprite_tool(Parameters(AnimateSpriteParams {
                spec: pixcraft_core::demo_sprite_anim_spec(),
                output_path: None,
                preview_path: None,
                meta_path: None,
                tres_path: None,
                texture_res_path: None,
            }))
            .await
            .expect("animate_sprite");
        assert_ne!(anim.is_error, Some(true));

        let iso = server
            .build_iso_tile_tool(Parameters(BuildIsoTileParams {
                spec: pixcraft_core::demo_iso_tile_spec(),
                output_path: None,
                preview_path: None,
                meta_path: None,
                tres_path: None,
                texture_res_path: None,
            }))
            .await
            .expect("build_iso_tile");
        assert_ne!(iso.is_error, Some(true));

        let wang = server
            .build_wang_tileset_tool(Parameters(BuildWangParams {
                spec: pixcraft_core::demo_wang_spec(),
                output_path: None,
                preview_path: None,
                meta_path: None,
                tres_path: None,
                texture_res_path: None,
            }))
            .await
            .expect("build_wang_tileset");
        assert_ne!(wang.is_error, Some(true));

        let panel = server
            .build_ui_panel_tool(Parameters(BuildUiPanelParams {
                spec: pixcraft_core::demo_ui_panel_spec(),
                output_path: None,
                preview_path: None,
                meta_path: None,
                tres_path: None,
                texture_res_path: None,
            }))
            .await
            .expect("build_ui_panel");
        assert_ne!(panel.is_error, Some(true));

        let fx = server
            .build_fx_sheet_tool(Parameters(BuildFxSheetParams {
                spec: pixcraft_core::demo_fx_spec(),
                output_path: None,
                preview_path: None,
                meta_path: None,
                tres_path: None,
                texture_res_path: None,
            }))
            .await
            .expect("build_fx_sheet");
        assert_ne!(fx.is_error, Some(true));

        let atlas = server
            .pack_sprite_sheet_tool(Parameters(PackSpriteSheetParams {
                spec: pixcraft_core::demo_atlas_spec(),
                output_path: None,
                preview_path: None,
                meta_path: None,
                tres_path: None,
                texture_res_path: None,
            }))
            .await
            .expect("pack_sprite_sheet");
        assert_ne!(atlas.is_error, Some(true));

        let turn = server
            .render_turnaround_tool(Parameters(RenderTurnaroundParams {
                recipe: pixcraft_core::demo_voxel_recipe(),
                output_path: None,
                preview_path: None,
                meta_path: None,
                tres_path: None,
                texture_res_path: None,
            }))
            .await
            .expect("render_turnaround");
        assert_ne!(turn.is_error, Some(true));
    }
}
