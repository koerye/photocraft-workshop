use crate::image_buf::{ImageF32, TileAxis, clamp_coord, linear_to_srgb, srgb_to_linear, wrap_coord};

/// Multi-band Burt-Adelson Laplacian pyramid seamless synthesis.
///
/// Runs as separable 1D passes (Horizontal then Vertical) on active axes so that
/// every corner and every frequency band stays strictly periodic on the torus
/// without double-exposure ghosting.
pub fn make_seamless_pyramid(img: &ImageF32, axis: TileAxis, levels: Option<usize>) -> ImageF32 {
    let mut current = to_linear(img);

    if axis.wraps_x() {
        current = blend_axis_pyramid(&current, true, axis, levels);
    }
    if axis.wraps_y() {
        current = blend_axis_pyramid(&current, false, axis, levels);
    }

    from_linear(&current)
}

fn blend_axis_pyramid(
    lin: &ImageF32,
    horizontal: bool,
    axis: TileAxis,
    levels_opt: Option<usize>,
) -> ImageF32 {
    let w = lin.width;
    let h = lin.height;
    let (dx, dy) = if horizontal {
        ((w / 2) as i64, 0)
    } else {
        (0, (h / 2) as i64)
    };

    // During pass 1 (horizontal), only X wraps; during pass 2 (vertical), X also wraps if Both.
    let pass_axis = if horizontal {
        TileAxis::Horizontal
    } else {
        axis
    };

    // Image A is continuous across the center (x=W/2 or y=H/2); its seam is at the outer border.
    // Image B is shifted by half-period: continuous across the outer border, seam ONLY at center.
    let a = lin.clone();
    let b = lin.offset_wrap(dx, dy, pass_axis);

    // Mask M = 1 in central core [0.30, 0.70], 0 in outer margin [0, 0.18] U [0.82, 1.0],
    // with C1 smoothstep ramps in between. This avoids any high-frequency step line on smooth
    // directional textures (e.g. brushed metal) while keeping M=0 across A's border seam and
    // (1-M)=0 across B's center seam.
    let mut mask = ImageF32 {
        width: w,
        height: h,
        pixels: vec![[0.0; 4]; (w as usize) * (h as usize)],
    };
    for y in 0..h {
        let vy = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let vx = (x as f32 + 0.5) / w as f32;
            let coord = if horizontal { vx } else { vy };
            let m = if coord <= 0.18 || coord >= 0.82 {
                0.0
            } else if coord < 0.30 {
                let t = (coord - 0.18) / 0.12;
                t * t * (3.0 - 2.0 * t)
            } else if coord <= 0.70 {
                1.0
            } else {
                let t = (0.82 - coord) / 0.12;
                t * t * (3.0 - 2.0 * t)
            };
            mask.set(x, y, [m, m, m, m]);
        }
    }

    let min_dim = w.min(h) as f32;
    let max_levels = (min_dim.log2().floor() as usize).saturating_sub(1).clamp(2, 8);
    let num_levels = levels_opt.unwrap_or(max_levels).clamp(2, max_levels);

    let ga = build_gaussian_pyramid(&a, num_levels, pass_axis);
    let gb = build_gaussian_pyramid(&b, num_levels, pass_axis);
    let gm = build_gaussian_pyramid(&mask, num_levels, pass_axis);

    let la = build_laplacian_pyramid(&ga, pass_axis);
    let lb = build_laplacian_pyramid(&gb, pass_axis);

    // Blend each frequency band weighted by the matching Gaussian mask level.
    let mut blended_lap = Vec::with_capacity(la.len());
    for k in 0..la.len() {
        let mut lvl = ImageF32 {
            width: la[k].width,
            height: la[k].height,
            pixels: vec![[0.0; 4]; la[k].pixels.len()],
        };
        for i in 0..lvl.pixels.len() {
            let w_m = gm[k].pixels[i][0].clamp(0.0, 1.0);
            let inv_m = 1.0 - w_m;
            for c in 0..4 {
                lvl.pixels[i][c] = w_m * la[k].pixels[i][c] + inv_m * lb[k].pixels[i][c];
            }
        }
        blended_lap.push(lvl);
    }

    // Reconstruct from coarsest band back to full resolution.
    let mut acc = blended_lap.pop().unwrap_or_else(|| a.clone());
    while let Some(detail) = blended_lap.pop() {
        let up = upsample(&acc, detail.width, detail.height, pass_axis);
        let mut next = detail;
        for i in 0..next.pixels.len() {
            for c in 0..4 {
                next.pixels[i][c] += up.pixels[i][c];
            }
        }
        acc = next;
    }

    // Shift back so original interior framing stays anchored in place.
    acc
}

fn build_gaussian_pyramid(base: &ImageF32, levels: usize, axis: TileAxis) -> Vec<ImageF32> {
    let mut pyr = Vec::with_capacity(levels);
    pyr.push(base.clone());
    for _ in 1..levels {
        let prev = match pyr.last() {
            Some(p) => p,
            None => break,
        };
        if prev.width <= 4 || prev.height <= 4 {
            break;
        }
        pyr.push(downsample(prev, axis));
    }
    pyr
}

