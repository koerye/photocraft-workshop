use std::collections::BTreeMap;
use std::f32::consts::TAU;

use rayon::prelude::*;

use crate::buffer::{ColorBuf, GrayBuf, NodeOutput, TileLayoutBuf, Value};
use crate::graph::{BevelCornerMode, MultiWarpMode, SlopeBlurMode};
use crate::math::{
    hash_u64, hash2_f32, linear_to_srgb, periodic_edt_2d_pixels, smoothstep, srgb_to_linear,
    torus_delta, wrap_i32,
};

/// Separable periodic Torus Gaussian blur on a `GrayBuf` (`radius_uv` in normalized `[0..1]`).
pub fn blur_gray(src: &GrayBuf, radius_uv: f32) -> GrayBuf {
    let sigma = (radius_uv.max(0.0) * src.width as f32).min(src.width as f32 * 0.45);
    if sigma < 0.2 {
        return src.clone();
    }
    if sigma > 18.0 {
        return box_blur_gray_3pass(src, sigma);
    }

    let kernel = gaussian_kernel_1d(sigma);
    let half = (kernel.len() / 2) as i32;
    let w = src.width as usize;
    let h = src.height as usize;

    // Horizontal pass
    let mut temp = vec![0.0f32; w * h];
    temp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let src_off = y * w;
        for (x, dst) in row.iter_mut().enumerate() {
            let mut sum = 0.0f32;
            for (ki, &weight) in kernel.iter().enumerate() {
                let sx = wrap_i32(x as i32 + ki as i32 - half, src.width) as usize;
                sum += src.data[src_off + sx] * weight;
            }
            *dst = sum;
        }
    });

    // Vertical pass
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, dst) in row.iter_mut().enumerate() {
            let mut sum = 0.0f32;
            for (ki, &weight) in kernel.iter().enumerate() {
                let sy = wrap_i32(y as i32 + ki as i32 - half, src.height) as usize;
                sum += temp[sy * w + x] * weight;
            }
            *dst = sum;
        }
    });

    GrayBuf {
        width: src.width,
        height: src.height,
        data: out,
    }
}

/// Separable periodic Torus Gaussian blur on a `ColorBuf` (`radius_uv` in normalized `[0..1]`).
///
/// Blurs strictly in linear RGB (preserving physically accurate luminance/color energy) and uses
/// a 3-pass periodic box-blur approximation with `f64` accumulators for large `sigma > 18.0`
/// (matching `blur_gray` without capping at 24px).
pub fn blur_color(src: &ColorBuf, radius_uv: f32) -> ColorBuf {
    let sigma = (radius_uv.max(0.0) * src.width as f32).min(src.width as f32 * 0.45);
    if sigma < 0.2 {
        return src.clone();
    }

    let lin_data: Vec<[f32; 4]> = src
        .data
        .par_iter()
        .map(|p| {
            [
                srgb_to_linear(p[0]),
                srgb_to_linear(p[1]),
                srgb_to_linear(p[2]),
                p[3],
            ]
        })
        .collect();
    let lin_buf = ColorBuf {
        width: src.width,
        height: src.height,
        data: lin_data,
    };

    let blurred_lin = if sigma > 18.0 {
        box_blur_color_3pass(&lin_buf, sigma)
    } else {
        let kernel = gaussian_kernel_1d(sigma);
        let half = (kernel.len() / 2) as i32;
        let w = src.width as usize;
        let h = src.height as usize;

        let mut temp = vec![[0.0f32; 4]; w * h];
        temp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let src_off = y * w;
            for (x, dst) in row.iter_mut().enumerate() {
                let mut sum = [0.0f32; 4];
                for (ki, &weight) in kernel.iter().enumerate() {
                    let sx = wrap_i32(x as i32 + ki as i32 - half, src.width) as usize;
                    let p = lin_buf.data[src_off + sx];
                    for c in 0..4 {
                        sum[c] += p[c] * weight;
                    }
                }
                *dst = sum;
            }
        });

        let mut out = vec![[0.0f32; 4]; w * h];
        out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, dst) in row.iter_mut().enumerate() {
                let mut sum = [0.0f32; 4];
                for (ki, &weight) in kernel.iter().enumerate() {
                    let sy = wrap_i32(y as i32 + ki as i32 - half, src.height) as usize;
                    let p = temp[sy * w + x];
                    for c in 0..4 {
                        sum[c] += p[c] * weight;
                    }
                }
                *dst = sum;
            }
        });

        ColorBuf {
            width: src.width,
            height: src.height,
            data: out,
        }
    };

    let srgb_data: Vec<[f32; 4]> = blurred_lin
        .data
        .par_iter()
        .map(|p| {
            [
                linear_to_srgb(p[0]),
                linear_to_srgb(p[1]),
                linear_to_srgb(p[2]),
                p[3].clamp(0.0, 1.0),
            ]
        })
        .collect();

    ColorBuf {
        width: src.width,
        height: src.height,
        data: srgb_data,
    }
}

