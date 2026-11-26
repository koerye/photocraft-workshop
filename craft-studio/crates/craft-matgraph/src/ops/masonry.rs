use std::collections::BTreeMap;
use std::f32::consts::TAU;

use rayon::prelude::*;

use crate::buffer::{EMPTY_TILE_ID, GrayBuf, NodeOutput, TileLayoutBuf, TileLayoutSample, Value};
use crate::math::{hash_to_f32, hash_u64, hash2_f32, hash3_f32, lerp, periodic_perlin_2d, smoothstep, wrap_unit};

/// Smooth 1D continuous value noise along `[0, 1]` for micro-jagged stone nibble on retreating pockets.
#[inline]
fn noise_1d_smooth(t: f32, freq: f32, seed: u64) -> f32 {
    let x = t * freq;
    let i0 = x.floor() as i32;
    let f = x - i0 as f32;
    let s = f * f * (3.0 - 2.0 * f);
    let v0 = hash2_f32(i0, 0, seed);
    let v1 = hash2_f32(i0 + 1, 0, seed);
    lerp(v0, v1, s)
}

/// Asymmetric localized contact retreat along one edge of tile `(wx, wy)` at parameter `t ∈ [0, 1]`.
/// Keyed by `(wx, wy, edge_id)` — i.e., THIS tile's own identity — so adjacent tiles across a shared
/// seam retreat independently! Large stretches (~60–75%) return `0.0` for razor-tight hairline contact.
#[inline]
fn edge_local_retreat(
    wx: i32,
    wy: i32,
    edge_id: i32,
    t: f32,
    retreat_depth: f32,
    retreat_density: f32,
    seed: u64,
) -> f32 {
    if retreat_depth <= 1e-6 || retreat_density <= 1e-6 {
        return 0.0;
    }

    let mut total = 0.0f32;
    let edge_seed = hash_u64(
        seed ^ (wx as u32 as u64).wrapping_mul(0x9E37_79B1)
            ^ (wy as u32 as u64).wrapping_mul(0xC2B2_AE3D)
            ^ (edge_id as u32 as u64).wrapping_mul(0x1656_67B1),
    );

    // Up to 2 independent localized asymmetric collision pockets per edge
    for k in 0..2i32 {
        let h_exist = hash3_f32(wx, wy, edge_id * 8 + k * 4, seed ^ 0xA110_0001);
        if h_exist >= retreat_density {
            continue;
        }
        let h_pos = hash3_f32(wx, wy, edge_id * 8 + k * 4 + 1, seed ^ 0xA110_0002);
        let h_wid = hash3_f32(wx, wy, edge_id * 8 + k * 4 + 2, seed ^ 0xA110_0003);
        let h_amp = hash3_f32(wx, wy, edge_id * 8 + k * 4 + 3, seed ^ 0xA110_0004);
        let h_skew = hash_to_f32(hash_u64(edge_seed ^ ((k as u64 + 1).wrapping_mul(0x517C_C1B7))));

        // Slot 0: anywhere along interior; Slot 1: biased slightly closer to corners for natural corner pinches
        let tc = if k == 0 {
            0.12 + 0.76 * h_pos
        } else if h_pos < 0.5 {
            0.03 + 0.24 * (h_pos * 2.0)
        } else {
            0.73 + 0.24 * ((h_pos - 0.5) * 2.0)
        };
        let wc = 0.055 + 0.145 * h_wid;
        let dt = t - tc;
        let w_side = if dt < 0.0 {
            wc * (0.60 + 0.80 * h_skew)
        } else {
            wc * (1.40 - 0.80 * h_skew)
        };
        let q = (dt / w_side.max(0.01)).abs();
        if q < 1.0 {
            let bump = (1.0 - q * q).powi(2);
            let amp = retreat_depth * (0.35 + 0.65 * h_amp);
            total = total.max(bump * amp);
        }
    }

    // Subtle sparse corner collision pocket right at t ≈ 0 or t ≈ 1
    let c0_p = hash3_f32(wx, wy, edge_id * 4 + 20, seed ^ 0xB220_0001);
    if c0_p < retreat_density * 0.55 && t < 0.11 {
        let q = t / 0.11;
        let bump = (1.0 - q * q).powi(2);
        let amp = retreat_depth * (0.30 + 0.55 * hash3_f32(wx, wy, edge_id * 4 + 21, seed ^ 0xB220_0002));
        total = total.max(bump * amp);
    }
    let c1_p = hash3_f32(wx, wy, edge_id * 4 + 22, seed ^ 0xB220_0003);
    if c1_p < retreat_density * 0.55 && t > 0.89 {
        let q = (1.0 - t) / 0.11;
        let bump = (1.0 - q * q).powi(2);
        let amp = retreat_depth * (0.30 + 0.55 * hash3_f32(wx, wy, edge_id * 4 + 23, seed ^ 0xB220_0004));
        total = total.max(bump * amp);
    }

    if total > 0.0 {
        // Fine stone-nibble modulation ONLY where retreating so tight contact stretches stay crisp
        let nibble = 0.84 + 0.32 * noise_1d_smooth(t, 18.0, edge_seed ^ 0xC330_0001);
        total *= nibble;
    }
    total
}

