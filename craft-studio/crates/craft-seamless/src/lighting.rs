use rayon::prelude::*;

use crate::image_buf::{ImageF32, TileAxis, lab_to_srgb, srgb_to_lab};

/// Flattens uneven low-frequency illumination in CIE Lab `L*` channel only,
/// preserving hue, saturation, and high-frequency local texture detail.
///
/// Uses clamped boundary blur (never periodic wrap) so opposite borders of a
/// non-seamless texture are never averaged across the seam, and scales the blur
/// radius proportionally to image resolution (via fast downsample → blur → upsample
/// for large textures) with `f64` sliding accumulators.
///
/// `strength` in `[0.0, 1.0]`: `0.0` is a no-op; `0.5..0.85` removes lighting
/// gradients / vignetting that otherwise create repeating stripes when tiled.
pub fn equalize_illumination(img: &ImageF32, strength: f32, _axis: TileAxis) -> ImageF32 {
    let strength = strength.clamp(0.0, 1.0);
    if strength <= 1e-4 {
        return img.clone();
    }

    let w = img.width as usize;
    let h = img.height as usize;

    let lab_buf: Vec<[f32; 3]> = img
        .pixels
        .par_iter()
        .map(|p| srgb_to_lab([p[0], p[1], p[2]]))
        .collect();
    let l_chan: Vec<f32> = lab_buf.par_iter().map(|lab| lab[0]).collect();

    // Deterministic row-wise mean in f64
    let row_sums: Vec<f64> = l_chan
        .par_chunks(w)
        .map(|row| row.iter().map(|&v| v as f64).sum::<f64>())
        .collect();
    let l_mean = (row_sums.into_iter().sum::<f64>() / (w * h) as f64) as f32;

    // Resolution-proportional low-frequency blur (~14% of min dimension) with clamped boundaries.
    // For textures larger than 512px, downsample L* to <= 512px max dim, blur at exact
    // proportional radius with f64 accumulators, and bilinearly upsample back (fast & cap-free at 4K!).
    let blurred = low_freq_illumination_field(&l_chan, w, h, 0.14);

    let pixels: Vec<[f32; 4]> = lab_buf
        .par_iter()
        .enumerate()
        .map(|(i, &orig_lab)| {
            let mut lab = orig_lab;
            let drift = blurred[i] - l_mean;
            lab[0] = (lab[0] - strength * drift).clamp(0.0, 100.0);
            let rgb = lab_to_srgb(lab);
            [rgb[0], rgb[1], rgb[2], img.pixels[i][3]]
        })
        .collect();

    ImageF32 {
        width: img.width,
        height: img.height,
        pixels,
    }
}

fn low_freq_illumination_field(l_chan: &[f32], w: usize, h: usize, radius_frac: f32) -> Vec<f32> {
    const MAX_WORK_DIM: usize = 512;
    let max_dim = w.max(h);
    if max_dim <= MAX_WORK_DIM {
        let min_dim = w.min(h);
        let radius = ((min_dim as f32 * radius_frac).round() as usize).max(4);
        return three_pass_clamped_box_blur(l_chan, w, h, radius);
    }

    let scale = MAX_WORK_DIM as f32 / max_dim as f32;
    let sw = ((w as f32 * scale).round() as usize).clamp(16, MAX_WORK_DIM);
    let sh = ((h as f32 * scale).round() as usize).clamp(16, MAX_WORK_DIM);

    let small = downsample_area_scalar(l_chan, w, h, sw, sh);
    let radius = ((sw.min(sh) as f32 * radius_frac).round() as usize).max(4);
    let small_blurred = three_pass_clamped_box_blur(&small, sw, sh, radius);
    upsample_bilinear_clamped(&small_blurred, sw, sh, w, h)
}

