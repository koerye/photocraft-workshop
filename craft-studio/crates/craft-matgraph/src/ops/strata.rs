//! Pure-A Sculpted Rock & Geological Strata procedural operators (100% periodic on Torus).
//!
//! Architecture verified by Multi-AI Stage-5 Sign-Off & Phase-0 3-Seed Visual Closure:
//! - [`eval_planar_voronoi_strata`]: 3-stage internal pipeline (bounded periodic rotated-anisotropic
//!   Laguerre-Voronoi partition -> exact unwrapped affine planes -> sub-pixel analytic bisector
//!   one-sided low-plate steep cliff walls).
//! - [`eval_ridge_chisel_bevel`]: Strictly 3 inputs (`height`, `lip_dist`, `lip_drop`) using
//!   zero-drift C1 positive-hinge subtraction (`strength == 0` and out-of-support exact identity).
//! - [`eval_stress_fracture_trace`]: Strictly 5 inputs (`height`, `lip_dist`, `lip_drop`,
//!   `lip_dir_x`, `lip_dir_y`) tracing resolution-independent high-stress branching fractures
//!   inward into high plates with tapered width, endpoint-tapered micro-step, and sand-fill mask.

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use rayon::prelude::*;

use crate::buffer::{GrayBuf, NodeOutput, Value};
use crate::math::{hash2_f32, hash_u64, periodic_fbm, torus_delta};
use crate::ops::tone::soft_positive_hinge;

// ============================================================================
// Deterministic lightweight RNG (SplitMix64-derived, zero external crate deps)
// ============================================================================

struct DetRng(u64);

impl DetRng {
    fn new(seed: u64) -> Self {
        Self(hash_u64(seed ^ 0x9E37_79B9_7F4A_7C15))
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        hash_u64(self.0)
    }

    #[inline]
    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / ((1u64 << 24) as f32)
    }

    #[inline]
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

// ============================================================================
// 1. PlanarVoronoiStrata (3 Clean Internal Stages, Streaming Rayon 2-Pass)
// ============================================================================

#[derive(Debug, Clone)]
struct StrataSite {
    su: f32,
    sv: f32,
    weight: f32,
    plate_hash: f32,
}

#[derive(Debug, Clone)]
struct FittedPlate {
    active: bool,
    z: f32,
    gx: f32,
    gy: f32,
}

/// Stage 1 helper: generate staggered periodic Laguerre-Voronoi sites on `[0, 1)^2`.
fn stage1_generate_sites(
    nx: u32,
    ny: u32,
    stagger: f32,
    jitter: f32,
    weight_random: f32,
    seed: u64,
) -> Vec<StrataSite> {
    let mut rng = DetRng::new(seed ^ 0x517C_C1B7_2722_0A95);
    let jit = jitter.clamp(0.0, 0.95) * 0.5;
    let w_amp = weight_random.clamp(0.0, 0.12);
    let mut sites = Vec::with_capacity((nx * ny) as usize);
    for iy in 0..ny {
        let row_stag = if iy % 2 == 1 { stagger } else { 0.0 };
        for ix in 0..nx {
            let su = ((ix as f32 + 0.5 + row_stag + rng.range(-jit, jit)) / nx as f32).rem_euclid(1.0);
            let sv = ((iy as f32 + 0.5 + rng.range(-jit, jit)) / ny as f32).rem_euclid(1.0);
            let weight = rng.range(-w_amp * 0.72, w_amp);
            let plate_hash = 0.05 + 0.90 * hash2_f32(ix as i32, iy as i32, seed ^ 0xA5A5_1357);
            sites.push(StrataSite {
                su,
                sv,
                weight,
                plate_hash,
            });
        }
    }
    sites
}

/// Evaluate minimum periodic rotated-anisotropic Laguerre score and exact unwrapped offset
/// `(score, dx_warped, dy_warped, dx_raw, dy_raw)` for one site at pixel `(u, v)`.
#[inline]
#[allow(clippy::too_many_arguments)]
fn eval_site_periodic(
    site: &StrataSite,
    uw: f32,
    vw: f32,
    du_w: f32,
    dv_w: f32,
    ca: f32,
    sa: f32,
    elong_y: f32,
    r_search: i32,
) -> (f32, f32, f32, f32, f32) {
    let mut best_s = f32::INFINITY;
    let mut best_dx = 0.0f32;
    let mut best_dy = 0.0f32;
    for ky in -r_search..=r_search {
        let dy = vw - (site.sv + ky as f32);
        for kx in -r_search..=r_search {
            let dx = uw - (site.su + kx as f32);
            let rx = ca * dx - sa * dy;
            let ry = (sa * dx + ca * dy) * elong_y;
            let s = rx * rx + ry * ry - site.weight;
            if s < best_s {
                best_s = s;
                best_dx = dx;
                best_dy = dy;
            }
        }
    }
    // Exact unwarped offset relative to the EXACT SAME winning periodic site copy:
    // eliminates +-0.5 wrap discontinuities even when elongated cells span > 0.5 UV!
    (best_s, best_dx, best_dy, best_dx - du_w, best_dy - dv_w)
}

