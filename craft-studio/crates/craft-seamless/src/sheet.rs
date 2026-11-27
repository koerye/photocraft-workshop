use crate::analyze::{SeamReport, analyze_seams};
use crate::image_buf::{ImageF32, Result, TileAxis};

/// Render an `nx` by `ny` tiled repetition of `img`.
/// If `show_seam_guides` is true, draws subtle dashed crosshair markers along tile boundaries.
pub fn render_tiled(
    img: &ImageF32,
    nx: u32,
    ny: u32,
    show_seam_guides: bool,
) -> Result<ImageF32> {
    let nx = nx.clamp(1, 6);
    let ny = ny.clamp(1, 6);
    let tw = img.width;
    let th = img.height;
    let out_w = tw * nx;
    let out_h = th * ny;
    let mut out = ImageF32::new(out_w, out_h, [0.0, 0.0, 0.0, 1.0])?;

    for ty in 0..ny {
        for tx in 0..nx {
            blit(&mut out, img, tx * tw, ty * th);
        }
    }

    if show_seam_guides {
        let guide_color = [1.0, 0.25, 0.2, 0.85];
        for tx in 1..nx {
            let x = tx * tw;
            for y in 0..out_h {
                if (y / 6) % 2 == 0 {
                    blend_pixel(&mut out, x.saturating_sub(1), y, guide_color);
                    blend_pixel(&mut out, x.min(out_w - 1), y, guide_color);
                }
            }
        }
        for ty in 1..ny {
            let y = ty * th;
            for x in 0..out_w {
                if (x / 6) % 2 == 0 {
                    blend_pixel(&mut out, x, y.saturating_sub(1), guide_color);
                    blend_pixel(&mut out, x, y.min(out_h - 1), guide_color);
                }
            }
        }
    }

    Ok(out)
}

/// Overlay a color-coded seam error heatmap ribbon along the active borders of `img`:
/// green = seamless, yellow = mild, red = severe discontinuity.
pub fn render_seam_heatmap_overlay(img: &ImageF32, report: &SeamReport) -> ImageF32 {
    let mut out = img.clone();
    let w = img.width;
    let h = img.height;
    let ribbon = (w.min(h) / 36).clamp(3, 12);

    if report.horizontal.active && !report.horizontal.profile.is_empty() {
        for y in 0..h {
            let err = report
                .horizontal
                .profile
                .get(y as usize)
                .copied()
                .unwrap_or(0.0);
            let col = heat_color(err, 0.78);
            for dx in 0..ribbon {
                blend_pixel(&mut out, dx, y, col);
                blend_pixel(&mut out, w - 1 - dx, y, col);
            }
        }
    }

    if report.vertical.active && !report.vertical.profile.is_empty() {
        for x in 0..w {
            let err = report
                .vertical
                .profile
                .get(x as usize)
                .copied()
                .unwrap_or(0.0);
            let col = heat_color(err, 0.78);
            for dy in 0..ribbon {
                blend_pixel(&mut out, x, dy, col);
                blend_pixel(&mut out, x, h - 1 - dy, col);
            }
        }
    }

    out
}

/// Generate a 3-panel visual diagnostic contact sheet:
/// - Left: 1x1 texture with edge seam heatmap ribbon
/// - Middle: 2x2 tiled inspection view (with subtle dashed seam guides)
/// - Right: 3x3 macro tiling view (to spot repeating grid / lighting stripes)
pub fn render_diagnostic_sheet(
    img: &ImageF32,
    axis: TileAxis,
    panel_size: u32,
) -> Result<ImageF32> {
    let panel = panel_size.clamp(128, 768);
    let pad = 16u32;
    let bg = [0.11, 0.115, 0.13, 1.0];

    let report = analyze_seams(img, axis, true);
    let mut p1 = render_tiled_panel(img, 1, 1, panel, false)?;
    apply_panel_heatmap_overlay(&mut p1, &report);

    let (nx2, ny2) = match axis {
        TileAxis::Both => (2, 2),
        TileAxis::Horizontal => (2, 1),
        TileAxis::Vertical => (1, 2),
    };
    let p2 = render_tiled_panel(img, nx2, ny2, panel, true)?;

    let (nx3, ny3) = match axis {
        TileAxis::Both => (3, 3),
        TileAxis::Horizontal => (3, 1),
        TileAxis::Vertical => (1, 3),
    };
    let p3 = render_tiled_panel(img, nx3, ny3, panel, false)?;

    let total_w = pad * 4 + panel * 3;
    let total_h = pad * 2 + panel;
    let mut sheet = ImageF32::new(total_w, total_h, bg)?;

    blit(&mut sheet, &p1, pad, pad);
    blit(&mut sheet, &p2, pad * 2 + panel, pad);
    blit(&mut sheet, &p3, pad * 3 + panel * 2, pad);

    // Subtle 1px frame border around each panel
    let border = [0.35, 0.37, 0.42, 1.0];
    draw_rect_border(&mut sheet, pad, pad, panel, panel, border);
    draw_rect_border(&mut sheet, pad * 2 + panel, pad, panel, panel, border);
    draw_rect_border(&mut sheet, pad * 3 + panel * 2, pad, panel, panel, border);

    Ok(sheet)
}

