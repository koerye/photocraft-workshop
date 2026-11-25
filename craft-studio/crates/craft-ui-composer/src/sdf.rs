use crate::spec::{BubbleTail, SlotEmblem};
use crate::style_dna::{BevelProfile, CornerStyle, OrnamentKind};

/// Evaluate exact signed distance (negative inside, positive outside) to a centered UI shape
/// with half-extents `(hx, hy)` and corner parameter `radius`.
#[inline]
pub fn sd_ui_shape(
    px: f32,
    py: f32,
    hx: f32,
    hy: f32,
    style: CornerStyle,
    radius: f32,
) -> f32 {
    let hx = hx.max(1.0);
    let hy = hy.max(1.0);
    match style {
        CornerStyle::Rounded => sd_rounded_box(px, py, hx, hy, radius),
        CornerStyle::Pill => sd_rounded_box(px, py, hx, hy, hx.min(hy)),
        CornerStyle::Chamfer => sd_chamfer_box(px, py, hx, hy, radius),
        CornerStyle::Notched => sd_notched_box(px, py, hx, hy, radius),
        CornerStyle::ShieldHex => sd_shield_hex(px, py, hx, hy, radius),
        CornerStyle::GothicArch => sd_gothic_arch(px, py, hx, hy, radius),
    }
}

/// Exact signed distance to a rounded rectangle.
#[inline]
pub fn sd_rounded_box(px: f32, py: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let r = r.clamp(0.0, hx.min(hy));
    let qx = px.abs() - (hx - r);
    let qy = py.abs() - (hy - r);
    let out = qx.max(0.0).hypot(qy.max(0.0));
    let inside = qx.max(qy).min(0.0);
    out + inside - r
}

/// Exact signed distance to an octagon-chamfered box (45-degree corner bevels).
pub fn sd_chamfer_box(px: f32, py: f32, hx: f32, hy: f32, chamfer: f32) -> f32 {
    let c = chamfer.clamp(0.0, hx.min(hy) * 0.48);
    if c <= 0.25 {
        return sd_rounded_box(px, py, hx, hy, 0.0);
    }
    let ax = px.abs();
    let ay = py.abs();
    // Inside test: inside box AND inside diagonal plane ax + ay <= hx + hy - c.
    let inside = ax <= hx && ay <= hy && (ax + ay) <= (hx + hy - c);
    let d_top = sd_segment(ax, ay, 0.0, hy, hx - c, hy);
    let d_diag = sd_segment(ax, ay, hx - c, hy, hx, hy - c);
    let d_right = sd_segment(ax, ay, hx, hy - c, hx, 0.0);
    let d = d_top.min(d_diag).min(d_right);
    if inside { -d } else { d }
}

/// Exact signed distance to a stepped inward-notched tactical frame.
pub fn sd_notched_box(px: f32, py: f32, hx: f32, hy: f32, notch: f32) -> f32 {
    let n = notch.clamp(0.0, hx.min(hy) * 0.36);
    if n <= 0.5 {
        return sd_rounded_box(px, py, hx, hy, 0.0);
    }
    let ax = px.abs();
    let ay = py.abs();
    let in_outer = ax <= hx && ay <= hy;
    let in_cutout = ax > (hx - n) && ay > (hy - n);
    let inside = in_outer && !in_cutout;

    let d1 = sd_segment(ax, ay, 0.0, hy, hx - n, hy);
    let d2 = sd_segment(ax, ay, hx - n, hy, hx - n, hy - n);
    let d3 = sd_segment(ax, ay, hx - n, hy - n, hx, hy - n);
    let d4 = sd_segment(ax, ay, hx, hy - n, hx, 0.0);
    let d = d1.min(d2).min(d3).min(d4);
    // Tiny 1px micro-rounding keeps bevel normals clean at inner notch corners.
    (if inside { -d } else { d }) - 0.4
}

#[inline]
fn safe_clamp(v: f32, lo: f32, hi: f32) -> f32 {
    let hi = hi.max(0.0);
    let lo = lo.min(hi);
    v.clamp(lo, hi)
}

/// Exact signed distance to a faceted hexagonal shield silhouette.
pub fn sd_shield_hex(px: f32, py: f32, hx: f32, hy: f32, corner: f32) -> f32 {
    let ax = px.abs();
    let ay = py.abs();
    let cx = safe_clamp(corner * 1.15, 2.0, hx * 0.42);
    let nose_y = safe_clamp(hy * 0.24, 1.0, hy * 0.35);
    // First-quadrant vertices: (0, hy) -> (hx - cx, hy) -> (hx, nose_y) -> (hx, 0)
    // Line from (hx - cx, hy) to (hx, nose_y):
    let dx = cx;
    let dy = nose_y - hy; // negative
    // Outward normal for clockwise traversal in (+x, +y): (-dy, dx) = (hy - nose_y, cx)
    let side_val = (ax - (hx - cx)) * (hy - nose_y) + (ay - hy) * dx;
    let _ = dy;
    let inside = ax <= hx && ay <= hy && side_val <= 0.0;

    let d1 = sd_segment(ax, ay, 0.0, hy, hx - cx, hy);
    let d2 = sd_segment(ax, ay, hx - cx, hy, hx, nose_y);
    let d3 = sd_segment(ax, ay, hx, nose_y, hx, 0.0);
    let d = d1.min(d2).min(d3);
    if inside { -d } else { d }
}

/// Signed distance to a Gothic fantasy arch silhouette (ogive shouldered top + softly rounded base).
///
/// For narrow elements (`hx <= radius * 1.8`), forms a classic pointed gothic arch across the top.
/// For wide panels (`hx > radius * 1.8`), keeps the flat central top rail invariant so 9-slice
/// horizontal stretching stays completely distortion-free!
pub fn sd_gothic_arch(px: f32, py: f32, hx: f32, hy: f32, radius: f32) -> f32 {
    let r_top = safe_clamp(radius * 1.25, 2.0, hx.min(hy) * 0.48);
    let r_bot = safe_clamp(radius * 0.65, 1.0, hx.min(hy) * 0.35);
    let ax = px.abs();

    if py >= 0.0 {
        // Bottom half: sculpted subtly rounded corners with slight gothic taper.
        let qx = ax - (hx - r_bot);
        let qy = py - (hy - r_bot);
        let out = qx.max(0.0).hypot(qy.max(0.0));
        let inside = qx.max(qy).min(0.0);
        out + inside - r_bot
    } else {
        // Top half: ogive angled shoulder (two-stage gothic bevel) converging cleanly to top rail.
        let ay = -py; // distance upward from center [0..hy]
        let shoulder_x = (hx - r_top * 0.42).max(0.0);
        let shoulder_y = (hy - r_top * 0.48).max(0.0);
        let crown_x = (hx - r_top * 1.25).max(0.0);
        // Polygon in (+x, +up) quadrant:
        // (0, hy) -> (crown_x, hy) -> (shoulder_x, shoulder_y) -> (hx, hy - r_top) -> (hx, 0)
        let e1_out = (ax - crown_x) * (hy - shoulder_y) + (ay - hy) * (shoulder_x - crown_x);
        let e2_out = (ax - shoulder_x) * (shoulder_y - (hy - r_top))
            + (ay - shoulder_y) * (hx - shoulder_x);
        let inside = ax <= hx && ay <= hy && e1_out <= 0.0 && e2_out <= 0.0;

        let d0 = sd_segment(ax, ay, 0.0, hy, crown_x, hy);
        let d1 = sd_segment(ax, ay, crown_x, hy, shoulder_x, shoulder_y);
        let d2 = sd_segment(ax, ay, shoulder_x, shoulder_y, hx, hy - r_top);
        let d3 = sd_segment(ax, ay, hx, hy - r_top, hx, 0.0);
        let d = d0.min(d1).min(d2).min(d3);
        (if inside { -d } else { d }) - 0.8
    }
}

