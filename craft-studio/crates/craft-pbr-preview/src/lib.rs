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

    #[test]
    fn env_brdf_split_sum_avoids_double_fresnel_and_stays_bounded() {
        use crate::math3d::Vec3;
        use crate::pbr::env_brdf_reflectance;

        let f0_dielectric = Vec3::splat(0.04);
        // Check across full grazing-to-normal angles and roughness range
        for r_i in 1..=20 {
            let r = (r_i as f32 / 20.0).clamp(0.045, 1.0);
            for ndv_i in 1..=50 {
                let n_dot_v = ndv_i as f32 / 50.0;
                let refl = env_brdf_reflectance(f0_dielectric, r, n_dot_v);
                assert!(
                    refl.x >= 0.0 && refl.x <= 1.0,
                    "grazing dielectric reflectance out of physical [0, 1] bounds: r={r} ndv={n_dot_v} refl={}",
                    refl.x
                );
            }
        }

        // At normal incidence (n_dot_v = 1.0, smooth dielectric r = 0.05), reflectance must be close to F0 = 0.04
        let normal_refl = env_brdf_reflectance(f0_dielectric, 0.05, 1.0);
        assert!(
            (normal_refl.x - 0.04).abs() < 0.02,
            "expected smooth dielectric normal reflectance ~0.04, got {}",
            normal_refl.x
        );

        // At mid-grazing (n_dot_v = 0.25, r = 0.05), Karis F0*scale + bias (~0.23) is strictly
        // well below the old double-Fresnel bug (~0.40) and <= 1.0!
        let mid_grazing = env_brdf_reflectance(f0_dielectric, 0.05, 0.25);
        assert!(
            mid_grazing.x > 0.15 && mid_grazing.x < 0.30,
            "expected physical mid-grazing dielectric reflectance in (0.15, 0.30), got {}",
            mid_grazing.x
        );
    }

    #[test]
    fn directx_and_opengl_normal_formats_render_identical_lighting() {
        use craft_matgraph::{
            InputRef, MaterialGraph, NodeDef, NodeOp, NormalFormat, PbrOutputMap, ShapeKind,
        };

        let build = |fmt: NormalFormat| MaterialGraph {
            name: "normal_fmt_check".to_string(),
            seed: 7,
            resolution: 64,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new(
                    "bump",
                    NodeOp::Shape {
                        kind: ShapeKind::Paraboloid,
                        scale: 0.75,
                        sides: 6,
                        rounding: 0.0,
                        bevel: 0.0,
                    },
                ),
                NodeDef::new(
                    "nm",
                    NodeOp::HeightToNormal {
                        strength: 3.5,
                        format: fmt,
                        detail_weight: 0.7,
                    },
                )
                .with_input("input", "bump"),
            ],
            outputs: PbrOutputMap {
                height: Some(InputRef::node("bump")),
                normal: Some(InputRef::node("nm")),
                ..Default::default()
            },
        };

        let (mat_gl, _) =
            evaluate_graph(&build(NormalFormat::Opengl), None).unwrap_or_else(|e| unreachable!("{e}"));
        let (mat_dx, _) =
            evaluate_graph(&build(NormalFormat::Directx), None).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(mat_gl.normal_format, NormalFormat::Opengl);
        assert_eq!(mat_dx.normal_format, NormalFormat::Directx);

        let opts = PreviewOptions {
            sphere_size: 128,
            msaa_2x2: false,
            ..Default::default()
        };
        let img_gl = render_pbr_sphere(&mat_gl, 128, 128, &opts)
            .unwrap_or_else(|e| unreachable!("gl: {e}"));
        let img_dx = render_pbr_sphere(&mat_dx, 128, 128, &opts)
            .unwrap_or_else(|e| unreachable!("dx: {e}"));

        let mut max_diff = 0.0f32;
        for (a, b) in img_gl.pixels.iter().zip(img_dx.pixels.iter()) {
            for c in 0..3 {
                max_diff = max_diff.max((a[c] - b[c]).abs());
            }
        }
        assert!(
            max_diff < 1e-4,
            "OpenGL and DirectX normal maps of identical bump must preview identically, max_diff={max_diff}"
        );
    }

    #[test]
    fn rotated_key_light_moves_cast_floor_shadow() {
        let g = weathered_mossy_bricks(64);
        let (mat, _) = evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("{e}"));

        let opts_a = PreviewOptions {
            sphere_size: 128,
            msaa_2x2: false,
            light_azimuth_deg: 0.0,
            ..Default::default()
        };
        let opts_b = PreviewOptions {
            sphere_size: 128,
            msaa_2x2: false,
            light_azimuth_deg: 90.0,
            ..Default::default()
        };

        let img_a = render_pbr_sphere(&mat, 128, 128, &opts_a)
            .unwrap_or_else(|e| unreachable!("a: {e}"));
        let img_b = render_pbr_sphere(&mat, 128, 128, &opts_b)
            .unwrap_or_else(|e| unreachable!("b: {e}"));

        // Compare left vs right pedestal floor wings strictly outside the sphere silhouette
        // (`y in 102..124`, `x in 4..26` vs `x in 102..124`).
        // At azimuth=0 key light is front-left (-0.58, 0.66, +0.48) -> shadow falls on back-right (+X).
        // At azimuth=90 key light rotates to front-right (+0.48, 0.66, +0.58) -> shadow falls on back-left (-X).
        let floor_balance = |img: &craft_seamless::ImageF32| -> f32 {
            let mut left_sum = 0.0f32;
            let mut right_sum = 0.0f32;
            for y in 102..124 {
                for x in 4..26 {
                    left_sum += img.get(x, y)[0];
                }
                for x in 102..124 {
                    right_sum += img.get(x, y)[0];
                }
            }
            right_sum - left_sum
        };

        let bal_a = floor_balance(&img_a);
        let bal_b = floor_balance(&img_b);
        assert!(
            bal_a < -0.5 && bal_b > 0.5,
            "expected floor cast shadow to shift from right to left with +90deg azimuth: bal_0={bal_a:.3}, bal_90={bal_b:.3}"
        );
    }
}
