use thiserror::Error;

/// Errors returned by `craft-matgraph` graph validation, evaluation, and export.
#[derive(Debug, Error)]
pub enum MatGraphError {
    #[error("invalid resolution {0}: must be a power of two in [16..=4096]")]
    InvalidResolution(u32),

    #[error("duplicate node id `{0}`")]
    DuplicateNodeId(String),

    #[error("unknown node `{0}` referenced by `{1}`")]
    UnknownNode(String, String),

    #[error("unknown port `{port}` on node `{node}`")]
    UnknownPort { node: String, port: String },

    #[error("node `{node}` is missing required input `{input}`")]
    MissingInput { node: String, input: &'static str },

    #[error("node `{node}` input `{input}` expects {expected}")]
    InvalidInputType {
        node: String,
        input: &'static str,
        expected: &'static str,
    },

    #[error("cycle detected in material graph involving node `{0}`")]
    CycleDetected(String),

    #[error("unknown exposed parameter `{0}`")]
    UnknownParam(String),

    #[error("invalid parameter `{name}`: {reason}")]
    InvalidParameter { name: String, reason: String },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("image error: {0}")]
    Image(#[from] image::ImageError),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("seamless analysis error: {0}")]
    Seamless(#[from] craft_seamless::SeamlessError),
}

pub type Result<T> = std::result::Result<T, MatGraphError>;