fn box_blur_color_3pass(src: &ColorBuf, sigma: f32) -> ColorBuf {
    let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) * 0.5)
        .round()
        .max(1.0) as i32;
    let mut cur = src.clone();
    for _ in 0..3 {
        cur = box_blur_color_1pass(&cur, r);
    }
    cur
}

fn box_blur_color_1pass(src: &ColorBuf, radius: i32) -> ColorBuf {
    let w = src.width as usize;
    let h = src.height as usize;
    let rx = radius.min((src.width as i32 / 2).max(1));
    let ry = radius.min((src.height as i32 / 2).max(1));
    let inv_x = 1.0f64 / (2 * rx + 1) as f64;
    let inv_y = 1.0f64 / (2 * ry + 1) as f64;

    let mut temp = vec![[0.0f32; 4]; w * h];
    temp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let off = y * w;
        let mut acc = [0.0f64; 4];
        for dx in -rx..=rx {
            let p = src.data[off + wrap_i32(dx, src.width) as usize];
            for c in 0..4 {
                acc[c] += p[c] as f64;
            }
        }
        row[0] = [
            (acc[0] * inv_x) as f32,
            (acc[1] * inv_x) as f32,
            (acc[2] * inv_x) as f32,
            (acc[3] * inv_x) as f32,
        ];
        for (x, dst) in row.iter_mut().enumerate().skip(1) {
            let add_p = src.data[off + wrap_i32(x as i32 + rx, src.width) as usize];
            let sub_p = src.data[off + wrap_i32(x as i32 - rx - 1, src.width) as usize];
            for c in 0..4 {
                acc[c] += add_p[c] as f64 - sub_p[c] as f64;
            }
            *dst = [
                (acc[0] * inv_x) as f32,
                (acc[1] * inv_x) as f32,
                (acc[2] * inv_x) as f32,
                (acc[3] * inv_x) as f32,
            ];
        }
    });

    let mut cols = vec![[0.0f32; 4]; w * h];
    cols.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
        let mut acc = [0.0f64; 4];
        for dy in -ry..=ry {
            let p = temp[wrap_i32(dy, src.height) as usize * w + x];
            for c in 0..4 {
                acc[c] += p[c] as f64;
            }
        }
        col[0] = [
            (acc[0] * inv_y) as f32,
            (acc[1] * inv_y) as f32,
            (acc[2] * inv_y) as f32,
            (acc[3] * inv_y) as f32,
        ];
        for (y, dst) in col.iter_mut().enumerate().skip(1) {
            let add_p = temp[wrap_i32(y as i32 + ry, src.height) as usize * w + x];
            let sub_p = temp[wrap_i32(y as i32 - ry - 1, src.height) as usize * w + x];
            for c in 0..4 {
                acc[c] += add_p[c] as f64 - sub_p[c] as f64;
            }
            *dst = [
                (acc[0] * inv_y) as f32,
                (acc[1] * inv_y) as f32,
                (acc[2] * inv_y) as f32,
                (acc[3] * inv_y) as f32,
            ];
        }
    });

    let mut out = vec![[0.0f32; 4]; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, dst) in row.iter_mut().enumerate() {
            *dst = cols[x * h + y];
        }
    });

    ColorBuf {
        width: src.width,
        height: src.height,
        data: out,
    }
}

fn gaussian_kernel_1d(sigma: f32) -> Vec<f32> {
    let half = (sigma * 3.0).ceil().max(1.0) as i32;
    let len = (2 * half + 1) as usize;
    let mut k = Vec::with_capacity(len);
    let inv_2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut sum = 0.0f32;
    for i in -half..=half {
        let w = (-(i * i) as f32 * inv_2s2).exp();
        k.push(w);
        sum += w;
    }
    for w in &mut k {
        *w /= sum;
    }
    k
}

fn box_blur_gray_3pass(src: &GrayBuf, sigma: f32) -> GrayBuf {
    let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) * 0.5)
        .round()
        .max(1.0) as i32;
    let mut cur = src.clone();
    for _ in 0..3 {
        cur = box_blur_gray_1pass(&cur, r);
    }
    cur
}

