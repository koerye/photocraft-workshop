use serde::{Deserialize, Serialize};

use crate::image_buf::{ImageF32, TileAxis, lab_delta_e, luma, srgb_to_lab};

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
    /// Seam excess ratio: `edge_delta_e_mean / (interior_delta_e_mean + 0.5)`.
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
pub fn analyze_seams(img: &ImageF32, axis: TileAxis, include_profiles: bool) -> SeamReport {
    let w = img.width as usize;
    let h = img.height as usize;

    let mut lab = Vec::with_capacity(w * h);
    for p in &img.pixels {
        lab.push(srgb_to_lab([p[0], p[1], p[2]]));
    }

    let horizontal = analyze_horizontal(&lab, img, w, h, axis.wraps_x(), include_profiles);
    let vertical = analyze_vertical(&lab, img, w, h, axis.wraps_y(), include_profiles);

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

    let structure_score = estimate_structure_score(&lab, w, h);
    let repetitiveness_risk = estimate_repetitiveness_risk(img, axis);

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

fn analyze_horizontal(
    lab: &[[f32; 3]],
    img: &ImageF32,
    w: usize,
    h: usize,
    active: bool,
    include_profile: bool,
) -> AxisSeamMetrics {
    let mut seam_des = Vec::with_capacity(h);
    let mut band_sum = 0.0f64;
    let mut grad_sum = 0.0f64;
    let strip = 4.min(w / 4).max(1);

    for y in 0..h {
        let row = y * w;
        let l_edge = lab[row + (w - 1)];
        let r_edge = lab[row];
        let de = lab_delta_e(l_edge, r_edge);
        seam_des.push(de);

        // 4px strip average across the seam
        let mut l_avg = [0.0f32; 3];
        let mut r_avg = [0.0f32; 3];
        for s in 0..strip {
            let lp = lab[row + (w - 1 - s)];
            let rp = lab[row + s];
            for c in 0..3 {
                l_avg[c] += lp[c];
                r_avg[c] += rp[c];
            }
        }
        let inv = 1.0 / strip as f32;
        for c in 0..3 {
            l_avg[c] *= inv;
            r_avg[c] *= inv;
        }
        band_sum += lab_delta_e(l_avg, r_avg) as f64;

        // Second-order linear extrapolation jump
        let l_prev = lab[row + w.saturating_sub(2)];
        let r_next = lab[row + 1.min(w - 1)];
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
        grad_sum += 0.5 * (lab_delta_e(pred_r, r_edge) + lab_delta_e(pred_l, l_edge)) as f64;
    }

    // Interior baselines sampled evenly: both 1px adjacent and matching strip-width band diff!
    let x_step = (w / 32).max(1);
    let y_step = (h / 64).max(1);
    let mut int_sum = 0.0f64;
    let mut int_cnt = 0usize;
    let mut int_band_sum = 0.0f64;
    let mut int_band_cnt = 0usize;
    let mut y = 0;
    while y < h {
        let row = y * w;
        let mut x = 1;
        while x + 1 < w {
            int_sum += lab_delta_e(lab[row + x], lab[row + x + 1]) as f64;
            int_cnt += 1;
            if x >= strip && x + strip < w {
                let mut la = [0.0f32; 3];
                let mut ra = [0.0f32; 3];
                for s in 0..strip {
                    let lp = lab[row + (x - 1 - s)];
                    let rp = lab[row + (x + s)];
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

    // Margin illumination drift (left 15% vs right 15%)
    let margin = ((w as f32 * 0.15).round() as usize).clamp(1, w / 2);
    let mut left_l = 0.0f64;
    let mut right_l = 0.0f64;
    for y in 0..h {
        let row = y * w;
        for x in 0..margin {
            left_l += luma(img.pixels[row + x]) as f64;
            right_l += luma(img.pixels[row + (w - 1 - x)]) as f64;
        }
    }
    let denom = (h * margin) as f64;
    let drift = ((left_l - right_l).abs() / denom) as f32;

    build_axis_metrics(
        active,
        &seam_des,
        interior_mean,
        (band_sum / h as f64) as f32,
        interior_band_mean,
        (grad_sum / h as f64) as f32,
        drift,
        include_profile,
    )
}

fn analyze_vertical(
    lab: &[[f32; 3]],
    img: &ImageF32,
    w: usize,
    h: usize,
    active: bool,
    include_profile: bool,
) -> AxisSeamMetrics {
    let mut seam_des = Vec::with_capacity(w);
    let mut band_sum = 0.0f64;
    let mut grad_sum = 0.0f64;
    let strip = 4.min(h / 4).max(1);

    for x in 0..w {
        let t_edge = lab[(h - 1) * w + x];
        let b_edge = lab[x];
        let de = lab_delta_e(t_edge, b_edge);
        seam_des.push(de);

        let mut t_avg = [0.0f32; 3];
        let mut b_avg = [0.0f32; 3];
        for s in 0..strip {
            let tp = lab[(h - 1 - s) * w + x];
            let bp = lab[s * w + x];
            for c in 0..3 {
                t_avg[c] += tp[c];
                b_avg[c] += bp[c];
            }
        }
        let inv = 1.0 / strip as f32;
        for c in 0..3 {
            t_avg[c] *= inv;
            b_avg[c] *= inv;
        }
        band_sum += lab_delta_e(t_avg, b_avg) as f64;

        let t_prev = lab[h.saturating_sub(2) * w + x];
        let b_next = lab[1.min(h - 1) * w + x];
        let pred_b = [
            2.0 * t_edge[0] - t_prev[0],
            2.0 * t_edge[1] - t_prev[1],
            2.0 * t_edge[2] - t_prev[2],
        ];
        let pred_t = [
            2.0 * b_edge[0] - b_next[0],
            2.0 * b_edge[1] - b_next[1],
            2.0 * b_edge[2] - b_next[2],
        ];
        grad_sum += 0.5 * (lab_delta_e(pred_b, b_edge) + lab_delta_e(pred_t, t_edge)) as f64;
    }

    let x_step = (w / 64).max(1);
    let y_step = (h / 32).max(1);
    let mut int_sum = 0.0f64;
    let mut int_cnt = 0usize;
    let mut int_band_sum = 0.0f64;
    let mut int_band_cnt = 0usize;
    let mut y = 1;
    while y + 1 < h {
        let mut x = 0;
        while x < w {
            int_sum += lab_delta_e(lab[y * w + x], lab[(y + 1) * w + x]) as f64;
            int_cnt += 1;
            if y >= strip && y + strip < h {
                let mut ta = [0.0f32; 3];
                let mut ba = [0.0f32; 3];
                for s in 0..strip {
                    let tp = lab[(y - 1 - s) * w + x];
                    let bp = lab[(y + s) * w + x];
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

    let margin = ((h as f32 * 0.15).round() as usize).clamp(1, h / 2);
    let mut top_l = 0.0f64;
    let mut bot_l = 0.0f64;
    for y in 0..margin {
        for x in 0..w {
            top_l += luma(img.pixels[y * w + x]) as f64;
            bot_l += luma(img.pixels[(h - 1 - y) * w + x]) as f64;
        }
    }
    let denom = (w * margin) as f64;
    let drift = ((top_l - bot_l).abs() / denom) as f32;

    build_axis_metrics(
        active,
        &seam_des,
        interior_mean,
        (band_sum / w as f64) as f32,
        interior_band_mean,
        (grad_sum / w as f64) as f32,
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
    // and crisp structured textures do not trigger false seam positives.
    let raw_term = ((edge_mean - interior_mean * 1.15).max(0.0) / 16.0).clamp(0.0, 1.0);
    let band_term = ((band_mean - interior_band_mean * 1.15).max(0.0) / 16.0).clamp(0.0, 1.0);
    let excess_term = ((excess_ratio - 1.15).max(0.0) / 2.0).clamp(0.0, 1.0);
    let p95_term = ((edge_p95 - interior_mean * 2.5 - 4.0).max(0.0) / 30.0).clamp(0.0, 1.0);

    let seam_score = if active {
        (0.35 * raw_term + 0.30 * band_term + 0.25 * excess_term + 0.10 * p95_term).clamp(0.0, 1.0)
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
fn estimate_structure_score(lab: &[[f32; 3]], w: usize, h: usize) -> f32 {
    let mut mags = Vec::with_capacity((w / 2) * (h / 2));
    let step_x = (w / 128).max(1);
    let step_y = (h / 128).max(1);
    let mut y = 1;
    while y + 1 < h {
        let mut x = 1;
        while x + 1 < w {
            let gx = lab[y * w + (x + 1)][0] - lab[y * w + (x - 1)][0];
            let gy = lab[(y + 1) * w + x][0] - lab[(y - 1) * w + x][0];
            mags.push((gx * gx + gy * gy).sqrt());
            x += step_x;
        }
        y += step_y;
    }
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
