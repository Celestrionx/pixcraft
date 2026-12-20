//! `pixcraft-core`: Pure CPU deterministic pixel-art synthesis engine.

pub mod anim2d;
pub mod atlas;
pub mod canvas;
pub mod error;
pub mod font;
pub mod fx;
pub mod godot;
pub mod iso;
pub mod materials;
pub mod palette;
pub mod recipe;
pub mod recolor;
pub mod ui;
pub mod voxel;
pub mod wang;

pub use anim2d::{
    SpriteAnimFrameMeta, SpriteAnimMeta, SpriteAnimOutput, SpriteAnimSpec, SpriteMotion,
    animate_sprite, demo_sprite_anim_spec,
};
pub use atlas::{
    AtlasEntry, AtlasFrameMeta, AtlasMeta, AtlasSpec, PackedAtlas, demo_atlas_spec,
    pack_sprite_sheet,
};
pub use canvas::{CanvasStats, GradientDirection, PixelCanvas};
pub use error::PixError;
pub use font::{PixelFont, TextDraw, draw_text, glyph_dimensions, measure_text};
pub use fx::{FxFrameMeta, FxOutput, FxSheetMeta, FxSpec, FxStyle, build_fx_sheet, demo_fx_spec};
pub use godot::{
    anim2d_to_godot_tres, atlas_to_godot_tres, fx_sheet_to_godot_tres, iso_tile_to_godot_tres,
    resolve_res_path, turnaround_to_godot_tres, ui_panel_to_godot_tres, wang_tileset_to_godot_tres,
};
pub use iso::{IsoTileMeta, IsoTileOutput, IsoTileSpec, build_iso_tile, demo_iso_tile_spec};
pub use materials::{MaterialPattern, MaterialRamp, sample_material_pixel};
pub use palette::{
    Palette, PaletteFormat, PaletteInfo, PaletteSpec, ParsedPalette, list_presets,
    parse_palette_text,
};
pub use recipe::{
    ColorRef, ComposedSprite, DrawOp, OutlineSpec, ShadeSpec, SpriteRecipe, compose_sprite,
    demo_sprite_recipe,
};
pub use recolor::{
    PaletteSwapEntry, PaletteSwapSpec, RecoloredSprite, apply_palette_swap, recolor_canvas,
    recolor_png_bytes,
};
pub use ui::{
    CornerMotif, NineSliceMeta, UiPanelOutput, UiPanelSpec, UiState, UiStyle, build_ui_panel,
    demo_ui_panel_spec,
};
pub use voxel::{
    AnimFrame, ClipMeta, ClipSpec, DirectionMode, Easing, PartTransform, SheetFrameMeta,
    SpriteSheetMeta, TurnaroundLayerSheet, TurnaroundSheet, VoxelBox, VoxelRecipe,
    demo_voxel_recipe, render_turnaround,
};
pub use wang::{
    BIT_E, BIT_N, BIT_NE, BIT_NW, BIT_S, BIT_SE, BIT_SW, BIT_W, WangAtlasMeta, WangLayout,
    WangPeeringBits, WangSpec, WangTileMeta, WangTileset, build_wang_tileset, canonical_masks,
    demo_wang_spec, is_valid_blob_mask,
};
