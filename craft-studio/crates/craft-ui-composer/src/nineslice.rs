use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::baker::compute_shadow_pad;
use crate::error::{Result, UiComposerError};
use crate::style_dna::{CornerStyle, OrnamentKind, StyleDNA};

/// Exact 9-slice protected border margins in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NineSliceBorder {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

/// Godot `NinePatchRect` patch margin structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodotPatchMargin {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

const fn default_one() -> f32 {
    1.0
}

/// Engine-ready 9-slice metadata for Unity, Godot, and Unreal Slate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NineSliceMetadata {
    pub source_size: [u32; 2],
    pub border: NineSliceBorder,
    /// Unity `Sprite.border` Vector4 ordering: `[left, bottom, right, top]` in pixels.
    pub unity_border: [u32; 4],
    /// Godot `NinePatchRect` margins: `{ left, top, right, bottom }` in pixels.
    pub godot_patch_margin: GodotPatchMargin,
    /// Unreal Engine `FMargin` pixel ordering: `[left, top, right, bottom]`.
    pub unreal_slate_margin: [u32; 4],
    /// Unreal Engine `FSlateBrush::Margin` UV-normalized `[left/w, top/h, right/w, bottom/h]`.
    pub unreal_slate_margin_uv: [f32; 4],
    /// HiDPI/Retina bake pixel scale multiplier (`1.0` for logical 1× exports, `2.0` for 2× Retina).
    #[serde(default = "default_one")]
    pub scale: f32,
    /// Physical Unity `Sprite.border` `[left, bottom, right, top]` scaled by `scale` (populated when `scale != 1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaled_unity_border: Option<[u32; 4]>,
    /// Physical Godot `NinePatchRect` margins scaled by `scale` (populated when `scale != 1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaled_godot_patch_margin: Option<GodotPatchMargin>,
    /// Physical Unreal `FMargin` `[left, top, right, bottom]` scaled by `scale` (populated when `scale != 1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaled_unreal_slate_margin: Option<[u32; 4]>,
}

