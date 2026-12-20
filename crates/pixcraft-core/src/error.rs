use std::fmt;

/// Domain errors emitted by `pixcraft-core`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PixError {
    /// Canvas dimensions are zero or exceed the supported sprite cap.
    InvalidDimensions { width: u32, height: u32 },
    /// Color string could not be parsed as `#RRGGBB` or `#RRGGBBAA`.
    InvalidHexColor(String),
    /// Named palette preset does not exist or custom palette is empty.
    InvalidPalette(String),
    /// Palette index referenced by a draw operation is out of bounds.
    PaletteIndexOutOfRange { index: usize, len: usize },
    /// Recipe validation failed (empty layers, invalid scale, etc.).
    InvalidRecipe(String),
    /// PNG encoding failed.
    EncodeFailed(String),
}

impl fmt::Display for PixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimensions { width, height } => {
                write!(
                    f,
                    "invalid sprite dimensions {width}x{height} (must be 1..=256)"
                )
            }
            Self::InvalidHexColor(raw) => write!(f, "invalid hex color '{raw}'"),
            Self::InvalidPalette(msg) => write!(f, "invalid palette: {msg}"),
            Self::PaletteIndexOutOfRange { index, len } => {
                write!(
                    f,
                    "palette index {index} out of range (palette has {len} colors)"
                )
            }
            Self::InvalidRecipe(msg) => write!(f, "invalid recipe: {msg}"),
            Self::EncodeFailed(msg) => write!(f, "PNG encode failed: {msg}"),
        }
    }
}

impl std::error::Error for PixError {}