/// Evaluate exact Euclidean distance from point `(px, py)` to segment `(ax, ay)-(bx, by)`.
#[inline]
pub fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 1e-8 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (pax - bax * h).hypot(pay - bay * h)
}

/// Signed distance to a diamond (L1 rhombus) centered at `(0, 0)` with half-axes `(rx, ry)`.
#[inline]
pub fn sd_diamond(px: f32, py: f32, rx: f32, ry: f32) -> f32 {
    let rx = rx.max(0.5);
    let ry = ry.max(0.5);
    let ax = px.abs();
    let ay = py.abs();
    let inside = (ax / rx + ay / ry) <= 1.0;
    let d = sd_segment(ax, ay, 0.0, ry, rx, 0.0);
    if inside { -d } else { d }
}

/// Evaluate normalized heightfield `[0.0, 1.0]` for a bevel profile given inward distance
/// `d_in = (-sd).max(0.0)` and `bevel_width`, plus total interior width `max_span`.
#[inline]
pub fn eval_bevel_height(
    d_in: f32,
    bevel_width: f32,
    outer_border_width: f32,
    inner_inset: f32,
    profile: BevelProfile,
    is_recessed: bool,
) -> f32 {
    let bw = bevel_width.max(1.0);
    let t = (d_in / bw).clamp(0.0, 1.0);

    let effective_profile = if is_recessed {
        BevelProfile::Recessed
    } else {
        profile
    };

    // Frame ridge + inner architectural groove separating metallic frame from inner slate.
    let groove_center = outer_border_width + inner_inset * 0.55;
    let groove_half = (inner_inset * 0.42).clamp(1.0, 3.5);
    let groove = if outer_border_width > 1.0 && inner_inset > 0.5 {
        let g = ((d_in - groove_center).abs() / groove_half).clamp(0.0, 1.0);
        // Smooth dip at the seam between frame and interior body
        -(1.0 - g * g * (3.0 - 2.0 * g)) * 0.34
    } else {
        0.0
    };

    let base = match effective_profile {
        BevelProfile::Round => {
            let inv = 1.0 - t;
            (1.0 - inv * inv).max(0.0).sqrt()
        }
        BevelProfile::Chisel => {
            // Sharp metallic ridge peaking at the frame spine, sloping crisply on both sides!
            let ridge_pos = safe_clamp(outer_border_width * 0.52, 1.5, bw).max(0.25);
            if d_in <= ridge_pos {
                (d_in / ridge_pos).clamp(0.0, 1.0)
            } else if d_in <= outer_border_width + inner_inset {
                let fall = ((d_in - ridge_pos) / (outer_border_width + inner_inset - ridge_pos).max(1.0))
                    .clamp(0.0, 1.0);
                1.0 - fall * 0.38
            } else {
                0.62
            }
        }
        BevelProfile::Stepped => {
            if t < 0.38 {
                let s = (t / 0.38).clamp(0.0, 1.0);
                0.55 * s
            } else if t < 0.62 {
                0.55
            } else {
                let s = ((t - 0.62) / 0.38).clamp(0.0, 1.0);
                0.55 + 0.45 * s
            }
        }
        BevelProfile::Pillow => {
            // Smooth plump raised dome
            let smooth = t * t * (3.0 - 2.0 * t);
            let dome = (1.0 - (1.0 - t).powi(2)).max(0.0).sqrt();
            0.5 * smooth + 0.5 * dome
        }
        BevelProfile::Recessed => {
            // Slopes DOWNWARD from rim into deep sunken cavity
            let inv = 1.0 - t;
            0.85 * inv * inv
        }
    };

    (base + groove).clamp(-0.2, 1.15)
}

/// Evaluation output for procedural architectural ornaments at a single pixel.
#[derive(Debug, Clone, Copy, Default)]
pub struct OrnamentSample {
    /// Metallic / sculpted ornament coverage `[0, 1]`.
    pub metal_alpha: f32,
    /// Height contribution of the sculpted ornament `[0, 1]`.
    pub height: f32,
    /// Accent / emissive gem / neon energy mask `[0, 1]`.
    pub glow_alpha: f32,
    /// Subtle dark engraved socket / shadow rim around ornament `[0, 1]`.
    pub socket_ao: f32,
}