/// Derive exact 9-slice border margins strictly from `StyleDNA` geometry, ornament reach,
/// and drop shadow/glow padding so corners NEVER warp during arbitrary engine stretching.
pub fn compute_nine_slice_border(style: &StyleDNA, src_w: u32, src_h: u32) -> NineSliceBorder {
    let sh = compute_shadow_pad(style);
    let g = &style.geometry;
    let l = &style.lighting;

    let frame_depth = g.ink_outline_width + g.outer_border_width + g.inner_inset + g.inner_border_width;
    let bevel_reach = l.bevel_width * 0.75 + g.ink_outline_width;

    let (corner_x, corner_y_top, corner_y_bot) = match g.corner_style {
        CornerStyle::Rounded => (g.corner_radius, g.corner_radius, g.corner_radius),
        CornerStyle::Chamfer => (g.corner_radius, g.corner_radius, g.corner_radius),
        CornerStyle::Notched => (g.corner_radius + 1.0, g.corner_radius + 1.0, g.corner_radius + 1.0),
        CornerStyle::ShieldHex => (g.corner_radius * 1.18, g.corner_radius * 1.15, g.corner_radius * 1.15),
        CornerStyle::Pill => (g.corner_radius.max(12.0), g.corner_radius.max(12.0), g.corner_radius.max(12.0)),
        CornerStyle::GothicArch => (g.corner_radius * 1.60, g.corner_radius * 1.30, g.corner_radius * 0.85),
    };

    let s = g.ornament_size.max(0.0);
    let (orn_x, orn_y) = match g.ornament {
        OrnamentKind::None => (0.0, 0.0),
        OrnamentKind::CornerBrackets => (s * 1.50, s * 1.50),
        OrnamentKind::Rivets => (g.outer_border_width * 0.6 + s * 0.72 + 2.0, g.outer_border_width * 0.6 + s * 0.72 + 2.0),
        OrnamentKind::FiligreeDiamond => {
            let reach = g.outer_border_width * 0.90 + s * 1.56 + 2.0;
            (reach, reach)
        }
        OrnamentKind::TechNotches => {
            // Horizontal rail includes the twin status pips; vertical rail includes the clamp bar.
            let rx = s * 2.95 + 4.0;
            let ry = s * 2.35 + 4.0;
            (rx, ry)
        }
        OrnamentKind::GlowBars => (s * 1.65 + 2.0, g.outer_border_width + s * 1.10 + 6.0),
        OrnamentKind::RuyiClouds => {
            let reach = g.ink_outline_width + g.outer_border_width + s * 2.15 + 4.0;
            (reach, reach)
        }
        OrnamentKind::InkCrossCorners => {
            let reach = g.ink_outline_width + g.outer_border_width + s * 2.05 + 4.0;
            (reach, reach)
        }
        OrnamentKind::EmeraldFiligree => {
            let reach = g.outer_border_width + s * 2.10 + 4.0;
            (reach, reach)
        }
    };

    let safety = 3.0_f32;
    let raw_left = (sh.left + corner_x.max(frame_depth).max(bevel_reach).max(orn_x) + safety).ceil() as u32;
    let raw_right = (sh.right + corner_x.max(frame_depth).max(bevel_reach).max(orn_x) + safety).ceil() as u32;
    let raw_top = (sh.top + corner_y_top.max(frame_depth).max(bevel_reach).max(orn_y) + safety).ceil() as u32;
    let raw_bottom = (sh.bottom + corner_y_bot.max(frame_depth).max(bevel_reach).max(orn_y) + safety).ceil() as u32;

    // Guarantee at least a 6x6 stretchable center patch inside the source image.
    let max_each_x = src_w.saturating_sub(6) / 2;
    let max_each_y = src_h.saturating_sub(6) / 2;

    NineSliceBorder {
        left: raw_left.clamp(2, max_each_x.max(2)),
        right: raw_right.clamp(2, max_each_x.max(2)),
        top: raw_top.clamp(2, max_each_y.max(2)),
        bottom: raw_bottom.clamp(2, max_each_y.max(2)),
    }
}

/// Build full engine-ready `NineSliceMetadata` from `StyleDNA` and source dimensions at `1.0×` scale.
pub fn compute_nine_slice_metadata(style: &StyleDNA, src_w: u32, src_h: u32) -> NineSliceMetadata {
    compute_nine_slice_metadata_scaled(style, src_w, src_h, 1.0)
}

/// Build full engine-ready `NineSliceMetadata` at an explicit HiDPI/Retina `scale` multiplier.
/// Preserves logical 1× `border`, `unity_border`, `godot_patch_margin`, and `unreal_slate_margin`
/// for backward compatibility, while populating `scale` and `scaled_*` physical pixel borders
/// whenever `scale != 1.0`.
pub fn compute_nine_slice_metadata_scaled(
    style: &StyleDNA,
    src_w: u32,
    src_h: u32,
    scale: f32,
) -> NineSliceMetadata {
    let border = compute_nine_slice_border(style, src_w, src_h);
    let wf = src_w.max(1) as f32;
    let hf = src_h.max(1) as f32;
    let s = if scale.is_finite() {
        scale.clamp(0.25, 3.0)
    } else {
        1.0
    };
    let (scaled_unity_border, scaled_godot_patch_margin, scaled_unreal_slate_margin) =
        if (s - 1.0).abs() >= 0.01 {
            let sl = (border.left as f32 * s).round().max(1.0) as u32;
            let sr = (border.right as f32 * s).round().max(1.0) as u32;
            let st = (border.top as f32 * s).round().max(1.0) as u32;
            let sb = (border.bottom as f32 * s).round().max(1.0) as u32;
            (
                Some([sl, sb, sr, st]),
                Some(GodotPatchMargin {
                    left: sl,
                    top: st,
                    right: sr,
                    bottom: sb,
                }),
                Some([sl, st, sr, sb]),
            )
        } else {
            (None, None, None)
        };
    NineSliceMetadata {
        source_size: [src_w, src_h],
        border,
        unity_border: [border.left, border.bottom, border.right, border.top],
        godot_patch_margin: GodotPatchMargin {
            left: border.left,
            top: border.top,
            right: border.right,
            bottom: border.bottom,
        },
        unreal_slate_margin: [border.left, border.top, border.right, border.bottom],
        unreal_slate_margin_uv: [
            border.left as f32 / wf,
            border.top as f32 / hf,
            border.right as f32 / wf,
            border.bottom as f32 / hf,
        ],
        scale: s,
        scaled_unity_border,
        scaled_godot_patch_margin,
        scaled_unreal_slate_margin,
    }
}