fn box_blur_gray_1pass(src: &GrayBuf, radius: i32) -> GrayBuf {
    let w = src.width as usize;
    let h = src.height as usize;
    let rx = radius.min((src.width as i32 / 2).max(1));
    let ry = radius.min((src.height as i32 / 2).max(1));
    let inv_x = 1.0f64 / (2 * rx + 1) as f64;
    let inv_y = 1.0f64 / (2 * ry + 1) as f64;

    let mut temp = vec![0.0f32; w * h];
    temp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let off = y * w;
        let mut acc = 0.0f64;
        for dx in -rx..=rx {
            acc += src.data[off + wrap_i32(dx, src.width) as usize] as f64;
        }
        row[0] = (acc * inv_x) as f32;
        for (x, dst) in row.iter_mut().enumerate().skip(1) {
            let add_x = wrap_i32(x as i32 + rx, src.width) as usize;
            let sub_x = wrap_i32(x as i32 - rx - 1, src.width) as usize;
            acc += src.data[off + add_x] as f64 - src.data[off + sub_x] as f64;
            *dst = (acc * inv_x) as f32;
        }
    });

    let mut cols = vec![0.0f32; w * h];
    cols.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
        let mut acc = 0.0f64;
        for dy in -ry..=ry {
            acc += temp[wrap_i32(dy, src.height) as usize * w + x] as f64;
        }
        col[0] = (acc * inv_y) as f32;
        for (y, dst) in col.iter_mut().enumerate().skip(1) {
            let add_y = wrap_i32(y as i32 + ry, src.height) as usize;
            let sub_y = wrap_i32(y as i32 - ry - 1, src.height) as usize;
            acc += temp[add_y * w + x] as f64 - temp[sub_y * w + x] as f64;
            *dst = (acc * inv_y) as f32;
        }
    });

    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, dst) in row.iter_mut().enumerate() {
            *dst = cols[x * h + y];
        }
    });

    GrayBuf {
        width: src.width,
        height: src.height,
        data: out,
    }
}

pub fn eval_blur(input: &Value, radius: f32) -> NodeOutput {
    match input {
        Value::Gray(g) => NodeOutput::single(Value::gray(blur_gray(g, radius))),
        Value::Color(c) => NodeOutput::single(Value::color(blur_color(c, radius))),
        Value::Layout(l) => NodeOutput::single(Value::gray(blur_gray(&l.to_random_gray(), radius))),
    }
}

pub fn eval_directional_warp(
    source: &Value,
    warp: &GrayBuf,
    intensity: f32,
    angle_deg: f32,
) -> NodeOutput {
    let rad = angle_deg.to_radians();
    let dx = rad.cos() * intensity;
    let dy = rad.sin() * intensity;
    let (w, h) = source.dimensions();

    match source {
        Value::Gray(g) => {
            let out = GrayBuf::from_fn(w, h, |x, y, u, v| {
                let offset = warp.data[warp.idx(x, y)] - 0.5;
                g.sample_uv(u + dx * offset, v + dy * offset)
            });
            NodeOutput::single(Value::gray(out))
        }
        Value::Color(c) => {
            let out = ColorBuf::from_fn(w, h, |x, y, u, v| {
                let offset = warp.data[warp.idx(x, y)] - 0.5;
                c.sample_uv(u + dx * offset, v + dy * offset)
            });
            NodeOutput::single(Value::color(out))
        }
        Value::Layout(l) => {
            let g = l.to_random_gray();
            let out = GrayBuf::from_fn(w, h, |x, y, u, v| {
                let offset = warp.data[warp.idx(x, y)] - 0.5;
                g.sample_uv(u + dx * offset, v + dy * offset)
            });
            NodeOutput::single(Value::gray(out))
        }
    }
}

pub fn eval_multi_directional_warp(
    source: &Value,
    warp: &GrayBuf,
    intensity: f32,
    directions: u32,
    mode: MultiWarpMode,
    angle_offset_deg: f32,
) -> NodeOutput {
    let dirs = match directions {
        0..=2 => 2,
        3..=5 => 4,
        _ => 8,
    };
    let base_angle = angle_offset_deg.to_radians();
    let dir_vecs: Vec<(f32, f32)> = (0..dirs)
        .map(|i| {
            let a = base_angle + (i as f32 / dirs as f32) * TAU;
            (a.cos() * intensity, a.sin() * intensity)
        })
        .collect();
    let (w, h) = source.dimensions();
    let inv_dirs = 1.0 / dirs as f32;

    match source {
        Value::Gray(g) => {
            let out = GrayBuf::from_fn(w, h, |x, y, u, v| {
                let offset = warp.data[warp.idx(x, y)] - 0.5;
                match mode {
                    MultiWarpMode::Average => {
                        let mut sum = 0.0f32;
                        for &(dx, dy) in &dir_vecs {
                            sum += g.sample_uv(u + dx * offset, v + dy * offset);
                        }
                        sum * inv_dirs
                    }
                    MultiWarpMode::Min => {
                        let mut best = f32::INFINITY;
                        for &(dx, dy) in &dir_vecs {
                            best = best.min(g.sample_uv(u + dx * offset, v + dy * offset));
                        }
                        best
                    }
                    MultiWarpMode::Max => {
                        let mut best = f32::NEG_INFINITY;
                        for &(dx, dy) in &dir_vecs {
                            best = best.max(g.sample_uv(u + dx * offset, v + dy * offset));
                        }
                        best
                    }
                }
            });
            NodeOutput::single(Value::gray(out))
        }
        Value::Color(c) => {
            let out = ColorBuf::from_fn(w, h, |x, y, u, v| {
                let offset = warp.data[warp.idx(x, y)] - 0.5;
                let mut acc = match mode {
                    MultiWarpMode::Average => [0.0; 4],
                    MultiWarpMode::Min => [f32::INFINITY; 4],
                    MultiWarpMode::Max => [f32::NEG_INFINITY; 4],
                };
                for &(dx, dy) in &dir_vecs {
                    let s = c.sample_uv(u + dx * offset, v + dy * offset);
                    for ch in 0..4 {
                        match mode {
                            MultiWarpMode::Average => acc[ch] += s[ch] * inv_dirs,
                            MultiWarpMode::Min => acc[ch] = acc[ch].min(s[ch]),
                            MultiWarpMode::Max => acc[ch] = acc[ch].max(s[ch]),
                        }
                    }
                }
                acc
            });
            NodeOutput::single(Value::color(out))
        }
        Value::Layout(l) => {
            let g = l.to_random_gray();
            eval_multi_directional_warp(&Value::gray(g), warp, intensity, directions, mode, angle_offset_deg)
        }
    }
}

