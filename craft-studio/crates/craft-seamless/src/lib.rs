//! `craft-seamless`: Torus-topology seamless texture analysis, multi-algorithm synthesis,
//! and visual diagnostic sheet generation.
//!
//! Designed for both AI-Agent headless pipelines (quantitative diagnostics + deterministic synthesis)
//! and interactive PhotoCraft integration (no GUI/toolkit dependencies).

pub mod analyze;
pub mod image_buf;
pub mod inpaint;
pub mod lighting;
pub mod pyramid;
pub mod quilt;
pub mod sheet;

use serde::{Deserialize, Serialize};

pub use analyze::{AxisSeamMetrics, SeamReport, SeamlessStrategy, analyze_seams};
pub use image_buf::{ImageF32, Result, SeamlessError, TileAxis};
pub use lighting::equalize_illumination;
pub use sheet::{
    render_comparison_sheet, render_diagnostic_sheet, render_seam_heatmap_overlay, render_tiled,
};

/// Parameters controlling seamless texture synthesis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeamlessOptions {
    /// Which axes should become seamless (`both`, `horizontal`, `vertical`).
    #[serde(default)]
    pub axis: TileAxis,
    /// Algorithm strategy (`auto`, `multiband_pyramid`, `min_cut_quilt`, `offset_inpaint`).
    #[serde(default)]
    pub strategy: SeamlessStrategy,
    /// Low-frequency illumination flattening strength in `[0.0, 1.0]`.
    /// `None` uses the analyzer's automatic recommendation based on detected lighting drift.
    #[serde(default)]
    pub equalize_lighting: Option<f32>,
    /// Overlap/band ratio (used by `min_cut_quilt` in `[0.10..0.36]` and `offset_inpaint` in `[0.03..0.16]`).
    #[serde(default)]
    pub overlap: Option<f32>,
    /// Pyramid level count override for `multiband_pyramid`.
    #[serde(default)]
    pub pyramid_levels: Option<usize>,
    /// Poisson Red-Black SOR iteration count (used by `min_cut_quilt` and `offset_inpaint`).
    #[serde(default = "default_poisson_iters")]
    pub poisson_iters: usize,
    /// Deterministic RNG seed (used by `offset_inpaint`).
    #[serde(default = "default_seed")]
    pub seed: u64,
}

const fn default_poisson_iters() -> usize {
    120
}

const fn default_seed() -> u64 {
    42
}

impl Default for SeamlessOptions {
    fn default() -> Self {
        Self {
            axis: TileAxis::Both,
            strategy: SeamlessStrategy::Auto,
            equalize_lighting: None,
            overlap: None,
            pyramid_levels: None,
            poisson_iters: default_poisson_iters(),
            seed: default_seed(),
        }
    }
}

/// Result of running seamless synthesis, bundled with quantitative Before/After verification metrics.
#[derive(Debug, Clone)]
pub struct SeamlessOutcome {
    pub image: ImageF32,
    pub strategy_used: SeamlessStrategy,
    pub lighting_equalize_used: f32,
    pub before: SeamReport,
    pub after: SeamReport,
}

/// Summary metadata suitable for JSON serialization back to an AI Agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeamlessSummary {
    pub strategy_used: SeamlessStrategy,
    pub lighting_equalize_used: f32,
    pub seam_reduction_pct: f32,
    pub before: SeamReport,
    pub after: SeamReport,
}

impl SeamlessOutcome {
    pub fn summary(&self) -> SeamlessSummary {
        let reduction = if self.before.overall_seam_score > 1e-4 {
            ((self.before.overall_seam_score - self.after.overall_seam_score)
                / self.before.overall_seam_score
                * 100.0)
                .clamp(-100.0, 100.0)
        } else {
            0.0
        };
        SeamlessSummary {
            strategy_used: self.strategy_used,
            lighting_equalize_used: self.lighting_equalize_used,
            seam_reduction_pct: (reduction * 100.0).round() / 100.0,
            before: self.before.clone(),
            after: self.after.clone(),
        }
    }
}