/// Evaluate architectural ornaments around a rectangle `(hx, hy)`.
///
/// When `nine_slice_safe == true`, center-edge medallions are suppressed so all ornaments remain
/// strictly inside the 4 corner safe zones (plus horizontally/vertically invariant edge rails for
/// `GlowBars`), ensuring 100% distortion-free 9-slice stretching!
#[allow(clippy::too_many_arguments)]
pub fn eval_ornament(
    px: f32,
    py: f32,
    hx: f32,
    hy: f32,
    kind: OrnamentKind,
    size: f32,
    border_width: f32,
    nine_slice_safe: bool,
) -> OrnamentSample {
    if kind == OrnamentKind::None || size <= 0.5 {
        return OrnamentSample::default();
    }

    let ax = px.abs();
    let ay = py.abs();
    let s = safe_clamp(size, 4.0, hx.min(hy) * 0.45).max(0.5);
    let bw = border_width.max(1.0);

    match kind {
        OrnamentKind::None => OrnamentSample::default(),
        OrnamentKind::CornerBrackets => {
            // Sculpted L-shaped metallic armor corner clasps hugging the outer rim.
            let arm_len = s * 1.45;
            let thick = safe_clamp(bw * 0.72, 2.5, s * 0.45).max(0.5);
            let ox = hx - arm_len * 0.5;
            let oy = hy - thick * 0.5;
            let d_h = sd_rounded_box(ax - ox, ay - oy, arm_len * 0.5, thick * 0.5, 1.2);
            let d_v = sd_rounded_box(
                ax - (hx - thick * 0.5),
                ay - (hy - arm_len * 0.5),
                thick * 0.5,
                arm_len * 0.5,
                1.2,
            );
            let d = d_h.min(d_v);
            let alpha = coverage(d);
            let height = ((-d / (thick * 0.55)).clamp(0.0, 1.0)).sqrt();
            // Inner glowing corner stud
            let stud_d = ((ax - (hx - thick * 0.75)).hypot(ay - (hy - thick * 0.75))) - (thick * 0.28);
            let glow = coverage(stud_d);
            let socket = ((1.0 - (d.max(0.0) / 3.0)).clamp(0.0, 1.0)) * (1.0 - alpha) * 0.45;
            OrnamentSample {
                metal_alpha: alpha,
                height,
                glow_alpha: glow * 0.85,
                socket_ao: socket,
            }
        }
        OrnamentKind::Rivets => {
            let inset = (bw * 0.58 + s * 0.35).min(hx * 0.32).min(hy * 0.32);
            let r = (s * 0.28).clamp(2.2, 6.0);
            let rx = hx - inset;
            let ry = hy - inset;
            let d = (ax - rx).hypot(ay - ry) - r;
            let alpha = coverage(d);
            let dome = if d < 0.0 {
                let nr = ((d + r) / r).clamp(0.0, 1.0);
                (1.0 - nr * nr).max(0.0).sqrt()
            } else {
                0.0
            };
            let socket = (1.0 - ((d - 0.3).abs() / 2.2).clamp(0.0, 1.0)) * 0.65;
            OrnamentSample {
                metal_alpha: alpha,
                height: dome,
                glow_alpha: 0.0,
                socket_ao: socket * (1.0 - alpha * 0.8),
            }
        }
        OrnamentKind::FiligreeDiamond => {
            // Corner sculpted fantasy filigree diamond medallions seated cleanly on the frame miter
            // + optional top/bottom center crest medallion!
            let corner_inset = (bw * 0.88 + s * 0.44).min(hx * 0.35).min(hy * 0.35);
            let cx = hx - corner_inset;
            let cy = hy - corner_inset;
            let d_outer = sd_diamond(ax - cx, ay - cy, s * 0.56, s * 0.56);
            let d_gem = sd_diamond(ax - cx, ay - cy, s * 0.24, s * 0.24);

            // Ornamental stepped filigree wings extending cleanly along both corner rails
            let wing_h = sd_diamond(ax - (cx - s * 0.68), ay - cy, s * 0.34, s * 0.15);
            let wing_v = sd_diamond(ax - cx, ay - (cy - s * 0.68), s * 0.15, s * 0.34);

            let mut d_metal = d_outer.min(wing_h).min(wing_v);
            let mut d_glow = d_gem;

            // Top & bottom center crest medallion when NOT constrained to 9-slice stretching.
            if !nine_slice_safe && hx > s * 3.5 {
                let crest_y = hy - bw * 0.52;
                let d_crest = sd_diamond(ax, ay - crest_y, s * 0.85, s * 0.42);
                let d_crest_gem = sd_diamond(ax, ay - crest_y, s * 0.34, s * 0.19);
                d_metal = d_metal.min(d_crest);
                d_glow = d_glow.min(d_crest_gem);
            }

            let alpha = coverage(d_metal);
            let height = ((-d_metal / (s * 0.35)).clamp(0.0, 1.0)).powf(0.65);
            let glow = coverage(d_glow);
            let socket = (1.0 - (d_metal.max(0.0) / 3.2).clamp(0.0, 1.0)) * (1.0 - alpha) * 0.55;
            OrnamentSample {
                metal_alpha: alpha,
                height,
                glow_alpha: glow,
                socket_ao: socket,
            }
        }
        OrnamentKind::TechNotches => {
            // Sci-fi chamfered armor corner bars + neon status ticks along chamfered shoulders.
            let c_off = (s * 0.75).min(hx * 0.35).min(hy * 0.35);
            // Diagonal glowing energy strip running parallel to the chamfer cut
            let diag_d = sd_segment(
                ax,
                ay,
                hx - c_off - s * 0.35,
                hy - bw * 0.42,
                hx - bw * 0.42,
                hy - c_off - s * 0.35,
            ) - 1.5;
            // Precision metallic corner clamp around the chamfer
            let clamp_h = sd_rounded_box(
                ax - (hx - c_off - s * 0.95),
                ay - (hy - bw * 0.45),
                s * 0.55,
                (bw * 0.38).max(1.8),
                0.8,
            );
            let clamp_v = sd_rounded_box(
                ax - (hx - bw * 0.45),
                ay - (hy - c_off - s * 0.95),
                (bw * 0.38).max(1.8),
                s * 0.55,
                0.8,
            );
            // Twin micro status pips next to the horizontal clamp
            let pip1 = sd_rounded_box(
                ax - (hx - c_off - s * 1.72),
                ay - (hy - bw * 0.45),
                2.0,
                1.4,
                0.5,
            );
            let pip2 = sd_rounded_box(
                ax - (hx - c_off - s * 2.12),
                ay - (hy - bw * 0.45),
                2.0,
                1.4,
                0.5,
            );

            let d_metal = clamp_h.min(clamp_v);
            let d_glow = diag_d.min(pip1).min(pip2);
            let alpha = coverage(d_metal);
            let glow = coverage(d_glow);
            // Soft neon bloom halo around tech notches
            let bloom = (1.0 - (d_glow.max(0.0) / 5.5).clamp(0.0, 1.0)).powi(2) * 0.55;
            OrnamentSample {
                metal_alpha: alpha,
                height: ((-d_metal / 3.0).clamp(0.0, 1.0)).sqrt(),
                glow_alpha: glow.max(bloom),
                socket_ao: (1.0 - (d_metal.max(0.0) / 2.5).clamp(0.0, 1.0)) * (1.0 - alpha) * 0.4,
            }
        }
        OrnamentKind::GlowBars => {
            // Luminous pearl/neon energy rails inset symmetrically inside top & bottom edges.
            // Uniform across the horizontal center so 9-slice horizontal stretch stays razor clean!
            let inset_y = hy - (bw + 4.8);
            let span_x = (hx - s * 1.55).max(4.0);
            let d_bar = sd_segment(ax, ay, 0.0, inset_y, span_x, inset_y) - 1.2;
            // Delicate pearl corner dots
            let dot_x = (hx - s * 0.95).max(2.0);
            let dot_y = (hy - s * 0.95).max(2.0);
            let d_dot = (ax - dot_x).hypot(ay - dot_y) - 2.0;
            let d = d_bar.min(d_dot);
            let core = coverage(d);
            let halo = (1.0 - (d.max(0.0) / 6.5).clamp(0.0, 1.0)).powi(2) * 0.5;
            OrnamentSample {
                metal_alpha: 0.0,
                height: core * 0.35,
                glow_alpha: core.max(halo),
                socket_ao: 0.0,
            }
        }
        OrnamentKind::RuyiClouds => {
            // Chinese antique Ruyi cloud-scroll corner clasps + pearl curl finials!
            // Strictly confined inside the 4 corner safe zones when `nine_slice_safe == true`.
            let inset = (bw + 2.4).min(hx * 0.30).min(hy * 0.30);
            let cx = hx - inset - s * 0.56;
            let cy = hy - inset - s * 0.56;

            // Graceful curved outer corner clasp hugging the inner corner arc
            let arm_len = s * 1.38;
            let arm_t = (s * 0.24).clamp(1.8, 3.6);
            let d_arm_h = sd_rounded_box(
                ax - (hx - inset - arm_len * 0.5),
                ay - (hy - inset - arm_t * 0.5),
                arm_len * 0.5,
                arm_t * 0.5,
                arm_t * 0.45,
            );
            let d_arm_v = sd_rounded_box(
                ax - (hx - inset - arm_t * 0.5),
                ay - (hy - inset - arm_len * 0.5),
                arm_t * 0.5,
                arm_len * 0.5,
                arm_t * 0.45,
            );

            // Ruyi cloud-head trefoil scroll tucked gracefully inside the corner miter
            let r_main = (s * 0.38).clamp(2.6, 7.0);
            let r_lobe = (s * 0.24).clamp(1.8, 4.6);
            let d_curl_main = (ax - cx).hypot(ay - cy) - r_main;
            let d_lobe_h = (ax - (cx - r_main * 1.05)).hypot(ay - (cy + r_main * 0.26)) - r_lobe;
            let d_lobe_v = (ax - (cx + r_main * 0.26)).hypot(ay - (cy - r_main * 1.05)) - r_lobe;
            // Small trailing auspicious pearl along each bracket tip
            let d_bead_h = (ax - (hx - inset - arm_len - s * 0.24)).hypot(ay - (hy - inset - arm_t * 0.6)) - (arm_t * 0.55);
            let d_bead_v = (ax - (hx - inset - arm_t * 0.6)).hypot(ay - (hy - inset - arm_len - s * 0.24)) - (arm_t * 0.55);

            // Inner glowing jade-gold eye in the Ruyi center scroll
            let d_pearl = (ax - cx).hypot(ay - cy) - (r_main * 0.44);

            let mut d_metal = d_arm_h
                .min(d_arm_v)
                .min(d_curl_main)
                .min(d_lobe_h)
                .min(d_lobe_v)
                .min(d_bead_h)
                .min(d_bead_v);
            let mut d_glow = d_pearl;

            // Optional top/bottom auspicious cloud crest medallion on non-9-slice main dialog panels
            if !nine_slice_safe && hx > s * 4.2 {
                let crest_y = hy - (bw * 0.72 + 1.5);
                let c_main = (ax * 0.85).hypot(ay - crest_y) - s * 0.44;
                let c_side = ((ax - s * 0.58) * 0.92).hypot(ay - (crest_y - s * 0.06)) - s * 0.30;
                let c_tail = sd_rounded_box(ax, ay - (crest_y - s * 0.08), s * 1.18, s * 0.14, s * 0.12);
                let c_gem = (ax * 0.90).hypot(ay - crest_y) - s * 0.20;
                d_metal = d_metal.min(c_main).min(c_side).min(c_tail);
                d_glow = d_glow.min(c_gem);
            }

            let alpha = coverage(d_metal);
            let height = ((-d_metal / (s * 0.36)).clamp(0.0, 1.0)).sqrt();
            let glow = coverage(d_glow);
            // Crisp dark-ink socket contour (1.4px band right outside the Ruyi silhouette)
            let socket = (1.0 - (d_metal.max(0.0) / 1.8).clamp(0.0, 1.0)) * (1.0 - alpha) * 0.92;
            OrnamentSample {
                metal_alpha: alpha,
                height,
                glow_alpha: glow,
                socket_ao: socket,
            }
        }
        OrnamentKind::InkCrossCorners => {
            // Chinese Wuxia ink-wash extended corner brackets (`井`字出头墨框 + 回纹内折)
            // Kept strictly inside corner safe zones so 9-slice stretching stays 100% pixel-exact.
            let inset = (bw * 0.55 + 1.8).min(hx * 0.28).min(hy * 0.28);
            let t = safe_clamp(s * 0.20, 1.4, 2.8);
            let arm = safe_clamp(s * 1.65, 8.0, hx.min(hy) * 0.36);
            // Outer L-corner bold ink bars
            let d_h = sd_rounded_box(
                ax - (hx - inset - arm * 0.5),
                ay - (hy - inset),
                arm * 0.5,
                t * 0.5,
                t * 0.35,
            );
            let d_v = sd_rounded_box(
                ax - (hx - inset),
                ay - (hy - inset - arm * 0.5),
                t * 0.5,
                arm * 0.5,
                t * 0.35,
            );
            // Inner stepped Chinese fretwork (回纹) tiny square hook
            let hook_off = inset + s * 0.62;
            let hook_sz = safe_clamp(s * 0.42, 3.0, 7.5);
            let d_hook_outer = sd_rounded_box(
                ax - (hx - hook_off),
                ay - (hy - hook_off),
                hook_sz * 0.5,
                hook_sz * 0.5,
                0.6,
            );
            let d_hook = d_hook_outer.abs() - 0.85;
            // Tiny vermilion seal dot tucked inside corner intersection
            let d_dot = (ax - (hx - inset)).hypot(ay - (hy - inset)) - (t * 0.85);
            let d_ink = d_h.min(d_v).min(d_hook);
            let alpha = coverage(d_ink);
            let glow = coverage(d_dot);
            OrnamentSample {
                metal_alpha: alpha,
                height: ((-d_ink / 2.2).clamp(0.0, 1.0)).sqrt() * 0.55,
                glow_alpha: glow,
                socket_ao: 0.0,
            }
        }
        OrnamentKind::EmeraldFiligree => {
            // Sculpted vintage verdigris-emerald & antique-gold corner scroll filigree (`110240.png` style)
            let inset = (bw + 1.8).min(hx * 0.30).min(hy * 0.30);
            let cx = hx - inset - s * 0.52;
            let cy = hy - inset - s * 0.52;
            let arm_len = safe_clamp(s * 1.55, 7.0, hx.min(hy) * 0.38);
            let arm_t = safe_clamp(s * 0.22, 1.6, 3.2);
            // Sweeping corner L-bracket with flared filigree ends
            let d_ah = sd_rounded_box(
                ax - (hx - inset - arm_len * 0.5),
                ay - (hy - inset - arm_t * 0.45),
                arm_len * 0.5,
                arm_t * 0.5,
                arm_t * 0.48,
            );
            let d_av = sd_rounded_box(
                ax - (hx - inset - arm_t * 0.45),
                ay - (hy - inset - arm_len * 0.5),
                arm_t * 0.5,
                arm_len * 0.5,
                arm_t * 0.48,
            );
            // Ornate diamond medallion + flanking double volute curls
            let r_dia = safe_clamp(s * 0.46, 3.0, 8.5);
            let d_dia = sd_diamond(ax - cx, ay - cy, r_dia, r_dia);
            let r_curl = safe_clamp(s * 0.24, 1.8, 4.4);
            let d_c1 = (ax - (cx - r_dia * 0.92)).hypot(ay - (cy + r_dia * 0.16)) - r_curl;
            let d_c2 = (ax - (cx + r_dia * 0.16)).hypot(ay - (cy - r_dia * 0.92)) - r_curl;
            // Faceted emerald jewel inset in the diamond heart
            let d_gem = sd_diamond(ax - cx, ay - cy, r_dia * 0.46, r_dia * 0.46);

            let d_metal = d_ah.min(d_av).min(d_dia).min(d_c1).min(d_c2);
            let alpha = coverage(d_metal);
            let height = ((-d_metal / (s * 0.34).max(1.0)).clamp(0.0, 1.0)).sqrt();
            let glow = coverage(d_gem);
            let socket = (1.0 - (d_metal.max(0.0) / 2.2).clamp(0.0, 1.0)) * (1.0 - alpha) * 0.72;
            OrnamentSample {
                metal_alpha: alpha,
                height,
                glow_alpha: glow,
                socket_ao: socket,
            }
        }
    }
}