fn three_pass_clamped_box_blur(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let mut blurred = src.to_vec();
    let mut tmp = vec![0.0f32; w * h];
    for _ in 0..3 {
        box_blur_h_clamped(&blurred, &mut tmp, w, radius);
        box_blur_v_clamped(&tmp, &mut blurred, w, h, radius);
    }
    blurred
}

fn box_blur_h_clamped(src: &[f32], dst: &mut [f32], w: usize, radius: usize) {
    let r = radius.min(w.saturating_sub(1));
    let inv = 1.0f64 / (2 * r + 1) as f64;
    let ri = r as isize;
    let last = w.saturating_sub(1) as isize;

    dst.par_chunks_mut(w).enumerate().for_each(|(y, row_dst)| {
        let row = &src[y * w..(y + 1) * w];
        let mut acc = 0.0f64;
        for k in -ri..=ri {
            let sx = k.clamp(0, last) as usize;
            acc += row[sx] as f64;
        }
        row_dst[0] = (acc * inv) as f32;
        for (x, out) in row_dst.iter_mut().enumerate().skip(1) {
            let xi = x as isize;
            let add_x = (xi + ri).clamp(0, last) as usize;
            let sub_x = (xi - 1 - ri).clamp(0, last) as usize;
            acc += row[add_x] as f64 - row[sub_x] as f64;
            *out = (acc * inv) as f32;
        }
    });
}

fn box_blur_v_clamped(src: &[f32], dst: &mut [f32], w: usize, h: usize, radius: usize) {
    let r = radius.min(h.saturating_sub(1));
    let inv = 1.0f64 / (2 * r + 1) as f64;
    let ri = r as isize;
    let last = h.saturating_sub(1) as isize;

    // Parallel column blur into contiguous transposed buffer, then scatter back in parallel.
    let mut cols = vec![0.0f32; w * h];
    cols.par_chunks_mut(h).enumerate().for_each(|(x, col_dst)| {
        let mut acc = 0.0f64;
        for k in -ri..=ri {
            let sy = k.clamp(0, last) as usize;
            acc += src[sy * w + x] as f64;
        }
        col_dst[0] = (acc * inv) as f32;
        for (y, out) in col_dst.iter_mut().enumerate().skip(1) {
            let yi = y as isize;
            let add_y = (yi + ri).clamp(0, last) as usize;
            let sub_y = (yi - 1 - ri).clamp(0, last) as usize;
            acc += src[add_y * w + x] as f64 - src[sub_y * w + x] as f64;
            *out = (acc * inv) as f32;
        }
    });

    dst.par_chunks_mut(w).enumerate().for_each(|(y, row_dst)| {
        for (x, out) in row_dst.iter_mut().enumerate() {
            *out = cols[x * h + y];
        }
    });
}

fn downsample_area_scalar(
    src: &[f32],
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
) -> Vec<f32> {
    let mut out = vec![0.0f32; dst_w * dst_h];
    let sx_ratio = src_w as f64 / dst_w as f64;
    let sy_ratio = src_h as f64 / dst_h as f64;

    out.par_chunks_mut(dst_w).enumerate().for_each(|(dy, row)| {
        let y0 = (dy as f64 * sy_ratio).floor() as usize;
        let y1 = (((dy + 1) as f64 * sy_ratio).ceil() as usize)
            .max(y0 + 1)
            .min(src_h);
        for (dx, dst) in row.iter_mut().enumerate() {
            let x0 = (dx as f64 * sx_ratio).floor() as usize;
            let x1 = (((dx + 1) as f64 * sx_ratio).ceil() as usize)
                .max(x0 + 1)
                .min(src_w);
            let mut sum = 0.0f64;
            let mut cnt = 0usize;
            for sy in y0..y1 {
                let off = sy * src_w;
                for sx in x0..x1 {
                    sum += src[off + sx] as f64;
                    cnt += 1;
                }
            }
            *dst = (sum / cnt.max(1) as f64) as f32;
        }
    });
    out
}