/// Stretch a source component PNG into `(target_w, target_h)` using true 9-slice rendering:
/// - All 4 corners are copied **pixel-exact 1:1** (zero distortion, zero resampling blur!).
/// - Top/Bottom edges stretch horizontally with 1-axis bilinear interpolation.
/// - Left/Right edges stretch vertically with 1-axis bilinear interpolation.
/// - Center patch stretches cleanly across 2 axes strictly inside the center slice.
pub fn render_nine_slice(
    src: &RgbaImage,
    border: NineSliceBorder,
    target_w: u32,
    target_h: u32,
) -> Result<RgbaImage> {
    let (sw, sh) = src.dimensions();
    if sw < 4 || sh < 4 || target_w < 4 || target_h < 4 {
        return Err(UiComposerError::InvalidDimensions {
            width: target_w,
            height: target_h,
            reason: "source and target dimensions must be at least 4x4".to_owned(),
        });
    }

    let l = border.left.min(sw.saturating_sub(2) / 2);
    let r = border.right.min(sw.saturating_sub(2) / 2);
    let t = border.top.min(sh.saturating_sub(2) / 2);
    let b = border.bottom.min(sh.saturating_sub(2) / 2);

    // If target is smaller than left+right or top+bottom, shrink corners proportionally so we never panic.
    let (tl, tr) = if target_w < l + r {
        let scale = target_w as f32 / (l + r).max(1) as f32;
        let nl = (l as f32 * scale).floor() as u32;
        let nr = target_w.saturating_sub(nl);
        (nl, nr)
    } else {
        (l, r)
    };
    let (tt, tb) = if target_h < t + b {
        let scale = target_h as f32 / (t + b).max(1) as f32;
        let nt = (t as f32 * scale).floor() as u32;
        let nb = target_h.saturating_sub(nt);
        (nt, nb)
    } else {
        (t, b)
    };

    let src_mid_w = sw.saturating_sub(l + r).max(1);
    let src_mid_h = sh.saturating_sub(t + b).max(1);
    let dst_mid_w = target_w.saturating_sub(tl + tr);
    let dst_mid_h = target_h.saturating_sub(tt + tb);

    let mut out = RgbaImage::new(target_w, target_h);

    for dy in 0..target_h {
        // Determine source Y coordinate (exact integer for top/bottom corners & rails, bilinear inside mid)
        let (sy_exact, sy_f, sy_min, sy_max) = if dy < tt && tt == t {
            (Some(dy), dy as f32, 0, t.saturating_sub(1))
        } else if dy >= target_h - tb && tb == b {
            let offset_from_bottom = target_h - 1 - dy;
            let sy = sh - 1 - offset_from_bottom;
            (Some(sy), sy as f32, sh - b, sh - 1)
        } else if dy < tt {
            let u = (dy as f32 + 0.5) / tt.max(1) as f32 * t as f32 - 0.5;
            (None, u, 0, t.saturating_sub(1))
        } else if dy >= target_h - tb {
            let u = ((dy - (target_h - tb)) as f32 + 0.5) / tb.max(1) as f32 * b as f32 - 0.5;
            (None, (sh - b) as f32 + u, sh - b, sh - 1)
        } else {
            let v = ((dy - tt) as f32 + 0.5) / dst_mid_h.max(1) as f32;
            let sy = t as f32 + v * src_mid_w_or_h(src_mid_h) - 0.5;
            (None, sy, t, (sh - b).saturating_sub(1).max(t))
        };

        for dx in 0..target_w {
            let (sx_exact, sx_f, sx_min, sx_max) = if dx < tl && tl == l {
                (Some(dx), dx as f32, 0, l.saturating_sub(1))
            } else if dx >= target_w - tr && tr == r {
                let offset_from_right = target_w - 1 - dx;
                let sx = sw - 1 - offset_from_right;
                (Some(sx), sx as f32, sw - r, sw - 1)
            } else if dx < tl {
                let u = (dx as f32 + 0.5) / tl.max(1) as f32 * l as f32 - 0.5;
                (None, u, 0, l.saturating_sub(1))
            } else if dx >= target_w - tr {
                let u = ((dx - (target_w - tr)) as f32 + 0.5) / tr.max(1) as f32 * r as f32 - 0.5;
                (None, (sw - r) as f32 + u, sw - r, sw - 1)
            } else {
                let u = ((dx - tl) as f32 + 0.5) / dst_mid_w.max(1) as f32;
                let sx = l as f32 + u * src_mid_w_or_h(src_mid_w) - 0.5;
                (None, sx, l, (sw - r).saturating_sub(1).max(l))
            };

            let px = match (sx_exact, sy_exact) {
                (Some(sx), Some(sy)) => *src.get_pixel(sx, sy),
                (Some(sx), None) => sample_bilinear_clamped(src, sx as f32, sy_f, sx, sx, sy_min, sy_max),
                (None, Some(sy)) => sample_bilinear_clamped(src, sx_f, sy as f32, sx_min, sx_max, sy, sy),
                (None, None) => sample_bilinear_clamped(src, sx_f, sy_f, sx_min, sx_max, sy_min, sy_max),
            };
            out.put_pixel(dx, dy, px);
        }
    }

    Ok(out)
}

