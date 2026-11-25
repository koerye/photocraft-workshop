use std::collections::BTreeMap;
use std::f32::consts::TAU;

use rayon::prelude::*;

use crate::buffer::{GrayBuf, NodeOutput, Value};
use crate::graph::{ScatterBlendMode, TileShape};
use crate::math::{hash_u64, hash2_f32, smoothstep, torus_delta};

/// Periodic Torus TileGenerator (running bond bricks, squares, discs, paraboloids).
/// Multi-port outputs: `height` (default), `cell_id`, `mask`.
#[allow(clippy::too_many_arguments)]
pub fn eval_tile_generator(
    res: u32,
    count_x: u32,
    count_y: u32,
    offset_stagger: f32,
    gap_x: f32,
    gap_y: f32,
    bevel: f32,
    size_random: f32,
    pos_random: f32,
    rot_random_deg: f32,
    luma_random: f32,
    shape: TileShape,
    seed: u64,
) -> NodeOutput {
    let nx = count_x.max(1) as i32;
    let ny = count_y.max(1) as i32;
    let gx_gap = gap_x.clamp(0.0, 0.45);
    let gy_gap = gap_y.clamp(0.0, 0.45);
    let bev = bevel.clamp(0.0, 0.48);
    let s_rnd = size_random.clamp(0.0, 0.6);
    let p_rnd = pos_random.clamp(0.0, 0.45);
    let r_rnd = rot_random_deg.to_radians();
    let l_rnd = luma_random.clamp(0.0, 0.9);

    let seed_px = hash_u64(seed ^ 0x1010_2020);
    let seed_py = hash_u64(seed ^ 0x3030_4040);
    let seed_sz = hash_u64(seed ^ 0x5050_6060);
    let seed_rt = hash_u64(seed ^ 0x7070_8080);
    let seed_lm = hash_u64(seed ^ 0x9090_A0A0);
    let seed_id = hash_u64(seed ^ 0xB0B0_C0C0);

    let inv = 1.0 / res as f32;
    let aa_x = (1.5 * nx as f32 * inv).max(1e-4);
    let aa_y = (1.5 * ny as f32 * inv).max(1e-4);
    let aa = aa_x.max(aa_y);

    let w = res as usize;
    let rows: Vec<(Vec<f32>, Vec<f32>, Vec<f32>)> = (0..res)
        .into_par_iter()
        .map(|y| {
            let v = (y as f32 + 0.5) * inv;
            let grid_y = v * ny as f32;
            let cy = grid_y.floor() as i32;

            let mut r_h = vec![0.0f32; w];
            let mut r_id = vec![0.0f32; w];
            let mut r_mask = vec![0.0f32; w];

            for x in 0..res {
                let u = (x as f32 + 0.5) * inv;
                let mut best_h = 0.0f32;
                let mut best_id = 0.0f32;
                let mut best_mask = 0.0f32;

                for dy in -1..=1 {
                    let ry = cy + dy;
                    let wy = ry.rem_euclid(ny);
                    let row_stagger = (wy as f32) * offset_stagger;
                    let grid_x = u * nx as f32 - row_stagger;
                    let cx = grid_x.floor() as i32;

                    for dx in -1..=1 {
                        let rx = cx + dx;
                        let wx = rx.rem_euclid(nx);

                        let jx = (hash2_f32(wx, wy, seed_px) - 0.5) * p_rnd;
                        let jy = (hash2_f32(wx, wy, seed_py) - 0.5) * p_rnd;
                        let scale = 1.0 - hash2_f32(wx, wy, seed_sz) * s_rnd;
                        let angle = (hash2_f32(wx, wy, seed_rt) - 0.5) * 2.0 * r_rnd;
                        let luma = 1.0 - hash2_f32(wx, wy, seed_lm) * l_rnd;

                        let dx_local = grid_x - (rx as f32 + 0.5 + jx);
                        let dy_local = grid_y - (ry as f32 + 0.5 + jy);

                        let ca = angle.cos();
                        let sa = angle.sin();
                        let lx = (dx_local * ca + dy_local * sa) / scale.max(0.1);
                        let ly = (-dx_local * sa + dy_local * ca) / scale.max(0.1);

                        let hx = (0.5 - gx_gap).max(0.02);
                        let hy = (0.5 - gy_gap).max(0.02);

                        let (raw_h, mask_val) = match shape {
                            TileShape::Brick | TileShape::Square => {
                                let corner_r = if shape == TileShape::Brick {
                                    (bev * 0.45).min(hx * 0.4).min(hy * 0.4)
                                } else {
                                    (bev * 0.25).min(hx * 0.35).min(hy * 0.35)
                                };
                                let qx = lx.abs() - (hx - corner_r);
                                let qy = ly.abs() - (hy - corner_r);
                                let sdf = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt()
                                    + qx.max(qy).min(0.0)
                                    - corner_r;
                                let m = 1.0 - smoothstep(-aa, aa, sdf);
                                let h = if bev > aa {
                                    smoothstep(0.0, bev, -sdf)
                                } else {
                                    m
                                };
                                (h, m)
                            }
                            TileShape::Disc => {
                                let rad = hx.min(hy);
                                let sdf = (lx * lx + ly * ly).sqrt() - rad;
                                let m = 1.0 - smoothstep(-aa, aa, sdf);
                                let h = if bev > aa {
                                    smoothstep(0.0, bev, -sdf)
                                } else {
                                    m
                                };
                                (h, m)
                            }
                            TileShape::Paraboloid => {
                                let rx_n = lx / hx;
                                let ry_n = ly / hy;
                                let r2 = rx_n * rx_n + ry_n * ry_n;
                                let h = (1.0 - r2).max(0.0);
                                let m = 1.0 - smoothstep(0.95, 1.0, r2);
                                (h, m)
                            }
                        };

                        let weighted_h = raw_h * luma;
                        if weighted_h > best_h {
                            best_h = weighted_h;
                            best_id = 0.05 + 0.90 * hash2_f32(wx, wy, seed_id);
                        }
                        if mask_val > best_mask {
                            best_mask = mask_val;
                        }
                    }
                }

                let xi = x as usize;
                r_h[xi] = best_h.clamp(0.0, 1.0);
                r_id[xi] = if best_mask > 0.2 { best_id } else { 0.0 };
                r_mask[xi] = best_mask.clamp(0.0, 1.0);
            }
            (r_h, r_id, r_mask)
        })
        .collect();

    let total = w * w;
    let mut h_data = vec![0.0f32; total];
    let mut id_data = vec![0.0f32; total];
    let mut mask_data = vec![0.0f32; total];
    for (y, (rh, rid, rmask)) in rows.into_iter().enumerate() {
        let off = y * w;
        h_data[off..off + w].copy_from_slice(&rh);
        id_data[off..off + w].copy_from_slice(&rid);
        mask_data[off..off + w].copy_from_slice(&rmask);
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
        "cell_id".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: id_data,
        }),
    );
    ports.insert(
        "mask".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: mask_data,
        }),
    );
    NodeOutput::multi("height", ports)
}

