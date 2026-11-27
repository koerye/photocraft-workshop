use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use crate::buffer::{ColorBuf, GrayBuf, NodeOutput, Value};
use crate::error::Result;
use crate::graph::{GradientKind, ShapeKind};
use crate::math::{hash_u64, hash2_f32, periodic_fbm, smoothstep, wrap_unit};

#[allow(clippy::too_many_arguments)]
pub fn eval_perlin_noise(
    res: u32,
    scale_x: f32,
    scale_y: f32,
    octaves: u32,
    persistence: f32,
    lacunarity: f32,
    seed: u64,
    ridged: bool,
) -> NodeOutput {
    let buf = GrayBuf::from_fn(res, res, |_, _, u, v| {
        periodic_fbm(
            u,
            v,
            scale_x,
            scale_y,
            octaves,
            persistence,
            lacunarity,
            seed,
            ridged,
        )
    });
    NodeOutput::single(Value::gray(buf))
}

/// Periodic Torus Voronoi with exact Inigo Quilez border distance.
/// Ports: `f1` (default), `f2_minus_f1`, `edge_distance`, `cell_id`.
pub fn eval_voronoi_cells(
    res: u32,
    scale_x: f32,
    scale_y: f32,
    jitter: f32,
    seed: u64,
) -> NodeOutput {
    let nx = (scale_x.round() as i32).max(1);
    let ny = (scale_y.round() as i32).max(1);
    let jit = jitter.clamp(0.0, 1.0);
    let seed_x = hash_u64(seed ^ 0x1111_AAAA);
    let seed_y = hash_u64(seed ^ 0x2222_BBBB);
    let seed_id = hash_u64(seed ^ 0x9E37_79B9);

    let inv = 1.0 / res as f32;
    let total = (res as usize) * (res as usize);
    let mut f1_data = vec![0.0f32; total];
    let mut f2f1_data = vec![0.0f32; total];
    let mut edge_data = vec![0.0f32; total];
    let mut id_data = vec![0.0f32; total];

    use rayon::prelude::*;
    let w = res as usize;

    struct VoronoiRow {
        f1: Vec<f32>,
        f2f1: Vec<f32>,
        edge: Vec<f32>,
        id: Vec<f32>,
    }

    // Compute per-row in parallel into structured row buffers, then unpack cleanly.
    let rows: Vec<VoronoiRow> = (0..res)
        .into_par_iter()
        .map(|y| {
            let v = (y as f32 + 0.5) * inv;
            let py = v * ny as f32;
            let cy = py.floor() as i32;
            let mut r_f1 = vec![0.0f32; w];
            let mut r_f2f1 = vec![0.0f32; w];
            let mut r_edge = vec![0.0f32; w];
            let mut r_id = vec![0.0f32; w];

            for x in 0..res {
                let u = (x as f32 + 0.5) * inv;
                let px = u * nx as f32;
                let cx = px.floor() as i32;

                // Pass 1: find closest site in 3x3 torus neighborhood around (cx, cy).
                let mut best_d2 = f32::INFINITY;
                let mut second_d2 = f32::INFINITY;
                let mut best_rel = [0.0f32; 2];
                let mut best_cell = (0i32, 0i32);
                let mut best_rxy = (cx, cy);
                let mut best_dxy = (0i32, 0i32);
                let mut rels = [[0.0f32; 2]; 9];
                let mut idx = 0usize;

                for dy in -1..=1 {
                    let ry = cy + dy;
                    let wy = ry.rem_euclid(ny);
                    for dx in -1..=1 {
                        let rx = cx + dx;
                        let wx = rx.rem_euclid(nx);
                        let ox = 0.5 + (hash2_f32(wx, wy, seed_x) - 0.5) * jit;
                        let oy = 0.5 + (hash2_f32(wx, wy, seed_y) - 0.5) * jit;
                        let rel_x = (rx as f32 + ox) - px;
                        let rel_y = (ry as f32 + oy) - py;
                        rels[idx] = [rel_x, rel_y];
                        idx += 1;

                        let d2 = rel_x * rel_x + rel_y * rel_y;
                        if d2 < best_d2 {
                            second_d2 = best_d2;
                            best_d2 = d2;
                            best_rel = [rel_x, rel_y];
                            best_cell = (wx, wy);
                            best_rxy = (rx, ry);
                            best_dxy = (dx, dy);
                        } else if d2 < second_d2 {
                            second_d2 = d2;
                        }
                    }
                }

                // Pass 2: exact perpendicular distance to closest Voronoi cell bisector edge AND
                // second-closest site across the union of [-1..=1] around (cx, cy) and [-1..=1]
                // around best_cell `(best_rxy)` so cell boundaries have zero discontinuities.
                let mut min_edge = f32::INFINITY;
                let mut consider_neighbor = |rel: [f32; 2], check_second: bool| {
                    if check_second {
                        let d2 = rel[0] * rel[0] + rel[1] * rel[1];
                        if d2 < second_d2 {
                            second_d2 = d2;
                        }
                    }
                    let diff_x = rel[0] - best_rel[0];
                    let diff_y = rel[1] - best_rel[1];
                    let len = (diff_x * diff_x + diff_y * diff_y).sqrt();
                    if len > 1e-6 {
                        let mid_x = 0.5 * (rel[0] + best_rel[0]);
                        let mid_y = 0.5 * (rel[1] + best_rel[1]);
                        let edge_d = (mid_x * diff_x + mid_y * diff_y) / len;
                        if edge_d < min_edge {
                            min_edge = edge_d;
                        }
                    }
                };

                let mut k = 0usize;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let rel = rels[k];
                        k += 1;
                        if (dx, dy) == best_dxy {
                            continue;
                        }
                        consider_neighbor(rel, false);
                    }
                }

                for dy in -1..=1 {
                    let nry = best_rxy.1 + dy;
                    let nwy = nry.rem_euclid(ny);
                    for dx in -1..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nrx = best_rxy.0 + dx;
                        // Skip cells already evaluated in Pass 1 around (cx, cy).
                        if (nrx - cx).abs() <= 1 && (nry - cy).abs() <= 1 {
                            continue;
                        }
                        let nwx = nrx.rem_euclid(nx);
                        let ox = 0.5 + (hash2_f32(nwx, nwy, seed_x) - 0.5) * jit;
                        let oy = 0.5 + (hash2_f32(nwx, nwy, seed_y) - 0.5) * jit;
                        let rel = [(nrx as f32 + ox) - px, (nry as f32 + oy) - py];
                        consider_neighbor(rel, true);
                    }
                }

                let d1 = best_d2.sqrt();
                let d2 = second_d2.sqrt();
                let xi = x as usize;
                r_f1[xi] = d1.clamp(0.0, 1.0);
                r_f2f1[xi] = (d2 - d1).clamp(0.0, 1.0);
                r_edge[xi] = (min_edge.max(0.0) * 2.0).clamp(0.0, 1.0);
                r_id[xi] = 0.05 + 0.90 * hash2_f32(best_cell.0, best_cell.1, seed_id);
            }
            VoronoiRow {
                f1: r_f1,
                f2f1: r_f2f1,
                edge: r_edge,
                id: r_id,
            }
        })
        .collect();

    for (y, row) in rows.into_iter().enumerate() {
        let off = y * w;
        f1_data[off..off + w].copy_from_slice(&row.f1);
        f2f1_data[off..off + w].copy_from_slice(&row.f2f1);
        edge_data[off..off + w].copy_from_slice(&row.edge);
        id_data[off..off + w].copy_from_slice(&row.id);
    }

    let mut ports = BTreeMap::new();
    ports.insert(
        "f1".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: f1_data,
        }),
    );
    ports.insert(
        "f2_minus_f1".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: f2f1_data,
        }),
    );
    ports.insert(
        "edge_distance".to_string(),
        Value::gray(GrayBuf {
            width: res,
            height: res,
            data: edge_data,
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
    NodeOutput::multi("f1", ports)
}

pub fn eval_white_noise(res: u32, seed: u64) -> NodeOutput {
    let buf = GrayBuf::from_fn(res, res, |x, y, _, _| hash2_f32(x as i32, y as i32, seed));
    NodeOutput::single(Value::gray(buf))
}

pub fn eval_shape(
    res: u32,
    kind: ShapeKind,
    scale: f32,
    sides: u32,
    rounding: f32,
    bevel: f32,
) -> NodeOutput {
    let s = scale.clamp(0.05, 1.0);
    let half = 0.5 * s;
    let round_r = rounding.clamp(0.0, 0.99) * half;
    let bev = bevel.clamp(0.0, 1.0) * half;
    let aa = (1.5 / res as f32).max(1e-4);

    let buf = GrayBuf::from_fn(res, res, |_, _, u, v| {
        let px = u - 0.5;
        let py = v - 0.5;
        match kind {
            ShapeKind::Disc => {
                let d = (px * px + py * py).sqrt() - half;
                sdf_to_height(d, bev, aa)
            }
            ShapeKind::Square => {
                let d = sdf_rounded_box(px, py, half, half, round_r);
                sdf_to_height(d, bev, aa)
            }
            ShapeKind::Brick => {
                let d = sdf_rounded_box(px, py, half, half * 0.55, round_r * 0.55);
                sdf_to_height(d, bev, aa)
            }
            ShapeKind::Paraboloid => {
                let r = (px * px + py * py).sqrt() / half;
                (1.0 - r * r).max(0.0)
            }
            ShapeKind::Bell => {
                let r = (px * px + py * py).sqrt() / half;
                if r >= 1.0 {
                    0.0
                } else {
                    0.5 * (1.0 + (r * PI).cos())
                }
            }
            ShapeKind::Capsule => {
                let seg_half = (half * 0.55).max(1e-4);
                let cap_r = (half * 0.35).max(1e-4);
                let cx = px.clamp(-seg_half, seg_half);
                let d = ((px - cx).powi(2) + py * py).sqrt() - cap_r;
                sdf_to_height(d, bev, aa)
            }
            ShapeKind::Polygon => {
                let n = sides.clamp(3, 16) as f32;
                let a = py.atan2(px) + PI / n;
                let sector = TAU / n;
                let r = (px * px + py * py).sqrt();
                let d = (a.rem_euclid(sector) - 0.5 * sector).cos() * r - half * (PI / n).cos();
                sdf_to_height(d, bev, aa)
            }
            ShapeKind::Star => {
                let n = sides.clamp(3, 16) as f32;
                let r = (px * px + py * py).sqrt();
                let a = py.atan2(px);
                let wave = 0.5 + 0.5 * (a * n).cos();
                let target_r = half * (0.45 + 0.55 * wave);
                let d = r - target_r;
                sdf_to_height(d, bev, aa)
            }
            ShapeKind::Wave => {
                let val = 0.5 + 0.5 * (u * TAU * (1.0 / s.max(0.1)).round().max(1.0)).sin();
                val.clamp(0.0, 1.0)
            }
        }
    });
    NodeOutput::single(Value::gray(buf))
}

#[inline]
fn sdf_rounded_box(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let r = r.min(bx).min(by);
    let qx = px.abs() - (bx - r);
    let qy = py.abs() - (by - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

#[inline]
fn sdf_to_height(sdf: f32, bevel: f32, aa: f32) -> f32 {
    if bevel <= aa {
        1.0 - smoothstep(-aa, aa, sdf)
    } else {
        ((-sdf) / bevel).clamp(0.0, 1.0)
    }
}

pub fn eval_gradient(res: u32, kind: GradientKind, angle_deg: f32, tiling: f32) -> NodeOutput {
    let rad = angle_deg.to_radians();
    let tile = tiling.round().max(1.0);
    // Snap wavevector to integer torus frequencies so gradient is 100% periodic at any angle!
    let mut kx = (rad.cos() * tile).round();
    let ky = (rad.sin() * tile).round();
    if kx.abs() < 0.5 && ky.abs() < 0.5 {
        kx = tile;
    }

    let buf = GrayBuf::from_fn(res, res, |_, _, u, v| match kind {
        GradientKind::Linear => wrap_unit(u * kx + v * ky),
        GradientKind::Axial => {
            let phase = wrap_unit(u * kx + v * ky);
            1.0 - (2.0 * phase - 1.0).abs()
        }
        GradientKind::Radial => {
            let tu = wrap_unit(u * tile) - 0.5;
            let tv = wrap_unit(v * tile) - 0.5;
            (1.0 - 2.0 * (tu * tu + tv * tv).sqrt()).clamp(0.0, 1.0)
        }
    });
    NodeOutput::single(Value::gray(buf))
}

pub fn eval_constant_gray(res: u32, value: f32) -> NodeOutput {
    NodeOutput::single(Value::gray(GrayBuf::new(res, res, value.clamp(0.0, 1.0))))
}

pub fn eval_constant_color(res: u32, rgba: [f32; 4]) -> NodeOutput {
    let c = [
        rgba[0].clamp(0.0, 1.0),
        rgba[1].clamp(0.0, 1.0),
        rgba[2].clamp(0.0, 1.0),
        rgba[3].clamp(0.0, 1.0),
    ];
    NodeOutput::single(Value::color(ColorBuf::new(res, res, c)))
}

pub fn eval_bitmap_input(res: u32, path: &str) -> Result<NodeOutput> {
    let buf = ColorBuf::load_resized(path, res, res)?;
    Ok(NodeOutput::single(Value::color(buf)))
}

/// Evaluate a [`NodeOp::LiveImage`] from an in-memory [`ColorBuf`] (bilinearly resampled to `res×res`
/// if dimensions differ), falling back to `fallback_path` on disk or neutral mid-gray if absent.
pub fn eval_live_image(
    res: u32,
    live: Option<&ColorBuf>,
    fallback_path: Option<&str>,
) -> Result<NodeOutput> {
    if let Some(src) = live {
        if src.width == res && src.height == res {
            return Ok(NodeOutput::single(Value::color(src.clone())));
        }
        let buf = ColorBuf::from_fn(res, res, |_, _, u, v| src.sample_uv(u, v));
        return Ok(NodeOutput::single(Value::color(buf)));
    }
    if let Some(path) = fallback_path
        && !path.is_empty()
        && std::path::Path::new(path).exists()
    {
        return eval_bitmap_input(res, path);
    }
    Ok(NodeOutput::single(Value::color(ColorBuf::new(
        res,
        res,
        [0.5, 0.5, 0.5, 1.0],
    ))))
}