/// Analytic periodic shared-edge masonry layout generator.
///
/// Outputs:
/// - `height` (default): sculpted flat-tilted masonry plateau with crisp narrow contact bevel
/// - `mask`: anti-aliased stone face coverage (`1` stone, `0` joint crevice)
/// - `dist_to_edge`: normalized inward distance to tile edge (`0` at joint, `1` at tile center)
/// - `random_gray`: stable per-tile ID hash in `[0.05..0.95]` (independent of height!)
/// - `random_slope`: smooth per-tile directional ramp aligned with tile planar tilt
/// - `layout`: lossless [`TileLayoutBuf`] carrying exact integer `tile_id` and unwrapped `(local_x, local_y)`
#[allow(clippy::too_many_arguments)]
pub fn eval_tile_contact_layout(
    res: u32,
    count_x: u32,
    count_y: u32,
    offset_stagger: f32,
    shared_edge_wobble: f32,
    shared_edge_freq: f32,
    contact_gap: f32,
    retreat_depth: f32,
    retreat_density: f32,
    bevel_width: f32,
    corner_round: f32,
    tilt_strength: f32,
    height_random: f32,
    grout_height: f32,
    offset_x: f32,
    offset_y: f32,
    seed: u64,
) -> NodeOutput {
    let nx = count_x.clamp(1, 64) as i32;
    let ny = count_y.clamp(1, 64) as i32;
    let wob = shared_edge_wobble.clamp(0.0, 0.14);
    let freq_mult = shared_edge_freq.clamp(0.5, 4.0);
    let fx_c = ((nx as f32) * freq_mult).round().max(1.0) as i32;
    let fy_c = ((ny as f32) * freq_mult).round().max(1.0) as i32;
    let fx_f = (fx_c * 3).max(2);
    let fy_f = (fy_c * 3).max(2);

    let gap_base = contact_gap.clamp(0.0, 0.15);
    let ret_depth = retreat_depth.clamp(0.0, 0.18);
    let ret_dens = retreat_density.clamp(0.0, 1.0);
    let c_round = corner_round.clamp(0.0, 0.12);
    let tilt_s = tilt_strength.clamp(0.0, 0.30);
    let h_rand = height_random.clamp(0.0, 0.35);
    let grout_h = grout_height.clamp(0.0, 0.55);

    let seed_wx1 = hash_u64(seed ^ 0x1111_2222_3333_4444);
    let seed_wy1 = hash_u64(seed ^ 0x2222_3333_4444_5555);
    let seed_wx2 = hash_u64(seed ^ 0x3333_4444_5555_6666);
    let seed_wy2 = hash_u64(seed ^ 0x4444_5555_6666_7777);
    let seed_ret = hash_u64(seed ^ 0x5555_6666_7777_8888);
    let seed_h = hash_u64(seed ^ 0x6666_7777_8888_9999);
    let seed_tang = hash_u64(seed ^ 0x7777_8888_9999_AAAA);
    let seed_tmag = hash_u64(seed ^ 0x8888_9999_AAAA_BBBB);
    let seed_id = hash_u64(seed ^ 0x9999_AAAA_BBBB_CCCC);

    let inv = 1.0 / res as f32;
    let px_tile = (nx.max(ny) as f32) * inv;
    let bw = bevel_width.clamp(0.0, 0.25).max(1.25 * px_tile);

    struct RowOut {
        height: Vec<f32>,
        mask: Vec<f32>,
        dist: Vec<f32>,
        rand_gray: Vec<f32>,
        rand_slope: Vec<f32>,
        layout: Vec<TileLayoutSample>,
    }

    let w = res as usize;
    let rows: Vec<RowOut> = (0..res)
        .into_par_iter()
        .map(|y| {
            let v = (y as f32 + 0.5) * inv;
            let sv = wrap_unit(v + offset_y);

            let mut r_h = vec![0.0f32; w];
            let mut r_m = vec![0.0f32; w];
            let mut r_d = vec![0.0f32; w];
            let mut r_rg = vec![0.0f32; w];
            let mut r_rs = vec![0.0f32; w];
            let mut r_lay = vec![TileLayoutSample::default(); w];

            for x in 0..res {
                let u = (x as f32 + 0.5) * inv;
                let su = wrap_unit(u + offset_x);

                // Smooth periodic shared-edge diffeomorphism: adjacent tiles read the EXACT same curve!
                let (du_tile, dv_tile) = if wob > 1e-6 {
                    let wx_c = periodic_perlin_2d(su, sv, fx_c, fy_c, seed_wx1);
                    let wy_c = periodic_perlin_2d(su, sv, fx_c, fy_c, seed_wy1);
                    let wx_f = periodic_perlin_2d(su, sv, fx_f, fy_f, seed_wx2);
                    let wy_f = periodic_perlin_2d(su, sv, fx_f, fy_f, seed_wy2);
                    (
                        (wx_c * 0.80 + wx_f * 0.20) * wob,
                        (wy_c * 0.80 + wy_f * 0.20) * wob,
                    )
                } else {
                    (0.0, 0.0)
                };

                // Row coordinates first so running-bond stagger aligns seamlessly with horizontal edges
                let gv = sv * (ny as f32) + dv_tile;
                let row_i = gv.floor() as i32;
                let wy = row_i.rem_euclid(ny);
                let ly = (gv - row_i as f32) - 0.5;

                let row_stagger = (wy as f32) * offset_stagger;
                let gu = su * (nx as f32) + du_tile - row_stagger;
                let col_i = gu.floor() as i32;
                let wx = col_i.rem_euclid(nx);
                let lx = (gu - col_i as f32) - 0.5;

                let tile_id = (wy * nx + wx) as u32;

                // Nominal inward distances from all 4 shared boundaries
                let d_left = 0.5 + lx;
                let d_right = 0.5 - lx;
                let d_top = 0.5 + ly;
                let d_bottom = 0.5 - ly;
                let nominal_dist = d_left.min(d_right).min(d_top).min(d_bottom).max(0.0);

                // Independent asymmetric local contact retreat per side of each shared edge
                let t_vert = (ly + 0.5).clamp(0.0, 1.0);
                let t_horiz = (lx + 0.5).clamp(0.0, 1.0);

                let ret_l = edge_local_retreat(wx, wy, 0, t_vert, ret_depth, ret_dens, seed_ret);
                let ret_r = edge_local_retreat(wx, wy, 1, t_vert, ret_depth, ret_dens, seed_ret);
                let ret_t = edge_local_retreat(wx, wy, 2, t_horiz, ret_depth, ret_dens, seed_ret);
                let ret_b = edge_local_retreat(wx, wy, 3, t_horiz, ret_depth, ret_dens, seed_ret);

                let e_left = d_left - (gap_base + ret_l);
                let e_right = d_right - (gap_base + ret_r);
                let e_top = d_top - (gap_base + ret_t);
                let e_bottom = d_bottom - (gap_base + ret_b);

                // C1-continuous rounded interior box SDF (positive inside stone, negative in joint)
                let mx = e_left.min(e_right);
                let my = e_top.min(e_bottom);
                let sdf_in = if c_round > 1e-5 && mx < c_round && my < c_round {
                    let qx = c_round - mx;
                    let qy = c_round - my;
                    c_round - (qx * qx + qy * qy).sqrt()
                } else {
                    mx.min(my)
                };

                // Pixel-footprint anti-aliased face coverage & crisp narrow architectural shoulder bevel
                let mask = smoothstep(-0.65 * px_tile, 0.65 * px_tile, sdf_in);
                let t_shoulder = (sdf_in / bw).clamp(0.0, 1.0);
                let shoulder = 1.0 - (1.0 - t_shoulder).powf(1.55);
                let lip_drop = smoothstep(-0.85 * px_tile, 0.45 * px_tile, sdf_in);
                let profile = lerp(0.0, 0.40 + 0.60 * shoulder, lip_drop);

                // Deterministic per-tile base elevation & planar tilt (stable integer ID!)
                let rand_h = hash2_f32(wx, wy, seed_h) - 0.5;
                let tilt_ang = hash2_f32(wx, wy, seed_tang) * TAU;
                let tilt_mag = (0.30 + 0.70 * hash2_f32(wx, wy, seed_tmag)) * tilt_s;
                let tilt_proj = lx * tilt_ang.cos() + ly * tilt_ang.sin();
                let tile_top_h =
                    (0.80 + rand_h * h_rand + tilt_proj * tilt_mag).clamp(grout_h + 0.14, 0.96);

                let h_val = lerp(grout_h, tile_top_h, profile).clamp(0.0, 1.0);
                let rand_gray = 0.05 + 0.90 * hash2_f32(wx, wy, seed_id);
                let rand_slope = (0.5 + tilt_proj * 0.95).clamp(0.0, 1.0);

                let xi = x as usize;
                r_h[xi] = h_val;
                r_m[xi] = mask;
                r_d[xi] = (sdf_in * 2.0).clamp(0.0, 1.0);
                r_rg[xi] = rand_gray;
                r_rs[xi] = rand_slope;
                r_lay[xi] = TileLayoutSample {
                    tile_id,
                    grid_x: wx as u16,
                    grid_y: wy as u16,
                    local_x: lx,
                    local_y: ly,
                    dist_to_edge: sdf_in,
                    nominal_dist,
                };
            }

            RowOut {
                height: r_h,
                mask: r_m,
                dist: r_d,
                rand_gray: r_rg,
                rand_slope: r_rs,
                layout: r_lay,
            }
        })
        .collect();

    let total = w * w;
    let mut h_data = vec![0.0f32; total];
    let mut m_data = vec![0.0f32; total];
    let mut d_data = vec![0.0f32; total];
    let mut rg_data = vec![0.0f32; total];
    let mut rs_data = vec![0.0f32; total];
    let mut lay_data = vec![TileLayoutSample::default(); total];

    for (y, row) in rows.into_iter().enumerate() {
        let off = y * w;
        h_data[off..off + w].copy_from_slice(&row.height);
        m_data[off..off + w].copy_from_slice(&row.mask);
        d_data[off..off + w].copy_from_slice(&row.dist);
        rg_data[off..off + w].copy_from_slice(&row.rand_gray);
        rs_data[off..off + w].copy_from_slice(&row.rand_slope);
        lay_data[off..off + w].copy_from_slice(&row.layout);
    }

    let mut ports = BTreeMap::new();
    ports.insert(
        "height".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: h_data,
        }),
    );
    ports.insert(
        "mask".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: m_data,
        }),
    );
    ports.insert(
        "dist_to_edge".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: d_data,
        }),
    );
    ports.insert(
        "random_gray".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: rg_data,
        }),
    );
    ports.insert(
        "random_slope".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: rs_data,
        }),
    );
    ports.insert(
        "layout".to_string(),
        Value::layout(TileLayoutBuf {
            width: res,
            height: res,
            count_x: nx as u32,
            count_y: ny as u32,
            offset_stagger,
            offset_x,
            offset_y,
            seed,
            data: lay_data,
        }),
    );
    NodeOutput::multi("height", ports)
}