/// Evaluate SDF for procedural vector item emblems inside `IconSlot`s.
/// Coordinates `(nx, ny)` are normalized in `[-1.0, 1.0]`.
/// Returns `(primary_mask, accent_highlight_mask)` in `[0.0, 1.0]`.
pub fn eval_slot_emblem(nx: f32, ny: f32, emblem: SlotEmblem) -> (f32, f32) {
    match emblem {
        SlotEmblem::None => (0.0, 0.0),
        SlotEmblem::Sword => {
            // Diagonal fantasy blade from bottom-left (-0.65, 0.65) to top-right (0.68, -0.68)
            let c = std::f32::consts::FRAC_1_SQRT_2;
            let u = (nx - ny) * c; // along blade (+ = tip)
            let v = (nx + ny) * c; // perpendicular to blade
            // Tapered blade from u = -0.22 to +0.82
            let t = ((u + 0.22) / 1.04).clamp(0.0, 1.0);
            let half_w = if u > 0.58 {
                ((0.82 - u) / 0.24).clamp(0.0, 1.0) * 0.14
            } else {
                0.15 - t * 0.02
            };
            let d_blade = if (-0.22..=0.82).contains(&u) {
                v.abs() - half_w
            } else {
                ((u - u.clamp(-0.22, 0.82)).hypot(v)) - 0.02
            };
            // Crossguard at u = -0.24
            let d_guard = sd_rounded_box(u + 0.24, v, 0.065, 0.34, 0.03);
            // Grip & pommel
            let d_grip = sd_rounded_box(u + 0.48, v, 0.20, 0.055, 0.02);
            let d_pommel = (u + 0.70).hypot(v) - 0.095;
            let d_all = d_blade.min(d_guard).min(d_grip).min(d_pommel);
            // Fuller highlight ridge down the blade center
            let d_fuller = if (-0.12..=0.64).contains(&u) {
                v.abs() - 0.032
            } else {
                1.0
            };
            (emblem_cov(d_all), emblem_cov(d_fuller.min(d_pommel + 0.03)))
        }
        SlotEmblem::Shield => {
            // Heraldic kite shield
            let ax = nx.abs();
            let top_y = -0.66;
            let shoulder_y = 0.05;
            let tip_y = 0.76;
            let w_top = 0.58;
            let in_box = ny >= top_y && ny <= tip_y;
            let edge_x = if ny <= shoulder_y {
                w_top
            } else {
                let t = ((ny - shoulder_y) / (tip_y - shoulder_y)).clamp(0.0, 1.0);
                w_top * (1.0 - t * t)
            };
            let inside = in_box && ax <= edge_x;
            let d_top = sd_segment(ax, ny, 0.0, top_y, w_top, top_y);
            let d_side = sd_segment(ax, ny, w_top, top_y, w_top, shoulder_y);
            let d_taper = sd_segment(ax, ny, w_top, shoulder_y, 0.0, tip_y);
            let d_raw = d_top.min(d_side).min(d_taper);
            let d = if inside { -d_raw } else { d_raw };
            // Inner embossed emblem cross / crest
            let d_cross_v = sd_rounded_box(nx, ny - 0.02, 0.075, 0.40, 0.02);
            let d_cross_h = sd_rounded_box(nx, ny + 0.14, 0.30, 0.075, 0.02);
            let d_boss = nx.hypot(ny + 0.14) - 0.15;
            let accent = emblem_cov(d_cross_v.min(d_cross_h).min(d_boss)) * emblem_cov(d + 0.10);
            (emblem_cov(d), accent)
        }
        SlotEmblem::Crystal => {
            // Faceted hexagonal mana/soul crystal with inner radiant facet
            let d_outer = sd_diamond(nx, ny, 0.46, 0.76);
            let d_side_l = sd_diamond(nx + 0.28, ny - 0.08, 0.22, 0.46);
            let d_side_r = sd_diamond(nx - 0.28, ny - 0.08, 0.22, 0.46);
            let d_inner = sd_diamond(nx - 0.05, ny + 0.06, 0.20, 0.42);
            (
                emblem_cov(d_outer.min(d_side_l).min(d_side_r)),
                emblem_cov(d_inner),
            )
        }
        SlotEmblem::Potion => {
            // Alchemical round flask with neck, lip, and glowing liquid level
            let d_bulb = nx.hypot(ny - 0.18) - 0.48;
            let d_neck = sd_rounded_box(nx, ny + 0.42, 0.14, 0.24, 0.03);
            let d_lip = sd_rounded_box(nx, ny + 0.64, 0.22, 0.065, 0.03);
            let d_flask = d_bulb.min(d_neck).min(d_lip);
            let d_liquid = d_bulb.max(0.06 - ny);
            let d_bubble = (nx + 0.12).hypot(ny - 0.24) - 0.09;
            (
                emblem_cov(d_flask),
                (emblem_cov(d_liquid + 0.06) * 0.85).max(emblem_cov(d_bubble)),
            )
        }
        SlotEmblem::Core => {
            // Sci-fi mecha reactor core: outer segmented ring + inner radiant hex/circle
            let r = nx.hypot(ny);
            let d_ring = (r - 0.56).abs() - 0.11;
            let d_inner = r - 0.26;
            let d_spoke_h = sd_rounded_box(nx, ny, 0.72, 0.06, 0.02);
            let d_spoke_v = sd_rounded_box(nx, ny, 0.06, 0.72, 0.02);
            let d_outer = d_ring.min(d_spoke_h.max(r - 0.72)).min(d_spoke_v.max(r - 0.72));
            (emblem_cov(d_outer.min(d_inner)), emblem_cov(d_inner))
        }
        SlotEmblem::Star | SlotEmblem::Auto => {
            // 4-point celestial RPG star with nested core diamond
            let ax = nx.abs();
            let ay = ny.abs();
            let d_v = sd_diamond(ax, ay, 0.24, 0.74);
            let d_h = sd_diamond(ax, ay, 0.74, 0.24);
            let d_diag = sd_diamond((nx + ny) * 0.707, (nx - ny) * 0.707, 0.34, 0.34);
            let d_all = d_v.min(d_h).min(d_diag);
            let d_core = sd_diamond(ax, ay, 0.22, 0.22);
            (emblem_cov(d_all), emblem_cov(d_core))
        }
        SlotEmblem::ElixirGourd => {
            // Plump Q-version Chinese Xianxia jade gourd (宝葫芦 / 聚灵丹) with ribbon tie & cork!
            let d_lower = (nx * 0.96).hypot(ny - 0.24) - 0.44;
            let d_upper = (nx * 1.06).hypot(ny + 0.28) - 0.29;
            // Smooth union of lower & upper gourd bulbs
            let k = 0.14_f32;
            let h = (0.5 + 0.5 * (d_upper - d_lower) / k).clamp(0.0, 1.0);
            let d_gourd = d_upper * (1.0 - h) + d_lower * h - k * h * (1.0 - h);
            let d_neck = sd_rounded_box(nx, ny + 0.58, 0.12, 0.12, 0.04);
            let d_cork = sd_rounded_box(nx, ny + 0.69, 0.17, 0.06, 0.03);
            // Cute ribbon bow tied at gourd waist (ny = -0.04)
            let d_belt = sd_rounded_box(nx, ny + 0.04, 0.26, 0.065, 0.03);
            let d_tail_l = sd_segment(nx, ny, -0.22, -0.02, -0.44, 0.14) - 0.05;
            let d_tail_r = sd_segment(nx, ny, 0.22, -0.02, 0.44, 0.14) - 0.05;
            let d_all = d_gourd.min(d_neck).min(d_cork).min(d_belt).min(d_tail_l).min(d_tail_r);

            // Accent: waist silk ribbon + specular elixir highlight pearl
            let d_spec = (nx + 0.16).hypot(ny - 0.16) - 0.11;
            let d_ribbon = d_belt.min(d_tail_l).min(d_tail_r);
            (emblem_cov(d_all), emblem_cov(d_ribbon.min(d_spec)))
        }
        SlotEmblem::JadeSword => {
            // Crisp Q-version Chinese Jian flying sword (青莲剑) with slender tapered blade,
            // upturned lotus-wing crossguard, wrapped hilt, jade pommel ring & flowing tassel!
            let c = std::f32::consts::FRAC_1_SQRT_2;
            let u = (nx - ny) * c; // along sword (+ = tip)
            let v = (nx + ny) * c; // perpendicular
            // Sleek double-edged tapered jade blade from u = -0.18 to +0.86
            let half_w = if u > 0.56 {
                ((0.86 - u) / 0.30).clamp(0.0, 1.0) * 0.115
            } else {
                0.118 - ((u + 0.18) * 0.010).max(0.0)
            };
            let d_blade = if (-0.18..=0.86).contains(&u) {
                v.abs() - half_w
            } else {
                (u - u.clamp(-0.18, 0.86)).hypot(v) - 0.012
            };
            // Sleek upturned lotus-wing crossguard (distinct thin wingtips curving toward blade!)
            let guard_curve = -0.21 + v.abs() * 0.22;
            let d_guard = if v.abs() <= 0.34 {
                (u - guard_curve).abs() - 0.052
            } else {
                (u - (-0.21 + 0.34 * 0.22)).hypot(v.abs() - 0.34) - 0.052
            };
            let d_guard_center = (u + 0.21).hypot(v) - 0.105;
            // Wrapped grip, round pommel & cute curved tassel
            let d_hilt = sd_rounded_box(u + 0.45, v, 0.21, 0.048, 0.02);
            let d_pommel = (u + 0.68).hypot(v) - 0.095;
            let d_tassel1 = sd_segment(u, v, -0.74, 0.02, -0.82, 0.18) - 0.045;
            let d_tassel2 = sd_segment(u, v, -0.74, -0.02, -0.84, 0.06) - 0.038;
            let d_all = d_blade
                .min(d_guard)
                .min(d_guard_center)
                .min(d_hilt)
                .min(d_pommel)
                .min(d_tassel1)
                .min(d_tassel2);

            // Golden accent: central blade ridge + lotus crossguard + pommel & tassel!
            let d_spine = if (-0.10..=0.68).contains(&u) {
                v.abs() - 0.026
            } else {
                1.0
            };
            let d_gold = d_guard
                .min(d_guard_center)
                .min(d_pommel)
                .min(d_tassel1)
                .min(d_tassel2)
                .min(d_spine);
            (emblem_cov(d_all), emblem_cov(d_gold))
        }
        SlotEmblem::Talisman => {
            // Chinese Daoist imperial talisman scroll (御风符) with cinnabar rune strokes & seal!
            // Slight playful Q-version tilt (-7 deg)
            let ang = -0.12_f32;
            let ca = ang.cos();
            let sa = ang.sin();
            let rx = nx * ca - ny * sa;
            let ry = nx * sa + ny * ca;

            let d_paper = sd_rounded_box(rx, ry, 0.42, 0.72, 0.08);
            let d_top_tab = sd_rounded_box(rx, ry + 0.74, 0.18, 0.08, 0.04);
            let d_all = d_paper.min(d_top_tab);

            // Cinnabar calligraphy sigil inside talisman: top cloud curl + zigzag wind stroke + bottom square chop
            let d_bar1 = sd_segment(rx, ry, -0.22, -0.44, 0.22, -0.44) - 0.045;
            let d_bar2 = sd_segment(rx, ry, 0.0, -0.54, 0.0, 0.22) - 0.045;
            let d_zig1 = sd_segment(rx, ry, -0.22, -0.22, 0.22, -0.06) - 0.042;
            let d_zig2 = sd_segment(rx, ry, 0.22, -0.06, -0.20, 0.14) - 0.042;
            let d_seal = sd_rounded_box(rx, ry - 0.42, 0.14, 0.14, 0.03);
            let d_inner_border = (sd_rounded_box(rx, ry, 0.34, 0.63, 0.05)).abs() - 0.025;
            let d_rune = d_bar1
                .min(d_bar2)
                .min(d_zig1)
                .min(d_zig2)
                .min(d_seal)
                .min(d_inner_border);
            (emblem_cov(d_all), emblem_cov(d_rune) * emblem_cov(d_paper + 0.04))
        }
        SlotEmblem::SpiritLotus => {
            // Radiant Q-version Golden Elixir Pill (九转金丹) floating above a blooming Sacred Lotus!
            let ax = nx.abs();
            // Floating golden immortal elixir pill orb cleanly separated above the lotus cup
            let d_orb = nx.hypot(ny + 0.24) - 0.26;
            // Delicate golden immortal halo crescent arching over the orb
            let r_halo = nx.hypot(ny + 0.24);
            let d_halo = ((r_halo - 0.43).abs() - 0.036).max(ny + 0.18);

            // Vesica / pointed lotus petal helper: intersection of two offset circles -> crisp pointed tips!
            let vesica = |px: f32, py: f32, r: f32, d: f32| -> f32 {
                let d1 = (px - d).hypot(py) - r;
                let d2 = (px + d).hypot(py) - r;
                d1.max(d2)
            };

            // Center upright pointed lotus petal (tip at ny ~ 0.10, base at ny ~ 0.64)
            let d_p0 = vesica(nx, ny - 0.37, 0.34, 0.19);
            // Twin side lotus petals fanning outward & upward at ±40° around base (0, 0.56)
            let px1 = ax - 0.04;
            let py1 = ny - 0.56;
            let c1 = 0.766_f32; // cos(40°)
            let s1 = 0.643_f32; // sin(40°)
            let rx1 = px1 * c1 + py1 * s1;
            let ry1 = -px1 * s1 + py1 * c1;
            let d_p1 = vesica(rx1, ry1 + 0.25, 0.32, 0.185);

            // Twin outer lower petals fanning wide at ±66° around base (0, 0.60)
            let px2 = ax - 0.06;
            let py2 = ny - 0.60;
            let c2 = 0.407_f32; // cos(66°)
            let s2 = 0.914_f32; // sin(66°)
            let rx2 = px2 * c2 + py2 * s2;
            let ry2 = -px2 * s2 + py2 * c2;
            let d_p2 = vesica(rx2, ry2 + 0.26, 0.29, 0.175);

            let d_lotus = d_p0.min(d_p1).min(d_p2);
            let d_all = d_orb.min(d_halo).min(d_lotus);

            // Entire floating golden pill orb + halo ring uses radiant imperial gold accent!
            let d_gold = d_orb.min(d_halo);
            (emblem_cov(d_all), emblem_cov(d_gold))
        }
        SlotEmblem::Boot => {
            // Curved fantasy/leather winged boot silhouette with folded cuff, upturned toe & ankle wings
            let smin = |a: f32, b: f32, k: f32| -> f32 {
                let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
                b * (1.0 - h) + a * h - k * h * (1.0 - h)
            };
            let d_shaft = sd_rounded_box(nx + 0.18, ny + 0.02, 0.21, 0.44, 0.09);
            let d_foot = sd_rounded_box(nx - 0.10, ny - 0.40, 0.42, 0.16, 0.11);
            let d_toe = sd_segment(nx, ny, 0.34, 0.44, 0.64, 0.28) - 0.12;
            let d_body = smin(smin(d_shaft, d_foot, 0.10), d_toe, 0.09);
            let d_heel = sd_rounded_box(nx + 0.26, ny - 0.55, 0.14, 0.09, 0.03);
            let d_sole = sd_segment(nx, ny, -0.34, 0.58, 0.50, 0.56) - 0.055;
            let d_cuff = sd_rounded_box(nx + 0.18, ny + 0.48, 0.26, 0.10, 0.05);
            // Swept fantasy wing feathers extending backward from ankle
            let d_w1 = sd_segment(nx, ny, -0.32, -0.04, -0.76, -0.38) - 0.072;
            let d_w2 = sd_segment(nx, ny, -0.32, 0.10, -0.70, -0.14) - 0.064;
            let d_w3 = sd_segment(nx, ny, -0.32, 0.24, -0.58, 0.08) - 0.056;
            let d_wings = d_w1.min(d_w2).min(d_w3);
            let d_buckle = sd_rounded_box(nx - 0.06, ny - 0.24, 0.085, 0.065, 0.02);

            let d_all = d_body.min(d_heel).min(d_sole).min(d_cuff).min(d_wings);
            let d_accent = d_cuff.min(d_wings).min(d_buckle).min(d_sole);
            (emblem_cov(d_all), emblem_cov(d_accent))
        }
        SlotEmblem::Staff => {
            // Diagonal wooden/crystal mage staff with crescent cradle & glowing crystal orb tip
            let c = std::f32::consts::FRAC_1_SQRT_2;
            let u = (nx - ny) * c; // along staff (+ = orb tip)
            let v = (nx + ny) * c; // perpendicular
            let d_shaft = sd_rounded_box(u + 0.28, v, 0.54, 0.060, 0.03);
            let d_collar = sd_rounded_box(u - 0.22, v, 0.052, 0.165, 0.025);
            let d_ferrule = sd_rounded_box(u + 0.80, v, 0.062, 0.082, 0.03);
            // Crescent claw cradling the orb at (u = 0.52, v = 0.0)
            let r_cradle = (u - 0.52).hypot(v);
            let d_arc = ((r_cradle - 0.30).abs() - 0.050).max(u - 0.62);
            let d_tip_cap = (u - 0.62).hypot(v.abs() - 0.28) - 0.050;
            let d_cradle = d_arc.min(d_tip_cap);
            // Glowing spherical crystal orb + crisp small floating crown spark
            let d_orb = r_cradle - 0.195;
            let d_spark = sd_emblem_diamond(u - 0.85, v, 0.09, 0.075);

            let d_all = d_shaft
                .min(d_collar)
                .min(d_ferrule)
                .min(d_cradle)
                .min(d_orb)
                .min(d_spark);
            let d_accent = d_orb.min(d_spark).min(d_collar).min(d_ferrule);
            (emblem_cov(d_all), emblem_cov(d_accent))
        }
        SlotEmblem::Armor => {
            // Stylized RPG chestplate / cuirass silhouette with curved pauldrons, V-collar & crest
            let smin = |a: f32, b: f32, k: f32| -> f32 {
                let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
                b * (1.0 - h) + a * h - k * h * (1.0 - h)
            };
            let ax = nx.abs();
            let d_chest = sd_rounded_box(nx, ny + 0.14, 0.39, 0.36, 0.10);
            let d_waist = sd_rounded_box(nx, ny - 0.24, 0.31, 0.20, 0.08);
            let d_fauld = sd_triangle(ax, ny, (0.0, 0.32), (0.39, 0.36), (0.0, 0.74)) - 0.035;
            let d_torso_raw = smin(d_chest, d_waist, 0.08).min(d_fauld);
            // Sculpted collar neckline cutout at top center
            let d_neck = nx.hypot((ny + 0.57) * 0.92) - 0.22;
            let d_torso = d_torso_raw.max(-d_neck);
            // Bold rounded shoulder pauldrons arching outward on left & right
            let d_pauldron = ((ax - 0.50).hypot((ny + 0.30) * 1.12) - 0.26)
                .max(ny + 0.04 - (ax - 0.50) * 0.22);

            let d_all = d_torso.min(d_pauldron);

            // Accent: collar trim, belt clasp, crisp small chest crest diamond + ridge, pauldron lower trim
            let d_collar_trim = ((nx.hypot((ny + 0.57) * 0.92) - 0.26).abs() - 0.040).max(d_torso);
            let d_belt = sd_rounded_box(nx, ny - 0.28, 0.33, 0.060, 0.025).max(d_torso_raw + 0.01);
            let d_crest = sd_emblem_diamond(nx, ny + 0.06, 0.14, 0.18)
                .min(sd_rounded_box(nx, ny - 0.02, 0.036, 0.24, 0.018));
            let d_pauldron_trim = ((d_pauldron + 0.055).abs() - 0.032).max(d_pauldron);
            let d_accent = d_collar_trim.min(d_belt).min(d_crest).min(d_pauldron_trim);
            (emblem_cov(d_all), emblem_cov(d_accent))
        }
        SlotEmblem::Ring => {
            // Ornate golden ring band with bezel setting & proportional faceted crown gem
            let r_band = (nx * 0.96).hypot(ny - 0.16);
            let d_band = (r_band - 0.43).abs() - 0.102;
            let d_bezel = sd_rounded_box(nx, ny + 0.30, 0.19, 0.085, 0.04);
            // Faceted table-cut top jewel perched cleanly on the crown
            let d_gem = sd_emblem_diamond(nx, ny + 0.49, 0.31, 0.26).max(-0.68 - ny);
            let d_all = d_band.min(d_bezel).min(d_gem);
            (emblem_cov(d_all), emblem_cov(d_gem))
        }
        SlotEmblem::Scroll => {
            // Diagonally tilted rolled parchment scroll with wooden rod ends & tied ribbon bow
            let ang = -0.60_f32;
            let ca = ang.cos();
            let sa = ang.sin();
            let u = nx * ca - ny * sa; // along scroll cylinder
            let v = nx * sa + ny * ca; // across scroll cylinder

            let d_roll = sd_rounded_box(u, v, 0.54, 0.22, 0.075);
            let d_rod = sd_rounded_box(u, v, 0.72, 0.062, 0.02);
            let d_knob = (u.abs() - 0.74).hypot(v) - 0.105;
            let d_wood_ends = d_rod.min(d_knob).max(0.50 - u.abs());

            // Tied silk ribbon band + knot + fluttering ribbon tails
            let d_ribbon_band = sd_rounded_box(u, v, 0.105, 0.25, 0.035);
            let d_knot = u.hypot(v - 0.22) - 0.088;
            let d_tail1 = sd_segment(u, v, -0.02, 0.24, -0.22, 0.56) - 0.050;
            let d_tail2 = sd_segment(u, v, 0.04, 0.24, 0.24, 0.52) - 0.050;
            let d_ribbon = d_ribbon_band.min(d_knot).min(d_tail1).min(d_tail2);

            let d_all = d_roll.min(d_rod).min(d_knob).min(d_ribbon);
            let d_accent = d_ribbon.min(d_wood_ends);
            (emblem_cov(d_all), emblem_cov(d_accent))
        }
        SlotEmblem::Ore => {
            // Faceted angular crystal/metal ore nugget cluster with slender jutting mineral shards
            let d_core = sd_emblem_diamond(nx * 0.92, ny - 0.14, 0.56, 0.46)
                .max(sd_rounded_box(nx, ny - 0.16, 0.46, 0.38, 0.04));
            let d_left = sd_emblem_diamond(nx + 0.36, ny - 0.26, 0.26, 0.22);
            let d_right = sd_emblem_diamond(nx - 0.34, ny - 0.28, 0.25, 0.20);
            let d_rock = d_core.min(d_left).min(d_right);

            // Three sharp angled crystalline/metallic ore spikes jutting out of the rock base
            let rx1 = (nx - 0.12) * 0.94 + (ny + 0.28) * 0.34;
            let ry1 = -(nx - 0.12) * 0.34 + (ny + 0.28) * 0.94;
            let d_sp1 = sd_emblem_diamond(rx1, ry1, 0.17, 0.44);

            let rx2 = (nx + 0.26) * 0.87 - (ny + 0.20) * 0.50;
            let ry2 = (nx + 0.26) * 0.50 + (ny + 0.20) * 0.87;
            let d_sp2 = sd_emblem_diamond(rx2, ry2, 0.14, 0.36);

            let rx3 = (nx - 0.40) * 0.64 + (ny + 0.02) * 0.77;
            let ry3 = -(nx - 0.40) * 0.77 + (ny + 0.02) * 0.64;
            let d_sp3 = sd_emblem_diamond(rx3, ry3, 0.12, 0.28);

            // Embedded gleaming mineral facet veins inside the main rock boulder
            let d_vein1 = sd_emblem_diamond(nx + 0.10, ny - 0.22, 0.13, 0.09);
            let d_vein2 = sd_emblem_diamond(nx - 0.18, ny - 0.32, 0.10, 0.08);

            let d_shards = d_sp1.min(d_sp2).min(d_sp3);
            let d_all = d_rock.min(d_shards);
            let d_accent = d_shards.min(d_vein1).min(d_vein2);
            (emblem_cov(d_all), emblem_cov(d_accent))
        }
        SlotEmblem::Bolt => {
            // Sharp esports tactical lightning bolt (two crisp overlapping shards + luminous spine)
            let d_top = sd_triangle(nx, ny, (0.18, -0.82), (-0.50, 0.08), (0.08, 0.05));
            let d_bot = sd_triangle(nx, ny, (-0.08, -0.05), (0.50, -0.08), (-0.18, 0.82));
            let d_all = d_top.min(d_bot);

            let s1 = sd_segment(nx, ny, 0.10, -0.58, -0.24, -0.01) - 0.068;
            let s2 = sd_segment(nx, ny, -0.24, -0.01, 0.24, -0.02) - 0.068;
            let s3 = sd_segment(nx, ny, 0.24, -0.02, -0.10, 0.56) - 0.068;
            let d_spine = s1.min(s2).min(s3).max(d_all + 0.02);
            (emblem_cov(d_all), emblem_cov(d_spine))
        }
        SlotEmblem::Crosshair => {
            // Crisp 4-tick tactical targeting reticle circle + glowing center dot
            let r = nx.hypot(ny);
            let d_ring = (r - 0.48).abs() - 0.064;
            let d_t = sd_rounded_box(nx, ny + 0.54, 0.052, 0.25, 0.018);
            let d_b = sd_rounded_box(nx, ny - 0.54, 0.052, 0.25, 0.018);
            let d_l = sd_rounded_box(nx + 0.54, ny, 0.25, 0.052, 0.018);
            let d_r = sd_rounded_box(nx - 0.54, ny, 0.25, 0.052, 0.018);
            let d_ticks = d_t.min(d_b).min(d_l).min(d_r);
            let d_dot = r - 0.13;

            let d_all = d_ring.min(d_ticks).min(d_dot);
            let d_inner_tips = d_ticks.max(r - 0.43);
            let d_accent = d_dot.min(d_inner_tips);
            (emblem_cov(d_all), emblem_cov(d_accent))
        }
        SlotEmblem::DashArrow => {
            // Sleek forward double-chevron speed arrow (`>>`) with tactical speed lines
            let d_f1 = sd_segment(nx, ny, 0.10, -0.56, 0.66, 0.0) - 0.105;
            let d_f2 = sd_segment(nx, ny, 0.10, 0.56, 0.66, 0.0) - 0.105;
            let d_front = d_f1.min(d_f2);

            let d_r1 = sd_segment(nx, ny, -0.40, -0.56, 0.16, 0.0) - 0.098;
            let d_r2 = sd_segment(nx, ny, -0.40, 0.56, 0.16, 0.0) - 0.098;
            let d_rear = d_r1.min(d_r2);

            let d_s1 = sd_segment(nx, ny, -0.78, -0.24, -0.44, -0.24) - 0.044;
            let d_s2 = sd_segment(nx, ny, -0.84, 0.0, -0.32, 0.0) - 0.050;
            let d_s3 = sd_segment(nx, ny, -0.78, 0.24, -0.44, 0.24) - 0.044;

            let d_all = d_front.min(d_rear).min(d_s1).min(d_s2).min(d_s3);
            let d_accent = d_front.min(d_s2);
            (emblem_cov(d_all), emblem_cov(d_accent))
        }
    }
}

