use std::collections::BTreeMap;

use rayon::prelude::*;

use crate::buffer::{GrayBuf, NodeOutput, Value};
use crate::math::{lerp, smoothstep, wrap_i32};

/// Precomputed 4-tap bilinear periodic stencil for an upwind displacement vector `(dx_px, dy_px)`.
#[derive(Debug, Clone, Copy)]
struct UpwindStencil {
    ix0: i32,
    iy0: i32,
    ix1: i32,
    iy1: i32,
    w00: f32,
    w10: f32,
    w01: f32,
    w11: f32,
}

impl UpwindStencil {
    fn from_offset(dx_px: f32, dy_px: f32) -> Self {
        let ix0 = dx_px.floor() as i32;
        let iy0 = dy_px.floor() as i32;
        let fx = dx_px - ix0 as f32;
        let fy = dy_px - iy0 as f32;
        Self {
            ix0,
            iy0,
            ix1: ix0 + 1,
            iy1: iy0 + 1,
            w00: (1.0 - fx) * (1.0 - fy),
            w10: fx * (1.0 - fy),
            w01: (1.0 - fx) * fy,
            w11: fx * fy,
        }
    }

    #[inline]
    fn sample(&self, buf: &[f32], x: i32, y: i32, res: u32) -> f32 {
        let w = res as usize;
        let x0 = wrap_i32(x + self.ix0, res) as usize;
        let x1 = wrap_i32(x + self.ix1, res) as usize;
        let r0 = (wrap_i32(y + self.iy0, res) as usize) * w;
        let r1 = (wrap_i32(y + self.iy1, res) as usize) * w;
        self.w00 * buf[r0 + x0]
            + self.w10 * buf[r0 + x1]
            + self.w01 * buf[r1 + x0]
            + self.w11 * buf[r1 + x1]
    }
}

