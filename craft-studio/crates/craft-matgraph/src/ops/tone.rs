use std::collections::BTreeMap;

use rayon::prelude::*;

use crate::buffer::{ColorBuf, GrayBuf, NodeOutput, Value};
use crate::graph::{BlendMode, SmoothCombineMode};
use crate::math::{hsl_to_rgb, lerp, linear_to_srgb, rgb_to_hsl, smoothstep, srgb_to_linear};
use crate::ops::sculpt::{blur_color, blur_gray};

/// Zero-drift C1 smooth positive part `max(x, 0)`:
/// - `x <= -k` -> strictly `0.0` (exact zero drift outside support)
/// - `x >= +k` -> strictly `x` (exact linear identity inside support)
/// - `-k < x < k` -> `(x + k)^2 / (4k)` (C1 value & slope continuous at both `-k` and `+k`)
#[inline]
pub fn soft_positive_hinge(x: f32, k: f32) -> f32 {
    if k <= 1e-7 {
        x.max(0.0)
    } else if x <= -k {
        0.0
    } else if x >= k {
        x
    } else {
        let t = x + k;
        (t * t) / (4.0 * k)
    }
}

#[inline]
fn remap_level(v: f32, in_low: f32, in_high: f32, gamma: f32, out_low: f32, out_high: f32) -> f32 {
    let span = (in_high - in_low).max(1e-5);
    let t = ((v - in_low) / span).clamp(0.0, 1.0);
    let g = gamma.clamp(0.05, 10.0);
    let curved = t.powf(1.0 / g);
    lerp(out_low, out_high, curved).clamp(0.0, 1.0)
}

pub fn eval_levels(
    input: &Value,
    in_low: f32,
    in_high: f32,
    gamma: f32,
    out_low: f32,
    out_high: f32,
) -> NodeOutput {
    match input {
        Value::Gray(g) => {
            let data = g
                .data
                .par_iter()
                .map(|&v| remap_level(v, in_low, in_high, gamma, out_low, out_high))
                .collect();
            NodeOutput::single(Value::gray(GrayBuf {
                width: g.width,
                height: g.height,
                data,
            }))
        }
        Value::Color(c) => {
            let data = c
                .data
                .par_iter()
                .map(|p| {
                    [
                        remap_level(p[0], in_low, in_high, gamma, out_low, out_high),
                        remap_level(p[1], in_low, in_high, gamma, out_low, out_high),
                        remap_level(p[2], in_low, in_high, gamma, out_low, out_high),
                        p[3],
                    ]
                })
                .collect();
            NodeOutput::single(Value::color(ColorBuf {
                width: c.width,
                height: c.height,
                data,
            }))
        }
        Value::Layout(l) => eval_levels(&Value::gray(l.to_random_gray()), in_low, in_high, gamma, out_low, out_high),
    }
}

/// Substance Designer's Histogram Scan: isolates mask bands cleanly via `position` and `contrast`.
pub fn eval_histogram_scan(
    input: &GrayBuf,
    position: f32,
    contrast: f32,
    invert_position: bool,
) -> NodeOutput {
    let pos = position.clamp(0.0, 1.0);
    let cont = contrast.clamp(0.0, 0.999);
    // Threshold moves inversely with position (position=0 -> all black, position=1 -> all white)
    let center = if invert_position { pos } else { 1.0 - pos };
    let half_w = (1.0 - cont) * 0.5;
    let lo = center - half_w;
    let hi = center + half_w;

    let data = input
        .data
        .par_iter()
        .map(|&v| {
            let val = if invert_position { 1.0 - v } else { v };
            if (hi - lo).abs() < 1e-5 {
                if val >= center { 1.0 } else { 0.0 }
            } else {
                ((val - lo) / (hi - lo)).clamp(0.0, 1.0)
            }
        })
        .collect();
    NodeOutput::single(Value::gray(GrayBuf {
        width: input.width,
        height: input.height,
        data,
    }))
}

pub fn eval_histogram_range(input: &GrayBuf, range: f32, position: f32) -> NodeOutput {
    let r = range.clamp(0.0, 1.0);
    let pos = position.clamp(0.0, 1.0);
    let half = 0.5 * r;
    let lo = (pos - half).clamp(0.0, 1.0);
    let hi = (pos + half).clamp(0.0, 1.0);
    let data = input
        .data
        .par_iter()
        .map(|&v| lerp(lo, hi, v.clamp(0.0, 1.0)))
        .collect();
    NodeOutput::single(Value::gray(GrayBuf {
        width: input.width,
        height: input.height,
        data,
    }))
}