// =============================================================================
// PlanarChiselBevel — ZBrush TrimDynamic-Class Asymmetric Sculpted Facets
// =============================================================================

/// Polynomial smooth minimum (`C1` continuous within `|a - b| < k`, exact `min(a, b)` outside).
#[inline]
fn smin_poly(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-6 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Polynomial smooth maximum (`C1` continuous within `|a - b| < k`, exact `max(a, b)` outside).
#[inline]
fn smax_poly(a: f32, b: f32, k: f32) -> f32 {
    -smin_poly(-a, -b, k)
}

#[derive(Debug, Clone)]
enum ChiselFacet {
    /// Diagonal inclined chisel plane cutting across one corner `(cx, cy) ∈ {±0.5}^2`.
    /// Naturally exits above `H` inside the tile with zero artificial clip boundaries!
    CornerPlane {
        cx: f32,
        cy: f32,
        nx: f32,
        ny: f32,
        h_corner: f32,
        slope: f32,
        compound: Option<(f32, f32)>,
        phase: f32,
    },
    /// Asymmetric 3-plane wedge cut along one straight edge:
    /// `P(s, t) = smax(P_main, P_left_cheek, P_right_cheek)`.
    /// Inside `[-w_left, +w_right]`, `P == P_main` (flat inclined bevel facet);
    /// outside, angled flanking cheek planes rise steeply until `P > H` (zero clip-mask steps!).
    EdgeWedge {
        ex: f32,
        ey: f32,
        nx: f32,
        ny: f32,
        tx: f32,
        ty: f32,
        h_edge: f32,
        slope_in: f32,
        slope_tilt: f32,
        w_left: f32,
        w_right: f32,
        cheek_left: f32,
        cheek_right: f32,
        compound: Option<(f32, f32)>,
        phase: f32,
    },
}

impl ChiselFacet {
    #[inline]
    fn eval(&self, lx: f32, ly: f32, irregularity: f32, cheek_k: f32) -> f32 {
        match *self {
            Self::CornerPlane {
                cx,
                cy,
                nx,
                ny,
                h_corner,
                slope,
                compound,
                phase,
            } => {
                let s = (lx - cx) * nx + (ly - cy) * ny;
                let mut p = h_corner + slope * s;
                if let Some((h2, slope2)) = compound {
                    let p2 = h2 + slope2 * s;
                    p = smin_poly(p, p2, cheek_k * 1.1);
                }
                if irregularity > 1e-6 {
                    p += facet_micro_pert(lx, ly, phase) * irregularity;
                }
                p
            }
            Self::EdgeWedge {
                ex,
                ey,
                nx,
                ny,
                tx,
                ty,
                h_edge,
                slope_in,
                slope_tilt,
                w_left,
                w_right,
                cheek_left,
                cheek_right,
                compound,
                phase,
            } => {
                let dx = lx - ex;
                let dy = ly - ey;
                let s = dx * nx + dy * ny;
                let t = dx * tx + dy * ty;

                // Main sculpted bevel plane with subtle lengthwise taper tilt
                let mut p_main = h_edge + slope_in * s + slope_tilt * t;
                if let Some((h2, slope2)) = compound {
                    let p2 = h2 + slope2 * s + slope_tilt * t * 0.7;
                    p_main = smin_poly(p_main, p2, cheek_k * 1.1);
                }

                // Flanking cheek planes rise steeply outside [-w_left, w_right], exiting naturally above H
                let p_left = p_main + cheek_left * (-w_left - t);
                let p_right = p_main + cheek_right * (t - w_right);
                let mut p = smax_poly(p_main, p_left, cheek_k);
                p = smax_poly(p, p_right, cheek_k);

                if irregularity > 1e-6 {
                    p += facet_micro_pert(lx, ly, phase) * irregularity;
                }
                p
            }
        }
    }
}

/// Tile-local smooth stone-grain perturbation (depends ONLY on unwrapped `(lx, ly)` and per-facet
/// `phase`, guaranteeing exact Torus wrap & translation invariance!).
#[inline]
fn facet_micro_pert(lx: f32, ly: f32, phase: f32) -> f32 {
    let a = (lx * 13.0 + ly * 9.0 + phase).sin() * 0.52
        + (lx * 7.0 - ly * 17.0 + phase * 1.63).cos() * 0.48;
    let b = (lx * 27.0 - ly * 21.0 + phase * 2.17).sin() * 0.55
        + (lx * 35.0 + ly * 19.0 + phase * 0.87).cos() * 0.45;
    a * 0.72 + b * 0.28
}

#[inline]
fn tile_rand(tile_id: u32, channel: u64, seed: u64) -> f32 {
    hash_to_f32(hash_u64(
        u64::from(tile_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ channel.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ seed,
    ))
}

/// ZBrush `TrimDynamic`-class asymmetric planar chisel bevels & broken corner facets.
///
/// Consumes `layout` (`TileLayoutBuf`) and upstream `height` (`GrayBuf`), outputting:
/// - `height` (default): chiseled stone height (`smin(H, plane_i)`)
/// - `facet_mask`: smooth coverage of exposed sculpted bevel planes (`[0..1]`)
/// - `ridge_mask`: crisp narrow highlight band right along the plane-to-plateau break crease (`[0..1]`)
#[allow(clippy::too_many_arguments)]
pub fn eval_planar_chisel_bevel(
    layout: &TileLayoutBuf,
    height: &GrayBuf,
    chip_density: f32,
    max_corner_chips: u32,
    max_edge_chips: u32,
    chip_width: f32,
    chip_depth: f32,
    asymmetry: f32,
    ridge_softness: f32,
    irregularity: f32,
    compound_prob: f32,
    seed: u64,
) -> NodeOutput {
    let res = height.width;
    let total_tiles = (layout.count_x as usize) * (layout.count_y as usize);
    let dens = chip_density.clamp(0.0, 1.0);
    let max_c = max_corner_chips.min(4);
    let max_e = max_edge_chips.min(4);
    let base_w = chip_width.clamp(0.02, 0.48);
    let base_d = chip_depth.clamp(0.01, 0.65);
    let asym = asymmetry.clamp(0.0, 1.0);
    let irreg = irregularity.clamp(0.0, 0.06);
    let comp_p = compound_prob.clamp(0.0, 1.0);

    // Pass 1: compute translation-invariant interior mean stone elevation per tile_id
    // so chisel depth is calibrated accurately to each tile's actual plateau height!
    let mut sum_h = vec![0.0f64; total_tiles];
    let mut cnt_h = vec![0u32; total_tiles];
    let n_px = height.data.len().min(layout.data.len());
    for i in 0..n_px {
        let s = layout.data[i];
        let tid = s.tile_id as usize;
        if tid < total_tiles && s.dist_to_edge > 0.10 {
            sum_h[tid] += f64::from(height.data[i]);
            cnt_h[tid] += 1;
        }
    }
    let tile_ref_h: Vec<f32> = (0..total_tiles)
        .map(|tid| {
            if cnt_h[tid] > 0 {
                (sum_h[tid] / f64::from(cnt_h[tid])) as f32
            } else {
                0.80
            }
        })
        .collect();

    // Pass 2: deterministically construct per-tile chisel facet plans (zero allocation in pixel loop!)
    let tile_plans: Vec<Vec<ChiselFacet>> = (0..total_tiles)
        .map(|tid_usize| {
            let tid = tid_usize as u32;
            let ref_h = tile_ref_h[tid_usize];
            let mut facets = Vec::new();

            // Preserve calm intact tiles ("完整砖面的留白")!
            let active_roll = tile_rand(tid, 1, seed);
            if active_roll >= dens {
                return facets;
            }
            // Tiered wear intensity: some active tiles get 1 delicate cut, hero damaged tiles get bold wide facets
            let wear_tier = if dens > 1e-4 {
                (active_roll / dens).clamp(0.0, 1.0)
            } else {
                0.0
            };

            // 2A. Corner wedge chisel planes (up to `max_c`, chosen deterministically without duplicate corners)
            let corners: [(f32, f32, f32, f32); 4] = [
                (-0.5, -0.5, 1.0, 1.0),  // Top-Left -> inward (+x, +y)
                (0.5, -0.5, -1.0, 1.0),  // Top-Right -> inward (-x, +y)
                (-0.5, 0.5, 1.0, -1.0),  // Bottom-Left -> inward (+x, -y)
                (0.5, 0.5, -1.0, -1.0),  // Bottom-Right -> inward (-x, -y)
            ];
            let mut corner_perm = [0usize, 1, 2, 3];
            for i in (1..4).rev() {
                let j = ((tile_rand(tid, 10 + i as u64, seed) * ((i + 1) as f32)).floor() as usize).min(i);
                corner_perm.swap(i, j);
            }
            let n_corners = if max_c == 0 {
                0
            } else {
                let r = tile_rand(tid, 20, seed) * (0.45 + 0.75 * wear_tier);
                ((r * (max_c as f32 + 0.65)).floor() as u32).min(max_c)
            };

            for slot in 0..n_corners {
                let c_idx = corner_perm[slot as usize];
                let (cx, cy, sx, sy) = corners[c_idx];
                let ch = 100 + (slot as u64) * 16;

                // Asymmetric diagonal cut angle (20°..70° instead of boring 45° symmetry!)
                let ang_u = tile_rand(tid, ch, seed);
                let ang = lerp(
                    std::f32::consts::FRAC_PI_4,
                    0.34 + 0.89 * ang_u,
                    0.35 + 0.65 * asym,
                );
                let nx = ang.cos() * sx;
                let ny = ang.sin() * sy;

                // Dramatic width/depth variation across facets (small crisp nicks + bold sweeping TrimDynamic wedges!)
                let hero_boost = if tile_rand(tid, ch + 7, seed) < 0.38 {
                    1.38
                } else {
                    0.85
                };
                let size_scale =
                    (0.55 + 1.05 * tile_rand(tid, ch + 1, seed).powf(0.82) * (0.72 + 0.45 * wear_tier))
                        * hero_boost;
                let reach = (base_w * 1.25 * size_scale).clamp(0.035, 0.48);
                let depth = (base_d * (0.68 + 0.68 * tile_rand(tid, ch + 2, seed))).clamp(0.035, 0.62);
                let slope = depth / reach;
                let h_corner = (ref_h - depth).max(0.05);

                // Optional steeper outer compound bevel (two-plane TrimDynamic rim!)
                let compound = if tile_rand(tid, ch + 3, seed) < comp_p {
                    let outer_extra = depth * (0.35 + 0.35 * tile_rand(tid, ch + 4, seed));
                    let outer_reach = (reach * (0.32 + 0.22 * tile_rand(tid, ch + 5, seed))).max(0.015);
                    Some((
                        (h_corner - outer_extra * 0.55).max(0.04),
                        (depth * 0.65 + outer_extra) / outer_reach,
                    ))
                } else {
                    None
                };

                facets.push(ChiselFacet::CornerPlane {
                    cx,
                    cy,
                    nx,
                    ny,
                    h_corner,
                    slope,
                    compound,
                    phase: tile_rand(tid, ch + 6, seed) * TAU,
                });
            }

            // 2B. Edge-segment asymmetric 3-plane wedge bevels (up to `max_e`)
            // (ex_base, ey_base, nx_base, ny_base, tx_base, ty_base)
            let edges: [(f32, f32, f32, f32, f32, f32); 4] = [
                (-0.5, 0.0, 1.0, 0.0, 0.0, 1.0),  // Left
                (0.5, 0.0, -1.0, 0.0, 0.0, 1.0),  // Right
                (0.0, -0.5, 0.0, 1.0, 1.0, 0.0),  // Top
                (0.0, 0.5, 0.0, -1.0, 1.0, 0.0),  // Bottom
            ];
            let mut edge_perm = [0usize, 1, 2, 3];
            for i in (1..4).rev() {
                let j = ((tile_rand(tid, 30 + i as u64, seed) * ((i + 1) as f32)).floor() as usize).min(i);
                edge_perm.swap(i, j);
            }
            let n_edges = if max_e == 0 {
                0
            } else {
                let r = tile_rand(tid, 40, seed) * (0.50 + 0.65 * wear_tier);
                ((r * (max_e as f32 + 0.60)).floor() as u32).min(max_e)
            };

            for slot in 0..n_edges {
                let e_idx = edge_perm[slot as usize];
                let (bx, by, bnx, bny, btx, bty) = edges[e_idx];
                let ch = 200 + (slot as u64) * 16;

                let pos_along = (tile_rand(tid, ch, seed) - 0.5) * 0.62;
                let ex = bx + btx * pos_along;
                let ey = by + bty * pos_along;

                // Slight angular skew (±14°) so edge bevels read as hand-struck oblique chisels
                let skew = (tile_rand(tid, ch + 1, seed) - 0.5) * 0.48 * asym;
                let (ss, cs) = skew.sin_cos();
                let nx = bnx * cs - bny * ss;
                let ny = bnx * ss + bny * cs;
                let tx = -ny;
                let ty = nx;

                let hero_edge = if tile_rand(tid, ch + 11, seed) < 0.35 {
                    1.35
                } else {
                    0.90
                };
                let reach = (base_w * (0.45 + 0.90 * tile_rand(tid, ch + 2, seed)) * hero_edge).clamp(0.03, 0.36);
                let depth = (base_d * (0.55 + 0.65 * tile_rand(tid, ch + 3, seed))).clamp(0.03, 0.54);
                let slope_in = depth / reach;
                let h_edge = (ref_h - depth).max(0.05);

                let span_base = (base_w * (1.20 + 1.55 * tile_rand(tid, ch + 4, seed)) * hero_edge).clamp(0.07, 0.46);
                let split = 0.5 + (tile_rand(tid, ch + 5, seed) - 0.5) * 0.72 * asym;
                let w_left = (span_base * split).max(0.02);
                let w_right = (span_base * (1.0 - split)).max(0.02);

                let slope_tilt = (tile_rand(tid, ch + 6, seed) - 0.5) * 0.58 * slope_in * asym;
                // Strongly asymmetric flanking cheeks (one crisp steep break, one gentler tapered run-out!)
                let steep_left = tile_rand(tid, ch + 12, seed) < 0.5;
                let cheek_a = slope_in * (2.2 + 2.0 * tile_rand(tid, ch + 7, seed));
                let cheek_b = slope_in * (0.65 + 0.85 * tile_rand(tid, ch + 8, seed));
                let (cheek_left, cheek_right) = if steep_left {
                    (cheek_a, lerp(cheek_a, cheek_b, 0.4 + 0.6 * asym))
                } else {
                    (lerp(cheek_a, cheek_b, 0.4 + 0.6 * asym), cheek_a)
                };

                let compound = if tile_rand(tid, ch + 9, seed) < comp_p * 0.75 {
                    let outer_reach = (reach * 0.38).max(0.015);
                    Some((
                        (h_edge - depth * 0.28).max(0.04),
                        (depth * 0.92) / outer_reach,
                    ))
                } else {
                    None
                };

                facets.push(ChiselFacet::EdgeWedge {
                    ex,
                    ey,
                    nx,
                    ny,
                    tx,
                    ty,
                    h_edge,
                    slope_in,
                    slope_tilt,
                    w_left,
                    w_right,
                    cheek_left,
                    cheek_right,
                    compound,
                    phase: tile_rand(tid, ch + 10, seed) * TAU,
                });
            }

            facets
        })
        .collect();

    let px_tile = (layout.count_x.max(layout.count_y) as f32) / (res.max(1) as f32);
    let avg_slope = (base_d / base_w.max(0.02)).clamp(0.3, 6.0);
    // Pixel-footprint-aware smooth-min crease radius (~1.5–2px crisp anti-aliased ridges!)
    let k_ridge = ridge_softness.clamp(0.0, 0.06).max(px_tile * 0.85 * avg_slope).clamp(0.002, 0.05);
    let k_cheek = (k_ridge * 1.15).clamp(0.003, 0.06);
    let k_multi = (k_ridge * 0.85).clamp(0.002, 0.05);

    // Pass 3: evaluate all pixels in parallel
    let w = res as usize;
    let rows: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = (0..res)
        .into_par_iter()
        .map(|y| {
            let row_off = (y as usize) * w;
            let mut r_h = vec![0.0f32; w];
            let mut r_f = vec![0.0f32; w];
            let mut r_r = vec![0.0f32; w];

            for x in 0..w {
                let idx = row_off + x;
                let h0 = height.data[idx];
                let s = layout.data[idx];
                if s.tile_id == EMPTY_TILE_ID || (s.tile_id as usize) >= total_tiles {
                    r_h[x] = h0;
                    continue;
                }
                let facets = &tile_plans[s.tile_id as usize];
                if facets.is_empty() {
                    r_h[x] = h0;
                    continue;
                }

                let mut p_min = 2.0f32;
                for facet in facets {
                    let p = facet.eval(s.local_x, s.local_y, irreg, k_cheek);
                    p_min = if p_min > 1.5 {
                        p
                    } else {
                        smin_poly(p_min, p, k_multi)
                    };
                }

                // Only sculpt stone faces; naturally leaves deeper grout floors untouched!
                let h_out = smin_poly(h0, p_min, k_ridge).clamp(0.0, 1.0);
                let in_stone = smoothstep(-0.4 * px_tile, 0.8 * px_tile, s.dist_to_edge);
                let facet_cov = smoothstep(-0.25 * k_ridge, 1.25 * k_ridge, h0 - p_min) * in_stone;

                // Crisp crease ridge right where the planar chisel plane meets the upper stone plateau
                let crease_dist = (h0 - p_min).abs() / (k_ridge * 2.1).max(0.004);
                let ridge = (1.0 - crease_dist.clamp(0.0, 1.0)).powi(2)
                    * smoothstep(0.0, 2.8 * px_tile, s.dist_to_edge);

                r_h[x] = h_out;
                r_f[x] = facet_cov.clamp(0.0, 1.0);
                r_r[x] = ridge.clamp(0.0, 1.0);
            }

            (r_h, r_f, r_r)
        })
        .collect();

    let total = w * w;
    let mut h_data = vec![0.0f32; total];
    let mut f_data = vec![0.0f32; total];
    let mut r_data = vec![0.0f32; total];
    for (y, (rh, rf, rr)) in rows.into_iter().enumerate() {
        let off = y * w;
        h_data[off..off + w].copy_from_slice(&rh);
        f_data[off..off + w].copy_from_slice(&rf);
        r_data[off..off + w].copy_from_slice(&rr);
    }

    let mut ports = BTreeMap::new();
    ports.insert(
        "height".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: h_data,
        }),
    );
    ports.insert(
        "facet_mask".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: f_data,
        }),
    );
    ports.insert(
        "ridge_mask".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: r_data,
        }),
    );
    NodeOutput::multi("height", ports)
}