/// Generate a 2-row Before vs. After comparison contact sheet:
/// - Top row: Before (Heatmap | 2x2 with seam guides | 3x3 macro tile)
/// - Bottom row: After (Heatmap | 2x2 with seam guides | 3x3 macro tile)
pub fn render_comparison_sheet(
    before: &ImageF32,
    after: &ImageF32,
    axis: TileAxis,
    panel_size: u32,
) -> Result<ImageF32> {
    let top = render_diagnostic_sheet(before, axis, panel_size)?;
    let bot = render_diagnostic_sheet(after, axis, panel_size)?;
    let divider = 6u32;
    let mut out = ImageF32::new(top.width, top.height + bot.height + divider, [0.22, 0.24, 0.28, 1.0])?;
    blit(&mut out, &top, 0, 0);
    blit(&mut out, &bot, 0, top.height + divider);
    Ok(out)
}

fn blit(dst: &mut ImageF32, src: &ImageF32, ox: u32, oy: u32) {
    for y in 0..src.height {
        let dy = oy + y;
        if dy >= dst.height {
            break;
        }
        for x in 0..src.width {
            let dx = ox + x;
            if dx >= dst.width {
                break;
            }
            dst.set(dx, dy, src.get(x, y));
        }
    }
}

fn blend_pixel(dst: &mut ImageF32, x: u32, y: u32, src: [f32; 4]) {
    if x >= dst.width || y >= dst.height {
        return;
    }
    let a = src[3].clamp(0.0, 1.0);
    let bg = dst.get(x, y);
    let out = [
        src[0] * a + bg[0] * (1.0 - a),
        src[1] * a + bg[1] * (1.0 - a),
        src[2] * a + bg[2] * (1.0 - a),
        1.0,
    ];
    dst.set(x, y, out);
}

fn draw_rect_border(dst: &mut ImageF32, x0: u32, y0: u32, w: u32, h: u32, col: [f32; 4]) {
    let x1 = x0 + w - 1;
    let y1 = y0 + h - 1;
    for x in x0..=x1 {
        dst.set(x, y0, col);
        dst.set(x, y1, col);
    }
    for y in y0..=y1 {
        dst.set(x0, y, col);
        dst.set(x1, y, col);
    }
}