/// Periodic rotated-anisotropic Laguerre-Voronoi affine-plane strata generator with exact
/// sub-pixel analytic bisector one-sided steep cliff drops on the low-plate side.
#[allow(clippy::too_many_arguments)]
pub fn eval_planar_voronoi_strata(
    res: u32,
    elevation_prior: Option<&GrayBuf>,
    warp_x: Option<&GrayBuf>,
    warp_y: Option<&GrayBuf>,
    count_x: u32,
    count_y: u32,
    stagger: f32,
    jitter: f32,
    angle_deg: f32,
    elong_y: f32,
    weight_random: f32,
    warp_intensity: f32,
    tier_snap: f32,
    tier_steps: f32,
    height_random: f32,
    tilt_strength: f32,
    wall_scale: f32,
    min_wall: f32,
    max_wall: f32,
    wall_gamma: f32,
    lip_threshold: f32,
    lip_rounding: f32,
    seed: u64,
) -> NodeOutput {
    let nx = count_x.clamp(1, 16);
    let ny = count_y.clamp(1, 16);
    let elong = elong_y.clamp(0.25, 1.0);
    let rad = angle_deg.to_radians();
    let ca = rad.cos();
    let sa = rad.sin();
    let elong2 = elong * elong;
    // Bounded integer-shift search guarantees exact periodicity for any rotation & anisotropy >= 0.25
    let r_search = ((1.0 / elong).ceil() as i32).clamp(1, 3);
    let warp_amp = warp_intensity.clamp(0.0, 0.20);
    let w_min = min_wall.clamp(0.002, 0.15);
    let w_max = max_wall.clamp(w_min, 0.25);
    let w_scale = wall_scale.clamp(0.0, 0.80);
    let w_gamma = wall_gamma.clamp(0.5, 6.0);
    let lip_thr = lip_threshold.clamp(0.005, 0.50);
    let lip_rnd = lip_rounding.clamp(0.0, 0.03);

    // ===== Stage 1: Periodic Laguerre-Voronoi Site Generation & Winning Plate Pass =====
    let sites = stage1_generate_sites(nx, ny, stagger, jitter, weight_random, seed);
    let n_sites = sites.len();
    let w_usize = res as usize;
    let inv_res = 1.0 / res as f32;

    // Precompute prior gradient step (resolution-independent 1/128 UV)
    let grad_step = ((res as f32 / 128.0).round() as i32).max(1);
    let inv_2step_uv = 1.0 / (2.0 * grad_step as f32 * inv_res);

    // Pass 1 (parallel per row): assign winning plate ID and accumulate per-plate prior statistics
    struct RowStats {
        labels: Vec<u16>,
        counts: Vec<u64>,
        sum_z: Vec<f64>,
        sum_gx: Vec<f64>,
        sum_gy: Vec<f64>,
    }

    let row_stats: Vec<RowStats> = (0..res)
        .into_par_iter()
        .map(|y| {
            let v = (y as f32 + 0.5) * inv_res;
            let yi = y as i32;
            let mut labels = vec![0u16; w_usize];
            let mut counts = vec![0u64; n_sites];
            let mut sum_z = vec![0.0f64; n_sites];
            let mut sum_gx = vec![0.0f64; n_sites];
            let mut sum_gy = vec![0.0f64; n_sites];

            for x in 0..res {
                let u = (x as f32 + 0.5) * inv_res;
                let idx = (y as usize) * w_usize + (x as usize);
                let du_w = warp_x.map_or(0.0, |wx| (wx.data[idx] - 0.5) * 2.0 * warp_amp);
                let dv_w = warp_y.map_or(0.0, |wy| (wy.data[idx] - 0.5) * 2.0 * warp_amp);
                let uw = (u + du_w).rem_euclid(1.0);
                let vw = (v + dv_w).rem_euclid(1.0);

                let mut win_i = 0usize;
                let mut best_s = f32::INFINITY;
                for (i, site) in sites.iter().enumerate() {
                    let (s, _, _, _, _) =
                        eval_site_periodic(site, uw, vw, du_w, dv_w, ca, sa, elong, r_search);
                    if s < best_s {
                        best_s = s;
                        win_i = i;
                    }
                }
                labels[x as usize] = win_i as u16;
                counts[win_i] += 1;

                if let Some(pr) = elevation_prior {
                    let xi = x as i32;
                    sum_z[win_i] += pr.data[idx] as f64;
                    let gx = (pr.get_wrap(xi + grad_step, yi) - pr.get_wrap(xi - grad_step, yi))
                        * inv_2step_uv;
                    let gy = (pr.get_wrap(xi, yi + grad_step) - pr.get_wrap(xi, yi - grad_step))
                        * inv_2step_uv;
                    sum_gx[win_i] += gx as f64;
                    sum_gy[win_i] += gy as f64;
                }
            }

            RowStats {
                labels,
                counts,
                sum_z,
                sum_gx,
                sum_gy,
            }
        })
        .collect();

    let mut total_counts = vec![0u64; n_sites];
    let mut total_z = vec![0.0f64; n_sites];
    let mut total_gx = vec![0.0f64; n_sites];
    let mut total_gy = vec![0.0f64; n_sites];
    let mut label_buf = vec![0u16; w_usize * w_usize];

    for (y, rs) in row_stats.into_iter().enumerate() {
        let off = y * w_usize;
        label_buf[off..off + w_usize].copy_from_slice(&rs.labels);
        for i in 0..n_sites {
            total_counts[i] += rs.counts[i];
            total_z[i] += rs.sum_z[i];
            total_gx[i] += rs.sum_gx[i];
            total_gy[i] += rs.sum_gy[i];
        }
    }

    // ===== Stage 2: Fit Exact Per-Plate Affine Plane Parameters =====
    let mut rng_plane = DetRng::new(seed ^ 0x3C6E_F372_FE94_F82B);
    let t_snap = tier_snap.clamp(0.0, 1.0);
    let t_steps = tier_steps.clamp(1.0, 12.0);
    let h_rnd = height_random.clamp(0.0, 0.45);
    let tilt = tilt_strength.clamp(0.0, 0.80);
    let min_active_px = ((res as u64 * res as u64) / 10_000).max(4);

    let mut plates = Vec::with_capacity(n_sites);
    for i in 0..n_sites {
        let cnt = total_counts[i];
        let active = cnt >= min_active_px;
        let base_mz = if elevation_prior.is_some() && cnt > 0 {
            (total_z[i] / cnt as f64) as f32
        } else {
            rng_plane.range(0.18, 0.82)
        };
        let tier = (base_mz * t_steps).round() / t_steps;
        let z = (base_mz * (1.0 - t_snap) + tier * t_snap + rng_plane.range(-h_rnd, h_rnd))
            .clamp(0.08, 0.92);

        let (pr_gx, pr_gy) = if elevation_prior.is_some() && cnt > 0 {
            (
                (total_gx[i] / cnt as f64) as f32 * 0.16,
                (total_gy[i] / cnt as f64) as f32 * 0.10,
            )
        } else {
            (0.0, 0.0)
        };
        let gx = (pr_gx + rng_plane.range(-tilt, tilt)).clamp(-0.42, 0.42);
        let gy = (pr_gy + rng_plane.range(-tilt * 0.62, tilt * 0.62)).clamp(-0.28, 0.28);

        plates.push(FittedPlate { active, z, gx, gy });
    }

    // ===== Stage 3: Sub-Pixel Analytic Bisector One-Sided Steep Cliff Walls =====
    struct RowOutputs {
        height: Vec<f32>,
        plate_id: Vec<f32>,
        cliff_wall: Vec<f32>,
        lip_dist: Vec<f32>,
        lip_drop: Vec<f32>,
        lip_dir_x: Vec<f32>,
        lip_dir_y: Vec<f32>,
    }

    let rows_out: Vec<RowOutputs> = (0..res)
        .into_par_iter()
        .map(|y| {
            let v = (y as f32 + 0.5) * inv_res;
            let row_off = (y as usize) * w_usize;
            let mut r_h = vec![0.0f32; w_usize];
            let mut r_id = vec![0.0f32; w_usize];
            let mut r_cw = vec![0.0f32; w_usize];
            let mut r_ld = vec![1.0f32; w_usize];
            let mut r_lp = vec![0.0f32; w_usize];
            let mut r_dx = vec![0.5f32; w_usize];
            let mut r_dy = vec![0.5f32; w_usize];

            let mut site_eval = vec![(0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32); n_sites];

            for x in 0..res {
                let xi = x as usize;
                let u = (x as f32 + 0.5) * inv_res;
                let idx = row_off + xi;
                let du_w = warp_x.map_or(0.0, |wx| (wx.data[idx] - 0.5) * 2.0 * warp_amp);
                let dv_w = warp_y.map_or(0.0, |wy| (wy.data[idx] - 0.5) * 2.0 * warp_amp);
                let uw = (u + du_w).rem_euclid(1.0);
                let vw = (v + dv_w).rem_euclid(1.0);

                let win_i = label_buf[idx] as usize;
                for (i, site) in sites.iter().enumerate() {
                    site_eval[i] =
                        eval_site_periodic(site, uw, vw, du_w, dv_w, ca, sa, elong, r_search);
                }

                let (win_s, win_dx, win_dy, win_dx_r, win_dy_r) = site_eval[win_i];
                let own_p = &plates[win_i];
                let own_h = own_p.z + own_p.gx * win_dx_r + own_p.gy * win_dy_r;

                let mut h_val = own_h;
                let mut cw_val = 0.0f32;
                let mut best_lip_d = 1.0f32;
                let mut best_lip_drop = 0.0f32;
                let mut best_dir_x = 0.0f32;
                let mut best_dir_y = 0.0f32;

                for j in 0..n_sites {
                    if j == win_i || !plates[j].active {
                        continue;
                    }
                    let (sj, j_dx, j_dy, j_dx_r, j_dy_r) = site_eval[j];
                    let score_diff = (sj - win_s).max(0.0);

                    // Bisector normal in UV space under rotated anisotropic metric M = R^T diag(1, elong^2) R
                    let cdx = j_dx - win_dx;
                    let cdy = j_dy - win_dy;
                    let rcx = ca * cdx - sa * cdy;
                    let rcy = (sa * cdx + ca * cdy) * elong2;
                    let nx_b = ca * rcx + sa * rcy;
                    let ny_b = -sa * rcx + ca * rcy;
                    let nlen = (nx_b * nx_b + ny_b * ny_b).sqrt().max(1e-6);
                    let d_uv = score_diff / (2.0 * nlen);

                    // Fast rejection outside both cliff wall & lip tracking radii
                    let search_lim = (w_max * 1.05).max(0.11);
                    if d_uv >= search_lim {
                        continue;
                    }

                    let pj = plates[j].z + plates[j].gx * j_dx_r + plates[j].gy * j_dy_r;
                    let delta = pj - own_h;

                    // Case A: Low-plate side (neighbor j is strictly higher -> one-sided steep cliff wall!)
                    if delta > 0.003 {
                        let w_loc = (w_min + delta * w_scale).clamp(w_min, w_max);
                        if d_uv < w_loc {
                            let t = (d_uv / w_loc).clamp(0.0, 1.0);
                            let r_prof = 1.0 - (1.0 - t).powf(w_gamma);
                            // Match the high-side lip easing EXACTLY at d_uv = 0 so height is C0-continuous
                            // across the Voronoi boundary (zero 1px staircase step discontinuity!).
                            let lip_ease = if lip_rnd > 1e-5 && delta > lip_thr {
                                0.011 * delta
                            } else {
                                0.0
                            };
                            let pj_top = pj - lip_ease;
                            let cand = pj_top * (1.0 - r_prof) + own_h * r_prof;
                            if cand > h_val {
                                h_val = cand;
                                let dn = ((delta - 0.05) * 3.0).clamp(0.0, 1.0);
                                cw_val = cw_val.max((1.0 - r_prof) * dn);
                            }
                        }
                    } else if delta < -lip_thr && d_uv < best_lip_d {
                        // Case B: High-plate side (neighbor j is substantially lower -> record lip metadata)
                        best_lip_d = d_uv;
                        best_lip_drop = -delta;
                        best_dir_x = nx_b / nlen;
                        best_dir_y = ny_b / nlen;
                    }
                }

                // Subtle convex micro-lip easing strictly on major high-side cliff lips
                if lip_rnd > 1e-5 && best_lip_d < lip_rnd {
                    let lip_soft = (1.0 - best_lip_d / lip_rnd).clamp(0.0, 1.0);
                    h_val -= 0.011 * best_lip_drop * lip_soft * lip_soft;
                }

                r_h[xi] = h_val.clamp(0.0, 1.0);
                r_id[xi] = sites[win_i].plate_hash;
                r_cw[xi] = cw_val.clamp(0.0, 1.0);
                r_ld[xi] = best_lip_d.clamp(0.0, 1.0);
                r_lp[xi] = best_lip_drop.clamp(0.0, 1.0);
                if best_lip_drop > 0.0 {
                    r_dx[xi] = (0.5 + 0.5 * best_dir_x).clamp(0.0, 1.0);
                    r_dy[xi] = (0.5 + 0.5 * best_dir_y).clamp(0.0, 1.0);
                }
            }

            RowOutputs {
                height: r_h,
                plate_id: r_id,
                cliff_wall: r_cw,
                lip_dist: r_ld,
                lip_drop: r_lp,
                lip_dir_x: r_dx,
                lip_dir_y: r_dy,
            }
        })
        .collect();

    let total = w_usize * w_usize;
    let mut h_data = vec![0.0f32; total];
    let mut id_data = vec![0.0f32; total];
    let mut cw_data = vec![0.0f32; total];
    let mut ld_data = vec![0.0f32; total];
    let mut lp_data = vec![0.0f32; total];
    let mut dx_data = vec![0.0f32; total];
    let mut dy_data = vec![0.0f32; total];

    for (y, row) in rows_out.into_iter().enumerate() {
        let off = y * w_usize;
        h_data[off..off + w_usize].copy_from_slice(&row.height);
        id_data[off..off + w_usize].copy_from_slice(&row.plate_id);
        cw_data[off..off + w_usize].copy_from_slice(&row.cliff_wall);
        ld_data[off..off + w_usize].copy_from_slice(&row.lip_dist);
        lp_data[off..off + w_usize].copy_from_slice(&row.lip_drop);
        dx_data[off..off + w_usize].copy_from_slice(&row.lip_dir_x);
        dy_data[off..off + w_usize].copy_from_slice(&row.lip_dir_y);
    }

    let mk = |data: Vec<f32>| {
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data,
        })
    };
    let mut ports = BTreeMap::new();
    ports.insert("height".to_string(), mk(h_data));
    ports.insert("plate_id".to_string(), mk(id_data));
    ports.insert("cliff_wall".to_string(), mk(cw_data));
    ports.insert("lip_dist".to_string(), mk(ld_data));
    ports.insert("lip_drop".to_string(), mk(lp_data));
    ports.insert("lip_dir_x".to_string(), mk(dx_data));
    ports.insert("lip_dir_y".to_string(), mk(dy_data));
    NodeOutput::multi("height", ports)
}