// =============================================================================
// EdgeSeededFracture — Local Boundary-Seeded Polyline Cracks & Corner Shards
// =============================================================================

/// Closest point on 2D line segment `a -> b` from `p`.
/// Returns `(perpendicular_distance, signed_side, t_along_segment_0_to_1)`.
#[inline]
fn point_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32, f32) {
    let vx = bx - ax;
    let vy = by - ay;
    let len2 = vx * vx + vy * vy;
    if len2 <= 1e-10 {
        let dx = px - ax;
        let dy = py - ay;
        return ((dx * dx + dy * dy).sqrt(), 1.0, 0.0);
    }
    let t = (((px - ax) * vx + (py - ay) * vy) / len2).clamp(0.0, 1.0);
    let cx = ax + vx * t;
    let cy = ay + vy * t;
    let dx = px - cx;
    let dy = py - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    let cross = vx * (py - ay) - vy * (px - ax);
    let side = if cross >= 0.0 { 1.0 } else { -1.0 };
    (dist, side, t)
}

#[derive(Debug, Clone)]
struct CrackSegment {
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    u0: f32,
    u1: f32,
    width_scale: f32,
    depth_scale: f32,
    has_mouth: bool,
}

#[derive(Debug, Clone)]
struct CornerShardPlan {
    cx: f32,
    cy: f32,
    ax: f32,
    ay: f32,
    mx: f32,
    my: f32,
    bx: f32,
    by: f32,
    n1x: f32,
    n1y: f32,
    n2x: f32,
    n2y: f32,
    shard_is_convex: bool,
    sink: f32,
    tilt_x: f32,
    tilt_y: f32,
    w_intact: f32,
    w_shard: f32,
    cut_depth: f32,
    phase: f32,
}

