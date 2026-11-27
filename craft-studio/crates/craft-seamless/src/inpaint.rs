use std::collections::{BTreeMap, HashSet};

use rayon::prelude::*;

use crate::image_buf::{ImageF32, TileAxis, lab_delta_e, linear_to_srgb, srgb_to_lab};
use crate::pyramid::{from_linear, to_linear};
use crate::quilt::poisson_dirichlet_masked;

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
struct InpaintDiagnostics {
    unique_donors_used: usize,
    total_targets: usize,
    zero_context_targets: usize,
    zero_weight_masked_pixels: usize,
}

/// 50% Offset + Deterministic Onion-Peel Narrow-Band Patch Synthesis (Linear RGB) + Dirichlet Poisson Fusion.
///
/// Leaves ~80-90% of the original interior pixels completely untouched and heals the masked seam
/// band from outside inward so every target patch matches against unmasked/known context border
/// pixels and every masked pixel receives overlapping linear-RGB feathered donor coverage.
pub fn make_seamless_offset_inpaint(
    img: &ImageF32,
    axis: TileAxis,
    band_fraction: f32,
    seed: u64,
    poisson_iters: usize,
) -> ImageF32 {
    make_seamless_offset_inpaint_impl(img, axis, band_fraction, seed, poisson_iters).0
}

#[cfg(not(test))]
type InpaintResult = (ImageF32, ());

#[cfg(test)]
type InpaintResult = (ImageF32, InpaintDiagnostics);