#[inline]
pub fn coverage(sd: f32) -> f32 {
    (0.5 - sd).clamp(0.0, 1.0)
}

/// Exact signed distance to a 2D triangle `(p0, p1, p2)` (negative inside, positive outside).
pub fn sd_triangle(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let e0 = (p1.0 - p0.0, p1.1 - p0.1);
    let e1 = (p2.0 - p1.0, p2.1 - p1.1);
    let e2 = (p0.0 - p2.0, p0.1 - p2.1);

    let v0 = (px - p0.0, py - p0.1);
    let v1 = (px - p1.0, py - p1.1);
    let v2 = (px - p2.0, py - p2.1);

    let dot = |a: (f32, f32), b: (f32, f32)| a.0 * b.0 + a.1 * b.1;
    let cross = |a: (f32, f32), b: (f32, f32)| a.0 * b.1 - a.1 * b.0;

    let t0 = (dot(v0, e0) / dot(e0, e0).max(1e-8)).clamp(0.0, 1.0);
    let t1 = (dot(v1, e1) / dot(e1, e1).max(1e-8)).clamp(0.0, 1.0);
    let t2 = (dot(v2, e2) / dot(e2, e2).max(1e-8)).clamp(0.0, 1.0);

    let pq0 = (v0.0 - e0.0 * t0, v0.1 - e0.1 * t0);
    let pq1 = (v1.0 - e1.0 * t1, v1.1 - e1.1 * t1);
    let pq2 = (v2.0 - e2.0 * t2, v2.1 - e2.1 * t2);

    let s = cross(e0, e2).signum();
    let d0 = (dot(pq0, pq0), s * (v0.0 * e0.1 - v0.1 * e0.0));
    let d1 = (dot(pq1, pq1), s * (v1.0 * e1.1 - v1.1 * e1.0));
    let d2 = (dot(pq2, pq2), s * (v2.0 * e2.1 - v2.1 * e2.0));

    let min_dist_sq = d0.0.min(d1.0).min(d2.0);
    let min_side = d0.1.min(d1.1).min(d2.1);
    -min_dist_sq.max(0.0).sqrt() * min_side.signum()
}