pub fn eval_invert(input: &Value) -> NodeOutput {
    match input {
        Value::Gray(g) => {
            let data = g.data.par_iter().map(|&v| (1.0 - v).clamp(0.0, 1.0)).collect();
            NodeOutput::single(Value::gray(GrayBuf {
                width: g.width,
                height: g.height,
                data,
            }))
        }
        Value::Color(c) => {
            let data = c
                .data
                .par_iter()
                .map(|p| {
                    [
                        (1.0 - p[0]).clamp(0.0, 1.0),
                        (1.0 - p[1]).clamp(0.0, 1.0),
                        (1.0 - p[2]).clamp(0.0, 1.0),
                        p[3],
                    ]
                })
                .collect();
            NodeOutput::single(Value::color(ColorBuf {
                width: c.width,
                height: c.height,
                data,
            }))
        }
        Value::Layout(l) => eval_invert(&Value::gray(l.to_random_gray())),
    }
}

#[inline]
fn blend_scalar(bg: f32, fg: f32, mode: BlendMode) -> f32 {
    match mode {
        BlendMode::Copy => fg,
        BlendMode::Add => (bg + fg).clamp(0.0, 1.0),
        BlendMode::Subtract => (bg - fg).clamp(0.0, 1.0),
        BlendMode::Multiply => (bg * fg).clamp(0.0, 1.0),
        BlendMode::Screen => (1.0 - (1.0 - bg) * (1.0 - fg)).clamp(0.0, 1.0),
        BlendMode::Overlay => {
            if bg < 0.5 {
                (2.0 * bg * fg).clamp(0.0, 1.0)
            } else {
                (1.0 - 2.0 * (1.0 - bg) * (1.0 - fg)).clamp(0.0, 1.0)
            }
        }
        BlendMode::Max => bg.max(fg),
        BlendMode::Min => bg.min(fg),
        BlendMode::SoftLight => {
            ((1.0 - 2.0 * fg) * bg * bg + 2.0 * fg * bg).clamp(0.0, 1.0)
        }
        BlendMode::Divide => (bg / fg.max(1e-4)).clamp(0.0, 1.0),
        BlendMode::SmoothMin => (bg - soft_positive_hinge(bg - fg, 0.025)).clamp(0.0, 1.0),
        BlendMode::SmoothMax => (bg + soft_positive_hinge(fg - bg, 0.025)).clamp(0.0, 1.0),
    }
}

pub fn eval_blend(
    bg: &Value,
    fg: &Value,
    mask: Option<&GrayBuf>,
    mode: BlendMode,
    opacity: f32,
) -> NodeOutput {
    let op = opacity.clamp(0.0, 1.0);
    if bg.is_color() || fg.is_color() {
        let cb = bg.as_color();
        let cf = fg.as_color();
        let data = cb
            .data
            .par_iter()
            .zip(cf.data.par_iter())
            .enumerate()
            .map(|(i, (b, f))| {
                let m = mask.map_or(1.0, |mb| mb.data[i].clamp(0.0, 1.0)) * op;
                [
                    lerp(b[0], blend_scalar(b[0], f[0], mode), m).clamp(0.0, 1.0),
                    lerp(b[1], blend_scalar(b[1], f[1], mode), m).clamp(0.0, 1.0),
                    lerp(b[2], blend_scalar(b[2], f[2], mode), m).clamp(0.0, 1.0),
                    lerp(b[3], f[3], m).clamp(0.0, 1.0),
                ]
            })
            .collect();
        NodeOutput::single(Value::color(ColorBuf {
            width: cb.width,
            height: cb.height,
            data,
        }))
    } else {
        let gb = bg.as_gray();
        let gf = fg.as_gray();
        let data = gb
            .data
            .par_iter()
            .zip(gf.data.par_iter())
            .enumerate()
            .map(|(i, (&b, &f))| {
                let m = mask.map_or(1.0, |mb| mb.data[i].clamp(0.0, 1.0)) * op;
                lerp(b, blend_scalar(b, f, mode), m).clamp(0.0, 1.0)
            })
            .collect();
        NodeOutput::single(Value::gray(GrayBuf {
            width: gb.width,
            height: gb.height,
            data,
        }))
    }
}

