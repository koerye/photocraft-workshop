use thiserror::Error;

/// Errors produced by `craft-ui-composer`.
#[derive(Debug, Error)]
pub enum UiComposerError {
    #[error("invalid dimensions {width}x{height}: {reason}")]
    InvalidDimensions {
        width: u32,
        height: u32,
        reason: String,
    },
    #[error("invalid color string `{input}`: expected #RRGGBB or #RRGGBBAA")]
    InvalidColor { input: String },
    #[error("invalid StyleDNA `{field}`: {reason}")]
    InvalidStyle { field: &'static str, reason: String },
    #[error("invalid UISpec `{node_id}`: {reason}")]
    InvalidSpec { node_id: String, reason: String },
    #[error("font error: {0}")]
    Font(String),
    #[error("SVG skin error: {0}")]
    Svg(String),
    #[error("image I/O error: {0}")]
    Image(#[from] image::ImageError),
    #[error("filesystem I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type ComposerError = UiComposerError;
pub type Result<T> = std::result::Result<T, UiComposerError>;
