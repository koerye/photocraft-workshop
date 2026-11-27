use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::image_buf::{ImageF32, TileAxis, lab_delta_e, luma, srgb_to_lab, srgb_to_linear};

/// Recommended seamless synthesis algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SeamlessStrategy {
    /// Automatically pick based on texture structure analysis.
    #[default]
    Auto,
    /// Multi-band Burt-Adelson Laplacian pyramid blending on Torus.
    /// Best for organic / stochastic textures (dirt, clouds, grass, water, fabric).
    MultibandPyramid,
    /// Periodic Dynamic-Programming minimum-error boundary cut + Torus Poisson gradient blending.
    /// Best for structured textures (bricks, cobbles, wood planks, scales, tiles).
    MinCutQuilt,
    /// 50% offset + deterministic narrow-band patch synthesis + Poisson fusion.
    /// Preserves the majority of original interior pixels untouched.
    OffsetInpaint,
}

/// Quantitative metrics along one wrap axis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisSeamMetrics {
    /// Whether this axis is evaluated as active.
    pub active: bool,
    /// Mean perceptual CIE Lab Delta-E across the wrap seam (`x=W-1 <-> x=0` or `y=H-1 <-> y=0`).
    pub edge_delta_e_mean: f32,
    /// 95th percentile CIE Lab Delta-E along the seam (catches localized hard breaks).
    pub edge_delta_e_p95: f32,
    /// Mean adjacent-pixel Lab Delta-E inside the interior (texture roughness baseline).
    pub interior_delta_e_mean: f32,
    /// Seam excess ratio: `edge_delta_e_mean / (interior_delta_e_mean + 0.75)`.
    /// Values around `<= 1.15` indicate the seam blends naturally into texture roughness.
    pub seam_excess_ratio: f32,
    /// Multi-scale (4px strip) mean Lab Delta-E across the seam (catches low-frequency illumination step).
    pub band_delta_e_mean: f32,
    /// Gradient/slope discontinuity across the seam in Lab space.
    pub gradient_jump_mean: f32,
    /// Luminance drift between opposite 15% margins (0..1 scale).
    pub luminance_drift: f32,
    /// Normalized axis seam severity score in `[0.0, 1.0]` (`0.0` = seamless, `1.0` = severe seam).
    pub seam_score: f32,
    /// Per-pixel normalized seam error profile along the seam (`[0.0, 1.0]`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profile: Vec<f32>,
}

/// Complete machine-readable diagnosis returned to AI Agents and UI overlays.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeamReport {
    pub width: u32,
    pub height: u32,
    pub axis: TileAxis,
    /// Left-right wrap boundary (`x = W-1 <-> x = 0`).
    pub horizontal: AxisSeamMetrics,
    /// Top-bottom wrap boundary (`y = H-1 <-> y = 0`).
    pub vertical: AxisSeamMetrics,
    /// Combined seam severity score in `[0.0, 1.0]` (lower is better; `< 0.12` is visually seamless).
    pub overall_seam_score: f32,
    /// High-level verdict: `"seamless"`, `"minor_seam"`, `"visible_seam"`, or `"severe_seam"`.
    pub verdict: String,
    /// Macro repetitiveness / salient blotch risk in `[0.0, 1.0]` (high = obvious grid feel at 3x3).
    pub repetitiveness_risk: f32,
    /// Texture structure score in `[0.0, 1.0]` (high = sharp brick/tile edges; low = organic/smooth).
    pub structure_score: f32,
    /// Recommended repair strategy based on structure and seam diagnostics.
    pub recommended_strategy: SeamlessStrategy,
    /// Recommended illumination equalization strength (`0.0` = not needed, up to `0.8`).
    pub recommended_lighting_equalize: f32,
    /// Actionable hints for the AI Agent.
    pub notes: Vec<String>,
}

