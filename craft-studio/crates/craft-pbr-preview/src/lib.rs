//! `craft-pbr-preview`: Deterministic supersampled (2×2 MSAA) Cook-Torrance GGX 3D PBR
//! material verification renderer and studio contact-sheet generator.

pub mod font;
pub mod math3d;
pub mod pbr;
pub mod scene;
pub mod sheet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use scene::{render_pbr_sphere, render_pbr_tiled_plane};
pub use sheet::{render_pbr_sheet, save_image_f32_png, save_pbr_sheet};

/// Errors produced by `craft-pbr-preview`.
#[derive(Debug, Error)]
pub enum PreviewError {
    #[error("material graph error: {0}")]
    MatGraph(#[from] craft_matgraph::MatGraphError),
    #[error("seamless image error: {0}")]
    Seamless(#[from] craft_seamless::SeamlessError),
    #[error("image I/O error: {0}")]
    Image(#[from] image::ImageError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, PreviewError>;

/// Rendering parameters for `craft-pbr-preview`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewOptions {
    /// Pixel size of the left 3D PBR sphere panel (default `560`).
    #[serde(default = "default_sphere_size")]
    pub sphere_size: u32,
    /// Vertical meridian tiling factor on the 3D sphere (horizontal is `2 * tiling_sphere` for 1:1 aspect).
    #[serde(default = "default_tiling_sphere")]
    pub tiling_sphere: f32,
    /// Tiling factor on the oblique 2×2 plane (default `2.0`).
    #[serde(default = "default_tiling_plane")]
    pub tiling_plane: f32,
    /// Steep Parallax Occlusion Mapping depth driven by the `height` map (default `0.024`).
    #[serde(default = "default_parallax")]
    pub parallax_depth: f32,
    /// Linear studio exposure multiplier before ACES Filmic tone mapping (default `1.18`).
    #[serde(default = "default_exposure")]
    pub exposure: f32,
    /// Enable 2×2 supersampled anti-aliasing (default `true`).
    #[serde(default = "default_true")]
    pub msaa_2x2: bool,
    /// Optional material title override printed in the contact sheet header.
    #[serde(default)]
    pub material_name: Option<String>,
    /// Interactive horizontal sphere rotation in degrees (default `0.0`).
    #[serde(default)]
    pub sphere_yaw_deg: f32,
    /// Interactive vertical sphere pitch in degrees (default `0.0`).
    #[serde(default)]
    pub sphere_pitch_deg: f32,
    /// Optional studio directional lighting azimuth rotation in degrees around `+Y` (default `0.0`).
    /// Used for dual-angle oblique raking-light PBR inspection; `0.0` preserves exact calibrated rig.
    #[serde(default)]
    pub light_azimuth_deg: f32,
    /// Optional key-light elevation override in degrees (`5..=80`, `None` keeps calibrated studio rig).
    #[serde(default)]
    pub light_elevation_deg: Option<f32>,
}

const fn default_sphere_size() -> u32 {
    560
}
const fn default_tiling_sphere() -> f32 {
    1.5
}
const fn default_tiling_plane() -> f32 {
    2.0
}
const fn default_parallax() -> f32 {
    0.024
}
const fn default_exposure() -> f32 {
    1.18
}
const fn default_true() -> bool {
    true
}

impl Default for PreviewOptions {
    fn default() -> Self {
        Self {
            sphere_size: default_sphere_size(),
            tiling_sphere: default_tiling_sphere(),
            tiling_plane: default_tiling_plane(),
            parallax_depth: default_parallax(),
            exposure: default_exposure(),
            msaa_2x2: default_true(),
            material_name: None,
            sphere_yaw_deg: 0.0,
            sphere_pitch_deg: 0.0,
            light_azimuth_deg: 0.0,
            light_elevation_deg: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_matgraph::{evaluate_graph, weathered_mossy_bricks};

    #[test]
    fn renders_deterministic_3d_pbr_contact_sheet() {
        let g = weathered_mossy_bricks(128);
        let (mat, _) = evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("eval: {e}"));
        let opts = PreviewOptions {
            sphere_size: 256,
            msaa_2x2: true,
            ..Default::default()
        };

        let s1 = render_pbr_sheet(&mat, &opts).unwrap_or_else(|e| unreachable!("render1: {e}"));
        let s2 = render_pbr_sheet(&mat, &opts).unwrap_or_else(|e| unreachable!("render2: {e}"));

        assert_eq!(s1.width, s2.width);
        assert_eq!(s1.height, s2.height);
        assert_eq!(s1.pixels, s2.pixels);

        // Sanity: image is not flat / NaN
        let mut min_l = f32::INFINITY;
        let mut max_l = f32::NEG_INFINITY;
        for p in &s1.pixels {
            assert!(!p[0].is_nan() && !p[1].is_nan() && !p[2].is_nan());
            let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
            min_l = min_l.min(l);
            max_l = max_l.max(l);
        }
        assert!(max_l - min_l > 0.4, "expected rich tonal contrast, got {}..{}", min_l, max_l);
    }
}