// ============================================================================
// 2. RidgeChiselBevel (Strictly 3 Inputs, Zero-Drift C1 Hinge Subtraction)
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct ChiselWedge {
    cu: f32,
    cv: f32,
    ca: f32,
    sa: f32,
    rx: f32,
    ry: f32,
    depth: f32,
    sgn: f32,
    k_loc: f32,
}

/// Resolution-independent deterministic sampling of high-stress lip anchors on a fixed 64x64 UV grid.
fn sample_lip_candidates(lip_dist: &GrayBuf, lip_drop: &GrayBuf, max_dist: f32, min_drop: f32) -> Vec<(f32, f32)> {
    const GRID: u32 = 64;
    let inv = 1.0 / GRID as f32;
    let mut out = Vec::new();
    for gy in 0..GRID {
        let v = (gy as f32 + 0.5) * inv;
        for gx in 0..GRID {
            let u = (gx as f32 + 0.5) * inv;
            let d = lip_dist.sample_uv(u, v);
            let drop = lip_drop.sample_uv(u, v);
            if d < max_dist && drop >= min_drop {
                out.push((u, v));
            }
        }
    }
    out
}

/// Local analytical ZBrush TrimDynamic ridge & shoulder wedge bevels (strictly 3 inputs:
/// `height`, `lip_dist`, `lip_drop` -> outputs: `height`, `facet_mask`).
#[allow(clippy::too_many_arguments)]
pub fn eval_ridge_chisel_bevel(
    height: &GrayBuf,
    lip_dist: &GrayBuf,
    lip_drop: &GrayBuf,
    strength: f32,
    lip_bevel_width: f32,
    lip_bevel_slope: f32,
    wedge_count: u32,
    wedge_depth: f32,
    wedge_width: f32,
    wedge_length: f32,
    angle_deg: f32,
    angle_random_deg: f32,
    smoothness: f32,
    seed: u64,
) -> NodeOutput {
    let w = height.width;
    let h = height.height;
    let str_clamped = strength.clamp(0.0, 2.5);

    // Exact bit-for-bit identity when strength == 0!
    if str_clamped <= 0.0 {
        let mut ports = BTreeMap::new();
        ports.insert("height".to_string(), Value::gray(height.clone()));
        ports.insert("facet_mask".to_string(), Value::gray(GrayBuf::new(w, h, 0.0)));
        return NodeOutput::multi("height", ports);
    }

    let mut rng = DetRng::new(seed ^ 0xD1B5_4A32_D192_ED03);
    let n_wedges = wedge_count.min(64);
    let lip_w = lip_bevel_width.clamp(0.0, 0.16);
    let lip_s = lip_bevel_slope.clamp(0.0, 5.0);
    let base_rx = wedge_width.clamp(0.008, 0.18);
    let base_ry = wedge_length.clamp(0.015, 0.30);
    let base_d = wedge_depth.clamp(0.0, 0.20) * str_clamped;
    let k_smooth = smoothness.clamp(0.0, 0.025);

    let candidates = sample_lip_candidates(lip_dist, lip_drop, 0.026, 0.06);
    let mut wedges = Vec::with_capacity(n_wedges as usize);
    let lip_target = ((n_wedges as f32) * 0.78).round() as u32;

    for wi in 0..n_wedges {
        let (cu, cv) = if !candidates.is_empty() && wi < lip_target {
            let pick = (rng.next_u64() as usize) % candidates.len();
            candidates[pick]
        } else {
            (rng.next_f32(), rng.next_f32())
        };
        let ang_deg = if rng.next_f32() < 0.74 {
            angle_deg + rng.range(-angle_random_deg, angle_random_deg)
        } else {
            -angle_deg * 0.75 + rng.range(-angle_random_deg, angle_random_deg)
        };
        let rad = ang_deg.to_radians();
        let rx = base_rx * rng.range(0.58, 1.38);
        let ry = base_ry * rng.range(0.55, 1.38);
        let depth = base_d * rng.range(0.55, 1.25);
        let sgn = if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
        let k_loc = k_smooth.min(depth * 0.35);
        wedges.push(ChiselWedge {
            cu,
            cv,
            ca: rad.cos(),
            sa: rad.sin(),
            rx,
            ry,
            depth,
            sgn,
            k_loc,
        });
    }

    let seed_env_a = hash_u64(seed ^ 0x1111_2222);
    let seed_env_b = hash_u64(seed ^ 0x3333_4444);
    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    let w_usize = w as usize;

    let rows: Vec<(Vec<f32>, Vec<f32>)> = (0..h)
        .into_par_iter()
        .map(|y| {
            let v = (y as f32 + 0.5) * inv_h;
            let row_off = (y as usize) * w_usize;
            let mut rh = vec![0.0f32; w_usize];
            let mut rf = vec![0.0f32; w_usize];

            for x in 0..w {
                let xi = x as usize;
                let idx = row_off + xi;
                let u = (x as f32 + 0.5) * inv_w;
                let h0 = height.data[idx];
                let ld = lip_dist.data[idx];
                let drop = lip_drop.data[idx];

                let mut cut_total = 0.0f32;
                let mut fmask = 0.0f32;

                // 1. Localized analytical ridge chamfer planes along major cliff lips
                if lip_w > 1e-5 && lip_s > 1e-5 && drop > 1e-4 && ld < lip_w * 1.4 {
                    let drop_w = (drop * 3.0).clamp(0.0, 1.0);
                    let env_a = periodic_fbm(u, v, 3.0, 3.0, 3, 0.50, 2.0, seed_env_a, false) * 2.0 - 1.0;
                    let env_b = periodic_fbm(u, v, 5.0, 5.0, 3, 0.50, 2.0, seed_env_b, false) * 2.0 - 1.0;

                    let w1 = ((env_a - 0.02) * lip_w * 1.25).clamp(0.0, lip_w) * drop_w;
                    let w2 = ((env_b - 0.10) * lip_w * 0.60).clamp(0.0, lip_w * 0.50) * drop_w;
                    let raw1 = (w1 - ld) * lip_s * str_clamped;
                    let raw2 = (w2 - ld) * (lip_s * 1.50) * str_clamped;
                    let c1 = soft_positive_hinge(raw1, k_smooth);
                    let c2 = soft_positive_hinge(raw2, k_smooth * 0.65);
                    let c_lip = c1.max(c2);
                    if c_lip > 0.0 {
                        cut_total += c_lip;
                        fmask = fmask.max((c_lip * 16.0).clamp(0.0, 1.0));
                    }
                }

                // 2. Compact-support asymmetric TrimDynamic planar chisel wedges
                for wd in &wedges {
                    let du = torus_delta(u, wd.cu);
                    let dv = torus_delta(v, wd.cv);
                    let max_r = wd.rx.max(wd.ry) * 1.5;
                    if du.abs() > max_r || dv.abs() > max_r {
                        continue;
                    }
                    let lx = wd.ca * du - wd.sa * dv;
                    let ly = wd.sa * du + wd.ca * dv;
                    let s_lx = lx * wd.sgn;
                    let x_fall = if s_lx >= 0.0 {
                        s_lx / wd.rx
                    } else {
                        (-s_lx) / (wd.rx * 0.36)
                    };
                    let y_fall = ly.abs() / wd.ry;
                    let raw_w = wd.depth * (1.0 - x_fall - y_fall);
                    if raw_w > -wd.k_loc {
                        let cw = soft_positive_hinge(raw_w, wd.k_loc);
                        if cw > 0.0 {
                            cut_total += cw;
                            fmask = fmask.max((cw * 20.0).clamp(0.0, 1.0));
                        }
                    }
                }

                // Exact identity outside support (when cut_total == 0.0, h0 is untouched!)
                rh[xi] = if cut_total > 0.0 {
                    (h0 - cut_total).clamp(0.0, 1.0)
                } else {
                    h0
                };
                rf[xi] = fmask;
            }
            (rh, rf)
        })
        .collect();

    let total = w_usize * (h as usize);
    let mut out_h = vec![0.0f32; total];
    let mut out_f = vec![0.0f32; total];
    for (y, (rh, rf)) in rows.into_iter().enumerate() {
        let off = y * w_usize;
        out_h[off..off + w_usize].copy_from_slice(&rh);
        out_f[off..off + w_usize].copy_from_slice(&rf);
    }

    let mut ports = BTreeMap::new();
    ports.insert(
        "height".to_string(),
        Value::gray(GrayBuf {
            width: w,
            height: h,
            data: out_h,
        }),
    );
    ports.insert(
        "facet_mask".to_string(),
        Value::gray(GrayBuf {
            width: w,
            height: h,
            data: out_f,
        }),
    );
    NodeOutput::multi("height", ports)
}