/// Iterative advection SlopeBlur along the slope height gradient (stone chipping / erosion / painterly facets).
pub fn eval_slope_blur(
    source: &Value,
    slope: &GrayBuf,
    intensity: f32,
    samples: u32,
    mode: SlopeBlurMode,
) -> NodeOutput {
    let steps = samples.clamp(1, 32);
    let step_len = intensity / steps as f32;
    let (w, h) = source.dimensions();
    let du = 1.0 / w as f32;
    let dv = 1.0 / h as f32;

    // Precompute smooth UV-space gradient field (gx, gy) of the slope map on Torus.
    // Scaling Scharr finite differences by `res / 256.0` keeps gradient magnitude resolution-independent
    // across 256 / 512 / 1K / 2K / 4K!
    let mut grad_x = vec![0.0f32; (w as usize) * (h as usize)];
    let mut grad_y = vec![0.0f32; (w as usize) * (h as usize)];
    let width_usize = w as usize;
    let res_scale_x = w as f32 / 256.0;
    let res_scale_y = h as f32 / 256.0;

    let grad_rows: Vec<(Vec<f32>, Vec<f32>)> = (0..h)
        .into_par_iter()
        .map(|y| {
            let mut gx = vec![0.0f32; width_usize];
            let mut gy = vec![0.0f32; width_usize];
            let yi = y as i32;
            for x in 0..w {
                let xi = x as i32;
                // Scharr 3x3 gradient on Torus
                let tl = slope.get_wrap(xi - 1, yi - 1);
                let tc = slope.get_wrap(xi, yi - 1);
                let tr = slope.get_wrap(xi + 1, yi - 1);
                let ml = slope.get_wrap(xi - 1, yi);
                let mr = slope.get_wrap(xi + 1, yi);
                let bl = slope.get_wrap(xi - 1, yi + 1);
                let bc = slope.get_wrap(xi, yi + 1);
                let br = slope.get_wrap(xi + 1, yi + 1);

                let dx =
                    ((3.0 * tr + 10.0 * mr + 3.0 * br) - (3.0 * tl + 10.0 * ml + 3.0 * bl))
                        * res_scale_x;
                let dy =
                    ((3.0 * bl + 10.0 * bc + 3.0 * br) - (3.0 * tl + 10.0 * tc + 3.0 * tr))
                        * res_scale_y;
                let len = (dx * dx + dy * dy).sqrt();
                if len > 1e-6 {
                    // Normalize smoothly while attenuating near-flat noise regions
                    let mag = (len * 0.25).min(1.0);
                    gx[x as usize] = (dx / len) * mag;
                    gy[x as usize] = (dy / len) * mag;
                }
            }
            (gx, gy)
        })
        .collect();

    for (y, (gx, gy)) in grad_rows.into_iter().enumerate() {
        let off = y * width_usize;
        grad_x[off..off + width_usize].copy_from_slice(&gx);
        grad_y[off..off + width_usize].copy_from_slice(&gy);
    }

    let gx_buf = GrayBuf {
        width: w,
        height: h,
        data: grad_x,
    };
    let gy_buf = GrayBuf {
        width: w,
        height: h,
        data: grad_y,
    };

    let _ = (du, dv);
    let inv_n = 1.0 / (steps + 1) as f32;

    match source {
        Value::Gray(g) => {
            let out = GrayBuf::from_fn(w, h, |_, _, u, v| {
                let mut cu = u;
                let mut cv = v;
                let first = g.sample_uv(cu, cv);
                let mut acc = first;
                for _ in 0..steps {
                    let vx = gx_buf.sample_uv(cu, cv);
                    let vy = gy_buf.sample_uv(cu, cv);
                    cu += vx * step_len;
                    cv += vy * step_len;
                    let s = g.sample_uv(cu, cv);
                    match mode {
                        SlopeBlurMode::Blur => acc += s,
                        SlopeBlurMode::Min => acc = acc.min(s),
                        SlopeBlurMode::Max => acc = acc.max(s),
                    }
                }
                match mode {
                    SlopeBlurMode::Blur => (acc * inv_n).clamp(0.0, 1.0),
                    SlopeBlurMode::Min | SlopeBlurMode::Max => acc.clamp(0.0, 1.0),
                }
            });
            NodeOutput::single(Value::gray(out))
        }
        Value::Color(c) => {
            let out = ColorBuf::from_fn(w, h, |_, _, u, v| {
                let mut cu = u;
                let mut cv = v;
                let first = c.sample_uv(cu, cv);
                let mut acc = first;
                for _ in 0..steps {
                    let vx = gx_buf.sample_uv(cu, cv);
                    let vy = gy_buf.sample_uv(cu, cv);
                    cu += vx * step_len;
                    cv += vy * step_len;
                    let s = c.sample_uv(cu, cv);
                    for ch in 0..4 {
                        match mode {
                            SlopeBlurMode::Blur => acc[ch] += s[ch],
                            SlopeBlurMode::Min => acc[ch] = acc[ch].min(s[ch]),
                            SlopeBlurMode::Max => acc[ch] = acc[ch].max(s[ch]),
                        }
                    }
                }
                if mode == SlopeBlurMode::Blur {
                    for ch in &mut acc {
                        *ch = (*ch * inv_n).clamp(0.0, 1.0);
                    }
                }
                acc
            });
            NodeOutput::single(Value::color(out))
        }
        Value::Layout(l) => {
            let g = l.to_random_gray();
            eval_slope_blur(&Value::gray(g), slope, intensity, samples, mode)
        }
    }
}