/// Evaluate physically directional downwind-occluded sand drift propagation on a periodic Torus.
///
/// Key invariants:
/// 1. **Deterministic double-buffered ping-pong**: every iteration reads strictly from the prior
///    buffer, guaranteeing bitwise determinism across Rayon threads AND exact Torus shift-restore
///    invariance for any integer pixel translation `(dx, dy)`!
/// 2. **Source-driven & barrier-occluded**: empty low crevices with zero upwind supply stay clean
///    (`T == 0`); tall stone walls higher than incoming candidate sand (`H_stone > S_in`) block
///    incoming flow and create crisp hard contact edges; deep supply spills over low joints/chiseled
///    corners and decays smoothly downwind into feathered soft edges.
/// 3. **Single coherent height**: outputs `H_final = H_stone + T` (plus optional ripple detail
///    strictly inside covered sand), `sand_thickness`, and continuous `sand_coverage`.
#[allow(clippy::too_many_arguments)]
pub fn eval_wind_drift_blend(
    stone_height: &GrayBuf,
    sand_source: &GrayBuf,
    sand_detail: Option<&GrayBuf>,
    wind_angle_deg: f32,
    max_distance: f32,
    sand_elevation: f32,
    source_threshold: f32,
    decay_per_uv: f32,
    occlusion_block: f32,
    lateral_spread: f32,
    coverage_scale: f32,
    edge_crispness: f32,
    detail_strength: f32,
) -> NodeOutput {
    let res = stone_height.width;
    let w = res as usize;
    let total = w * w;

    let dist_uv = max_distance.clamp(0.0, 0.55);
    let max_elev = sand_elevation.clamp(0.20, 1.05);
    let src_thresh = source_threshold.clamp(0.0, 0.95);
    let decay_rate = decay_per_uv.clamp(0.05, 8.0);
    let occ_block = occlusion_block.clamp(0.0, 1.0);
    let lat_spread = lateral_spread.clamp(0.0, 0.85);
    let cov_scale = coverage_scale.clamp(0.006, 0.30);
    let crisp = edge_crispness.clamp(0.0, 0.98);
    let det_str = detail_strength.clamp(0.0, 0.15);

    // 1. Initialize source sand elevation `s_src`:
    //    Only regions where `sand_source > source_threshold` emit candidate sand; elsewhere `0.0`!
    let mut s_src = vec![0.0f32; total];
    let inv_span = 1.0 / (1.0 - src_thresh).max(0.02);
    s_src
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst)| {
            let m = sand_source.data[i];
            if m > src_thresh {
                let t = ((m - src_thresh) * inv_span).clamp(0.0, 1.0);
                // Smooth core ramp so hero sand tongue core sits well above stone while skirts taper cleanly
                let shaped = t.powf(0.68);
                *dst = lerp(0.46 * max_elev, max_elev, shaped);
            } else {
                *dst = 0.0;
            }
        });

    // 2. Deterministic periodic double-buffered downwind propagation.
    //    Scales step_px proportionally when `(dist_uv * res) > 180 * base_step_px` so 2K/4K
    //    cover the full requested `dist_uv` without truncation, while preserving exact Torus
    //    shift-and-restore invariance!
    let base_step_px = if res >= 1024 {
        2.0f32
    } else if res >= 512 {
        1.5f32
    } else {
        1.0f32
    };
    let total_px = dist_uv * res as f32;
    let max_steps = 180.0f32;
    let step_px = if total_px > max_steps * base_step_px {
        total_px / max_steps
    } else {
        base_step_px
    };
    let steps = if step_px > 1e-6 {
        (total_px / step_px).round().clamp(0.0, max_steps) as usize
    } else {
        0
    };
    let step_uv = step_px / (res.max(1) as f32);
    let step_decay = decay_rate * step_uv;
    let lat_decay = step_decay * (1.25 + 0.65 * (1.0 - lat_spread));

    // Wind blows along `(+cos, +sin)`, so upwind source lies along `(-cos, -sin)`!
    let rad = wind_angle_deg.to_radians();
    let lat_ang = (14.0 + 18.0 * lat_spread).to_radians();
    let st_main = UpwindStencil::from_offset(-rad.cos() * step_px, -rad.sin() * step_px);
    let st_left = UpwindStencil::from_offset(
        -(rad + lat_ang).cos() * step_px,
        -(rad + lat_ang).sin() * step_px,
    );
    let st_right = UpwindStencil::from_offset(
        -(rad - lat_ang).cos() * step_px,
        -(rad - lat_ang).sin() * step_px,
    );

    let mut cur = s_src.clone();
    let mut next = vec![0.0f32; total];
    let h_data = &stone_height.data;

    let propagate_ray = |s_up: f32, h_up: f32, base_decay: f32| -> f32 {
        if s_up <= 1e-4 {
            return 0.0;
        }
        let clearance = s_up - h_up;
        // Solid stone wall higher than incoming sand blocks this upwind ray!
        if clearance <= -0.008 {
            if occ_block >= 0.99 {
                return 0.0;
            }
            // Partial bleed only when occlusion_block < 1
            let leak = (1.0 - occ_block) * (-((-clearance) * 18.0)).exp();
            return ((s_up - base_decay * 2.5) * leak).max(0.0);
        }
        // Grazing crest over a tile lip incurs extra barrier drag proportional to occlusion_block
        // and scaled by `step_uv` so physical drag per UV distance is resolution-invariant.
        let clear_t = smoothstep(-0.008, 0.055, clearance);
        let barrier_drag = occ_block * (1.0 - clear_t) * (base_decay * 3.5 + 6.0 * step_uv);
        let propagated = s_up - base_decay - barrier_drag;
        if clear_t < 0.05 && occ_block > 0.5 {
            0.0
        } else {
            propagated.max(0.0)
        }
    };

    for _ in 0..steps {
        next.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let yi = y as i32;
            let row_off = y * w;
            for (x, dst) in row.iter_mut().enumerate() {
                let xi = x as i32;
                let s_m = st_main.sample(&cur, xi, yi, res);
                let h_m = st_main.sample(h_data, xi, yi, res);
                let mut best = propagate_ray(s_m, h_m, step_decay);

                if lat_spread > 0.02 {
                    let s_l = st_left.sample(&cur, xi, yi, res);
                    if s_l > best + lat_decay {
                        let h_l = st_left.sample(h_data, xi, yi, res);
                        best = best.max(propagate_ray(s_l, h_l, lat_decay));
                    }
                    let s_r = st_right.sample(&cur, xi, yi, res);
                    if s_r > best + lat_decay {
                        let h_r = st_right.sample(h_data, xi, yi, res);
                        best = best.max(propagate_ray(s_r, h_r, lat_decay));
                    }
                }

                // Preserve upwind source and current accumulated crest cleanly
                let idx = row_off + x;
                *dst = s_src[idx].max(cur[idx]).max(best);
            }
        });
        std::mem::swap(&mut cur, &mut next);
    }

    // 3. Final physical composition: T = max(0, S - H_stone), H_final = H_stone + T + detail
    let mut out_h = vec![0.0f32; total];
    let mut out_thick = vec![0.0f32; total];
    let mut out_cov = vec![0.0f32; total];

    let norm_thick_inv = 1.0 / (cov_scale * 3.2).max(0.02);
    // Crisp painterly edge shaping around the thin-sand transition while preserving smooth downwind fade
    let cov_lo = lerp(0.0, 0.14, crisp);
    let cov_hi = lerp(1.0, 0.42, crisp);

    out_h
        .par_iter_mut()
        .zip(out_thick.par_iter_mut())
        .zip(out_cov.par_iter_mut())
        .enumerate()
        .for_each(|(i, ((dst_h, dst_t), dst_c))| {
            let hs = h_data[i];
            let s_cand = cur[i];
            let raw_t = (s_cand - hs).max(0.0);

            // Subtle fine brushwork/ripple variation only where sand is present
            let det = sand_detail
                .map(|d| d.data[i] - 0.5)
                .unwrap_or(0.0);

            // Organic lacy painterly edge breakup inside thin sand skirts (strictly zero when raw_t == 0!)
            let in_skirt = smoothstep(0.0, cov_scale * 0.25, raw_t);
            let lace_amp = cov_scale * (0.28 + 0.52 * crisp) * smoothstep(0.0, 0.015, det_str);
            let t_eff = (raw_t + det * lace_amp * in_skirt).max(0.0);
            let norm_cov = (t_eff / cov_scale).clamp(0.0, 1.0);
            let cov = smoothstep(cov_lo, cov_hi, norm_cov);

            // Deep sand builds smooth wind-rippled mound; thin dust follows underlying stone micro-relief!
            let ripple_h = det * det_str * smoothstep(0.08, 0.85, cov);
            *dst_h = (hs + raw_t + ripple_h).clamp(0.0, 1.0);
            *dst_t = (raw_t * norm_thick_inv).clamp(0.0, 1.0);
            *dst_c = cov.clamp(0.0, 1.0);
        });

    let mut ports = BTreeMap::new();
    ports.insert(
        "height".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: out_h,
        }),
    );
    ports.insert(
        "sand_thickness".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: out_thick,
        }),
    );
    ports.insert(
        "sand_coverage".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: out_cov,
        }),
    );
    NodeOutput::multi("height", ports)
}