/// Analyze how seamlessly `img` tiles along `axis`.
///
/// Computes CIE Lab strictly on-the-fly for seam border strips, coprime-strided interior samples,
/// and structure samples in parallel (zero full-image Lab allocation).
pub fn analyze_seams(img: &ImageF32, axis: TileAxis, include_profiles: bool) -> SeamReport {
    let w = img.width as usize;
    let h = img.height as usize;

    let ((horizontal, vertical), (structure_score, repetitiveness_risk)) = rayon::join(
        || {
            rayon::join(
                || analyze_horizontal(img, w, h, axis.wraps_x(), include_profiles),
                || analyze_vertical(img, w, h, axis.wraps_y(), include_profiles),
            )
        },
        || {
            rayon::join(
                || estimate_structure_score(img, w, h),
                || estimate_repetitiveness_risk(img, axis),
            )
        },
    );

    let overall_seam_score = match axis {
        TileAxis::Both => (horizontal.seam_score.max(vertical.seam_score) * 0.65
            + 0.5 * (horizontal.seam_score + vertical.seam_score) * 0.35)
            .clamp(0.0, 1.0),
        TileAxis::Horizontal => horizontal.seam_score,
        TileAxis::Vertical => vertical.seam_score,
    };

    let verdict = if overall_seam_score < 0.12 {
        "seamless"
    } else if overall_seam_score < 0.28 {
        "minor_seam"
    } else if overall_seam_score < 0.52 {
        "visible_seam"
    } else {
        "severe_seam"
    }
    .to_string();

    let max_drift = match axis {
        TileAxis::Both => horizontal.luminance_drift.max(vertical.luminance_drift),
        TileAxis::Horizontal => horizontal.luminance_drift,
        TileAxis::Vertical => vertical.luminance_drift,
    };

    let recommended_lighting_equalize = if max_drift > 0.10 {
        0.75
    } else if max_drift > 0.05 {
        0.45
    } else {
        0.0
    };

    let recommended_strategy = if structure_score >= 0.22 {
        SeamlessStrategy::MinCutQuilt
    } else if overall_seam_score < 0.25 && structure_score >= 0.14 {
        SeamlessStrategy::OffsetInpaint
    } else {
        SeamlessStrategy::MultibandPyramid
    };

    let mut notes = Vec::new();
    if overall_seam_score < 0.12 {
        notes.push("Edges are already visually seamless along the requested axis.".to_string());
    } else {
        if axis.wraps_x() && horizontal.seam_score >= 0.12 {
            notes.push(format!(
                "Horizontal wrap seam detected (DeltaE={:.1}, excess={:.2}x).",
                horizontal.edge_delta_e_mean, horizontal.seam_excess_ratio
            ));
        }
        if axis.wraps_y() && vertical.seam_score >= 0.12 {
            notes.push(format!(
                "Vertical wrap seam detected (DeltaE={:.1}, excess={:.2}x).",
                vertical.edge_delta_e_mean, vertical.seam_excess_ratio
            ));
        }
    }
    if recommended_lighting_equalize > 0.0 {
        notes.push(format!(
            "Uneven lighting drift ({:.1}%) detected; enable equalize_lighting={:.2} to avoid tiling stripes.",
            max_drift * 100.0,
            recommended_lighting_equalize
        ));
    }
    if repetitiveness_risk > 0.45 {
        notes.push(
            "High macro saliency / contrast hotspots detected; inspect 3x3 tiled sheet for visible grid repetition."
                .to_string(),
        );
    }

    SeamReport {
        width: img.width,
        height: img.height,
        axis,
        horizontal,
        vertical,
        overall_seam_score,
        verdict,
        repetitiveness_risk,
        structure_score,
        recommended_strategy,
        recommended_lighting_equalize,
        notes,
    }
}

#[inline]
fn lab_at(img: &ImageF32, idx: usize) -> [f32; 3] {
    let p = img.pixels[idx];
    srgb_to_lab([p[0], p[1], p[2]])
}

/// Fast CIE Lab `L*`-only conversion for gradient structure scoring (skips X/Z cube roots).
#[inline]
fn lab_l_at(img: &ImageF32, idx: usize) -> f32 {
    let p = img.pixels[idx];
    let r = srgb_to_linear(p[0]);
    let g = srgb_to_linear(p[1]);
    let b = srgb_to_linear(p[2]);
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
    let fy = if y > 0.008_856 {
        y.cbrt()
    } else {
        7.787 * y + 16.0 / 116.0
    };
    116.0 * fy - 16.0
}