/// Make `img` seamlessly tileable along `opts.axis` and return both the synthesized image
/// and Before/After quantitative diagnostics.
pub fn make_seamless(img: &ImageF32, opts: &SeamlessOptions) -> Result<SeamlessOutcome> {
    if let Some(eq) = opts.equalize_lighting
        && !(0.0..=1.0).contains(&eq)
    {
        return Err(SeamlessError::InvalidParameter {
            name: "equalize_lighting",
            reason: "must be within [0.0, 1.0]".to_string(),
        });
    }

    let before = analyze_seams(img, opts.axis, false);

    let strategy_used = match opts.strategy {
        SeamlessStrategy::Auto => before.recommended_strategy,
        explicit => explicit,
    };

    let eq_strength = opts
        .equalize_lighting
        .unwrap_or(before.recommended_lighting_equalize)
        .clamp(0.0, 1.0);

    let prepped = if eq_strength > 1e-4 {
        equalize_illumination(img, eq_strength, opts.axis)
    } else {
        img.clone()
    };

    let mut result = match strategy_used {
        SeamlessStrategy::MultibandPyramid | SeamlessStrategy::Auto => {
            pyramid::make_seamless_pyramid(&prepped, opts.axis, opts.pyramid_levels)
        }
        SeamlessStrategy::MinCutQuilt => quilt::make_seamless_quilt(
            &prepped,
            opts.axis,
            opts.overlap.unwrap_or(0.24),
            opts.poisson_iters,
        ),
        SeamlessStrategy::OffsetInpaint => inpaint::make_seamless_offset_inpaint(
            &prepped,
            opts.axis,
            opts.overlap.unwrap_or(0.09),
            opts.seed,
            opts.poisson_iters,
        ),
    };
    result.clamp_unit();

    let after = analyze_seams(&result, opts.axis, false);

    Ok(SeamlessOutcome {
        image: result,
        strategy_used,
        lighting_equalize_used: eq_strength,
        before,
        after,
    })
}