fn make_seamless_offset_inpaint_impl(
    img: &ImageF32,
    axis: TileAxis,
    band_fraction: f32,
    seed: u64,
    poisson_iters: usize,
) -> InpaintResult {
    let w = img.width;
    let h = img.height;
    let wu = w as usize;
    let hu = h as usize;

    let dx = if axis.wraps_x() { (w / 2) as i64 } else { 0 };
    let dy = if axis.wraps_y() { (h / 2) as i64 } else { 0 };

    // Center the original outer seams so they sit cleanly in the interior of `shifted`.
    let shifted = img.offset_wrap(dx, dy, axis);
    let band_frac = band_fraction.clamp(0.03, 0.16);
    let half_bx = if axis.wraps_x() {
        ((w as f32 * band_frac * 0.5).round() as usize).clamp(4, wu / 6)
    } else {
        0
    };
    let half_by = if axis.wraps_y() {
        ((h as f32 * band_frac * 0.5).round() as usize).clamp(4, hu / 6)
    } else {
        0
    };

    let cx = wu / 2;
    let cy = hu / 2;
    let mut masked = vec![false; wu * hu];
    for y in 0..hu {
        let in_y = axis.wraps_y() && y.abs_diff(cy) <= half_by;
        for x in 0..wu {
            let in_x = axis.wraps_x() && x.abs_diff(cx) <= half_bx;
            masked[y * wu + x] = in_x || in_y;
        }
    }

    // Work in linear RGB for patch blending AND keep perceptual Lab for donor context matching.
    let base_lin = to_linear(&shifted);
    let orig_lab: Vec<[f32; 3]> = shifted
        .pixels
        .par_iter()
        .map(|p| srgb_to_lab([p[0], p[1], p[2]]))
        .collect();
    let mut synth_lab = orig_lab.clone();
    let mut known: Vec<bool> = masked.iter().map(|&m| !m).collect();

    // Keep patch radius well-sized for clean context matching AND bounded so donors always exist.
    let max_rad_x = if axis.wraps_x() {
        (wu / 2).saturating_sub(half_bx + 3) / 2
    } else {
        wu / 4
    };
    let max_rad_y = if axis.wraps_y() {
        (hu / 2).saturating_sub(half_by + 3) / 2
    } else {
        hu / 4
    };
    let max_safe_rad = max_rad_x.min(max_rad_y).max(4);
    let patch_rad = half_bx.max(half_by).clamp(6, 24).min(max_safe_rad);
    let stride = ((patch_rad * 2) / 3).max(4);

    let mut accum = vec![[0.0f32; 4]; wu * hu];
    let mut wsum = vec![0.0f32; wu * hu];
    let mut rng = SplitMix64::new(seed ^ ((w as u64) << 32) ^ (h as u64));

    // Precompute clean donor candidate centers strictly outside the masked cross with patch margin.
    let margin_x = if axis.wraps_x() {
        half_bx + patch_rad + 1
    } else {
        patch_rad + 1
    };
    let margin_y = if axis.wraps_y() {
        half_by + patch_rad + 1
    } else {
        patch_rad + 1
    };
    let mut donors = Vec::new();
    let cand_step_x = (wu / 28).max(3);
    let cand_step_y = (hu / 28).max(3);

    let mut sy = patch_rad + 1;
    while sy + patch_rad + 1 < hu {
        let clear_y = !axis.wraps_y() || sy.abs_diff(cy) > margin_y;
        let mut sx = patch_rad + 1;
        while sx + patch_rad + 1 < wu {
            let clear_x = !axis.wraps_x() || sx.abs_diff(cx) > margin_x;
            if clear_x && clear_y {
                donors.push((sx, sy));
            }
            sx += cand_step_x;
        }
        sy += cand_step_y;
    }

    // Fallback donor candidates if the image is very small.
    if donors.is_empty() {
        let qx1 = (wu / 4).clamp(patch_rad.min(wu - 1), wu.saturating_sub(1));
        let qy1 = (hu / 4).clamp(patch_rad.min(hu - 1), hu.saturating_sub(1));
        let qx3 = ((3 * wu) / 4).clamp(0, wu.saturating_sub(1));
        let qy3 = ((3 * hu) / 4).clamp(0, hu.saturating_sub(1));
        donors.push((qx1, qy1));
        if (qx3, qy3) != (qx1, qy1) {
            donors.push((qx3, qy3));
        }
    }

    // Build onion-peel target layers (outside -> inward):
    // 1. Vertical arm outside horizontal band (if wraps_x)
    // 2. Horizontal arm outside vertical band (if wraps_y)
    // 3. Central cross intersection box peeled ring-by-ring from perimeter to center (if Both)
    let mut layers: Vec<Vec<(usize, usize)>> = Vec::new();

    if axis.wraps_x() {
        let arm_ys = arm_positions(
            hu,
            stride,
            patch_rad,
            axis.wraps_y().then_some((cy, half_by)),
        );
        for d in peel_offsets(half_bx, stride) {
            let mut layer = Vec::with_capacity(arm_ys.len() * 2);
            for &ty in &arm_ys {
                layer.push((cx.saturating_sub(d), ty));
                if d > 0 && cx + d < wu {
                    layer.push((cx + d, ty));
                }
            }
            if !layer.is_empty() {
                layers.push(layer);
            }
        }
    }

    if axis.wraps_y() {
        let arm_xs = arm_positions(
            wu,
            stride,
            patch_rad,
            axis.wraps_x().then_some((cx, half_bx)),
        );
        for d in peel_offsets(half_by, stride) {
            let mut layer = Vec::with_capacity(arm_xs.len() * 2);
            for &tx in &arm_xs {
                layer.push((tx, cy.saturating_sub(d)));
                if d > 0 && cy + d < hu {
                    layer.push((tx, cy + d));
                }
            }
            if !layer.is_empty() {
                layers.push(layer);
            }
        }
    }

    if axis.wraps_x() && axis.wraps_y() {
        let mut box_xs = Vec::new();
        for d in peel_offsets(half_bx, stride) {
            box_xs.push(cx.saturating_sub(d));
            if d > 0 && cx + d < wu {
                box_xs.push(cx + d);
            }
        }
        let mut box_ys = Vec::new();
        for d in peel_offsets(half_by, stride) {
            box_ys.push(cy.saturating_sub(d));
            if d > 0 && cy + d < hu {
                box_ys.push(cy + d);
            }
        }
        let mut rings: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for &ty in &box_ys {
            let dy_in = half_by.saturating_sub(ty.abs_diff(cy));
            for &tx in &box_xs {
                let dx_in = half_bx.saturating_sub(tx.abs_diff(cx));
                let depth = dx_in.min(dy_in);
                rings.entry(depth).or_default().push((tx, ty));
            }
        }
        for (_, ring_targets) in rings {
            if !ring_targets.is_empty() {
                layers.push(ring_targets);
            }
        }
    }

    // Build symmetric sample offset list covering both -patch_rad and +patch_rad edges.
    let sample_step = (patch_rad / 4).max(1) as isize;
    let pr = patch_rad as isize;
    let mut sample_offs = Vec::new();
    let mut o = -pr;
    while o <= pr {
        sample_offs.push(o);
        o += sample_step;
    }
    if sample_offs.last().copied() != Some(pr) {
        sample_offs.push(pr);
    }

    let mut used_donors: HashSet<(usize, usize)> = HashSet::new();
    let mut total_targets = 0usize;
    let mut zero_context_targets = 0usize;
    let inv_r = 1.0 / (patch_rad as f32 + 1.0);

    for layer in &layers {
        let mut touched = Vec::new();

        for &(tx, ty) in layer {
            total_targets += 1;
            let mut best_donor = donors[0];
            let mut best_err = f32::INFINITY;
            let mut had_context = false;

            // Deterministic subsample up to 64 donors for speed + diversity.
            let num_checks = donors.len().min(64);
            for check in 0..num_checks {
                let idx = if donors.len() <= 64 {
                    check
                } else {
                    (rng.next_u64() as usize) % donors.len()
                };
                let (dx_c, dy_c) = donors[idx];
                let mut err = 0.0f32;
                let mut count = 0u32;

                for &oy in &sample_offs {
                    let py = wrap_or_clamp(ty as isize + oy, hu, axis.wraps_y());
                    let qy = wrap_or_clamp(dy_c as isize + oy, hu, axis.wraps_y());
                    let p_row = py * wu;
                    let q_row = qy * wu;
                    for &ox in &sample_offs {
                        let px = wrap_or_clamp(tx as isize + ox, wu, axis.wraps_x());
                        let p_idx = p_row + px;
                        if known[p_idx] {
                            let qx = wrap_or_clamp(dx_c as isize + ox, wu, axis.wraps_x());
                            let de = lab_delta_e(synth_lab[p_idx], orig_lab[q_row + qx]);
                            err += de * de;
                            count += 1;
                        }
                    }
                }

                if count > 0 {
                    had_context = true;
                    let mean_err = err / count as f32;
                    if mean_err < best_err {
                        best_err = mean_err;
                        best_donor = (dx_c, dy_c);
                    }
                }
            }

            if !had_context {
                zero_context_targets += 1;
            }
            used_donors.insert(best_donor);

            // Feather-splat best donor in LINEAR RGB into the masked patch accumulator.
            let (dx_c, dy_c) = best_donor;
            for oy in -pr..=pr {
                let wy = (1.0 - (oy.unsigned_abs() as f32) * inv_r).max(0.05);
                let py = wrap_or_clamp(ty as isize + oy, hu, axis.wraps_y());
                let qy = wrap_or_clamp(dy_c as isize + oy, hu, axis.wraps_y());
                let p_row = py * wu;
                let q_row = qy * wu;
                for ox in -pr..=pr {
                    let px = wrap_or_clamp(tx as isize + ox, wu, axis.wraps_x());
                    let p_idx = p_row + px;
                    if !masked[p_idx] {
                        continue;
                    }
                    let wx = (1.0 - (ox.unsigned_abs() as f32) * inv_r).max(0.05);
                    let wt = wx * wy;
                    let qx = wrap_or_clamp(dx_c as isize + ox, wu, axis.wraps_x());
                    let src_lin = base_lin.pixels[q_row + qx];
                    for c in 0..4 {
                        accum[p_idx][c] += src_lin[c] * wt;
                    }
                    wsum[p_idx] += wt;
                    touched.push(p_idx);
                }
            }
        }

        // Promote newly synthesized pixels to `known` and refresh their Lab context for inner layers.
        touched.sort_unstable();
        touched.dedup();
        for p_idx in touched {
            let ws = wsum[p_idx];
            if ws > 1e-6 {
                let inv = 1.0 / ws;
                let srgb = [
                    linear_to_srgb((accum[p_idx][0] * inv).clamp(0.0, 1.0)),
                    linear_to_srgb((accum[p_idx][1] * inv).clamp(0.0, 1.0)),
                    linear_to_srgb((accum[p_idx][2] * inv).clamp(0.0, 1.0)),
                ];
                synth_lab[p_idx] = srgb_to_lab(srgb);
                known[p_idx] = true;
            }
        }
    }

    let mut patch_lin = base_lin.clone();
    let mut zero_weight_masked_pixels = 0usize;
    for i in 0..(wu * hu) {
        if masked[i] {
            if wsum[i] > 1e-6 {
                let inv = 1.0 / wsum[i];
                for c in 0..4 {
                    patch_lin.pixels[i][c] = (accum[i][c] * inv).clamp(0.0, 1.0);
                }
            } else {
                zero_weight_masked_pixels += 1;
            }
        }
    }

    // Fuse the synthesized linear-RGB seam band cleanly into untouched original pixels via Dirichlet Poisson solve.
    let fused_lin = poisson_dirichlet_masked(
        &base_lin,
        &patch_lin,
        &masked,
        axis,
        poisson_iters.clamp(30, 350),
    );
    let fused_srgb = from_linear(&fused_lin);

    // Shift back to preserve original composition framing.
    let out = fused_srgb.offset_wrap(-dx, -dy, axis);

    #[cfg(test)]
    {
        (
            out,
            InpaintDiagnostics {
                unique_donors_used: used_donors.len(),
                total_targets,
                zero_context_targets,
                zero_weight_masked_pixels,
            },
        )
    }

    #[cfg(not(test))]
    {
        let _ = (used_donors, total_targets, zero_context_targets, zero_weight_masked_pixels);
        (out, ())
    }
}