impl CornerShardPlan {
    #[inline]
    fn signed_cut_dist(&self, lx: f32, ly: f32) -> f32 {
        let l1 = (lx - self.ax) * self.n1x + (ly - self.ay) * self.n1y;
        let l2 = (lx - self.mx) * self.n2x + (ly - self.my) * self.n2y;
        let in_intact = if self.shard_is_convex {
            l1 >= 0.0 || l2 >= 0.0
        } else {
            l1 >= 0.0 && l2 >= 0.0
        };
        let (d1, _, _) = point_to_segment(lx, ly, self.ax, self.ay, self.mx, self.my);
        let (d2, _, _) = point_to_segment(lx, ly, self.mx, self.my, self.bx, self.by);
        let d_abs = d1.min(d2);
        let raw_s = if in_intact { d_abs } else { -d_abs };
        // Subtle tile-local crystalline break wobble (100% shift-invariant!)
        let wobble = facet_micro_pert(lx * 1.4, ly * 1.4, self.phase) * 0.0042;
        raw_s + wobble
    }
}

#[derive(Debug, Clone, Default)]
struct TileFracturePlan {
    cracks: Vec<CrackSegment>,
    crack_phase: f32,
    crack_base_w: f32,
    crack_base_d: f32,
    shard: Option<CornerShardPlan>,
}

