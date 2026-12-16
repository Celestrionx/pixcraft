//! `pixcraft-core`: Pure CPU deterministic pixel-art synthesis engine.

pub mod canvas;
pub mod error;
pub mod palette;
pub mod recipe;

pub use canvas::{CanvasStats, PixelCanvas};
pub use error::PixError;
pub use palette::{Palette, PaletteInfo, PaletteSpec, list_presets};
pub use recipe::{
    ColorRef, ComposedSprite, DrawOp, OutlineSpec, ShadeSpec, SpriteRecipe, compose_sprite,
    demo_sprite_recipe,
};