/// Physically natural height-based blend of layer A and layer B.
/// Multi-port outputs: `height` (default), `mask` (0=A, 1=B), `color`.
pub fn eval_height_blend(
    height_a: &GrayBuf,
    height_b: &GrayBuf,
    color_a: Option<&Value>,
    color_b: Option<&Value>,
    height_offset: f32,
    contrast: f32,
) -> NodeOutput {
    let w = height_a.width;
    let h = height_a.height;
    let eps = (1.0 - contrast.clamp(0.0, 0.995)).max(0.005) * 0.28;

    let ca = color_a.map(Value::as_color);
    let cb = color_b.map(Value::as_color);

    let len = height_a.data.len();
    let mut out_h = vec![0.0f32; len];
    let mut out_m = vec![0.0f32; len];
    let mut out_c = vec![[0.0f32; 4]; len];

    out_h
        .par_iter_mut()
        .zip(out_m.par_iter_mut())
        .zip(out_c.par_iter_mut())
        .enumerate()
        .for_each(|(i, ((dh, dm), dc))| {
            let ha = height_a.data[i];
            let hb = height_b.data[i] + height_offset;
            let mask = smoothstep(-eps, eps, hb - ha);
            *dm = mask;
            *dh = lerp(ha, hb.clamp(0.0, 1.0), mask).clamp(0.0, 1.0);

            let pa = ca.as_ref().map_or([ha, ha, ha, 1.0], |buf| buf.data[i]);
            let pb = cb
                .as_ref()
                .map_or([hb.clamp(0.0, 1.0), hb.clamp(0.0, 1.0), hb.clamp(0.0, 1.0), 1.0], |buf| buf.data[i]);
            *dc = [
                lerp(pa[0], pb[0], mask).clamp(0.0, 1.0),
                lerp(pa[1], pb[1], mask).clamp(0.0, 1.0),
                lerp(pa[2], pb[2], mask).clamp(0.0, 1.0),
                lerp(pa[3], pb[3], mask).clamp(0.0, 1.0),
            ];
        });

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
        "mask".to_string(),
        Value::gray(GrayBuf {
            width: w,
            height: h,
            data: out_m,
        }),
    );
    ports.insert(
        "color".to_string(),
        Value::color(ColorBuf {
            width: w,
            height: h,
            data: out_c,
        }),
    );
    NodeOutput::multi("height", ports)
}

/// Perceptual linear-blended multi-stop RGBA GradientMap.
pub fn eval_gradient_map(input: &GrayBuf, stops: &[(f32, [f32; 4])]) -> NodeOutput {
    let mut sorted: Vec<(f32, [f32; 4])> = if stops.is_empty() {
        vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, [1.0, 1.0, 1.0, 1.0])]
    } else {
        stops.to_vec()
    };
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Pre-convert RGB stops to linear for perceptually smooth non-muddy interpolation
    let lin_stops: Vec<(f32, [f32; 4])> = sorted
        .iter()
        .map(|&(t, c)| {
            (
                t.clamp(0.0, 1.0),
                [
                    srgb_to_linear(c[0]),
                    srgb_to_linear(c[1]),
                    srgb_to_linear(c[2]),
                    c[3].clamp(0.0, 1.0),
                ],
            )
        })
        .collect();

    let data = input
        .data
        .par_iter()
        .map(|&raw| {
            let t = raw.clamp(0.0, 1.0);
            if t <= lin_stops[0].0 {
                return sorted[0].1;
            }
            let last = lin_stops.len() - 1;
            if t >= lin_stops[last].0 {
                return sorted[last].1;
            }
            for w in lin_stops.windows(2) {
                let (t0, c0) = w[0];
                let (t1, c1) = w[1];
                if t >= t0 && t <= t1 {
                    let span = (t1 - t0).max(1e-6);
                    let f = ((t - t0) / span).clamp(0.0, 1.0);
                    return [
                        linear_to_srgb(lerp(c0[0], c1[0], f)),
                        linear_to_srgb(lerp(c0[1], c1[1], f)),
                        linear_to_srgb(lerp(c0[2], c1[2], f)),
                        lerp(c0[3], c1[3], f).clamp(0.0, 1.0),
                    ];
                }
            }
            sorted[last].1
        })
        .collect();

    NodeOutput::single(Value::color(ColorBuf {
        width: input.width,
        height: input.height,
        data,
    }))
}