/// Choose a non-power-of-two stride coprime to common tile divisions (`2, 3, 4, 5, 8, 16`)
/// so interior sampling never locks harmonically onto periodic grid boundaries.
fn coprime_stride(dim: usize, target_samples: usize) -> usize {
    let mut step = (dim / target_samples).max(1);
    if step <= 1 {
        return 1;
    }
    if step == 2 && dim >= 16 {
        return 3;
    }
    if step.is_multiple_of(2) {
        step += 1;
    }
    let cap = dim.saturating_sub(2).max(1);
    while step < cap
        && step > 3
        && (step.is_multiple_of(3) || step.is_multiple_of(5) || dim.is_multiple_of(step))
    {
        step += 2;
    }
    step.min(cap)
}

#[inline]
fn grad_extrap_error(l_prev: [f32; 3], l_edge: [f32; 3], r_edge: [f32; 3], r_next: [f32; 3]) -> f32 {
    let pred_r = [
        2.0 * l_edge[0] - l_prev[0],
        2.0 * l_edge[1] - l_prev[1],
        2.0 * l_edge[2] - l_prev[2],
    ];
    let pred_l = [
        2.0 * r_edge[0] - r_next[0],
        2.0 * r_edge[1] - r_next[1],
        2.0 * r_edge[2] - r_next[2],
    ];
    0.5 * (lab_delta_e(pred_r, r_edge) + lab_delta_e(pred_l, l_edge))
}

fn analyze_horizontal(
    img: &ImageF32,
    w: usize,
    h: usize,
    active: bool,
    include_profile: bool,
) -> AxisSeamMetrics {
    let strip = 4.min(w / 4).max(1);
    let edge_tap_count = strip.max(2).min(w);

    // Compute border seam metrics on-the-fly in parallel across rows (no W*H Lab allocation).
    let row_metrics: Vec<(f32, f32, f32)> = (0..h)
        .into_par_iter()
        .map(|y| {
            let row = y * w;
            let mut left_strip = [[0.0f32; 3]; 4];
            let mut right_strip = [[0.0f32; 3]; 4];
            for s in 0..edge_tap_count {
                left_strip[s] = lab_at(img, row + (w - 1 - s));
                right_strip[s] = lab_at(img, row + s);
            }

            let l_edge = left_strip[0];
            let r_edge = right_strip[0];
            let de = lab_delta_e(l_edge, r_edge);

            let mut l_avg = [0.0f32; 3];
            let mut r_avg = [0.0f32; 3];
            for s in 0..strip {
                for c in 0..3 {
                    l_avg[c] += left_strip[s][c];
                    r_avg[c] += right_strip[s][c];
                }
            }
            let inv = 1.0 / strip as f32;
            for c in 0..3 {
                l_avg[c] *= inv;
                r_avg[c] *= inv;
            }
            let band_de = lab_delta_e(l_avg, r_avg);

            let prev_idx = 1.min(edge_tap_count - 1);
            let grad_de = grad_extrap_error(
                left_strip[prev_idx],
                l_edge,
                r_edge,
                right_strip[prev_idx],
            );
            (de, band_de, grad_de)
        })
        .collect();

    let mut seam_des = Vec::with_capacity(h);
    let mut band_sum = 0.0f64;
    let mut grad_sum = 0.0f64;
    for (de, band_de, grad_de) in row_metrics {
        seam_des.push(de);
        band_sum += band_de as f64;
        grad_sum += grad_de as f64;
    }

    // Interior baselines sampled with prime/coprime strides (eliminates harmonic tile-grid aliasing).
    let x_step = coprime_stride(w, 32);
    let y_step = coprime_stride(h, 64);
    let mut int_sum = 0.0f64;
    let mut int_cnt = 0usize;
    let mut int_band_sum = 0.0f64;
    let mut int_band_cnt = 0usize;
    let mut int_grad_sum = 0.0f64;
    let mut int_grad_samples = Vec::new();

    let mut y = 0;
    while y < h {
        let row = y * w;
        let phase = (y * 5) % x_step;
        let mut x = 1 + phase;
        while x + 1 < w {
            let lx = lab_at(img, row + x);
            let rx = lab_at(img, row + x + 1);
            int_sum += lab_delta_e(lx, rx) as f64;
            int_cnt += 1;

            if x >= 1 && x + 2 < w {
                let l_prev = lab_at(img, row + x - 1);
                let r_next = lab_at(img, row + x + 2);
                let g = grad_extrap_error(l_prev, lx, rx, r_next);
                int_grad_sum += g as f64;
                int_grad_samples.push(g);
            }

            if x >= strip && x + strip < w {
                let mut la = [0.0f32; 3];
                let mut ra = [0.0f32; 3];
                for s in 0..strip {
                    let lp = if s == 0 {
                        lab_at(img, row + (x - 1))
                    } else {
                        lab_at(img, row + (x - 1 - s))
                    };
                    let rp = if s == 0 {
                        lx
                    } else if s == 1 {
                        rx
                    } else {
                        lab_at(img, row + (x + s))
                    };
                    for c in 0..3 {
                        la[c] += lp[c];
                        ra[c] += rp[c];
                    }
                }
                let inv = 1.0 / strip as f32;
                for c in 0..3 {
                    la[c] *= inv;
                    ra[c] *= inv;
                }
                int_band_sum += lab_delta_e(la, ra) as f64;
                int_band_cnt += 1;
            }
            x += x_step;
        }
        y += y_step;
    }

    let interior_mean = if int_cnt > 0 {
        (int_sum / int_cnt as f64) as f32
    } else {
        1.0
    };
    let interior_band_mean = if int_band_cnt > 0 {
        (int_band_sum / int_band_cnt as f64) as f32
    } else {
        interior_mean
    };
    let (interior_grad_mean, interior_grad_p98) = if !int_grad_samples.is_empty() {
        let mean = (int_grad_sum / int_grad_samples.len() as f64) as f32;
        int_grad_samples.sort_by(|a, b| a.total_cmp(b));
        let p98_idx = ((int_grad_samples.len() as f32 * 0.98) as usize)
            .min(int_grad_samples.len().saturating_sub(1));
        (mean, int_grad_samples[p98_idx])
    } else {
        (interior_mean, interior_mean)
    };

    // Margin illumination drift (left 15% vs right 15%) computed in parallel deterministically.
    let margin = ((w as f32 * 0.15).round() as usize).clamp(1, w / 2);
    let row_drifts: Vec<(f64, f64)> = (0..h)
        .into_par_iter()
        .map(|y| {
            let row = y * w;
            let mut ll = 0.0f64;
            let mut rl = 0.0f64;
            for x in 0..margin {
                ll += luma(img.pixels[row + x]) as f64;
                rl += luma(img.pixels[row + (w - 1 - x)]) as f64;
            }
            (ll, rl)
        })
        .collect();
    let (left_l, right_l) = row_drifts
        .into_iter()
        .fold((0.0f64, 0.0f64), |(al, ar), (ll, rl)| (al + ll, ar + rl));
    let denom = (h * margin) as f64;
    let drift = ((left_l - right_l).abs() / denom) as f32;

    build_axis_metrics(
        active,
        &seam_des,
        interior_mean,
        (band_sum / h as f64) as f32,
        interior_band_mean,
        (grad_sum / h as f64) as f32,
        interior_grad_mean,
        interior_grad_p98,
        drift,
        include_profile,
    )
}