// ============================================================================
// 3. StressFractureTrace (Strictly 5 Inputs, Branching Cracks + Micro-Step)
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct FractureSegment {
    mu: f32,
    mv: f32,
    vx: f32,
    vy: f32,
    seg_len2: f32,
    nx: f32,
    ny: f32,
    t0: f32,
    t1: f32,
    base_w: f32,
    step_amp: f32,
    half_box_u: f32,
    half_box_v: f32,
}

#[allow(clippy::too_many_arguments)]
fn push_jagged_branch(
    segs: &mut Vec<FractureSegment>,
    rng: &mut DetRng,
    u0: f32,
    v0: f32,
    ang0: f32,
    length: f32,
    base_w: f32,
    step_amp: f32,
    n_segs: usize,
) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(n_segs + 1);
    pts.push((u0, v0));
    let mut cu = u0;
    let mut cv = v0;
    let mut ca = ang0;
    let seg_l = length / n_segs as f32;
    for _ in 0..n_segs {
        ca += rng.range(-0.44, 0.44);
        cu += ca.cos() * seg_l;
        cv += ca.sin() * seg_l;
        pts.push((cu, cv));
    }

    let pad_uv = (base_w * 7.5).max(0.026);
    for s_i in 0..n_segs {
        let (p0u, p0v) = pts[s_i];
        let (p1u, p1v) = pts[s_i + 1];
        let vx = p1u - p0u;
        let vy = p1v - p0v;
        let seg_len2 = (vx * vx + vy * vy).max(1e-10);
        let seg_len = seg_len2.sqrt();
        segs.push(FractureSegment {
            mu: (0.5 * (p0u + p1u)).rem_euclid(1.0),
            mv: (0.5 * (p0v + p1v)).rem_euclid(1.0),
            vx,
            vy,
            seg_len2,
            nx: -vy / seg_len,
            ny: vx / seg_len,
            t0: s_i as f32 / n_segs as f32,
            t1: (s_i + 1) as f32 / n_segs as f32,
            base_w,
            step_amp,
            half_box_u: vx.abs() * 0.5 + pad_uv,
            half_box_v: vy.abs() * 0.5 + pad_uv,
        });
    }
    pts
}