/// Periodic Torus Euclidean / Chebyshev distance-field Bevel.
pub fn eval_bevel(
    input: &GrayBuf,
    distance: f32,
    smoothing: f32,
    corner_mode: BevelCornerMode,
    threshold: f32,
) -> NodeOutput {
    let w = input.width;
    let h = input.height;
    let dist_px = (distance.abs() * w as f32).max(1.0);
    let inside_mask: Vec<bool> = input.data.iter().map(|&v| v > threshold).collect();

    let raw_data: Vec<f32> = if distance >= 0.0 {
        let d_in = match corner_mode {
            BevelCornerMode::Round => periodic_edt_2d_pixels(w, h, &inside_mask),
            BevelCornerMode::Angular => periodic_chebyshev_dt_pixels(w, h, &inside_mask),
        };
        d_in.par_iter()
            .map(|&d| (d / dist_px).clamp(0.0, 1.0))
            .collect()
    } else {
        // Negative distance creates outward chamfer expansion (skip unused `d_in` EDT!)
        let outside_mask: Vec<bool> = inside_mask.iter().map(|&b| !b).collect();
        let d_out = match corner_mode {
            BevelCornerMode::Round => periodic_edt_2d_pixels(w, h, &outside_mask),
            BevelCornerMode::Angular => periodic_chebyshev_dt_pixels(w, h, &outside_mask),
        };
        inside_mask
            .par_iter()
            .enumerate()
            .map(|(i, &inside)| {
                if inside {
                    1.0
                } else {
                    (1.0 - d_out[i] / dist_px).clamp(0.0, 1.0)
                }
            })
            .collect()
    };

    let mut out = GrayBuf {
        width: w,
        height: h,
        data: raw_data,
    };
    if smoothing > 1e-4 {
        out = blur_gray(&out, smoothing.clamp(0.0, 0.08));
    }
    NodeOutput::single(Value::gray(out))
}