/// Generate descending onion-peel distances from `half_band` down to `0` by `stride`.
fn peel_offsets(half_band: usize, stride: usize) -> Vec<usize> {
    let step = stride.max(1);
    let mut offs = Vec::new();
    let mut d = half_band;
    loop {
        offs.push(d);
        if d == 0 {
            break;
        }
        d = d.saturating_sub(step);
    }
    offs
}

/// Generate 1D target centers along an arm covering `[0..len)` (optionally excluding the
/// perpendicular band `[center - half_excl ..= center + half_excl]`).
fn arm_positions(
    len: usize,
    stride: usize,
    patch_rad: usize,
    exclude_center: Option<(usize, usize)>,
) -> Vec<usize> {
    let step = stride.max(1);
    let mut out = Vec::new();
    let mut push_segment = |start: usize, end: usize| {
        if start >= end {
            return;
        }
        let mut p = start;
        while p < end {
            out.push(p);
            p += step;
        }
        let last = out.last().copied().unwrap_or(start);
        if last + patch_rad < end {
            out.push(end - 1);
        }
    };

    if let Some((center, half_excl)) = exclude_center {
        let seg1_end = center.saturating_sub(half_excl);
        let seg2_start = (center + half_excl + 1).min(len);
        push_segment(0, seg1_end);
        push_segment(seg2_start, len);
    } else {
        push_segment(0, len);
    }
    out
}