/// Shift image by half-period (or custom offset) with periodic wrap to inspect or hand-edit center seams.
pub fn offset_half(img: &ImageF32, axis: TileAxis) -> ImageF32 {
    img.offset_wrap((img.width / 2) as i64, (img.height / 2) as i64, axis)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_periodic_sine(w: u32, h: u32) -> ImageF32 {
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            let v = (y as f32 / h as f32) * std::f32::consts::TAU;
            for x in 0..w {
                let u = (x as f32 / w as f32) * std::f32::consts::TAU;
                let r = 0.5 + 0.35 * (u * 3.0).sin() * (v * 2.0).cos();
                let g = 0.45 + 0.3 * (u * 2.0 + v * 3.0).sin();
                let b = 0.4 + 0.25 * (v * 4.0).cos();
                pixels.push([r, g, b, 1.0]);
            }
        }
        ImageF32::from_pixels(w, h, pixels).unwrap_or_else(|_| unreachable!())
    }

    fn make_non_seamless_organic(w: u32, h: u32) -> ImageF32 {
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            let yn = y as f32 / h as f32;
            for x in 0..w {
                let xn = x as f32 / w as f32;
                // Deliberately non-periodic frequencies + strong lighting ramp across X and Y
                let wave = 0.22 * (xn * 11.3 + yn * 4.7).sin()
                    + 0.14 * (xn * 23.7 - yn * 19.1).cos()
                    + 0.08 * ((xn * 41.0).sin() * (yn * 37.0).cos());
                let ramp = 0.26 * xn - 0.18 * yn;
                let r = (0.48 + wave + ramp).clamp(0.05, 0.95);
                let g = (0.40 + wave * 0.8 + ramp * 0.9).clamp(0.05, 0.95);
                let b = (0.30 + wave * 0.6 + ramp * 0.7).clamp(0.05, 0.95);
                pixels.push([r, g, b, 1.0]);
            }
        }
        ImageF32::from_pixels(w, h, pixels).unwrap_or_else(|_| unreachable!())
    }

    fn make_non_seamless_bricks(w: u32, h: u32) -> ImageF32 {
        let mut pixels = Vec::with_capacity((w * h) as usize);
        let bh = 29.0f32; // deliberately non-dividing brick height
        let bw = 53.0f32; // deliberately non-dividing brick width
        for y in 0..h {
            let row_idx = (y as f32 / bh).floor() as i32;
            let ly = (y as f32) % bh;
            let x_off = if row_idx % 2 == 0 { 0.0 } else { bw * 0.5 };
            for x in 0..w {
                let bx = x as f32 + x_off;
                let col_idx = (bx / bw).floor() as i32;
                let lx = bx % bw;
                let is_mortar = ly < 3.0 || lx < 3.0;
                if is_mortar {
                    pixels.push([0.28, 0.27, 0.25, 1.0]);
                } else {
                    let h_id = ((row_idx * 73856093) ^ (col_idx * 19349663)).unsigned_abs();
                    let jitter = ((h_id % 100) as f32 / 100.0 - 0.5) * 0.16;
                    let grad = 0.14 * (x as f32 / w as f32);
                    let r = (0.62 + jitter + grad).clamp(0.1, 0.95);
                    let g = (0.32 + jitter * 0.6 + grad * 0.7).clamp(0.1, 0.95);
                    let b = (0.24 + jitter * 0.5 + grad * 0.5).clamp(0.1, 0.95);
                    pixels.push([r, g, b, 1.0]);
                }
            }
        }
        ImageF32::from_pixels(w, h, pixels).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn periodic_texture_scores_seamless() {
        let img = make_periodic_sine(128, 128);
        let report = analyze_seams(&img, TileAxis::Both, true);
        assert!(
            report.overall_seam_score < 0.08,
            "expected periodic texture to score seamless, got {}",
            report.overall_seam_score
        );
        assert_eq!(report.verdict, "seamless");
        assert_eq!(report.horizontal.profile.len(), 128);
        assert_eq!(report.vertical.profile.len(), 128);
    }

    #[test]
    fn pyramid_eliminates_organic_seams_even_on_odd_dimensions() {
        let img = make_non_seamless_organic(131, 117);
        let opts = SeamlessOptions {
            axis: TileAxis::Both,
            strategy: SeamlessStrategy::MultibandPyramid,
            equalize_lighting: Some(0.6),
            ..Default::default()
        };
        let res = make_seamless(&img, &opts);
        assert!(res.is_ok());
        if let Ok(out) = res {
            assert!(out.before.overall_seam_score > 0.35);
            assert!(
                out.after.overall_seam_score < 0.08,
                "after pyramid seam score too high: {}",
                out.after.overall_seam_score
            );
            assert!(out.after.overall_seam_score < out.before.overall_seam_score * 0.2);
        }
    }

    #[test]
    fn quilt_eliminates_brick_seams() {
        let img = make_non_seamless_bricks(160, 160);
        let opts = SeamlessOptions {
            axis: TileAxis::Both,
            strategy: SeamlessStrategy::MinCutQuilt,
            equalize_lighting: Some(0.5),
            ..Default::default()
        };
        let res = make_seamless(&img, &opts);
        assert!(res.is_ok());
        if let Ok(out) = res {
            assert!(out.before.overall_seam_score > 0.20);
            assert!(
                out.after.overall_seam_score < out.before.overall_seam_score * 0.35,
                "quilt did not reduce brick seams enough: before={} after={}",
                out.before.overall_seam_score,
                out.after.overall_seam_score
            );
        }
    }

    #[test]
    fn offset_inpaint_is_deterministic_and_reduces_seams() {
        let img = make_non_seamless_organic(128, 128);
        let opts = SeamlessOptions {
            axis: TileAxis::Both,
            strategy: SeamlessStrategy::OffsetInpaint,
            equalize_lighting: Some(0.5),
            seed: 12345,
            ..Default::default()
        };
        let a = make_seamless(&img, &opts);
        let b = make_seamless(&img, &opts);
        assert!(a.is_ok() && b.is_ok());
        if let (Ok(ra), Ok(rb)) = (a, b) {
            assert_eq!(ra.image.pixels, rb.image.pixels);
            assert!(ra.after.overall_seam_score < ra.before.overall_seam_score * 0.35);
        }
    }

    #[test]
    fn horizontal_only_mode_preserves_vertical_boundary() {
        let img = make_non_seamless_organic(128, 96);
        let opts = SeamlessOptions {
            axis: TileAxis::Horizontal,
            strategy: SeamlessStrategy::MultibandPyramid,
            equalize_lighting: Some(0.0),
            ..Default::default()
        };
        let res = make_seamless(&img, &opts);
        assert!(res.is_ok());
        if let Ok(out) = res {
            assert!(out.after.horizontal.seam_score < 0.08);
            assert!(!out.after.vertical.active);
        }
    }

    #[test]
    fn diagnostic_and_comparison_sheets_render_cleanly() {
        let before = make_non_seamless_organic(96, 96);
        let opts = SeamlessOptions::default();
        if let Ok(out) = make_seamless(&before, &opts) {
            let sheet = render_diagnostic_sheet(&out.image, TileAxis::Both, 160);
            assert!(sheet.is_ok());
            let cmp = render_comparison_sheet(&before, &out.image, TileAxis::Both, 160);
            assert!(cmp.is_ok());
        }
    }
}
