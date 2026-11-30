use std::f32::consts::TAU;

use rayon::prelude::*;

use crate::buffer::{ColorBuf, GrayBuf, NodeOutput, Value};
use crate::graph::NormalFormat;
use crate::ops::sculpt::blur_gray;

/// Multi-scale Scharr tangent-space normal map generator (100% periodic & resolution-independent).
///
/// Convention verified mathematically:
/// - `dh/dx < 0` on right side of a raised bump -> `nx = -dh/dx > 0` (`R > 0.5`).
/// - `dh/dy > 0` on top side of a raised bump (image y grows downward):
///   - OpenGL (`+Y` up): `ny = +dh/dy > 0` (`G > 0.5` on top of bump).
///   - DirectX (`+Y` down): `ny = -dh/dy < 0` (`G < 0.5` on top of bump).
pub fn eval_height_to_normal(
    height: &GrayBuf,
    strength: f32,
    format: NormalFormat,
    detail_weight: f32,
) -> NodeOutput {
    let w = height.width;
    let h = height.height;
    let dw = detail_weight.clamp(0.0, 1.0);
    let macro_w = 1.0 - dw;
    // Normalize pixel derivative to UV derivative so normal angles are resolution-independent
    let slope_scale = strength * (w as f32 / 256.0) * 0.42;
    let y_sign = match format {
        NormalFormat::Opengl => 1.0f32,
        NormalFormat::Directx => -1.0f32,
    };

    let scharr = |xi: i32, yi: i32, step: i32| -> (f32, f32) {
        let tl = height.get_wrap(xi - step, yi - step);
        let tc = height.get_wrap(xi, yi - step);
        let tr = height.get_wrap(xi + step, yi - step);
        let ml = height.get_wrap(xi - step, yi);
        let mr = height.get_wrap(xi + step, yi);
        let bl = height.get_wrap(xi - step, yi + step);
        let bc = height.get_wrap(xi, yi + step);
        let br = height.get_wrap(xi + step, yi + step);

        // Divide by 32 * step for exact Scharr finite-difference derivative
        let norm = 1.0 / (32.0 * step as f32);
        let gx = ((3.0 * tr + 10.0 * mr + 3.0 * br) - (3.0 * tl + 10.0 * ml + 3.0 * bl)) * norm;
        let gy = ((3.0 * bl + 10.0 * bc + 3.0 * br) - (3.0 * tl + 10.0 * tc + 3.0 * tr)) * norm;
        (gx, gy)
    };

    let out = ColorBuf::from_fn(w, h, |x, y, _, _| {
        let xi = x as i32;
        let yi = y as i32;
        let (gx1, gy1) = scharr(xi, yi, 1);
        let (gx2, gy2) = scharr(xi, yi, 2);
        let gx = (gx1 * dw + gx2 * macro_w) * slope_scale;
        let gy = (gy1 * dw + gy2 * macro_w) * slope_scale;

        let nx = -gx;
        let ny = y_sign * gy;
        let nz = 1.0f32;
        let inv_len = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
        [
            (nx * inv_len * 0.5 + 0.5).clamp(0.0, 1.0),
            (ny * inv_len * 0.5 + 0.5).clamp(0.0, 1.0),
            (nz * inv_len * 0.5 + 0.5).clamp(0.0, 1.0),
            1.0,
        ]
    });

    NodeOutput::single(Value::color(out))
}

/// Periodic Torus Horizon-Based Ambient Occlusion (HBAO).
pub fn eval_height_to_ao(
    height: &GrayBuf,
    radius: f32,
    strength: f32,
    directions: u32,
    steps: u32,
) -> NodeOutput {
    let w = height.width;
    let h = height.height;
    let dirs = directions.clamp(4, 32);
    let n_steps = steps.clamp(2, 24);
    let rad = radius.clamp(0.004, 0.25);
    let height_scale = 0.085; // physical height-to-UV aspect ratio for crisp cavity horizons

    let dir_vecs: Vec<(f32, f32)> = (0..dirs)
        .map(|i| {
            let a = (i as f32 + 0.5) / dirs as f32 * TAU;
            (a.cos(), a.sin())
        })
        .collect();
    let inv_dirs = 1.0 / dirs as f32;

    let out = GrayBuf::from_fn(w, h, |x, y, u, v| {
        let h0 = height.data[height.idx(x, y)];
        let mut occ_sum = 0.0f32;

        for &(dx, dy) in &dir_vecs {
            let mut max_sin = 0.0f32;
            for s in 1..=n_steps {
                let frac = s as f32 / n_steps as f32;
                let dist = rad * frac;
                let hs = height.sample_uv(u + dx * dist, v + dy * dist);
                let dh = (hs - h0) * height_scale;
                if dh > 0.0 {
                    let sin_elev = dh / (dist * dist + dh * dh).sqrt();
                    let atten = 1.0 - frac * frac * 0.35;
                    let weighted = sin_elev * atten;
                    if weighted > max_sin {
                        max_sin = weighted;
                    }
                }
            }
            occ_sum += max_sin;
        }

        let avg_occ = occ_sum * inv_dirs;
        (1.0 - avg_occ * strength).clamp(0.0, 1.0)
    });

    NodeOutput::single(Value::gray(out))
}