/// High-stress cliff-lip-seeded branching fracture tracer (strictly 5 inputs:
/// `height`, `lip_dist`, `lip_drop`, `lip_dir_x`, `lip_dir_y` -> outputs: `height`, `crack_mask`, `sand_fill`).
#[allow(clippy::too_many_arguments)]
pub fn eval_stress_fracture_trace(
    height: &GrayBuf,
    lip_dist: &GrayBuf,
    lip_drop: &GrayBuf,
    lip_dir_x: &GrayBuf,
    lip_dir_y: &GrayBuf,
    strength: f32,
    crack_count: u32,
    min_lip_drop: f32,
    crack_length: f32,
    crack_width: f32,
    crack_depth: f32,
    step_amplitude: f32,
    branch_prob: f32,
    sand_width_scale: f32,
    seed: u64,
) -> NodeOutput {
    let w = height.width;
    let h = height.height;
    let str_c = strength.clamp(0.0, 2.5);
    let n_cracks = crack_count.min(32) as usize;

    // Exact bit-for-bit identity when strength == 0 or crack_count == 0!
    if str_c <= 0.0 || n_cracks == 0 {
        let mut ports = BTreeMap::new();
        ports.insert("height".to_string(), Value::gray(height.clone()));
        ports.insert("crack_mask".to_string(), Value::gray(GrayBuf::new(w, h, 0.0)));
        ports.insert("sand_fill".to_string(), Value::gray(GrayBuf::new(w, h, 0.0)));
        return NodeOutput::multi("height", ports);
    }

    let mut rng = DetRng::new(seed ^ 0x94D0_49BB_1331_11EB);
    let mut candidates = sample_lip_candidates(lip_dist, lip_drop, 0.018, min_lip_drop.clamp(0.01, 0.5));

    // Deterministic Fisher-Yates shuffle
    for i in (1..candidates.len()).rev() {
        let j = (rng.next_u64() as usize) % (i + 1);
        candidates.swap(i, j);
    }

    // Greedily pick well-separated high-stress origins on Torus
    let mut chosen: Vec<(f32, f32)> = Vec::with_capacity(n_cracks);
    for (cu, cv) in candidates {
        let far = chosen.iter().all(|&(pu, pv)| {
            let du = torus_delta(cu, pu);
            let dv = torus_delta(cv, pv);
            (du * du + dv * dv).sqrt() > 0.15
        });
        if far {
            chosen.push((cu, cv));
            if chosen.len() >= n_cracks {
                break;
            }
        }
    }

    if chosen.is_empty() {
        let mut ports = BTreeMap::new();
        ports.insert("height".to_string(), Value::gray(height.clone()));
        ports.insert("crack_mask".to_string(), Value::gray(GrayBuf::new(w, h, 0.0)));
        ports.insert("sand_fill".to_string(), Value::gray(GrayBuf::new(w, h, 0.0)));
        return NodeOutput::multi("height", ports);
    }

    let base_len = crack_length.clamp(0.04, 0.65);
    let base_w = crack_width.clamp(0.0008, 0.020);
    let c_depth = crack_depth.clamp(0.0, 0.18) * str_c;
    let s_amp = step_amplitude.clamp(0.0, 0.08) * str_c;
    let b_prob = branch_prob.clamp(0.0, 1.0);
    let sand_mul = sand_width_scale.clamp(1.0, 5.0);

    let mut segs: Vec<FractureSegment> = Vec::with_capacity(chosen.len() * 14);
    for (cu, cv) in chosen {
        // Decode signed unit vector (high -> low); shoot INWARD into high plate (-dir)!
        let dx = lip_dir_x.sample_uv(cu, cv) * 2.0 - 1.0;
        let dy = lip_dir_y.sample_uv(cu, cv) * 2.0 - 1.0;
        let in_ang = if dx * dx + dy * dy > 1e-4 {
            (-dy).atan2(-dx) + rng.range(-0.55, 0.55)
        } else {
            rng.range(0.0, TAU)
        };
        let len = base_len * rng.range(0.70, 1.30);
        let bw = base_w * rng.range(0.75, 1.25);
        let step = s_amp * rng.range(0.65, 1.25) * if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };

        let pts = push_jagged_branch(&mut segs, &mut rng, cu, cv, in_ang, len, bw, step, 8);
        if rng.next_f32() < b_prob && pts.len() > 3 {
            let (mu, mv) = pts[3];
            let sgn_b = if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
            let b_ang = in_ang + sgn_b * rng.range(0.55, 1.10);
            let pts2 = push_jagged_branch(
                &mut segs,
                &mut rng,
                mu,
                mv,
                b_ang,
                len * 0.62,
                bw * 0.76,
                step * 0.55,
                5,
            );
            if rng.next_f32() < b_prob * 0.6 && pts2.len() > 2 {
                let (mu2, mv2) = pts2[2];
                let sgn_b2 = if rng.next_f32() < 0.5 { 1.0 } else { -1.0 };
                let b2_ang = b_ang + sgn_b2 * rng.range(0.55, 1.0);
                push_jagged_branch(
                    &mut segs,
                    &mut rng,
                    mu2,
                    mv2,
                    b2_ang,
                    len * 0.38,
                    bw * 0.60,
                    step * 0.35,
                    3,
                );
            }
        }
    }

    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    let w_usize = w as usize;
    let step_cap = (s_amp * 1.4).max(0.005);

    let rows: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = (0..h)
        .into_par_iter()
        .map(|y| {
            let v = (y as f32 + 0.5) * inv_h;
            let row_off = (y as usize) * w_usize;
            let mut rh = vec![0.0f32; w_usize];
            let mut rc = vec![0.0f32; w_usize];
            let mut rs = vec![0.0f32; w_usize];

            // Pre-filter segments overlapping row v on Torus
            let active_segs: Vec<&FractureSegment> = segs
                .iter()
                .filter(|seg| torus_delta(v, seg.mv).abs() <= seg.half_box_v)
                .collect();

            if active_segs.is_empty() {
                rh.copy_from_slice(&height.data[row_off..row_off + w_usize]);
                return (rh, rc, rs);
            }

            for x in 0..w {
                let xi = x as usize;
                let idx = row_off + xi;
                let u = (x as f32 + 0.5) * inv_w;
                let h0 = height.data[idx];

                let mut c_groove = 0.0f32;
                let mut c_step = 0.0f32;
                let mut c_sand = 0.0f32;

                for seg in &active_segs {
                    let du_m = torus_delta(u, seg.mu);
                    if du_m.abs() > seg.half_box_u {
                        continue;
                    }
                    let dv_m = torus_delta(v, seg.mv);
                    let rx = du_m + 0.5 * seg.vx;
                    let ry = dv_m + 0.5 * seg.vy;
                    let proj = ((rx * seg.vx + ry * seg.vy) / seg.seg_len2).clamp(0.0, 1.0);
                    let px = rx - proj * seg.vx;
                    let py = ry - proj * seg.vy;
                    let dist = (px * px + py * py).sqrt();

                    let t_glob = seg.t0 + proj * (seg.t1 - seg.t0);
                    let w_loc = seg.base_w * (1.30 * (1.0 - 0.72 * t_glob)).clamp(0.28, 1.30);

                    if dist < w_loc * 5.0 {
                        let signed_side = px * seg.nx + py * seg.ny;
                        if dist < w_loc {
                            let g = (1.0 - dist / w_loc).clamp(0.0, 1.0).powf(1.35) * (1.0 - 0.30 * t_glob);
                            if g > c_groove {
                                c_groove = g;
                            }
                        }
                        if dist < w_loc * sand_mul {
                            let sd = (1.0 - dist / (w_loc * sand_mul)).clamp(0.0, 1.0) * (1.0 - 0.25 * t_glob);
                            if sd > c_sand {
                                c_sand = sd;
                            }
                        }
                        if seg.step_amp.abs() > 1e-6 {
                            let env = (PI * t_glob.clamp(0.0, 1.0)).sin();
                            let side_fade = (-dist / (w_loc * 4.5)).exp();
                            let st = seg.step_amp * env * side_fade * (signed_side / (w_loc * 0.9)).tanh();
                            c_step += st * 0.5;
                        }
                    }
                }

                rh[xi] = if c_groove > 0.0 || c_step != 0.0 {
                    (h0 - c_depth * c_groove + c_step.clamp(-step_cap, step_cap)).clamp(0.0, 1.0)
                } else {
                    h0
                };
                rc[xi] = c_groove.clamp(0.0, 1.0);
                rs[xi] = c_sand.clamp(0.0, 1.0);
            }
            (rh, rc, rs)
        })
        .collect();

    let total = w_usize * (h as usize);
    let mut out_h = vec![0.0f32; total];
    let mut out_c = vec![0.0f32; total];
    let mut out_s = vec![0.0f32; total];
    for (y, (rh, rc, rs)) in rows.into_iter().enumerate() {
        let off = y * w_usize;
        out_h[off..off + w_usize].copy_from_slice(&rh);
        out_c[off..off + w_usize].copy_from_slice(&rc);
        out_s[off..off + w_usize].copy_from_slice(&rs);
    }

    let mut ports = BTreeMap::new();
    ports.insert(
        "height".to_string(),
        Value::gray(GrayBuf {
            width: w,
            height: h,
            data: out_h,
        }),
    );
    ports.insert(
        "crack_mask".to_string(),
        Value::gray(GrayBuf {
            width: w,
            height: h,
            data: out_c,
        }),
    );
    ports.insert(
        "sand_fill".to_string(),
        Value::gray(GrayBuf {
            width: w,
            height: h,
            data: out_s,
        }),
    );
    NodeOutput::multi("height", ports)
}