#[inline]
fn src_mid_w_or_h(span: u32) -> f32 {
    span.max(1) as f32
}

fn sample_bilinear_clamped(
    img: &RgbaImage,
    x: f32,
    y: f32,
    x_min: u32,
    x_max: u32,
    y_min: u32,
    y_max: u32,
) -> Rgba<u8> {
    let x = x.clamp(x_min as f32, x_max as f32);
    let y = y.clamp(y_min as f32, y_max as f32);
    let x0 = (x.floor() as u32).clamp(x_min, x_max);
    let y0 = (y.floor() as u32).clamp(y_min, y_max);
    let x1 = (x0 + 1).min(x_max);
    let y1 = (y0 + 1).min(y_max);
    let fx = (x - x0 as f32).clamp(0.0, 1.0);
    let fy = (y - y0 as f32).clamp(0.0, 1.0);

    let p00 = img.get_pixel(x0, y0).0;
    let p10 = img.get_pixel(x1, y0).0;
    let p01 = img.get_pixel(x0, y1).0;
    let p11 = img.get_pixel(x1, y1).0;

    // Premultiplied bilinear interpolation prevents dark fringe halos on semi-transparent edges.
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let a00 = f32::from(p00[3]) / 255.0;
    let a10 = f32::from(p10[3]) / 255.0;
    let a01 = f32::from(p01[3]) / 255.0;
    let a11 = f32::from(p11[3]) / 255.0;

    let out_a = (a00 * w00 + a10 * w10 + a01 * w01 + a11 * w11).clamp(0.0, 1.0);
    if out_a <= 1e-5 {
        return Rgba([0, 0, 0, 0]);
    }
    let inv_a = 1.0 / out_a;
    let mut rgba = [0_u8; 4];
    for c in 0..3 {
        let premul = f32::from(p00[c]) * a00 * w00
            + f32::from(p10[c]) * a10 * w10
            + f32::from(p01[c]) * a01 * w01
            + f32::from(p11[c]) * a11 * w11;
        rgba[c] = (premul * inv_a).clamp(0.0, 255.0).round() as u8;
    }
    rgba[3] = (out_a * 255.0).round() as u8;
    Rgba(rgba)
}