/// Exact periodic Torus L∞ (Chebyshev) distance transform for crisp angular/chamfered sci-fi corners.
fn periodic_chebyshev_dt_pixels(width: u32, height: u32, inside_mask: &[bool]) -> Vec<f32> {
    let w = width as usize;
    let h = height as usize;
    let max_d = (width.max(height)) as f32;
    let mut dist = vec![max_d; w * h];
    for (i, &inside) in inside_mask.iter().enumerate() {
        if !inside {
            dist[i] = 0.0;
        }
    }
    // 2-pass Chamfer propagation repeated twice for exact periodic wrap across torus seams
    for _ in 0..2 {
        // Forward sweep
        for y in 0..h {
            let ym = wrap_i32(y as i32 - 1, height) as usize;
            for x in 0..w {
                let xm = wrap_i32(x as i32 - 1, width) as usize;
                let xp = wrap_i32(x as i32 + 1, width) as usize;
                let idx = y * w + x;
                let mut d = dist[idx];
                d = d.min(dist[y * w + xm] + 1.0);
                d = d.min(dist[ym * w + xm] + 1.0);
                d = d.min(dist[ym * w + x] + 1.0);
                d = d.min(dist[ym * w + xp] + 1.0);
                dist[idx] = d;
            }
        }
        // Backward sweep
        for y in (0..h).rev() {
            let yp = wrap_i32(y as i32 + 1, height) as usize;
            for x in (0..w).rev() {
                let xm = wrap_i32(x as i32 - 1, width) as usize;
                let xp = wrap_i32(x as i32 + 1, width) as usize;
                let idx = y * w + x;
                let mut d = dist[idx];
                d = d.min(dist[y * w + xp] + 1.0);
                d = d.min(dist[yp * w + xm] + 1.0);
                d = d.min(dist[yp * w + x] + 1.0);
                d = d.min(dist[yp * w + xp] + 1.0);
                dist[idx] = d;
            }
        }
    }
    dist
}

/// Periodic Torus EdgeDetect: detects step transitions and produces crisp outlines / islands.
pub fn eval_edge_detect(
    input: &GrayBuf,
    width_uv: f32,
    roundness: f32,
    tolerance: f32,
) -> NodeOutput {
    let w = input.width;
    let h = input.height;
    let tol = tolerance.clamp(0.005, 0.5);

    // Detect boundary pixels where gradient exceeds tolerance
    let mut is_interior = vec![true; (w as usize) * (h as usize)];
    is_interior
        .par_chunks_mut(w as usize)
        .enumerate()
        .for_each(|(y, row)| {
            let yi = y as i32;
            for (x, dst) in row.iter_mut().enumerate() {
                let xi = x as i32;
                let c = input.get_wrap(xi, yi);
                let r = input.get_wrap(xi + 1, yi);
                let l = input.get_wrap(xi - 1, yi);
                let d = input.get_wrap(xi, yi + 1);
                let u = input.get_wrap(xi, yi - 1);
                let max_diff = (c - r)
                    .abs()
                    .max((c - l).abs())
                    .max((c - d).abs())
                    .max((c - u).abs());
                *dst = max_diff <= tol;
            }
        });

    let dist = periodic_edt_2d_pixels(w, h, &is_interior);
    let edge_px = (width_uv.max(0.002) * w as f32).max(1.0);

    // Output 1.0 inside islands, 0.0 on detected edge grooves (classic Substance EdgeDetect!)
    let mut out = GrayBuf {
        width: w,
        height: h,
        data: dist
            .par_iter()
            .map(|&d| smoothstep(edge_px * 0.65, edge_px * 1.15, d))
            .collect(),
    };

    if roundness > 1e-3 {
        let blurred = blur_gray(&out, (roundness * 0.025).clamp(0.002, 0.04));
        out = GrayBuf {
            width: w,
            height: h,
            data: blurred
                .data
                .par_iter()
                .map(|&v| smoothstep(0.42, 0.58, v))
                .collect(),
        };
    }

    NodeOutput::single(Value::gray(out))
}