/// Directly sample an `nx × ny` periodic tiling of `img` into a `panel × panel` buffer via
/// wrapped UV sampling (with area-averaged multi-tap filtering when downsampling) to avoid
/// allocating giant `nx*W × ny*H` intermediate buffers at 2K/4K.
fn render_tiled_panel(
    img: &ImageF32,
    nx: u32,
    ny: u32,
    panel: u32,
    show_seam_guides: bool,
) -> Result<ImageF32> {
    let nx = nx.clamp(1, 6);
    let ny = ny.clamp(1, 6);
    let mut out = ImageF32::new(panel, panel, [0.0, 0.0, 0.0, 1.0])?;

    let foot_x = (img.width as f32 * nx as f32) / panel as f32;
    let foot_y = (img.height as f32 * ny as f32) / panel as f32;
    let taps_x = (foot_x.ceil() as u32).clamp(1, 4);
    let taps_y = (foot_y.ceil() as u32).clamp(1, 4);
    let inv_taps = 1.0 / (taps_x * taps_y) as f32;
    let scale_x = nx as f32 * img.width as f32 / panel as f32;
    let scale_y = ny as f32 * img.height as f32 / panel as f32;

    for py in 0..panel {
        for px in 0..panel {
            let mut acc = [0.0f32; 4];
            for ty in 0..taps_y {
                let sy_f = (py as f32 + (ty as f32 + 0.5) / taps_y as f32) * scale_y - 0.5;
                let y0 = sy_f.floor() as i64;
                let fy = sy_f - y0 as f32;
                for tx in 0..taps_x {
                    let sx_f = (px as f32 + (tx as f32 + 0.5) / taps_x as f32) * scale_x - 0.5;
                    let x0 = sx_f.floor() as i64;
                    let fx = sx_f - x0 as f32;

                    let p00 = img.get_axis(x0, y0, TileAxis::Both);
                    let p10 = img.get_axis(x0 + 1, y0, TileAxis::Both);
                    let p01 = img.get_axis(x0, y0 + 1, TileAxis::Both);
                    let p11 = img.get_axis(x0 + 1, y0 + 1, TileAxis::Both);
                    for c in 0..4 {
                        let top = p00[c] + (p10[c] - p00[c]) * fx;
                        let bot = p01[c] + (p11[c] - p01[c]) * fx;
                        acc[c] += top + (bot - top) * fy;
                    }
                }
            }
            out.set(
                px,
                py,
                [
                    (acc[0] * inv_taps).clamp(0.0, 1.0),
                    (acc[1] * inv_taps).clamp(0.0, 1.0),
                    (acc[2] * inv_taps).clamp(0.0, 1.0),
                    (acc[3] * inv_taps).clamp(0.0, 1.0),
                ],
            );
        }
    }

    if show_seam_guides {
        let guide_color = [1.0, 0.25, 0.2, 0.85];
        for tx in 1..nx {
            let x = ((tx as f32 / nx as f32) * panel as f32).round() as u32;
            let x = x.min(panel.saturating_sub(1));
            for y in 0..panel {
                if (y / 6) % 2 == 0 {
                    blend_pixel(&mut out, x.saturating_sub(1), y, guide_color);
                    blend_pixel(&mut out, x, y, guide_color);
                }
            }
        }
        for ty in 1..ny {
            let y = ((ty as f32 / ny as f32) * panel as f32).round() as u32;
            let y = y.min(panel.saturating_sub(1));
            for x in 0..panel {
                if (x / 6) % 2 == 0 {
                    blend_pixel(&mut out, x, y.saturating_sub(1), guide_color);
                    blend_pixel(&mut out, x, y, guide_color);
                }
            }
        }
    }

    Ok(out)
}

fn apply_panel_heatmap_overlay(panel: &mut ImageF32, report: &SeamReport) {
    let w = panel.width;
    let h = panel.height;
    let ribbon = (w.min(h) / 36).clamp(3, 12);

    if report.horizontal.active && !report.horizontal.profile.is_empty() {
        let prof_len = report.horizontal.profile.len();
        for y in 0..h {
            let src_y = ((y as usize) * prof_len / (h as usize)).min(prof_len - 1);
            let col = heat_color(report.horizontal.profile[src_y], 0.78);
            for dx in 0..ribbon {
                blend_pixel(panel, dx, y, col);
                blend_pixel(panel, w - 1 - dx, y, col);
            }
        }
    }

    if report.vertical.active && !report.vertical.profile.is_empty() {
        let prof_len = report.vertical.profile.len();
        for x in 0..w {
            let src_x = ((x as usize) * prof_len / (w as usize)).min(prof_len - 1);
            let col = heat_color(report.vertical.profile[src_x], 0.78);
            for dy in 0..ribbon {
                blend_pixel(panel, x, dy, col);
                blend_pixel(panel, x, h - 1 - dy, col);
            }
        }
    }
}

/// Maps normalized seam error `[0..1]` to Green -> Yellow -> Red heatmap color.
fn heat_color(err: f32, alpha: f32) -> [f32; 4] {
    let t = err.clamp(0.0, 1.0);
    if t < 0.5 {
        let k = t * 2.0;
        [0.12 + 0.85 * k, 0.82 + 0.08 * k, 0.22 * (1.0 - k), alpha]
    } else {
        let k = (t - 0.5) * 2.0;
        [0.97, 0.90 * (1.0 - k) + 0.14 * k, 0.10, alpha]
    }
}