/// Edge-seeded local stone fracture generator (max 1 primary 1–2 segment polyline per damaged brick
/// with boundary-connected V-mouth and zero-width anti-aliased tip) + independent detached corner shards.
///
/// Consumes `layout` (`TileLayoutBuf`), `height` (`GrayBuf`), and optional `damage_weight` (`GrayBuf`).
/// Outputs: `height` (default), `crack_mask`, `shard_mask`, `lip_mask`.
#[allow(clippy::too_many_arguments)]
pub fn eval_edge_seeded_fracture(
    layout: &TileLayoutBuf,
    height: &GrayBuf,
    damage_weight: Option<&GrayBuf>,
    crack_density: f32,
    crack_width: f32,
    crack_depth: f32,
    crack_length: f32,
    mouth_flare: f32,
    shard_density: f32,
    shard_size: f32,
    shard_sink: f32,
    shard_tilt: f32,
    seed: u64,
) -> NodeOutput {
    let res = height.width;
    let total_tiles = (layout.count_x as usize) * (layout.count_y as usize);
    let c_dens = crack_density.clamp(0.0, 1.0);
    let c_wid = crack_width.clamp(0.002, 0.05);
    let c_dep = crack_depth.clamp(0.01, 0.55);
    let c_len = crack_length.clamp(0.12, 0.92);
    let flare = mouth_flare.clamp(0.0, 4.0);

    let s_dens = shard_density.clamp(0.0, 1.0);
    let s_size = shard_size.clamp(0.14, 0.62);
    let s_sink = shard_sink.clamp(0.0, 0.25);
    let s_tilt = shard_tilt.clamp(0.0, 0.28);

    // Optional per-tile translation-invariant damage weight average
    let tile_weight: Vec<f32> = if let Some(dw) = damage_weight {
        let mut sum_w = vec![0.0f64; total_tiles];
        let mut cnt_w = vec![0u32; total_tiles];
        let n_px = dw.data.len().min(layout.data.len());
        for i in 0..n_px {
            let tid = layout.data[i].tile_id as usize;
            if tid < total_tiles {
                sum_w[tid] += f64::from(dw.data[i]);
                cnt_w[tid] += 1;
            }
        }
        (0..total_tiles)
            .map(|tid| {
                if cnt_w[tid] > 0 {
                    (sum_w[tid] / f64::from(cnt_w[tid])) as f32
                } else {
                    1.0
                }
            })
            .collect()
    } else {
        vec![1.0f32; total_tiles]
    };

    // Precompute deterministic fracture + shard plan per integer tile_id (zero alloc in pixel loop!)
    let plans: Vec<TileFracturePlan> = (0..total_tiles)
        .map(|tid_usize| {
            let tid = tid_usize as u32;
            let wt = tile_weight[tid_usize].clamp(0.0, 1.5);
            let mut plan = TileFracturePlan::default();

            // 1. Independent Detached Corner Shard (max 1 per tile, preserves clean silhouette!)
            let mut sharded_corner: Option<usize> = None;
            let shard_roll = tile_rand(tid, 301, seed);
            if shard_roll < (s_dens * wt).clamp(0.0, 0.95) {
                let c_idx = ((tile_rand(tid, 302, seed) * 4.0).floor() as usize).min(3);
                sharded_corner = Some(c_idx);
                let corners: [(f32, f32, f32, f32); 4] = [
                    (-0.5, -0.5, 1.0, 1.0),
                    (0.5, -0.5, -1.0, 1.0),
                    (-0.5, 0.5, 1.0, -1.0),
                    (0.5, 0.5, -1.0, -1.0),
                ];
                let (cx, cy, sx, sy) = corners[c_idx];

                // Asymmetric boundary endpoints along the two edges meeting at (cx, cy)
                let da = (s_size * (0.58 + 0.84 * tile_rand(tid, 303, seed))).clamp(0.14, 0.64);
                let db = (s_size * (0.58 + 0.84 * tile_rand(tid, 304, seed))).clamp(0.14, 0.64);
                let ax = cx + sx * da;
                let ay = cy;
                let bx = cx;
                let by = cy + sy * db;

                // Slight stone-cleavage bend at secant midpoint M
                let dx = bx - ax;
                let dy = by - ay;
                let chord_len = (dx * dx + dy * dy).sqrt().max(1e-4);
                let px_u = -dy / chord_len;
                let py_u = dx / chord_len;
                let bend = (tile_rand(tid, 305, seed) - 0.5) * 0.14 * chord_len;
                let frac_m = 0.36 + 0.28 * tile_rand(tid, 306, seed);
                let mx = lerp(ax, bx, frac_m) + px_u * bend;
                let my = lerp(ay, by, frac_m) + py_u * bend;

                // Compute unit normals pointing strictly AWAY from corner (cx, cy) into intact tile
                let orient_normal = |p0x: f32, p0y: f32, p1x: f32, p1y: f32| -> (f32, f32) {
                    let ex = p1x - p0x;
                    let ey = p1y - p0y;
                    let el = (ex * ex + ey * ey).sqrt().max(1e-5);
                    let mut nx = -ey / el;
                    let mut ny = ex / el;
                    if (cx - p0x) * nx + (cy - p0y) * ny > 0.0 {
                        nx = -nx;
                        ny = -ny;
                    }
                    (nx, ny)
                };
                let (n1x, n1y) = orient_normal(ax, ay, mx, my);
                let (n2x, n2y) = orient_normal(mx, my, bx, by);
                let shard_is_convex = (bx - mx) * n1x + (by - my) * n1y < 0.0;

                let sink = s_sink * (0.55 + 0.80 * tile_rand(tid, 307, seed));
                let tilt_ang = tile_rand(tid, 308, seed) * TAU;
                let tilt_mag = s_tilt * (0.45 + 0.85 * tile_rand(tid, 309, seed));
                let w_intact = c_wid * (0.80 + 0.55 * tile_rand(tid, 310, seed));
                let w_shard = c_wid * (1.05 + 0.75 * tile_rand(tid, 311, seed));
                let cut_depth = c_dep * (0.85 + 0.40 * tile_rand(tid, 312, seed));

                plan.shard = Some(CornerShardPlan {
                    cx,
                    cy,
                    ax,
                    ay,
                    mx,
                    my,
                    bx,
                    by,
                    n1x,
                    n1y,
                    n2x,
                    n2y,
                    shard_is_convex,
                    sink,
                    tilt_x: tilt_ang.cos() * tilt_mag,
                    tilt_y: tilt_ang.sin() * tilt_mag,
                    w_intact,
                    w_shard,
                    cut_depth,
                    phase: tile_rand(tid, 313, seed) * TAU,
                });
            }

            // 2. Edge-Seeded Local Polyline Crack (max 1 primary crack per damaged brick!)
            let crack_roll = tile_rand(tid, 401, seed);
            if crack_roll < (c_dens * wt).clamp(0.0, 0.95) {
                // Pick an edge (if this tile also has a corner shard, avoid the two edges touching that corner)
                let edge_idx = if let Some(c_idx) = sharded_corner {
                    let opp_edges: [[usize; 2]; 4] = [
                        [1, 3], // TL shard -> Right or Bottom edge
                        [0, 3], // TR shard -> Left or Bottom edge
                        [1, 2], // BL shard -> Right or Top edge
                        [0, 2], // BR shard -> Left or Top edge
                    ];
                    let pick = usize::from(tile_rand(tid, 402, seed) >= 0.5);
                    opp_edges[c_idx][pick]
                } else {
                    ((tile_rand(tid, 402, seed) * 4.0).floor() as usize).min(3)
                };

                // Edge anchor slightly outside ±0.5 so entry V-mouth connects seamlessly to shared joint!
                let t_entry = (tile_rand(tid, 403, seed) - 0.5) * 0.74;
                let (p0x, p0y, base_ang) = match edge_idx {
                    0 => (-0.515, t_entry, 0.0f32),                              // Left -> +X
                    1 => (0.515, t_entry, std::f32::consts::PI),                 // Right -> -X
                    2 => (t_entry, -0.515, std::f32::consts::FRAC_PI_2),         // Top -> +Y
                    _ => (t_entry, 0.515, -std::f32::consts::FRAC_PI_2),         // Bottom -> -Y
                };

                // Asymmetric entry deflection (±14°..46°)
                let sign1 = if tile_rand(tid, 404, seed) < 0.5 { 1.0 } else { -1.0 };
                let defl1 = sign1 * (0.24 + 0.56 * tile_rand(tid, 405, seed));
                let ang1 = base_ang + defl1;

                let total_len = c_len * (0.52 + 0.78 * tile_rand(tid, 406, seed));
                let two_seg = tile_rand(tid, 407, seed) < 0.78;
                let frac1 = if two_seg {
                    0.42 + 0.24 * tile_rand(tid, 408, seed)
                } else {
                    1.0
                };
                let len1 = total_len * frac1;
                let p1x = (p0x + ang1.cos() * len1).clamp(-0.44, 0.44);
                let p1y = (p0y + ang1.sin() * len1).clamp(-0.44, 0.44);

                plan.crack_base_w = c_wid * (0.78 + 0.52 * tile_rand(tid, 409, seed));
                plan.crack_base_d = c_dep * (0.72 + 0.56 * tile_rand(tid, 410, seed));
                plan.crack_phase = tile_rand(tid, 411, seed) * TAU;

                plan.cracks.push(CrackSegment {
                    ax: p0x,
                    ay: p0y,
                    bx: p1x,
                    by: p1y,
                    u0: 0.0,
                    u1: frac1,
                    width_scale: 1.0,
                    depth_scale: 1.0,
                    has_mouth: true,
                });

                if two_seg {
                    let sign2 = if tile_rand(tid, 412, seed) < 0.65 { -sign1 } else { sign1 };
                    let bend2 = sign2 * (0.34 + 0.58 * tile_rand(tid, 413, seed));
                    let ang2 = ang1 + bend2;
                    let len2 = total_len * (1.0 - frac1);
                    let p2x = (p1x + ang2.cos() * len2).clamp(-0.43, 0.43);
                    let p2y = (p1y + ang2.sin() * len2).clamp(-0.43, 0.43);

                    plan.cracks.push(CrackSegment {
                        ax: p1x,
                        ay: p1y,
                        bx: p2x,
                        by: p2y,
                        u0: frac1,
                        u1: 1.0,
                        width_scale: 1.0,
                        depth_scale: 1.0,
                        has_mouth: false,
                    });

                    // Sparse short natural Y-tick hairline spur at the elbow (~22% of cracked tiles only)
                    if tile_rand(tid, 414, seed) < 0.22 {
                        let spur_ang = ang1 - bend2 * 0.85;
                        let spur_len = total_len * (0.18 + 0.16 * tile_rand(tid, 415, seed));
                        let sx2 = (p1x + spur_ang.cos() * spur_len).clamp(-0.43, 0.43);
                        let sy2 = (p1y + spur_ang.sin() * spur_len).clamp(-0.43, 0.43);
                        plan.cracks.push(CrackSegment {
                            ax: p1x,
                            ay: p1y,
                            bx: sx2,
                            by: sy2,
                            u0: frac1.max(0.35),
                            u1: 1.0,
                            width_scale: 0.62,
                            depth_scale: 0.58,
                            has_mouth: false,
                        });
                    }
                }
            }

            plan
        })
        .collect();

    let px_tile = (layout.count_x.max(layout.count_y) as f32) / (res.max(1) as f32);
    let w = res as usize;

    struct FractureRow {
        h: Vec<f32>,
        c: Vec<f32>,
        s: Vec<f32>,
        l: Vec<f32>,
    }

    let rows: Vec<FractureRow> = (0..res)
        .into_par_iter()
        .map(|y| {
            let row_off = (y as usize) * w;
            let mut r_h = vec![0.0f32; w];
            let mut r_c = vec![0.0f32; w];
            let mut r_s = vec![0.0f32; w];
            let mut r_l = vec![0.0f32; w];

            for x in 0..w {
                let idx = row_off + x;
                let h0 = height.data[idx];
                let s = layout.data[idx];
                if s.tile_id == EMPTY_TILE_ID || (s.tile_id as usize) >= total_tiles {
                    r_h[x] = h0;
                    continue;
                }
                let plan = &plans[s.tile_id as usize];
                if plan.cracks.is_empty() && plan.shard.is_none() {
                    r_h[x] = h0;
                    continue;
                }

                let in_stone = smoothstep(-0.4 * px_tile, 0.8 * px_tile, s.dist_to_edge);
                let mut h_cur = h0;
                let mut crack_cov = 0.0f32;
                let mut shard_cov = 0.0f32;
                let mut lip_cov = 0.0f32;

                // A. Independent Detached Corner Shard (independent sink + tilt + asymmetric break seam!)
                if let Some(sh) = &plan.shard {
                    let s_cut = sh.signed_cut_dist(s.local_x, s.local_y);
                    let aa = (0.85 * px_tile).max(1e-4);
                    let inside_shard = smoothstep(aa, -aa, s_cut) * in_stone;
                    shard_cov = inside_shard;

                    if inside_shard > 1e-4 {
                        let d_tilt = (s.local_x - sh.cx) * sh.tilt_x + (s.local_y - sh.cy) * sh.tilt_y;
                        let h_sunk = (h_cur - sh.sink + d_tilt).clamp(0.14, 0.96);
                        h_cur = lerp(h_cur, h_sunk, inside_shard);
                    }

                    // Asymmetric break groove along s_cut == 0 with crisp independent lips on both sides
                    let half_w = if s_cut >= 0.0 { sh.w_intact } else { sh.w_shard };
                    let eff_w = half_w.max(px_tile * 0.95);
                    let q = (s_cut.abs() / eff_w).clamp(0.0, 1.0);
                    let groove = (1.0 - smoothstep(0.0, 1.0, q)).powf(1.30) * in_stone;
                    if groove > 1e-4 {
                        h_cur = (h_cur - sh.cut_depth * groove).max(0.08);
                        crack_cov = crack_cov.max(groove);
                    }

                    // Sunlit/exposed intact lip right on the raised parent shoulder
                    if s_cut > 0.0 && s_cut < eff_w * 2.8 {
                        let lip = smoothstep(eff_w * 0.45, eff_w * 1.15, s_cut)
                            * (1.0 - smoothstep(eff_w * 1.35, eff_w * 2.8, s_cut))
                            * in_stone;
                        lip_cov = lip_cov.max(lip);
                    }
                }

                // B. Edge-Seeded 1–2 Segment Polyline Crack (widened entry V-mouth -> zero-width AA tip!)
                if !plan.cracks.is_empty() && in_stone > 1e-4 {
                    let wobble = facet_micro_pert(s.local_x * 2.1, s.local_y * 2.1, plan.crack_phase) * 0.0038;
                    let mut best_carve = 0.0f32;
                    let mut best_cov = 0.0f32;
                    let mut best_lip = 0.0f32;

                    for seg in &plan.cracks {
                        let (raw_d, side, t_seg) =
                            point_to_segment(s.local_x, s.local_y, seg.ax, seg.ay, seg.bx, seg.by);
                        let u = lerp(seg.u0, seg.u1, t_seg).clamp(0.0, 1.0);
                        let taper = (1.0 - u).max(0.0);

                        // Entry V-mouth notch connected right into the shared tile boundary
                        let mouth_boost = if seg.has_mouth && u < 0.24 {
                            let m = (0.24 - u) / 0.24;
                            m * m
                        } else {
                            0.0
                        };

                        let base_w = plan.crack_base_w
                            * seg.width_scale
                            * taper.powf(0.82)
                            * (1.0 + flare * mouth_boost);
                        let asym_w = if side >= 0.0 { base_w * 1.18 } else { base_w * 0.82 };
                        let eff_w = asym_w.max(px_tile * 0.90);
                        // Sub-pixel footprint coverage smoothly fades zero-width tip without dots!
                        let tip_aa = (asym_w / eff_w).clamp(0.0, 1.0);

                        let dist_eff = (raw_d + wobble * side * (0.35 + 0.65 * taper)).max(0.0);
                        if dist_eff < eff_w * 2.6 {
                            let q = (dist_eff / eff_w).clamp(0.0, 1.0);
                            let cov = (1.0 - smoothstep(0.0, 1.0, q)) * tip_aa;
                            let depth_u = plan.crack_base_d
                                * seg.depth_scale
                                * taper.powf(1.05)
                                * (1.0 + 0.35 * mouth_boost);
                            let carve = depth_u * cov.powf(1.18);
                            best_carve = best_carve.max(carve);
                            best_cov = best_cov.max(cov);

                            if side < 0.0 && dist_eff > eff_w * 0.45 {
                                let lip = smoothstep(eff_w * 0.45, eff_w * 1.15, dist_eff)
                                    * (1.0 - smoothstep(eff_w * 1.30, eff_w * 2.6, dist_eff))
                                    * taper.powf(0.5);
                                best_lip = best_lip.max(lip);
                            }
                        }
                    }

                    if best_carve > 1e-4 {
                        h_cur = (h_cur - best_carve * in_stone).max(0.08);
                        crack_cov = crack_cov.max(best_cov * in_stone);
                    }
                    lip_cov = lip_cov.max(best_lip * in_stone);
                }

                r_h[x] = h_cur.clamp(0.0, 1.0);
                r_c[x] = crack_cov.clamp(0.0, 1.0);
                r_s[x] = shard_cov.clamp(0.0, 1.0);
                r_l[x] = lip_cov.clamp(0.0, 1.0);
            }

            FractureRow {
                h: r_h,
                c: r_c,
                s: r_s,
                l: r_l,
            }
        })
        .collect();

    let total = w * w;
    let mut h_data = vec![0.0f32; total];
    let mut c_data = vec![0.0f32; total];
    let mut s_data = vec![0.0f32; total];
    let mut l_data = vec![0.0f32; total];
    for (y, row) in rows.into_iter().enumerate() {
        let off = y * w;
        h_data[off..off + w].copy_from_slice(&row.h);
        c_data[off..off + w].copy_from_slice(&row.c);
        s_data[off..off + w].copy_from_slice(&row.s);
        l_data[off..off + w].copy_from_slice(&row.l);
    }

    let mut ports = BTreeMap::new();
    ports.insert(
        "height".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: h_data,
        }),
    );
    ports.insert(
        "crack_mask".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: c_data,
        }),
    );
    ports.insert(
        "shard_mask".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: s_data,
        }),
    );
    ports.insert(
        "lip_mask".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: l_data,
        }),
    );
    NodeOutput::multi("height", ports)
}