/// Periodic Torus Connected-Component Analyzer (`FloodFill`).
/// Multi-port outputs:
/// - `random_gray` (default)
/// - `gradient_x`
/// - `gradient_y`
/// - `random_slope`
/// - `bbox_size`
/// - `distance_to_edge`
pub fn eval_flood_fill(input: &GrayBuf, threshold: f32, seed: u64) -> NodeOutput {
    let w = input.width as usize;
    let h = input.height as usize;
    let n = w * h;

    let fg: Vec<bool> = input.data.iter().map(|&v| v > threshold).collect();

    // Disjoint Set Union (Union-Find) on the periodic Torus (4-connectivity)
    let mut parent: Vec<u32> = (0..n as u32).collect();

    fn find(parent: &mut [u32], mut x: u32) -> u32 {
        while parent[x as usize] != x {
            let p = parent[x as usize];
            parent[x as usize] = parent[p as usize];
            x = p;
        }
        x
    }

    fn union(parent: &mut [u32], a: u32, b: u32) {
        let ra = find(parent, a);
        let rb = find(parent, b);
        if ra != rb {
            if ra < rb {
                parent[rb as usize] = ra;
            } else {
                parent[ra as usize] = rb;
            }
        }
    }

    for y in 0..h {
        let y_next = (y + 1) % h;
        for x in 0..w {
            let idx = y * w + x;
            if !fg[idx] {
                continue;
            }
            let x_next = (x + 1) % w;
            let right = y * w + x_next;
            if fg[right] {
                union(&mut parent, idx as u32, right as u32);
            }
            let down = y_next * w + x;
            if fg[down] {
                union(&mut parent, idx as u32, down as u32);
            }
        }
    }

    // Assign dense component IDs
    let mut root_to_comp = vec![u32::MAX; n];
    let mut pixel_comp = vec![u32::MAX; n];
    let mut num_comps = 0u32;

    for i in 0..n {
        if !fg[i] {
            continue;
        }
        let r = find(&mut parent, i as u32) as usize;
        let cid = if root_to_comp[r] == u32::MAX {
            let id = num_comps;
            root_to_comp[r] = id;
            num_comps += 1;
            id
        } else {
            root_to_comp[r]
        };
        pixel_comp[i] = cid;
    }

    let c_count = num_comps as usize;
    let mut sum_cos_u = vec![0.0f64; c_count];
    let mut sum_sin_u = vec![0.0f64; c_count];
    let mut sum_cos_v = vec![0.0f64; c_count];
    let mut sum_sin_v = vec![0.0f64; c_count];

    let inv_w = 1.0 / w as f64;
    let inv_h = 1.0 / h as f64;
    let tau64 = std::f64::consts::TAU;

    for y in 0..h {
        let ang_v = ((y as f64 + 0.5) * inv_h) * tau64;
        let (sv, cv) = ang_v.sin_cos();
        let row_off = y * w;
        for x in 0..w {
            let cid = pixel_comp[row_off + x];
            if cid == u32::MAX {
                continue;
            }
            let ang_u = ((x as f64 + 0.5) * inv_w) * tau64;
            let (su, cu) = ang_u.sin_cos();
            let c = cid as usize;
            sum_cos_u[c] += cu;
            sum_sin_u[c] += su;
            sum_cos_v[c] += cv;
            sum_sin_v[c] += sv;
        }
    }

    let mut cent_u = vec![0.5f32; c_count];
    let mut cent_v = vec![0.5f32; c_count];
    for c in 0..c_count {
        let au = sum_sin_u[c].atan2(sum_cos_u[c]);
        let av = sum_sin_v[c].atan2(sum_cos_v[c]);
        cent_u[c] = (au / tau64).rem_euclid(1.0) as f32;
        cent_v[c] = (av / tau64).rem_euclid(1.0) as f32;
    }

    // Exact Torus Euclidean Distance to edge
    let dist_px = periodic_edt_2d_pixels(input.width, input.height, &fg);

    // Track per-component bounding box in torus-local coordinates & max distance
    let mut min_du = vec![f32::INFINITY; c_count];
    let mut max_du = vec![f32::NEG_INFINITY; c_count];
    let mut min_dv = vec![f32::INFINITY; c_count];
    let mut max_dv = vec![f32::NEG_INFINITY; c_count];
    let mut max_dist = vec![1.0f32; c_count];

    let inv_wf = 1.0 / w as f32;
    let inv_hf = 1.0 / h as f32;
    for y in 0..h {
        let v = (y as f32 + 0.5) * inv_hf;
        let off = y * w;
        for x in 0..w {
            let idx = off + x;
            let cid = pixel_comp[idx];
            if cid == u32::MAX {
                continue;
            }
            let c = cid as usize;
            let u = (x as f32 + 0.5) * inv_wf;
            let du = torus_delta(u, cent_u[c]);
            let dv = torus_delta(v, cent_v[c]);
            min_du[c] = min_du[c].min(du);
            max_du[c] = max_du[c].max(du);
            min_dv[c] = min_dv[c].min(dv);
            max_dv[c] = max_dv[c].max(dv);
            max_dist[c] = max_dist[c].max(dist_px[idx]);
        }
    }

    // Resolution-invariant deterministic properties per island
    let seed_gray = hash_u64(seed ^ 0x5A5A_1111);
    let seed_slope = hash_u64(seed ^ 0xA5A5_2222);

    let mut comp_gray = vec![0.0f32; c_count];
    let mut comp_slope_cos = vec![0.0f32; c_count];
    let mut comp_slope_sin = vec![0.0f32; c_count];
    let mut comp_bbox = vec![0.0f32; c_count];

    for c in 0..c_count {
        let qx = (cent_u[c] * 2048.0).round() as i32;
        let qy = (cent_v[c] * 2048.0).round() as i32;
        comp_gray[c] = 0.05 + 0.90 * hash2_f32(qx, qy, seed_gray);
        let theta = hash2_f32(qx, qy, seed_slope) * TAU;
        comp_slope_cos[c] = theta.cos();
        comp_slope_sin[c] = theta.sin();
        let bw = (max_du[c] - min_du[c]).max(0.0);
        let bh = (max_dv[c] - min_dv[c]).max(0.0);
        comp_bbox[c] = (bw * bh).sqrt().clamp(0.0, 1.0);
    }

    let mut out_gray = vec![0.0f32; n];
    let mut out_gx = vec![0.0f32; n];
    let mut out_gy = vec![0.0f32; n];
    let mut out_slope = vec![0.0f32; n];
    let mut out_bbox = vec![0.0f32; n];
    let mut out_dist = vec![0.0f32; n];

    for y in 0..h {
        let v = (y as f32 + 0.5) * inv_hf;
        let off = y * w;
        for x in 0..w {
            let idx = off + x;
            let cid = pixel_comp[idx];
            if cid == u32::MAX {
                continue;
            }
            let c = cid as usize;
            let u = (x as f32 + 0.5) * inv_wf;
            let du = torus_delta(u, cent_u[c]);
            let dv = torus_delta(v, cent_v[c]);
            let span_u = (max_du[c] - min_du[c]).max(1e-5);
            let span_v = (max_dv[c] - min_dv[c]).max(1e-5);
            let gx = ((du - min_du[c]) / span_u).clamp(0.0, 1.0);
            let gy = ((dv - min_dv[c]) / span_v).clamp(0.0, 1.0);
            let sl =
                (0.5 + 0.85 * ((gx - 0.5) * comp_slope_cos[c] + (gy - 0.5) * comp_slope_sin[c]))
                    .clamp(0.0, 1.0);

            out_gray[idx] = comp_gray[c];
            out_gx[idx] = gx;
            out_gy[idx] = gy;
            out_slope[idx] = sl;
            out_bbox[idx] = comp_bbox[c];
            out_dist[idx] = (dist_px[idx] / max_dist[c]).clamp(0.0, 1.0);
        }
    }

    let mut ports = BTreeMap::new();
    let mk = |data: Vec<f32>| {
        Value::gray(GrayBuf {
            width: input.width,
            height: input.height,
            data,
        })
    };
    ports.insert("random_gray".to_string(), mk(out_gray));
    ports.insert("gradient_x".to_string(), mk(out_gx));
    ports.insert("gradient_y".to_string(), mk(out_gy));
    ports.insert("random_slope".to_string(), mk(out_slope));
    ports.insert("bbox_size".to_string(), mk(out_bbox));
    ports.insert("distance_to_edge".to_string(), mk(out_dist));

    NodeOutput::multi("random_gray", ports)
}