fn analyze_vertical(
    img: &ImageF32,
    w: usize,
    h: usize,
    active: bool,
    include_profile: bool,
) -> AxisSeamMetrics {
    let strip = 4.min(h / 4).max(1);
    let edge_tap_count = strip.max(2).min(h);

    let col_metrics: Vec<(f32, f32, f32)> = (0..w)
        .into_par_iter()
        .map(|x| {
            let mut top_strip = [[0.0f32; 3]; 4];
            let mut bot_strip = [[0.0f32; 3]; 4];
            for s in 0..edge_tap_count {
                top_strip[s] = lab_at(img, (h - 1 - s) * w + x);
                bot_strip[s] = lab_at(img, s * w + x);
            }

            let t_edge = top_strip[0];
            let b_edge = bot_strip[0];
            let de = lab_delta_e(t_edge, b_edge);

            let mut t_avg = [0.0f32; 3];
            let mut b_avg = [0.0f32; 3];
            for s in 0..strip {
                for c in 0..3 {
                    t_avg[c] += top_strip[s][c];
                    b_avg[c] += bot_strip[s][c];
                }
            }
            let inv = 1.0 / strip as f32;
            for c in 0..3 {
                t_avg[c] *= inv;
                b_avg[c] *= inv;
            }
            let band_de = lab_delta_e(t_avg, b_avg);

            let prev_idx = 1.min(edge_tap_count - 1);
            let grad_de = grad_extrap_error(
                top_strip[prev_idx],
                t_edge,
                b_edge,
                bot_strip[prev_idx],
            );
            (de, band_de, grad_de)
        })
        .collect();

    let mut seam_des = Vec::with_capacity(w);
    let mut band_sum = 0.0f64;
    let mut grad_sum = 0.0f64;
    for (de, band_de, grad_de) in col_metrics {
        seam_des.push(de);
        band_sum += band_de as f64;
        grad_sum += grad_de as f64;
    }

    let x_step = coprime_stride(w, 64);
    let y_step = coprime_stride(h, 32);
    let mut int_sum = 0.0f64;
    let mut int_cnt = 0usize;
    let mut int_band_sum = 0.0f64;
    let mut int_band_cnt = 0usize;
    let mut int_grad_sum = 0.0f64;
    let mut int_grad_samples = Vec::new();

    let mut x = 0;
    while x < w {
        let phase = (x * 5) % y_step;
        let mut y = 1 + phase;
        while y + 1 < h {
            let ty = lab_at(img, y * w + x);
            let by = lab_at(img, (y + 1) * w + x);
            int_sum += lab_delta_e(ty, by) as f64;
            int_cnt += 1;

            if y >= 1 && y + 2 < h {
                let t_prev = lab_at(img, (y - 1) * w + x);
                let b_next = lab_at(img, (y + 2) * w + x);
                let g = grad_extrap_error(t_prev, ty, by, b_next);
                int_grad_sum += g as f64;
                int_grad_samples.push(g);
            }

            if y >= strip && y + strip < h {
                let mut ta = [0.0f32; 3];
                let mut ba = [0.0f32; 3];
                for s in 0..strip {
                    let tp = lab_at(img, (y - 1 - s) * w + x);
                    let bp = if s == 0 {
                        ty
                    } else if s == 1 {
                        by
                    } else {
                        lab_at(img, (y + s) * w + x)
                    };
                    for c in 0..3 {
                        ta[c] += tp[c];
                        ba[c] += bp[c];
                    }
                }
                let inv = 1.0 / strip as f32;
                for c in 0..3 {
                    ta[c] *= inv;
                    ba[c] *= inv;
                }
                int_band_sum += lab_delta_e(ta, ba) as f64;
                int_band_cnt += 1;
            }
            y += y_step;
        }
        x += x_step;
    }

    let interior_mean = if int_cnt > 0 {
        (int_sum / int_cnt as f64) as f32
    } else {
        1.0
    };
    let interior_band_mean = if int_band_cnt > 0 {
        (int_band_sum / int_band_cnt as f64) as f32
    } else {
        interior_mean
    };
    let (interior_grad_mean, interior_grad_p98) = if !int_grad_samples.is_empty() {
        let mean = (int_grad_sum / int_grad_samples.len() as f64) as f32;
        int_grad_samples.sort_by(|a, b| a.total_cmp(b));
        let p98_idx = ((int_grad_samples.len() as f32 * 0.98) as usize)
            .min(int_grad_samples.len().saturating_sub(1));
        (mean, int_grad_samples[p98_idx])
    } else {
        (interior_mean, interior_mean)
    };

    let margin = ((h as f32 * 0.15).round() as usize).clamp(1, h / 2);
    let margin_sums: Vec<(f64, f64)> = (0..margin)
        .into_par_iter()
        .map(|y| {
            let mut tl = 0.0f64;
            let mut bl = 0.0f64;
            let top_off = y * w;
            let bot_off = (h - 1 - y) * w;
            for x in 0..w {
                tl += luma(img.pixels[top_off + x]) as f64;
                bl += luma(img.pixels[bot_off + x]) as f64;
            }
            (tl, bl)
        })
        .collect();
    let (top_l, bot_l) = margin_sums
        .into_iter()
        .fold((0.0f64, 0.0f64), |(at, ab), (tl, bl)| (at + tl, ab + bl));
    let denom = (w * margin) as f64;
    let drift = ((top_l - bot_l).abs() / denom) as f32;

    build_axis_metrics(
        active,
        &seam_des,
        interior_mean,
        (band_sum / w as f64) as f32,
        interior_band_mean,
        (grad_sum / w as f64) as f32,
        interior_grad_mean,
        interior_grad_p98,
        drift,
        include_profile,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_axis_metrics(
    active: bool,
    seam_des: &[f32],
    interior_mean: f32,
    band_mean: f32,
    interior_band_mean: f32,
    grad_mean: f32,
    interior_grad_mean: f32,
    interior_grad_p98: f32,
    drift: f32,
    include_profile: bool,
) -> AxisSeamMetrics {
    let n = seam_des.len().max(1);
    let edge_mean = (seam_des.iter().map(|&v| v as f64).sum::<f64>() / n as f64) as f32;
    let mut sorted = seam_des.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p95_idx = ((sorted.len() as f32 * 0.95) as usize).min(sorted.len().saturating_sub(1));
    let edge_p95 = sorted.get(p95_idx).copied().unwrap_or(0.0);

    let excess_ratio = edge_mean / (interior_mean + 0.75);

    // Compare seam metrics against matched-scale interior baselines so smooth periodic waves
    // and crisp structured tile grids (whose periodic grout lines sit on border x=0/y=0) do not
    // trigger false positives, while C0-continuous mirrored slope kinks (`grad_mean >> p98`) do.
    let raw_term = ((edge_mean - interior_mean * 1.15).max(0.0) / 16.0).clamp(0.0, 1.0);
    let band_term = ((band_mean - interior_band_mean * 1.15).max(0.0) / 16.0).clamp(0.0, 1.0);
    let excess_term = ((excess_ratio - 1.15).max(0.0) / 2.0).clamp(0.0, 1.0);
    let p95_term = ((edge_p95 - interior_mean * 2.5 - 4.0).max(0.0) / 30.0).clamp(0.0, 1.0);
    let grad_baseline = (interior_grad_mean * 1.35).max(interior_grad_p98 * 1.15);
    let grad_term = ((grad_mean - grad_baseline - 0.35).max(0.0) / 12.0).clamp(0.0, 1.0);

    let seam_score = if active {
        (0.31 * raw_term
            + 0.26 * band_term
            + 0.22 * excess_term
            + 0.09 * p95_term
            + 0.12 * grad_term)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };

    let profile = if include_profile {
        let scale = (interior_mean * 2.5 + 12.0).max(8.0);
        seam_des
            .iter()
            .map(|&v| ((v - interior_mean * 0.75).max(0.0) / scale).clamp(0.0, 1.0))
            .collect()
    } else {
        Vec::new()
    };

    AxisSeamMetrics {
        active,
        edge_delta_e_mean: round4(edge_mean),
        edge_delta_e_p95: round4(edge_p95),
        interior_delta_e_mean: round4(interior_mean),
        seam_excess_ratio: round4(excess_ratio),
        band_delta_e_mean: round4(band_mean),
        gradient_jump_mean: round4(grad_mean),
        luminance_drift: round4(drift),
        seam_score: round4(seam_score),
        profile,
    }
}

/// Estimates whether the texture has strong sharp structural boundaries (bricks, tiles, planks)
/// vs. stochastic/organic variation, using gradient kurtosis / strong-edge concentration.
fn estimate_structure_score(img: &ImageF32, w: usize, h: usize) -> f32 {
    let step_x = coprime_stride(w, 128);
    let step_y = coprime_stride(h, 128);
    let ys: Vec<usize> = (1..h.saturating_sub(1)).step_by(step_y).collect();
    let row_mags: Vec<Vec<f32>> = ys
        .into_par_iter()
        .map(|y| {
            let mut row_m = Vec::with_capacity((w / step_x) + 1);
            let mut x = 1;
            while x + 1 < w {
                let gx = lab_l_at(img, y * w + (x + 1)) - lab_l_at(img, y * w + (x - 1));
                let gy = lab_l_at(img, (y + 1) * w + x) - lab_l_at(img, (y - 1) * w + x);
                row_m.push((gx * gx + gy * gy).sqrt());
                x += step_x;
            }
            row_m
        })
        .collect();

    let mut mags: Vec<f32> = row_mags.into_iter().flatten().collect();
    if mags.is_empty() {
        return 0.0;
    }
    mags.sort_by(|a, b| a.total_cmp(b));
    let med = mags[mags.len() / 2];
    let p92 = mags[(mags.len() * 92) / 100];
    // Structured textures (bricks/tiles/panels) have flat interiors (low median gradient)
    // punctuated by sharp borders (high p92 gradient -> high p92/med ratio and strong p92).
    let ratio = p92 / (med + 0.8);
    let strength = (p92 / 22.0).clamp(0.0, 1.0);
    let peakiness = ((ratio - 2.2) / 5.0).clamp(0.0, 1.0);
    round4((0.6 * peakiness + 0.4 * strength * peakiness.sqrt()).clamp(0.0, 1.0))
}

/// Detects localized low-frequency salient hotspots / brightness gradients that create
/// an obvious repeating grid pattern when tiled 3x3.
fn estimate_repetitiveness_risk(img: &ImageF32, axis: TileAxis) -> f32 {
    let small = match img.resize_bilinear(48, 48, axis) {
        Ok(s) => s,
        Err(_) => return 0.0,
    };
    let n = small.pixels.len() as f32;
    let lumas: Vec<f32> = small.pixels.iter().map(|&p| luma(p)).collect();
    let mean = lumas.iter().sum::<f32>() / n;
    let var = lumas.iter().map(|&v| (v - mean) * (v - mean)).sum::<f32>() / n;
    let std_dev = var.sqrt();
    if std_dev < 1e-4 {
        return 0.0;
    }

    // Coarse 8x8 block means reveal macro spots / macro gradients.
    let mut block_means = Vec::with_capacity(64);
    for by in 0..8 {
        for bx in 0..8 {
            let mut sum = 0.0f32;
            for dy in 0..6 {
                for dx in 0..6 {
                    sum += lumas[(by * 6 + dy) * 48 + (bx * 6 + dx)];
                }
            }
            block_means.push(sum / 36.0);
        }
    }
    let max_dev = block_means
        .iter()
        .map(|&m| (m - mean).abs())
        .fold(0.0f32, f32::max);
    let block_var = block_means
        .iter()
        .map(|&m| (m - mean) * (m - mean))
        .sum::<f32>()
        / 64.0;
    let low_freq_ratio = block_var.sqrt() / (std_dev + 0.02);
    let hotspot = (max_dev / 0.30).clamp(0.0, 1.0);
    round4((0.55 * low_freq_ratio.clamp(0.0, 1.0) + 0.45 * hotspot).clamp(0.0, 1.0))
}

#[inline]
fn round4(v: f32) -> f32 {
    (v * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_c0_continuous_seam_has_nonzero_seam_score() {
        // Construct a C0-continuous mirrored V-wave along X:
        // pixel values match exactly across x = W-1 <-> x = 0 (`edge_delta_e_mean == 0`),
        // but slope reverses abruptly at the seam (`gradient_jump_mean >> interior_grad_mean`).
        let w = 64u32;
        let h = 64u32;
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for _y in 0..h {
            for x in 0..w {
                let half = (w / 2) as f32;
                let dist = ((x as f32 + 0.5) - half).abs() / half; // 1.0 at x=0 and x=w-1, 0.0 at center
                let v = (0.85 - 0.70 * dist).clamp(0.05, 0.95);
                pixels.push([v, v, v, 1.0]);
            }
        }
        let img = ImageF32::from_pixels(w, h, pixels).unwrap_or_else(|_| unreachable!());
        let rep = analyze_seams(&img, TileAxis::Horizontal, false);
        assert!(
            rep.horizontal.edge_delta_e_mean < 0.05,
            "expected C0 continuity at border, got edge_delta_e_mean={}",
            rep.horizontal.edge_delta_e_mean
        );
        assert!(
            rep.horizontal.gradient_jump_mean > 1.0,
            "expected strong gradient jump at mirrored border, got {}",
            rep.horizontal.gradient_jump_mean
        );
        assert!(
            rep.horizontal.seam_score > 0.0,
            "C0 mirrored seam must not score 0.0, got {}",
            rep.horizontal.seam_score
        );
    }

    #[test]
    fn coprime_stride_avoids_harmonic_aliasing_on_16px_tile_grid() {
        let step_512 = coprime_stride(512, 32);
        assert_ne!(step_512 % 2, 0);
        assert_ne!(step_512 % 16, 0);
        let step_256 = coprime_stride(256, 32);
        assert_ne!(step_256 % 2, 0);
        assert_ne!(step_256 % 8, 0);
    }
}