/// Multi-scale periodic surface curvature (`0.5` neutral, `>0.5` convex edges, `<0.5` concave crevices).
pub fn eval_height_to_curvature(height: &GrayBuf, strength: f32, radius: f32) -> NodeOutput {
    let r = radius.clamp(0.002, 0.08);
    let fine = blur_gray(height, r * 0.38);
    let broad = blur_gray(height, r);

    let data = height
        .data
        .par_iter()
        .enumerate()
        .map(|(i, &hc)| {
            let c_fine = hc - fine.data[i];
            let c_broad = hc - broad.data[i];
            let curv = c_fine * 0.65 + c_broad * 0.35;
            (0.5 + curv * strength * 5.0).clamp(0.0, 1.0)
        })
        .collect();

    NodeOutput::single(Value::gray(GrayBuf {
        width: height.width,
        height: height.height,
        data,
    }))
}

/// Derive PBR roughness from height/wear map.
pub fn eval_roughness_from_height(
    input: &GrayBuf,
    base_roughness: f32,
    variation: f32,
    invert: bool,
    min_roughness: f32,
    max_roughness: f32,
) -> NodeOutput {
    let lo = min_roughness.clamp(0.02, 1.0);
    let hi = max_roughness.clamp(lo, 1.0);
    let data = input
        .data
        .par_iter()
        .map(|&h| {
            let t = if invert { 1.0 - h } else { h };
            let r = base_roughness + (t - 0.5) * 2.0 * variation;
            r.clamp(lo, hi)
        })
        .collect();
    NodeOutput::single(Value::gray(GrayBuf {
        width: input.width,
        height: input.height,
        data,
    }))
}

/// Directional normal-to-slope projection `dot(N, L(azimuth_deg, elevation_deg))` remapped smoothly
/// through `[low, high]` with optional `gamma`.
///
/// Coordinate convention matches `eval_height_to_normal`:
/// - `+X` = right (`azimuth = 0°`), `+Y` = up in OpenGL (`azimuth = 90°`), `+Z` = outward (`elevation = 90°`).
/// - Upper-left key direction is `azimuth ≈ 145°`, `elevation ≈ 30°`.
/// - When `format == NormalFormat::Directx`, the input green channel (`-Y`) is flipped to OpenGL `+Y` before projection.
pub fn eval_normal_to_slope(
    input: &Value,
    azimuth_deg: f32,
    elevation_deg: f32,
    format: NormalFormat,
    low: f32,
    high: f32,
    gamma: f32,
) -> NodeOutput {
    let az = azimuth_deg.to_radians();
    let el = elevation_deg.clamp(-89.0, 89.9).to_radians();
    let lx = el.cos() * az.cos();
    let ly = el.cos() * az.sin();
    let lz = el.sin();

    let y_sign = match format {
        NormalFormat::Opengl => 1.0f32,
        NormalFormat::Directx => -1.0f32,
    };
    let span = (high - low).max(1e-5);
    let inv_g = 1.0 / gamma.clamp(0.05, 10.0);

    match input {
        Value::Color(c) => {
            let data = c
                .data
                .par_iter()
                .map(|p| {
                    let nx = p[0] * 2.0 - 1.0;
                    let ny = (p[1] * 2.0 - 1.0) * y_sign;
                    let nz = p[2] * 2.0 - 1.0;
                    let inv_len = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
                    let dot = (nx * lx + ny * ly + nz * lz) * inv_len;
                    let t = ((dot - low) / span).clamp(0.0, 1.0);
                    t.powf(inv_g).clamp(0.0, 1.0)
                })
                .collect();
            NodeOutput::single(Value::gray(GrayBuf {
                width: c.width,
                height: c.height,
                data,
            }))
        }
        Value::Gray(g) => {
            // Neutral flat normal fallback `(0, 0, 1)` when a grayscale buffer is mistakenly wired
            let dot = lz;
            let val = (((dot - low) / span).clamp(0.0, 1.0)).powf(inv_g).clamp(0.0, 1.0);
            NodeOutput::single(Value::gray(GrayBuf::new(g.width, g.height, val)))
        }
        Value::Layout(l) => {
            let dot = lz;
            let val = (((dot - low) / span).clamp(0.0, 1.0)).powf(inv_g).clamp(0.0, 1.0);
            NodeOutput::single(Value::gray(GrayBuf::new(l.width, l.height, val)))
        }
    }
}