pub fn eval_transform_2d(
    input: &Value,
    scale_x: f32,
    scale_y: f32,
    rotate_deg: f32,
    offset_x: f32,
    offset_y: f32,
) -> NodeOutput {
    let sx = if scale_x.abs() < 1e-4 { 1.0 } else { scale_x };
    let sy = if scale_y.abs() < 1e-4 { 1.0 } else { scale_y };
    let rad = -rotate_deg.to_radians();
    let ca = rad.cos();
    let sa = rad.sin();
    let (w, h) = input.dimensions();

    match input {
        Value::Gray(g) => {
            let out = GrayBuf::from_fn(w, h, |_, _, u, v| {
                let cx = u - 0.5 - offset_x;
                let cy = v - 0.5 - offset_y;
                let rx = (cx * ca - cy * sa) * sx + 0.5;
                let ry = (cx * sa + cy * ca) * sy + 0.5;
                g.sample_uv(rx, ry)
            });
            NodeOutput::single(Value::gray(out))
        }
        Value::Color(c) => {
            let out = ColorBuf::from_fn(w, h, |_, _, u, v| {
                let cx = u - 0.5 - offset_x;
                let cy = v - 0.5 - offset_y;
                let rx = (cx * ca - cy * sa) * sx + 0.5;
                let ry = (cx * sa + cy * ca) * sy + 0.5;
                c.sample_uv(rx, ry)
            });
            NodeOutput::single(Value::color(out))
        }
        Value::Layout(l) => {
            // Strict nearest-neighbor periodic transform preserves lossless integer tile IDs!
            let inv_w = 1.0 / w as f32;
            let inv_h = 1.0 / h as f32;
            let w_usize = w as usize;
            let mut data = vec![crate::buffer::TileLayoutSample::default(); w_usize * (h as usize)];
            data.par_chunks_mut(w_usize).enumerate().for_each(|(y, row)| {
                let v = (y as f32 + 0.5) * inv_h;
                for (x, dst) in row.iter_mut().enumerate() {
                    let u = (x as f32 + 0.5) * inv_w;
                    let cx = u - 0.5 - offset_x;
                    let cy = v - 0.5 - offset_y;
                    let rx = (cx * ca - cy * sa) * sx + 0.5;
                    let ry = (cx * sa + cy * ca) * sy + 0.5;
                    *dst = l.sample_nearest_uv(rx, ry);
                }
            });
            NodeOutput::single(Value::layout(TileLayoutBuf {
                width: w,
                height: h,
                count_x: l.count_x,
                count_y: l.count_y,
                offset_stagger: l.offset_stagger,
                offset_x: l.offset_x - offset_x,
                offset_y: l.offset_y - offset_y,
                seed: l.seed,
                data,
            }))
        }
    }
}