#[inline]
fn wrap_or_clamp(v: isize, len: usize, wrap: bool) -> usize {
    if wrap {
        v.rem_euclid(len as isize) as usize
    } else {
        v.clamp(0, len.saturating_sub(1) as isize) as usize
    }
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9E37_79B9_7F4A_7C15))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::analyze_seams;

    fn make_varied_non_seamless(w: u32, h: u32) -> ImageF32 {
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            let yn = y as f32 / h as f32;
            for x in 0..w {
                let xn = x as f32 / w as f32;
                let wave = 0.24 * (xn * 13.7 + yn * 7.3).sin()
                    + 0.16 * (xn * 29.1 - yn * 21.3).cos()
                    + 0.10 * ((xn * 47.0).sin() * (yn * 43.0).cos());
                let ramp = 0.28 * xn - 0.20 * yn;
                let r = (0.48 + wave + ramp).clamp(0.05, 0.95);
                let g = (0.42 + wave * 0.75 - ramp * 0.5).clamp(0.05, 0.95);
                let b = (0.35 + wave * 0.60 + ramp * 0.8).clamp(0.05, 0.95);
                pixels.push([r, g, b, 1.0]);
            }
        }
        ImageF32::from_pixels(w, h, pixels).unwrap_or_else(|_| unreachable!())
    }

    fn assert_inpaint_regression(size: u32) {
        let img = make_varied_non_seamless(size, size);
        let before = analyze_seams(&img, TileAxis::Both, false);
        let (out, diag) = make_seamless_offset_inpaint_impl(&img, TileAxis::Both, 0.09, 42, 120);
        let after = analyze_seams(&out, TileAxis::Both, false);

        assert!(
            diag.total_targets > 0,
            "{size}px: expected positive target count"
        );
        assert_eq!(
            diag.zero_context_targets, 0,
            "{size}px: every target must have known context pixels"
        );
        assert_eq!(
            diag.zero_weight_masked_pixels, 0,
            "{size}px: zero masked pixels may have wsum == 0"
        );
        assert!(
            diag.unique_donors_used >= 4,
            "{size}px: expected diverse matched donors (not always donors[0]), got {}",
            diag.unique_donors_used
        );
        assert!(
            after.overall_seam_score < before.overall_seam_score * 0.40,
            "{size}px: expected significant seam reduction: before={}, after={}",
            before.overall_seam_score,
            after.overall_seam_score
        );
    }

    #[test]
    fn offset_inpaint_256_uses_diverse_donors_and_heals_all_masked_pixels() {
        assert_inpaint_regression(256);
    }

    #[test]
    fn offset_inpaint_512_uses_diverse_donors_and_heals_all_masked_pixels() {
        assert_inpaint_regression(512);
    }
}
