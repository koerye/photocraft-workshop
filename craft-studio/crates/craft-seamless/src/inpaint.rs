use crate::image_buf::{ImageF32, TileAxis, lab_delta_e, srgb_to_lab};
use crate::pyramid::{from_linear, to_linear};
use crate::quilt::poisson_dirichlet_masked;

/// 50% Offset + Deterministic Narrow-Band Patch Synthesis + Dirichlet Poisson Fusion.
///
/// Leaves ~80-90% of the original interior pixels completely untouched and only
/// heals a narrow seam band by matching clean donor patches from the interior.
pub fn make_seamless_offset_inpaint(
    img: &ImageF32,
    axis: TileAxis,
    band_fraction: f32,
    seed: u64,
    poisson_iters: usize,
) -> ImageF32 {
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

    let lab: Vec<[f32; 3]> = shifted
        .pixels
        .iter()
        .map(|p| srgb_to_lab([p[0], p[1], p[2]]))
        .collect();

    // Synthesize donor texture inside the masked band via overlapping matched patches.
    let patch_rad = half_bx.max(half_by).clamp(6, 20);
    let patch_size = patch_rad * 2 + 1;
    let stride = (patch_rad).max(4);

    let mut accum = vec![[0.0f32; 4]; wu * hu];
    let mut wsum = vec![0.0f32; wu * hu];
    let mut rng = SplitMix64::new(seed ^ ((w as u64) << 32) ^ (h as u64));

    // Precompute clean donor candidate centers (strictly outside the masked cross with margin).
    let margin_x = if axis.wraps_x() { half_bx + patch_rad + 2 } else { patch_rad + 1 };
    let margin_y = if axis.wraps_y() { half_by + patch_rad + 2 } else { patch_rad + 1 };
    let mut donors = Vec::new();
    let cand_step_x = (wu / 24).max(3);
    let cand_step_y = (hu / 24).max(3);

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

    // Fallback donor list if the image is very small.
    if donors.is_empty() {
        donors.push(((wu / 4).max(patch_rad), (hu / 4).max(patch_rad)));
    }

    // Collect patch centers covering the masked bands.
    let mut targets = Vec::new();
    if axis.wraps_x() {
        let mut ty = 0usize;
        while ty < hu {
            targets.push((cx, ty));
            ty += stride;
        }
    }
    if axis.wraps_y() {
        let mut tx = 0usize;
        while tx < wu {
            if !axis.wraps_x() || tx.abs_diff(cx) > stride / 2 {
                targets.push((tx, cy));
            }
            tx += stride;
        }
    }

    // Match each target patch against clean donors using unmasked boundary pixels around the patch.
    let sample_step = (patch_rad / 4).max(1);
    for &(tx, ty) in &targets {
        let mut best_donor = donors[0];
        let mut best_err = f32::INFINITY;

        // Deterministic subsample up to 64 donors for speed + quality.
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

            let mut oy = -(patch_rad as isize);
            while oy <= patch_rad as isize {
                let mut ox = -(patch_rad as isize);
                while ox <= patch_rad as isize {
                    let px = wrap_or_clamp(tx as isize + ox, wu, axis.wraps_x());
                    let py = wrap_or_clamp(ty as isize + oy, hu, axis.wraps_y());
                    if !masked[py * wu + px] {
                        let qx = wrap_or_clamp(dx_c as isize + ox, wu, axis.wraps_x());
                        let qy = wrap_or_clamp(dy_c as isize + oy, hu, axis.wraps_y());
                        let de = lab_delta_e(lab[py * wu + px], lab[qy * wu + qx]);
                        err += de * de;
                        count += 1;
                    }
                    ox += sample_step as isize;
                }
                oy += sample_step as isize;
            }

            if count > 0 {
                let mean_err = err / count as f32;
                if mean_err < best_err {
                    best_err = mean_err;
                    best_donor = (dx_c, dy_c);
                }
            }
        }

        // Feather-splat best donor into the masked patch accumulator.
        let (dx_c, dy_c) = best_donor;
        let inv_r = 1.0 / (patch_rad as f32 + 1.0);
        for oy in -(patch_rad as isize)..=(patch_rad as isize) {
            let wy = (1.0 - (oy.unsigned_abs() as f32) * inv_r).max(0.05);
            let py = wrap_or_clamp(ty as isize + oy, hu, axis.wraps_y());
            let qy = wrap_or_clamp(dy_c as isize + oy, hu, axis.wraps_y());
            for ox in -(patch_rad as isize)..=(patch_rad as isize) {
                let px = wrap_or_clamp(tx as isize + ox, wu, axis.wraps_x());
                let p_idx = py * wu + px;
                if !masked[p_idx] {
                    continue;
                }
                let wx = (1.0 - (ox.unsigned_abs() as f32) * inv_r).max(0.05);
                let wt = wx * wy;
                let qx = wrap_or_clamp(dx_c as isize + ox, wu, axis.wraps_x());
                let src_px = shifted.pixels[qy * wu + qx];
                for c in 0..4 {
                    accum[p_idx][c] += src_px[c] * wt;
                }
                wsum[p_idx] += wt;
            }
        }
    }

    let mut patch_srgb = shifted.clone();
    for i in 0..(wu * hu) {
        if masked[i] && wsum[i] > 1e-6 {
            let inv = 1.0 / wsum[i];
            for c in 0..4 {
                patch_srgb.pixels[i][c] = (accum[i][c] * inv).clamp(0.0, 1.0);
            }
        }
    }

    let _ = patch_size; // documented patch window size

    // Fuse the synthesized seam band cleanly into untouched original pixels via Dirichlet Poisson solve.
    let base_lin = to_linear(&shifted);
    let patch_lin = to_linear(&patch_srgb);
    let fused_lin = poisson_dirichlet_masked(&base_lin, &patch_lin, &masked, axis, poisson_iters.clamp(30, 350));
    let fused_srgb = from_linear(&fused_lin);

    // Shift back to preserve original composition framing.
    fused_srgb.offset_wrap(-dx, -dy, axis)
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