/// Scatter an input `pattern` across a periodic `count_x × count_y` grid with optional
/// `scale_map`, `rot_map`, and `mask_map`.
#[allow(clippy::too_many_arguments)]
pub fn eval_tile_sampler(
    res: u32,
    pattern: &GrayBuf,
    scale_map: Option<&GrayBuf>,
    rot_map: Option<&GrayBuf>,
    mask_map: Option<&GrayBuf>,
    count_x: u32,
    count_y: u32,
    offset_stagger: f32,
    scale: f32,
    size_random: f32,
    pos_random: f32,
    rot_random_deg: f32,
    luma_random: f32,
    scale_map_strength: f32,
    rot_map_strength: f32,
    mask_threshold: f32,
    blend_mode: ScatterBlendMode,
    seed: u64,
) -> NodeOutput {
    let nx = count_x.max(1) as i32;
    let ny = count_y.max(1) as i32;
    let base_scale = scale.clamp(0.1, 2.5);
    let s_rnd = size_random.clamp(0.0, 0.8);
    let p_rnd = pos_random.clamp(0.0, 0.8);
    let r_rnd = rot_random_deg.to_radians();
    let l_rnd = luma_random.clamp(0.0, 0.9);

    let seed_px = hash_u64(seed ^ 0x1234_5678);
    let seed_py = hash_u64(seed ^ 0x2345_6789);
    let seed_sz = hash_u64(seed ^ 0x3456_789A);
    let seed_rt = hash_u64(seed ^ 0x4567_89AB);
    let seed_lm = hash_u64(seed ^ 0x5678_9ABC);

    let buf = GrayBuf::from_fn(res, res, |_, _, u, v| {
        let gy = v * ny as f32;
        let cy = gy.floor() as i32;
        let mut acc = 0.0f32;

        for dy in -1..=1 {
            let ry = cy + dy;
            let wy = ry.rem_euclid(ny);
            let stagger = (wy as f32) * offset_stagger;
            let gx = u * nx as f32 - stagger;
            let cx = gx.floor() as i32;

            for dx in -1..=1 {
                let rx = cx + dx;
                let wx = rx.rem_euclid(nx);

                let jx = (hash2_f32(wx, wy, seed_px) - 0.5) * p_rnd;
                let jy = (hash2_f32(wx, wy, seed_py) - 0.5) * p_rnd;

                let cell_center_u = ((wx as f32 + 0.5 + jx + stagger) / nx as f32).rem_euclid(1.0);
                let cell_center_v = ((wy as f32 + 0.5 + jy) / ny as f32).rem_euclid(1.0);

                if let Some(mask) = mask_map
                    && mask.sample_uv(cell_center_u, cell_center_v) < mask_threshold
                {
                    continue;
                }

                let mut sc = base_scale * (1.0 - hash2_f32(wx, wy, seed_sz) * s_rnd);
                if let Some(sm) = scale_map {
                    let mv = sm.sample_uv(cell_center_u, cell_center_v);
                    sc *= 1.0 + (mv - 0.5) * 2.0 * scale_map_strength;
                }
                let sc = sc.max(0.05);

                let mut angle = (hash2_f32(wx, wy, seed_rt) - 0.5) * 2.0 * r_rnd;
                if let Some(rm) = rot_map {
                    let rv = rm.sample_uv(cell_center_u, cell_center_v);
                    angle += rv * TAU * rot_map_strength;
                }

                let luma = 1.0 - hash2_f32(wx, wy, seed_lm) * l_rnd;
                let lx = gx - (rx as f32 + 0.5 + jx);
                let ly = gy - (ry as f32 + 0.5 + jy);

                let ca = angle.cos();
                let sa = angle.sin();
                let pu = (lx * ca + ly * sa) / sc + 0.5;
                let pv = (-lx * sa + ly * ca) / sc + 0.5;

                if (0.0..=1.0).contains(&pu) && (0.0..=1.0).contains(&pv) {
                    let sample = pattern.sample_uv(pu, pv) * luma;
                    acc = match blend_mode {
                        ScatterBlendMode::Max => acc.max(sample),
                        ScatterBlendMode::Add => (acc + sample).min(1.0),
                        ScatterBlendMode::Alpha => acc * (1.0 - sample) + sample,
                    };
                }
            }
        }
        acc.clamp(0.0, 1.0)
    });

    NodeOutput::single(Value::gray(buf))
}