/// Exact signed distance to a rounded box with independent top and bottom corner radii
/// (`r_top` for `py < 0`, `r_bot` for `py >= 0`), ideal for cozy upward-arched tab cards.
#[inline]
pub fn sd_rounded_box_asymmetric(
    px: f32,
    py: f32,
    hx: f32,
    hy: f32,
    r_top: f32,
    r_bot: f32,
) -> f32 {
    let r = if py < 0.0 { r_top } else { r_bot }
        .min(hx)
        .min(hy)
        .max(0.0);
    let qx = px.abs() - hx + r;
    let qy = py.abs() - hy + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Exact signed distance to a UI shape with an optional integrated comic speech-bubble pointer tail.
pub fn sd_speech_bubble(
    px: f32,
    py: f32,
    hx: f32,
    hy: f32,
    style: CornerStyle,
    radius: f32,
    tail: BubbleTail,
) -> f32 {
    let d_body = sd_ui_shape(px, py, hx, hy, style, radius);
    if tail == BubbleTail::None {
        return d_body;
    }

    let tail_len = (hx.min(hy) * 0.42).clamp(11.0, 18.0);
    let base_w = (hx.min(hy) * 0.46).clamp(12.0, 22.0);
    // Overlap slightly into the bubble body so contour & fill merge seamlessly.
    let overlap = 2.5_f32;

    let d_tail = match tail {
        BubbleTail::None => f32::MAX,
        BubbleTail::BottomLeft => {
            let bx = (-hx + (radius + 14.0).min(hx * 0.65)).clamp(-hx + 8.0, hx - base_w - 8.0);
            let p0 = (bx, hy - overlap);
            let p1 = (bx + base_w, hy - overlap);
            let tip = (bx - tail_len * 0.42, hy + tail_len);
            sd_triangle(px, py, p0, p1, tip) - 0.8
        }
        BubbleTail::BottomCenter => {
            let center_w = (hx.min(hy) * 0.66).clamp(16.0, 24.0);
            let half_b = center_w * 0.5;
            let p0 = (-half_b, hy - overlap);
            let p1 = (half_b, hy - overlap);
            let tip = (0.0, hy + tail_len);
            sd_triangle(px, py, p0, p1, tip) - 1.2
        }
        BubbleTail::BottomRight => {
            let bx = (hx - (radius + 14.0).min(hx * 0.65) - base_w).clamp(-hx + 8.0, hx - base_w - 8.0);
            let p0 = (bx, hy - overlap);
            let p1 = (bx + base_w, hy - overlap);
            let tip = (bx + base_w + tail_len * 0.42, hy + tail_len);
            sd_triangle(px, py, p0, p1, tip) - 0.8
        }
        BubbleTail::TopLeft => {
            let bx = (-hx + (radius + 14.0).min(hx * 0.65)).clamp(-hx + 8.0, hx - base_w - 8.0);
            let p0 = (bx, -hy + overlap);
            let p1 = (bx + base_w, -hy + overlap);
            let tip = (bx - tail_len * 0.42, -hy - tail_len);
            sd_triangle(px, py, p0, p1, tip) - 0.8
        }
        BubbleTail::Left => {
            let by = (0.0_f32).clamp(-hy + base_w * 0.5 + 4.0, hy - base_w * 0.5 - 4.0);
            let p0 = (-hx + overlap, by - base_w * 0.5);
            let p1 = (-hx + overlap, by + base_w * 0.5);
            let tip = (-hx - tail_len, by + tail_len * 0.18);
            sd_triangle(px, py, p0, p1, tip) - 0.8
        }
    };

    d_body.min(d_tail)
}

/// Subtle deterministic organic contour perturbation (in pixels) for hand-inked comic wobble edges.
#[inline]
pub fn comic_wobble_delta(px: f32, py: f32, seed: u64) -> f32 {
    let s = (seed % 997) as f32 * 0.13;
    let w1 = (px * 0.052 + s).sin() * (py * 0.031 + s * 0.7).cos() * 0.62;
    let w2 = (py * 0.064 - s * 1.1).sin() * (px * 0.027 + 0.8).cos() * 0.52;
    let w3 = ((px + py) * 0.088 + s * 1.7).sin() * 0.26;
    (w1 + w2 + w3) * 0.78
}

/// Exact signed distance to a small diamond in normalized `[-1, 1]` emblem space
/// (without the pixel-space `0.5` radius floor of [`sd_diamond`]).
#[inline]
fn sd_emblem_diamond(px: f32, py: f32, rx: f32, ry: f32) -> f32 {
    let rx = rx.max(0.01);
    let ry = ry.max(0.01);
    let ax = px.abs();
    let ay = py.abs();
    let inside = (ax / rx + ay / ry) <= 1.0;
    let d = sd_segment(ax, ay, 0.0, ry, rx, 0.0);
    if inside { -d } else { d }
}

#[inline]
fn emblem_cov(sd: f32) -> f32 {
    (0.5 - sd * 18.0).clamp(0.0, 1.0)
}