pub fn eval_hsl_adjust(
    input: &Value,
    hue_deg: f32,
    saturation: f32,
    lightness: f32,
) -> NodeOutput {
    let color = input.as_color();
    let data = color
        .data
        .par_iter()
        .map(|p| {
            let mut hsl = rgb_to_hsl([p[0], p[1], p[2]]);
            hsl[0] = (hsl[0] + hue_deg).rem_euclid(360.0);
            hsl[1] = (hsl[1] + saturation).clamp(0.0, 1.0);
            hsl[2] = (hsl[2] + lightness).clamp(0.0, 1.0);
            let rgb = hsl_to_rgb(hsl);
            [rgb[0], rgb[1], rgb[2], p[3]]
        })
        .collect();
    NodeOutput::single(Value::color(ColorBuf {
        width: color.width,
        height: color.height,
        data,
    }))
}

pub fn eval_sharpen(input: &Value, intensity: f32) -> NodeOutput {
    let k = intensity.clamp(0.0, 4.0);
    match input {
        Value::Gray(g) => {
            let blurred = blur_gray(g, 2.0 / g.width as f32);
            let data = g
                .data
                .par_iter()
                .zip(blurred.data.par_iter())
                .map(|(&s, &b)| (s + (s - b) * k).clamp(0.0, 1.0))
                .collect();
            NodeOutput::single(Value::gray(GrayBuf {
                width: g.width,
                height: g.height,
                data,
            }))
        }
        Value::Color(c) => {
            let blurred = blur_color(c, 2.0 / c.width as f32);
            let data = c
                .data
                .par_iter()
                .zip(blurred.data.par_iter())
                .map(|(s, b)| {
                    [
                        (s[0] + (s[0] - b[0]) * k).clamp(0.0, 1.0),
                        (s[1] + (s[1] - b[1]) * k).clamp(0.0, 1.0),
                        (s[2] + (s[2] - b[2]) * k).clamp(0.0, 1.0),
                        s[3],
                    ]
                })
                .collect();
            NodeOutput::single(Value::color(ColorBuf {
                width: c.width,
                height: c.height,
                data,
            }))
        }
        Value::Layout(l) => eval_sharpen(&Value::gray(l.to_random_gray()), intensity),
    }
}

/// Evaluate monotone Fritsch-Carlson cubic spline (or piecewise linear) LUT over `[0..1]`.
fn build_curve_lut(points: &[[f32; 2]], linear: bool) -> [f32; 1025] {
    let mut pts: Vec<[f32; 2]> = if points.len() < 2 {
        vec![[0.0, 0.0], [1.0, 1.0]]
    } else {
        points
            .iter()
            .map(|p| [p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)])
            .collect()
    };
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]));

    // Deduplicate identical x coordinates (keeping last)
    let mut clean: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for p in pts {
        if let Some(last) = clean.last_mut()
            && (p[0] - last[0]).abs() < 1e-5
        {
            *last = p;
            continue;
        }
        clean.push(p);
    }
    if clean.len() < 2 {
        clean = vec![[0.0, 0.0], [1.0, 1.0]];
    }

    let n = clean.len();
    let mut tangents = vec![0.0f32; n];
    if !linear && n >= 2 {
        let mut h = vec![0.0f32; n - 1];
        let mut delta = vec![0.0f32; n - 1];
        for i in 0..n - 1 {
            h[i] = (clean[i + 1][0] - clean[i][0]).max(1e-6);
            delta[i] = (clean[i + 1][1] - clean[i][1]) / h[i];
        }
        tangents[0] = delta[0];
        tangents[n - 1] = delta[n - 2];
        for i in 1..n - 1 {
            if delta[i - 1] * delta[i] <= 0.0 {
                tangents[i] = 0.0;
            } else {
                let w1 = 2.0 * h[i] + h[i - 1];
                let w2 = h[i] + 2.0 * h[i - 1];
                tangents[i] = (w1 + w2) / (w1 / delta[i - 1] + w2 / delta[i]);
            }
        }
        // Fritsch-Carlson overshoot clamp
        for i in 0..n - 1 {
            if delta[i].abs() < 1e-6 {
                tangents[i] = 0.0;
                tangents[i + 1] = 0.0;
            } else {
                let alpha = tangents[i] / delta[i];
                let beta = tangents[i + 1] / delta[i];
                let r2 = alpha * alpha + beta * beta;
                if r2 > 9.0 {
                    let tau = 3.0 / r2.sqrt();
                    tangents[i] = tau * alpha * delta[i];
                    tangents[i + 1] = tau * beta * delta[i];
                }
            }
        }
    }

    let mut lut = [0.0f32; 1025];
    for (idx, dst) in lut.iter_mut().enumerate() {
        let x = idx as f32 / 1024.0;
        if x <= clean[0][0] {
            *dst = clean[0][1];
            continue;
        }
        if x >= clean[n - 1][0] {
            *dst = clean[n - 1][1];
            continue;
        }
        let mut seg = 0usize;
        while seg + 1 < n - 1 && x > clean[seg + 1][0] {
            seg += 1;
        }
        let x0 = clean[seg][0];
        let x1 = clean[seg + 1][0];
        let y0 = clean[seg][1];
        let y1 = clean[seg + 1][1];
        let dx = (x1 - x0).max(1e-6);
        let t = ((x - x0) / dx).clamp(0.0, 1.0);
        let val = if linear {
            lerp(y0, y1, t)
        } else {
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            h00 * y0 + h10 * dx * tangents[seg] + h01 * y1 + h11 * dx * tangents[seg + 1]
        };
        *dst = val.clamp(0.0, 1.0);
    }
    lut
}