/// Circular splatter scatterer (wraps seamlessly on Torus).
#[allow(clippy::too_many_arguments)]
pub fn eval_splatter_circular(
    res: u32,
    pattern: &GrayBuf,
    count: u32,
    radius: f32,
    scale: f32,
    rot_align: bool,
    rot_random_deg: f32,
    size_random: f32,
    luma_random: f32,
    rings: u32,
    seed: u64,
) -> NodeOutput {
    let n = count.clamp(1, 128);
    let ring_count = rings.clamp(1, 8);
    let base_rad = radius.clamp(0.02, 0.48);
    let base_scale = scale.clamp(0.04, 1.0);
    let r_rnd = rot_random_deg.to_radians();
    let s_rnd = size_random.clamp(0.0, 0.8);
    let l_rnd = luma_random.clamp(0.0, 0.85);

    struct Stamp {
        cx: f32,
        cy: f32,
        inv_scale: f32,
        cos_a: f32,
        sin_a: f32,
        luma: f32,
    }

    let mut stamps = Vec::with_capacity((n * ring_count) as usize);
    for ring in 0..ring_count {
        let r_frac = if ring_count == 1 {
            1.0
        } else {
            (ring as f32 + 0.5) / ring_count as f32
        };
        let ring_r = base_rad * r_frac;
        for i in 0..n {
            let idx = (ring * n + i) as i32;
            let theta = (i as f32 / n as f32) * TAU
                + (ring as f32) * 0.5 * (TAU / n as f32)
                + (hash2_f32(idx, 1, seed) - 0.5) * 0.15;
            let cx = (0.5 + ring_r * theta.cos()).rem_euclid(1.0);
            let cy = (0.5 + ring_r * theta.sin()).rem_euclid(1.0);
            let sc = (base_scale * (1.0 - hash2_f32(idx, 2, seed) * s_rnd)).max(0.02);
            let base_rot = if rot_align { theta } else { 0.0 };
            let rot = base_rot + (hash2_f32(idx, 3, seed) - 0.5) * 2.0 * r_rnd;
            let luma = 1.0 - hash2_f32(idx, 4, seed) * l_rnd;
            stamps.push(Stamp {
                cx,
                cy,
                inv_scale: 1.0 / sc,
                cos_a: rot.cos(),
                sin_a: rot.sin(),
                luma,
            });
        }
    }

    let buf = GrayBuf::from_fn(res, res, |_, _, u, v| {
        let mut best = 0.0f32;
        for st in &stamps {
            let dx = torus_delta(u, st.cx);
            let dy = torus_delta(v, st.cy);
            let pu = (dx * st.cos_a + dy * st.sin_a) * st.inv_scale + 0.5;
            let pv = (-dx * st.sin_a + dy * st.cos_a) * st.inv_scale + 0.5;
            if (0.0..=1.0).contains(&pu) && (0.0..=1.0).contains(&pv) {
                let s = pattern.sample_uv(pu, pv) * st.luma;
                if s > best {
                    best = s;
                }
            }
        }
        best.clamp(0.0, 1.0)
    });

    NodeOutput::single(Value::gray(buf))
}