fn build_laplacian_pyramid(gauss: &[ImageF32], axis: TileAxis) -> Vec<ImageF32> {
    let mut lap = Vec::with_capacity(gauss.len());
    for k in 0..gauss.len() {
        if k + 1 < gauss.len() {
            let up = upsample(&gauss[k + 1], gauss[k].width, gauss[k].height, axis);
            let mut diff = gauss[k].clone();
            for i in 0..diff.pixels.len() {
                for c in 0..4 {
                    diff.pixels[i][c] -= up.pixels[i][c];
                }
            }
            lap.push(diff);
        } else {
            lap.push(gauss[k].clone());
        }
    }
    lap
}

const KERNEL_5: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];

fn blur_5tap(src: &ImageF32, axis: TileAxis) -> ImageF32 {
    let w = src.width;
    let h = src.height;
    let mut tmp = vec![[0.0f32; 4]; src.pixels.len()];

    // Horizontal pass
    for y in 0..h {
        let row = (y as usize) * (w as usize);
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (ki, &kw) in KERNEL_5.iter().enumerate() {
                let offset = ki as i64 - 2;
                let sx = if axis.wraps_x() {
                    wrap_coord(x as i64 + offset, w)
                } else {
                    clamp_coord(x as i64 + offset, w)
                };
                let p = src.pixels[row + sx as usize];
                for c in 0..4 {
                    acc[c] += p[c] * kw;
                }
            }
            tmp[row + x as usize] = acc;
        }
    }

    // Vertical pass
    let mut out = vec![[0.0f32; 4]; src.pixels.len()];
    for y in 0..h {
        let row_dst = (y as usize) * (w as usize);
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (ki, &kw) in KERNEL_5.iter().enumerate() {
                let offset = ki as i64 - 2;
                let sy = if axis.wraps_y() {
                    wrap_coord(y as i64 + offset, h)
                } else {
                    clamp_coord(y as i64 + offset, h)
                };
                let p = tmp[(sy as usize) * (w as usize) + x as usize];
                for c in 0..4 {
                    acc[c] += p[c] * kw;
                }
            }
            out[row_dst + x as usize] = acc;
        }
    }

    ImageF32 {
        width: w,
        height: h,
        pixels: out,
    }
}

fn downsample(src: &ImageF32, axis: TileAxis) -> ImageF32 {
    let blurred = blur_5tap(src, axis);
    let dst_w = src.width.div_ceil(2).max(2);
    let dst_h = src.height.div_ceil(2).max(2);
    let mut out = vec![[0.0f32; 4]; (dst_w as usize) * (dst_h as usize)];
    for y in 0..dst_h {
        let sy = (y * 2).min(src.height - 1);
        for x in 0..dst_w {
            let sx = (x * 2).min(src.width - 1);
            out[(y as usize) * (dst_w as usize) + x as usize] =
                blurred.pixels[(sy as usize) * (src.width as usize) + sx as usize];
        }
    }
    ImageF32 {
        width: dst_w,
        height: dst_h,
        pixels: out,
    }
}

fn upsample(src: &ImageF32, dst_w: u32, dst_h: u32, axis: TileAxis) -> ImageF32 {
    let mut out = vec![[0.0f32; 4]; (dst_w as usize) * (dst_h as usize)];
    let sx_scale = src.width as f32 / dst_w as f32;
    let sy_scale = src.height as f32 / dst_h as f32;
    for y in 0..dst_h {
        let fy = (y as f32 + 0.5) * sy_scale - 0.5;
        let y0 = fy.floor() as i64;
        let ty = fy - y0 as f32;
        for x in 0..dst_w {
            let fx = (x as f32 + 0.5) * sx_scale - 0.5;
            let x0 = fx.floor() as i64;
            let tx = fx - x0 as f32;

            let p00 = src.get_axis(x0, y0, axis);
            let p10 = src.get_axis(x0 + 1, y0, axis);
            let p01 = src.get_axis(x0, y0 + 1, axis);
            let p11 = src.get_axis(x0 + 1, y0 + 1, axis);

            let mut px = [0.0f32; 4];
            for c in 0..4 {
                let top = p00[c] + (p10[c] - p00[c]) * tx;
                let bot = p01[c] + (p11[c] - p01[c]) * tx;
                px[c] = top + (bot - top) * ty;
            }
            out[(y as usize) * (dst_w as usize) + x as usize] = px;
        }
    }
    ImageF32 {
        width: dst_w,
        height: dst_h,
        pixels: out,
    }
}

pub(crate) fn to_linear(img: &ImageF32) -> ImageF32 {
    let pixels = img
        .pixels
        .iter()
        .map(|p| [srgb_to_linear(p[0]), srgb_to_linear(p[1]), srgb_to_linear(p[2]), p[3]])
        .collect();
    ImageF32 {
        width: img.width,
        height: img.height,
        pixels,
    }
}

pub(crate) fn from_linear(img: &ImageF32) -> ImageF32 {
    let pixels = img
        .pixels
        .iter()
        .map(|p| {
            [
                linear_to_srgb(p[0]),
                linear_to_srgb(p[1]),
                linear_to_srgb(p[2]),
                p[3].clamp(0.0, 1.0),
            ]
        })
        .collect();
    ImageF32 {
        width: img.width,
        height: img.height,
        pixels,
    }
}