#[inline]
fn sample_curve_lut(lut: &[f32; 1025], v: f32) -> f32 {
    let f = v.clamp(0.0, 1.0) * 1024.0;
    let i0 = (f.floor() as usize).min(1023);
    let frac = f - i0 as f32;
    lerp(lut[i0], lut[i0 + 1], frac)
}

/// Monotone spline / linear LUT curve remapping (`Gray` or `Color`).
pub fn eval_curve(input: &Value, points: &[[f32; 2]], linear: bool) -> NodeOutput {
    let lut = build_curve_lut(points, linear);
    match input {
        Value::Gray(g) => {
            let data = g.data.par_iter().map(|&v| sample_curve_lut(&lut, v)).collect();
            NodeOutput::single(Value::gray(GrayBuf {
                width: g.width,
                height: g.height,
                data,
            }))
        }
        Value::Color(c) => {
            let data = c
                .data
                .par_iter()
                .map(|p| {
                    [
                        sample_curve_lut(&lut, p[0]),
                        sample_curve_lut(&lut, p[1]),
                        sample_curve_lut(&lut, p[2]),
                        p[3],
                    ]
                })
                .collect();
            NodeOutput::single(Value::color(ColorBuf {
                width: c.width,
                height: c.height,
                data,
            }))
        }
        Value::Layout(l) => eval_curve(&Value::gray(l.to_random_gray()), points, linear),
    }
}

/// Zero-drift C1 scalar SmoothMin / SmoothMax height combiner with exact coherent binary
/// dominant-layer mask (`0.0 = a wins`, `1.0 = b wins`).
pub fn eval_smooth_min_max(
    a: &GrayBuf,
    b: &GrayBuf,
    mode: SmoothCombineMode,
    smoothness: f32,
    b_offset: f32,
) -> NodeOutput {
    let k = smoothness.max(0.0);
    let len = a.data.len();
    let mut out_h = vec![0.0f32; len];
    let mut out_dom = vec![0.0f32; len];

    out_h
        .par_iter_mut()
        .zip(out_dom.par_iter_mut())
        .enumerate()
        .for_each(|(i, (dh, dd))| {
            let va = a.data[i];
            let vb = (b.data[i] + b_offset).clamp(0.0, 1.0);
            match mode {
                SmoothCombineMode::Max => {
                    *dh = (va + soft_positive_hinge(vb - va, k)).clamp(0.0, 1.0);
                    *dd = if vb > va { 1.0 } else { 0.0 };
                }
                SmoothCombineMode::Min => {
                    *dh = (va - soft_positive_hinge(va - vb, k)).clamp(0.0, 1.0);
                    *dd = if vb < va { 1.0 } else { 0.0 };
                }
            }
        });

    let mut ports = BTreeMap::new();
    ports.insert(
        "height".to_string(),
        Value::gray(GrayBuf {
            width: a.width,
            height: a.height,
            data: out_h,
        }),
    );
    ports.insert(
        "dominant_mask".to_string(),
        Value::gray(GrayBuf {
            width: a.width,
            height: a.height,
            data: out_dom,
        }),
    );
    NodeOutput::multi("height", ports)
}
