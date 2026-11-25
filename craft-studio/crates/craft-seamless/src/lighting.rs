use crate::image_buf::{ImageF32, TileAxis, lab_to_srgb, srgb_to_lab};

/// Flattens uneven low-frequency illumination in CIE Lab `L*` channel only,
/// preserving hue, saturation, and high-frequency local texture detail.
///
/// `strength` in `[0.0, 1.0]`: `0.0` is a no-op; `0.5..0.85` removes lighting
/// gradients / vignetting that otherwise create repeating stripes when tiled.
pub fn equalize_illumination(img: &ImageF32, strength: f32, axis: TileAxis) -> ImageF32 {
    let strength = strength.clamp(0.0, 1.0);
    if strength <= 1e-4 {
        return img.clone();
    }

    let w = img.width as usize;
    let h = img.height as usize;
    let mut lab_buf = Vec::with_capacity(w * h);
    let mut l_chan = Vec::with_capacity(w * h);
    let mut l_sum = 0.0f64;

    for p in &img.pixels {
        let lab = srgb_to_lab([p[0], p[1], p[2]]);
        l_sum += lab[0] as f64;
        l_chan.push(lab[0]);
        lab_buf.push(lab);
    }
    let l_mean = (l_sum / (w * h) as f64) as f32;

    // Large low-frequency radius (~14% of min dimension), clamped to keep contrast intact.
    let min_dim = img.width.min(img.height);
    let radius = ((min_dim as f32 * 0.14).round() as usize).clamp(4, 160);

    // Three-pass box blur closely approximates a Gaussian in O(W * H) time.
    let mut blurred = l_chan.clone();
    let mut tmp = vec![0.0f32; w * h];
    for _ in 0..3 {
        box_blur_h(&blurred, &mut tmp, w, h, radius, axis.wraps_x());
        box_blur_v(&tmp, &mut blurred, w, h, radius, axis.wraps_y());
    }

    let mut out = img.clone();
    for i in 0..(w * h) {
        let mut lab = lab_buf[i];
        let drift = blurred[i] - l_mean;
        lab[0] = (lab[0] - strength * drift).clamp(0.0, 100.0);
        let rgb = lab_to_srgb(lab);
        out.pixels[i] = [rgb[0], rgb[1], rgb[2], img.pixels[i][3]];
    }
    out
}

fn box_blur_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, radius: usize, wrap: bool) {
    let r = radius.min(w.saturating_sub(1));
    let win = (2 * r + 1) as f32;
    let inv = 1.0 / win;
    for y in 0..h {
        let row = y * w;
        let mut acc = 0.0f32;
        for k in -(r as isize)..=(r as isize) {
            let sx = idx_1d(k, w, wrap);
            acc += src[row + sx];
        }
        dst[row] = acc * inv;
        for x in 1..w {
            let add_x = idx_1d(x as isize + r as isize, w, wrap);
            let sub_x = idx_1d(x as isize - 1 - r as isize, w, wrap);
            acc += src[row + add_x] - src[row + sub_x];
            dst[row + x] = acc * inv;
        }
    }
}

fn box_blur_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, radius: usize, wrap: bool) {
    let r = radius.min(h.saturating_sub(1));
    let win = (2 * r + 1) as f32;
    let inv = 1.0 / win;
    for x in 0..w {
        let mut acc = 0.0f32;
        for k in -(r as isize)..=(r as isize) {
            let sy = idx_1d(k, h, wrap);
            acc += src[sy * w + x];
        }
        dst[x] = acc * inv;
        for y in 1..h {
            let add_y = idx_1d(y as isize + r as isize, h, wrap);
            let sub_y = idx_1d(y as isize - 1 - r as isize, h, wrap);
            acc += src[add_y * w + x] - src[sub_y * w + x];
            dst[y * w + x] = acc * inv;
        }
    }
}

#[inline]
fn idx_1d(v: isize, len: usize, wrap: bool) -> usize {
    if wrap {
        v.rem_euclid(len as isize) as usize
    } else {
        v.clamp(0, len.saturating_sub(1) as isize) as usize
    }
}