fn upsample_bilinear_clamped(
    src: &[f32],
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
) -> Vec<f32> {
    let mut out = vec![0.0f32; dst_w * dst_h];
    let sx_scale = src_w as f32 / dst_w as f32;
    let sy_scale = src_h as f32 / dst_h as f32;
    let max_x = src_w.saturating_sub(1) as isize;
    let max_y = src_h.saturating_sub(1) as isize;

    out.par_chunks_mut(dst_w).enumerate().for_each(|(y, row)| {
        let fy = (y as f32 + 0.5) * sy_scale - 0.5;
        let y0 = fy.floor() as isize;
        let ty = fy - y0 as f32;
        let sy0 = y0.clamp(0, max_y) as usize;
        let sy1 = (y0 + 1).clamp(0, max_y) as usize;
        let row0 = sy0 * src_w;
        let row1 = sy1 * src_w;

        for (x, dst) in row.iter_mut().enumerate() {
            let fx = (x as f32 + 0.5) * sx_scale - 0.5;
            let x0 = fx.floor() as isize;
            let tx = fx - x0 as f32;
            let sx0 = x0.clamp(0, max_x) as usize;
            let sx1 = (x0 + 1).clamp(0, max_x) as usize;

            let p00 = src[row0 + sx0];
            let p10 = src[row0 + sx1];
            let p01 = src[row1 + sx0];
            let p11 = src[row1 + sx1];
            let top = p00 + (p10 - p00) * tx;
            let bot = p01 + (p11 - p01) * tx;
            *dst = top + (bot - top) * ty;
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_buf::luma;

    #[test]
    fn equalize_illumination_flattens_linear_ramp_without_sawtooth_artifact() {
        let w = 256u32;
        let h = 128u32;
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for _y in 0..h {
            for x in 0..w {
                let t = x as f32 / (w - 1) as f32;
                let v = 0.25 + 0.50 * t;
                pixels.push([v, v, v, 1.0]);
            }
        }
        let img = ImageF32::from_pixels(w, h, pixels).unwrap_or_else(|_| unreachable!());
        let eq = equalize_illumination(&img, 0.85, TileAxis::Both);

        let before_jump = (luma(img.get(w - 1, h / 2)) - luma(img.get(0, h / 2))).abs();
        let after_jump = (luma(eq.get(w - 1, h / 2)) - luma(eq.get(0, h / 2))).abs();

        assert!(
            after_jump <= before_jump * 0.5,
            "expected border jump reduction >= 50%, got before={before_jump:.4}, after={after_jump:.4}"
        );

        // Verify monotonicity along the ramp row (no sawtooth dip/spike near borders!)
        let row_y = h / 2;
        for x in 1..w {
            let prev = luma(eq.get(x - 1, row_y));
            let cur = luma(eq.get(x, row_y));
            assert!(
                cur >= prev - 2e-3,
                "sawtooth reversal detected at x={x}: prev={prev:.5}, cur={cur:.5}"
            );
        }
    }

    #[test]
    fn equalize_illumination_scales_proportionally_above_512() {
        let w = 1024u32;
        let h = 1024u32;
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for _y in 0..h {
            for x in 0..w {
                let t = x as f32 / (w - 1) as f32;
                let v = 0.25 + 0.50 * t;
                pixels.push([v, v, v, 1.0]);
            }
        }
        let img = ImageF32::from_pixels(w, h, pixels).unwrap_or_else(|_| unreachable!());
        let eq = equalize_illumination(&img, 0.85, TileAxis::Both);
        let before_jump = (luma(img.get(w - 1, h / 2)) - luma(img.get(0, h / 2))).abs();
        let after_jump = (luma(eq.get(w - 1, h / 2)) - luma(eq.get(0, h / 2))).abs();
        assert!(
            after_jump <= before_jump * 0.5,
            "1024px border jump reduction < 50%: before={before_jump:.4}, after={after_jump:.4}"
        );
    }
}
