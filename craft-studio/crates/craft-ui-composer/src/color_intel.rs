//! Perceptual Game UI Color Intelligence Engine (`color_intel`).
//!
//! Implements:
//! 1. Explicitly separated luminance & color spaces (`luma_srgb`, `relative_luminance_y`,
//!    OKLab / OKLCH, CSS Color 4 sRGB gamut mapping, and APCA-W3 `0.0.98G-4g`).
//! 2. Continuous circular-ring hue-shifted material shading (`shade_oklch`) replacing
//!    destructive naive sRGB `darken()` for `color_policy_version >= 2`.
//! 3. Unified resolved control style (`ResolvedControlStyle`) shared identically by
//!    `layout`, `baker`, and `linter` (Hybrid V1+V2 policy with clean dark-ink fallback).
//! 4. Real-pixel glyph & contour-normal stroke-ring legibility inspector (per-pixel solid
//!    contrast quantiles, contiguous low-contrast run length, effective stroke coverage,
//!    longest stroke gap, fixed-bbox inner open ratio, and narrowest EDT stroke channel).
//! 5. Hybrid Agent-Region + Pure-Rust Fallback OKLab Reference Extractor, Intent-Driven
//!    Constrained Palette Synthesizer (with multi-modal variant support), and 3 Color
//!    Aesthetic Guardrails.

use std::collections::BTreeMap;

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::color::{Color, contrast_ratio, srgb_channel_to_linear};
use crate::craft_primitives::edt_2d;
use crate::spec::{ButtonVariant, InteractionState, ProgressStyle};
use crate::style_dna::StyleDNA;

/// Fixed APCA algorithm version identifier reported in telemetry.
pub const APCA_VERSION: &str = "APCA-W3-0.0.98G-4g";

/// Three-state game UI luminance architecture (replaces binary `is_light_theme()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LuminanceKey {
    /// Sunlit high-key cozy/casual UI (bright world, bright stage, light veil scrim).
    #[default]
    HighKeySunlit,
    /// Dramatic chiaroscuro split (deep atmospheric world/anchor + bright readable stage).
    SplitChiaroscuro,
    /// Atmospheric dark UI (dark stage + luminous beveled frames + ivory/amber ink).
    LowKeyLuminous,
}

/// Material-specific circular hue-shift anchor family for `shade_oklch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MaterialShadowProfile {
    /// Warm carved cedar/oak wood (yellow/orange shifts to rich amber-crimson, never olive).
    #[default]
    WoodCedar,
    /// Glossy casual/cartoon candy & jewel enamel (preserves vivid chroma in 2.5D thick lips).
    CandyEnamel,
    /// Warm storybook parchment / ivory paper (subtle warm sepia shift, low chroma creep).
    ParchmentPaper,
    /// Sci-fi brushed steel / anodized armor (shifts cool toward deep indigo/slate).
    CyberMetal,
    /// Saturated translucent gem / glass highlight (high chroma retention).
    GemGloss,
}

/// Perceptual OKLab coordinates (`L ∈ [0, 1]`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

/// Perceptual cylindrical OKLCH coordinates (`l ∈ [0, 1]`, `c >= 0`, `h_deg ∈ [0, 360)`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h_deg: f32,
}

/// Output of CSS Color 4 binary-search sRGB gamut mapping from OKLCH.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GamutMapResult {
    pub color: Color,
    pub l: f32,
    pub c_req: f32,
    pub c_mapped: f32,
    pub h_deg: f32,
    pub gamut_clipped: bool,
}

/// Complete audit record for one `shade_oklch` transformation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShadingTrace {
    pub input_hex: String,
    pub output_hex: String,
    pub input_oklch: Oklch,
    pub output_oklch: Oklch,
    pub c_req: f32,
    pub c_mapped: f32,
    pub gamut_clipped: bool,
    pub delta_h_deg: f32,
    pub delta_l: f32,
}

/// Encoded sRGB luminance proxy (`0..=1`, explicitly distinct from linear `Y` and `OKLab L`).
#[inline]
pub fn luma_srgb(c: Color) -> f32 {
    (0.2126 * f32::from(c.r) + 0.7152 * f32::from(c.g) + 0.0722 * f32::from(c.b)) / 255.0
}

/// Linear-light WCAG relative luminance `Y` (`0..=1`).
#[inline]
pub fn relative_luminance_y(c: Color) -> f32 {
    c.relative_luminance()
}

#[inline]
fn linear_to_srgb_ch(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    if u <= 0.003_130_8 {
        12.92 * u
    } else {
        1.055 * u.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert sRGB `Color` to perceptual `Oklab`.
pub fn srgb_to_oklab(c: Color) -> Oklab {
    let r = srgb_channel_to_linear(f32::from(c.r) / 255.0);
    let g = srgb_channel_to_linear(f32::from(c.g) / 255.0);
    let b = srgb_channel_to_linear(f32::from(c.b) / 255.0);

    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();

    Oklab {
        l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    }
}

/// Convert `Oklab` back to unclamped linear RGB `[r, g, b]`.
#[inline]
fn oklab_to_linear_rgb(lab: Oklab) -> [f32; 3] {
    let l_ = lab.l + 0.396_337_78 * lab.a + 0.215_803_76 * lab.b;
    let m_ = lab.l - 0.105_561_346 * lab.a - 0.063_854_17 * lab.b;
    let s_ = lab.l - 0.089_484_18 * lab.a - 1.291_485_5 * lab.b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

#[inline]
fn linear_rgb_in_srgb_gamut(rgb: [f32; 3]) -> bool {
    const EPS: f32 = 1e-4;
    rgb[0] >= -EPS
        && rgb[0] <= 1.0 + EPS
        && rgb[1] >= -EPS
        && rgb[1] <= 1.0 + EPS
        && rgb[2] >= -EPS
        && rgb[2] <= 1.0 + EPS
}

/// Convert `Color` to perceptual `Oklch`.
pub fn rgb_to_oklch(c: Color) -> Oklch {
    let lab = srgb_to_oklab(c);
    let chroma = lab.a.hypot(lab.b);
    let h_deg = wrap_deg(lab.b.atan2(lab.a).to_degrees());
    Oklch {
        l: lab.l.clamp(0.0, 1.0),
        c: chroma.max(0.0),
        h_deg,
    }
}

/// Perceptual Euclidean distance in OKLab space.
#[inline]
pub fn oklab_delta_e(a: Color, b: Color) -> f32 {
    let la = srgb_to_oklab(a);
    let lb = srgb_to_oklab(b);
    let dl = la.l - lb.l;
    let da = la.a - lb.a;
    let db = la.b - lb.b;
    (dl * dl + da * da + db * db).sqrt()
}

/// Wrap angle in degrees into `[0.0, 360.0)`.
#[inline]
pub fn wrap_deg(deg: f32) -> f32 {
    let r = deg % 360.0;
    if r < 0.0 { r + 360.0 } else { r }
}

/// Shortest signed angular delta `b - a` in `[-180.0, 180.0]`.
#[inline]
pub fn signed_hue_delta_deg(a_deg: f32, b_deg: f32) -> f32 {
    let mut d = (b_deg - a_deg) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d
}

/// Gamut-map `(l, c_req, h_deg)` into displayable sRGB while preserving lightness `l` and hue `h_deg`.
/// Reports both requested chroma `c_req` and actually displayable `c_mapped` so callers can distinguish
/// artistic intent from sRGB boundary compression.
pub fn gamut_map_srgb(l: f32, c_req: f32, h_deg: f32, alpha: u8) -> GamutMapResult {
    let l = l.clamp(0.0, 1.0);
    let c_req = c_req.max(0.0);
    let h = wrap_deg(h_deg);
    let rad = h.to_radians();
    let cos_h = rad.cos();
    let sin_h = rad.sin();

    if l <= 1e-4 {
        return GamutMapResult {
            color: Color::rgba(0, 0, 0, alpha),
            l: 0.0,
            c_req,
            c_mapped: 0.0,
            h_deg: h,
            gamut_clipped: c_req > 1e-4,
        };
    }
    if l >= 1.0 - 1e-4 {
        return GamutMapResult {
            color: Color::rgba(255, 255, 255, alpha),
            l: 1.0,
            c_req,
            c_mapped: 0.0,
            h_deg: h,
            gamut_clipped: c_req > 1e-4,
        };
    }

    let test_req = oklab_to_linear_rgb(Oklab {
        l,
        a: c_req * cos_h,
        b: c_req * sin_h,
    });
    let (c_mapped, clipped, lin_rgb) = if linear_rgb_in_srgb_gamut(test_req) {
        (c_req, false, test_req)
    } else {
        let mut lo = 0.0_f32;
        let mut hi = c_req;
        for _ in 0..18 {
            let mid = 0.5 * (lo + hi);
            let probe = oklab_to_linear_rgb(Oklab {
                l,
                a: mid * cos_h,
                b: mid * sin_h,
            });
            if linear_rgb_in_srgb_gamut(probe) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let mapped = oklab_to_linear_rgb(Oklab {
            l,
            a: lo * cos_h,
            b: lo * sin_h,
        });
        (lo, true, mapped)
    };

    let color = Color::rgba(
        (linear_to_srgb_ch(lin_rgb[0]) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb_ch(lin_rgb[1]) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb_ch(lin_rgb[2]) * 255.0).round().clamp(0.0, 255.0) as u8,
        alpha,
    );
    GamutMapResult {
        color,
        l,
        c_req,
        c_mapped,
        h_deg: h,
        gamut_clipped: clipped,
    }
}

/// APCA-W3 `0.0.98G-4g` signed perceptual lightness contrast `Lc` (`[-108, +106]`).
/// Positive values = dark text on light background; negative = light text on dark background.
pub fn apca_lc(fg: Color, bg: Color) -> f32 {
    fn y_apca(c: Color) -> f32 {
        let r = (f32::from(c.r) / 255.0).powf(2.4);
        let g = (f32::from(c.g) / 255.0).powf(2.4);
        let b = (f32::from(c.b) / 255.0).powf(2.4);
        let mut y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
        if y < 0.022 {
            y += (0.022 - y).powf(1.414);
        }
        y
    }

    let eff_fg = if fg.a < 255 {
        fg.over(bg.with_alpha(255))
    } else {
        fg
    };
    let yt = y_apca(eff_fg);
    let yb = y_apca(bg);
    if (yb - yt).abs() < 0.0005 {
        return 0.0;
    }
    if yb > yt {
        let sapc = (yb.powf(0.56) - yt.powf(0.57)) * 1.14;
        if sapc < 0.1 {
            0.0
        } else {
            (sapc - 0.027) * 100.0
        }
    } else {
        let sapc = (yb.powf(0.65) - yt.powf(0.62)) * 1.14;
        if sapc > -0.1 {
            0.0
        } else {
            (sapc + 0.027) * 100.0
        }
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Circular anchor hue positions in degrees (`0°, 45°, 90°, 135°, 180°, 225°, 270°, 315°`).
const HUE_ANCHORS_DEG: [f32; 8] = [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0];

struct MaterialRingConfig {
    /// Von-Mises concentration `κ` controlling interpolation smoothness around the hue ring.
    kappa: f32,
    /// Full lightness step `ΔL_full` where hue/chroma modulation reaches 100%.
    delta_l_full: f32,
    /// Signed hue shift offsets (degrees) for shadow (`ΔL < 0`) at the 8 anchors.
    shadow_d_mat: [f32; 8],
    /// Signed hue shift offsets (degrees) for highlight (`ΔL > 0`) at the 8 anchors.
    highlight_d_mat: [f32; 8],
    /// Temperature modulation offsets (`t ∈ [-1, +1]`: positive = warmer sunlit, negative = cooler moonlight).
    d_temp: [f32; 8],
    /// Target chroma boost at `u = 1` in shadows (`ΔL < 0`).
    shadow_delta_c: f32,
    /// Target chroma change at `u = 1` in highlights (`ΔL > 0`).
    highlight_delta_c: f32,
}

fn ring_config(profile: MaterialShadowProfile) -> MaterialRingConfig {
    match profile {
        // Warm carved wood: golden/ochre shadows swing toward rich burnt-sienna/crimson (never muddy olive)
        MaterialShadowProfile::WoodCedar => MaterialRingConfig {
            kappa: 3.2,
            delta_l_full: 0.24,
            shadow_d_mat: [-12.0, -14.0, -20.0, 14.0, 14.0, 10.0, -10.0, -10.0],
            highlight_d_mat: [14.0, 10.0, 4.0, -10.0, -8.0, -10.0, 8.0, 12.0],
            d_temp: [-4.0, -4.0, -6.0, 4.0, 4.0, 4.0, -4.0, -4.0],
            shadow_delta_c: 0.014,
            highlight_delta_c: -0.012,
        },
        // Glossy casual game candy/jewel enamel: vivid chroma retained in 2.5D thick edges!
        MaterialShadowProfile::CandyEnamel => MaterialRingConfig {
            kappa: 3.4,
            delta_l_full: 0.26,
            shadow_d_mat: [-16.0, -15.0, -22.0, 18.0, 16.0, 14.0, -12.0, -14.0],
            highlight_d_mat: [16.0, 12.0, 4.0, -14.0, -12.0, -12.0, 10.0, 14.0],
            d_temp: [-4.0, -5.0, -6.0, 5.0, 6.0, 4.0, -4.0, -4.0],
            shadow_delta_c: 0.018,
            highlight_delta_c: -0.010,
        },
        // Warm storybook parchment/paper: gentle sepia warmth, controlled chroma
        MaterialShadowProfile::ParchmentPaper => MaterialRingConfig {
            kappa: 3.0,
            delta_l_full: 0.22,
            shadow_d_mat: [-8.0, -10.0, -14.0, 8.0, 8.0, 6.0, -6.0, -8.0],
            highlight_d_mat: [6.0, 4.0, 2.0, -6.0, -4.0, -4.0, 4.0, 6.0],
            d_temp: [-3.0, -3.0, -4.0, 3.0, 3.0, 2.0, -2.0, -3.0],
            shadow_delta_c: 0.008,
            highlight_delta_c: -0.016,
        },
        // Sci-fi brushed steel / dark armor: shadows pull cool toward deep sapphire/indigo
        MaterialShadowProfile::CyberMetal => MaterialRingConfig {
            kappa: 3.2,
            delta_l_full: 0.25,
            shadow_d_mat: [-14.0, -10.0, -14.0, 18.0, 18.0, 14.0, -8.0, -12.0],
            highlight_d_mat: [10.0, 8.0, 2.0, -8.0, -10.0, -12.0, -6.0, 6.0],
            d_temp: [-4.0, -4.0, -5.0, 6.0, 8.0, 6.0, -4.0, -4.0],
            shadow_delta_c: 0.010,
            highlight_delta_c: -0.008,
        },
        // Luminous gem / glass highlight: strongest chromatic preservation
        MaterialShadowProfile::GemGloss => MaterialRingConfig {
            kappa: 3.6,
            delta_l_full: 0.26,
            shadow_d_mat: [-18.0, -16.0, -24.0, 20.0, 18.0, 16.0, -14.0, -16.0],
            highlight_d_mat: [16.0, 14.0, 6.0, -14.0, -14.0, -12.0, 12.0, 14.0],
            d_temp: [-5.0, -5.0, -6.0, 6.0, 6.0, 5.0, -5.0, -5.0],
            shadow_delta_c: 0.024,
            highlight_delta_c: -0.006,
        },
    }
}

/// Continuous circular-ring hue-shifted perceptual shading in OKLCH space.
///
/// Exact formulation:
/// - `w_i(h) = exp(κ * (cos(h - h_i) - 1))`
/// - `d(h) = Σ w_i(h) * (d_i_material + t * d_i_temp) / Σ w_i(h)`
/// - `u = smoothstep(0, ΔL_full, |ΔL|)`
/// - `L' = clamp(L + ΔL, 0, 1)`
/// - `h' = wrap(h + u * smoothstep(C_low, C_high, C) * d(h))`
/// - `C_req = max(0, C + u * ΔC_material)`
/// - `(L', C', h') = gamut_map_srgb(L', C_req, h')`
pub fn shade_oklch(
    base: Color,
    delta_l: f32,
    profile: MaterialShadowProfile,
    light_temp: f32,
) -> (Color, ShadingTrace) {
    let input_oklch = rgb_to_oklch(base);
    let cfg = ring_config(profile);
    let t = light_temp.clamp(-1.0, 1.0);
    let h_rad = input_oklch.h_deg.to_radians();

    let anchors = if delta_l < 0.0 {
        &cfg.shadow_d_mat
    } else {
        &cfg.highlight_d_mat
    };

    let mut w_sum = 0.0_f32;
    let mut d_sum = 0.0_f32;
    for i in 0..8 {
        let hi = HUE_ANCHORS_DEG[i].to_radians();
        let w = (cfg.kappa * ((h_rad - hi).cos() - 1.0)).exp();
        let temp_sign = if delta_l < 0.0 { 1.0 } else { -0.6 };
        let di = anchors[i] + temp_sign * t * cfg.d_temp[i];
        w_sum += w;
        d_sum += w * di;
    }
    let d_h = if w_sum > 1e-6 { d_sum / w_sum } else { 0.0 };

    let u = smoothstep(0.0, cfg.delta_l_full, delta_l.abs());
    let c_gate = smoothstep(0.015, 0.065, input_oklch.c);
    let applied_dh = u * c_gate * d_h;

    let l_next = (input_oklch.l + delta_l).clamp(0.0, 1.0);
    let h_next = wrap_deg(input_oklch.h_deg + applied_dh);
    let dc = if delta_l < 0.0 {
        cfg.shadow_delta_c * c_gate
    } else {
        cfg.highlight_delta_c * c_gate
    };
    let c_req = (input_oklch.c + u * dc).max(0.0);

    let mapped = gamut_map_srgb(l_next, c_req, h_next, base.a);
    let out_oklch = rgb_to_oklch(mapped.color);
    let trace = ShadingTrace {
        input_hex: base.to_hex(),
        output_hex: mapped.color.to_hex(),
        input_oklch,
        output_oklch: out_oklch,
        c_req,
        c_mapped: mapped.c_mapped,
        gamut_clipped: mapped.gamut_clipped,
        delta_h_deg: applied_dh,
        delta_l,
    };
    (mapped.color, trace)
}

// ---------------------------------------------------------------------------
// Unified Resolved Control Style (`color_policy_version >= 2`)
// Single source of truth consumed identically by `layout`, `baker`, and `linter`.
// ---------------------------------------------------------------------------

/// Semantic control class handled by the unified v2 style resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlStyleKind {
    TitlePlaque,
    TabActive,
    TabInactive,
    ButtonPrimary,
    ButtonSecondary,
    ButtonDanger,
    ButtonGhost,
    BadgeStatus,
    ProgressBar,
}

/// Complete resolved paint & text specification for a UI control.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedControlStyle {
    pub kind: ControlStyleKind,
    pub fill_top: Color,
    pub fill_mid: Color,
    pub fill_bot: Color,
    pub thick_lip: Color,
    pub border: Color,
    pub text_fg: Color,
    pub text_stroke: Option<Color>,
    pub text_stroke_px: f32,
    pub text_shadow_dy: f32,
    pub fallback_dark_ink: Color,
    pub solid_wcag_med: f32,
    pub solid_wcag_worst: f32,
    pub apca_lc_med: f32,
    pub policy_branch: String,
    pub lip_trace: ShadingTrace,
}

/// Resolve chromatic dark ink derived harmoniously from the theme's ink or surface hue.
pub fn theme_chromatic_dark_ink(fill: Color, style: &StyleDNA) -> Color {
    let ink = style.palette.text_primary.with_alpha(255);
    if ink.relative_luminance() < 0.08 && contrast_ratio(ink, fill) >= 4.5 {
        return ink;
    }
    // Derive a deep hue-harmonized chromatic espresso/slate from the fill itself.
    let ok = rgb_to_oklch(fill);
    let c_dark = (ok.c * 0.45).min(0.055);
    let mapped = gamut_map_srgb(0.20, c_dark, ok.h_deg, 255);
    if contrast_ratio(mapped.color, fill) >= 4.5 {
        mapped.color
    } else {
        Color::rgb(26, 20, 16)
    }
}

/// Resolve a crisp chromatic outline stroke color for white text over `fill`.
pub fn chromatic_stroke_for_white_text(
    fill: Color,
    profile: MaterialShadowProfile,
) -> Color {
    let (shaded, _) = shade_oklch(fill, -0.34, profile, 0.35);
    let ok = rgb_to_oklch(shaded);
    // Ensure strong contrast between pure white text and stroke ring (>= 7.5:1 nominal)
    let target_l = ok.l.min(0.35);
    gamut_map_srgb(target_l, ok.c.clamp(0.04, 0.11), ok.h_deg, 255).color
}

/// Unified v2 style resolver shared by `layout`, `baker`, and `linter` when
/// `style.hierarchy.color_policy_version >= 2`.
///
/// Key guarantees:
/// - **NEVER** applies legacy `darken(0.24..0.58)` to bright game fills.
/// - Derives top/bottom gradient & 2.5D thick lip via continuous OKLCH `shade_oklch`.
/// - Implements the verified Hybrid V1+V2 policy:
///   - Compact status/count/progress text (`BadgeStatus`, `ProgressBar`) defaults to bright fill
///     + clean dark chromatic ink (`stroke = None`, solid WCAG >= 4.5).
///   - Display/hero controls (`TitlePlaque`, `TabActive`, `ButtonSecondary` on mid-bright jewel
///     fills when `prefer_stroked_white` is true and `font_px >= 18.0`) permit white text with
///     calibrated chromatic stroke while preserving a deterministic `fallback_dark_ink`.
pub fn resolve_control_style_v2(
    kind: ControlStyleKind,
    raw_fill: Color,
    font_px: f32,
    prefer_stroked_white: bool,
    state: InteractionState,
    style: &StyleDNA,
) -> ResolvedControlStyle {
    let mat = match kind {
        ControlStyleKind::TitlePlaque => MaterialShadowProfile::WoodCedar,
        ControlStyleKind::TabInactive | ControlStyleKind::ButtonGhost => {
            MaterialShadowProfile::ParchmentPaper
        }
        _ => style.effective_shadow_material(),
    };
    let light_temp = match style.effective_luminance_key() {
        LuminanceKey::HighKeySunlit => 0.45,
        LuminanceKey::SplitChiaroscuro => 0.15,
        LuminanceKey::LowKeyLuminous => -0.35,
    };

    // Preserve the artist's luminous fill; only apply subtle state shifts via OKLCH.
    let fill_mid = match state {
        InteractionState::Normal => raw_fill,
        InteractionState::Hover => shade_oklch(raw_fill, 0.055, mat, light_temp).0,
        InteractionState::Pressed => shade_oklch(raw_fill, -0.075, mat, light_temp).0,
        InteractionState::Disabled => {
            let ok = rgb_to_oklch(raw_fill);
            gamut_map_srgb(ok.l.clamp(0.45, 0.78), ok.c * 0.28, ok.h_deg, raw_fill.a).color
        }
    };

    let (fill_top, _) = shade_oklch(fill_mid, 0.07, mat, light_temp);
    let (fill_bot, _) = shade_oklch(fill_mid, -0.08, mat, light_temp);
    let (thick_lip, lip_trace) = shade_oklch(fill_mid, -0.18, mat, light_temp);
    let border = if style.has_ink_outline() {
        style.effective_ink_outline_color()
    } else {
        thick_lip
    };

    let pure_white = Color::rgb(255, 253, 246);
    let dark_ink = theme_chromatic_dark_ink(fill_mid, style);
    let cr_dark_mid = contrast_ratio(dark_ink, fill_mid);
    let cr_dark_worst = cr_dark_mid
        .min(contrast_ratio(dark_ink, fill_top))
        .min(contrast_ratio(dark_ink, fill_bot));
    let cr_white_mid = contrast_ratio(pure_white, fill_mid);
    let cr_white_worst = cr_white_mid
        .min(contrast_ratio(pure_white, fill_top))
        .min(contrast_ratio(pure_white, fill_bot));

    let is_compact_role = matches!(
        kind,
        ControlStyleKind::BadgeStatus | ControlStyleKind::ProgressBar
    );
    let allow_stroked_white = !is_compact_role
        && prefer_stroked_white
        && font_px >= 18.0
        && state != InteractionState::Disabled;

    let (text_fg, text_stroke, text_stroke_px, text_shadow_dy, branch) =
        if state == InteractionState::Disabled {
            (style.palette.text_disabled, None, 0.0, 0.0, "v2_disabled")
        } else if cr_white_worst >= 4.5 && cr_white_mid >= cr_dark_mid {
            (pure_white, None, 0.0, 0.0, "v2_clean_white_on_dark")
        } else if allow_stroked_white && fill_mid.relative_luminance() < 0.55 {
            // Display/Hero jewel fill (e.g. sunlit teal tab/CTA or cedar title plaque):
            // preserve bright fill and add calibrated chromatic stroke + 2.5D shadow.
            let stroke_col = chromatic_stroke_for_white_text(fill_mid, mat);
            let sw = (font_px * 0.125).clamp(2.2, 8.0);
            let dy = (font_px * 0.08).clamp(1.4, 5.0);
            (
                pure_white,
                Some(stroke_col),
                sw,
                dy,
                "v2_display_white_stroked",
            )
        } else if cr_dark_worst >= 4.5 || cr_dark_mid >= cr_white_mid {
            // Hybrid V1 default for bright fills & compact 13-15px CJK badges/progress!
            (dark_ink, None, 0.0, 0.0, "v2_clean_dark_on_bright")
        } else {
            (pure_white, None, 0.0, 0.0, "v2_white_fallback")
        };

    let solid_wcag_med = contrast_ratio(text_fg, fill_mid);
    let solid_wcag_worst = solid_wcag_med
        .min(contrast_ratio(text_fg, fill_top))
        .min(contrast_ratio(text_fg, fill_bot));
    let apca_lc_med = apca_lc(text_fg, fill_mid);

    ResolvedControlStyle {
        kind,
        fill_top,
        fill_mid,
        fill_bot,
        thick_lip,
        border,
        text_fg,
        text_stroke,
        text_stroke_px,
        text_shadow_dy,
        fallback_dark_ink: dark_ink,
        solid_wcag_med,
        solid_wcag_worst,
        apca_lc_med,
        policy_branch: branch.to_owned(),
        lip_trace,
    }
}

/// Convenience helper for v2 `Button` colors delegating to [`resolve_control_style_v2`] at `1.0×` scale.
pub fn resolve_button_style_v2(
    variant: ButtonVariant,
    state: InteractionState,
    parent_bg: Color,
    style: &StyleDNA,
) -> ResolvedControlStyle {
    resolve_button_style_v2_scaled(variant, state, parent_bg, style, 1.0)
}

/// HiDPI-aware v2 `Button` style resolver: divides `style.typography.body_size` by `preview_scale`
/// so logical `font_px >= 18.0` policy branching is strictly invariant between 1× and 2×/3× bakes.
pub fn resolve_button_style_v2_scaled(
    variant: ButtonVariant,
    state: InteractionState,
    parent_bg: Color,
    style: &StyleDNA,
    preview_scale: f32,
) -> ResolvedControlStyle {
    let ps = preview_scale.clamp(0.25, 3.0);
    let (kind, raw, prefer_white) = match variant {
        ButtonVariant::Primary => (
            ControlStyleKind::ButtonPrimary,
            style.palette.accent_primary,
            style.palette.accent_primary.relative_luminance() < 0.45,
        ),
        ButtonVariant::Secondary => (
            ControlStyleKind::ButtonSecondary,
            style.palette.surface_elevated,
            true,
        ),
        ButtonVariant::Danger => (ControlStyleKind::ButtonDanger, style.palette.danger, true),
        ButtonVariant::Ghost => (
            ControlStyleKind::ButtonGhost,
            style.palette.bg_secondary.over(parent_bg),
            false,
        ),
    };
    resolve_control_style_v2(
        kind,
        raw.over(parent_bg),
        style.typography.body_size / ps,
        prefer_white,
        state,
        style,
    )
}

/// Convenience helper for v2 `ProgressBar` fill color (preserves luminous green/teal/gold without `darken(0.45)`!).
pub fn resolve_progress_fill_v2(fill_style: ProgressStyle, style: &StyleDNA) -> Color {
    match fill_style {
        ProgressStyle::Health => style.palette.danger,
        ProgressStyle::Mana => style.palette.accent_secondary,
        ProgressStyle::Energy => style.palette.success,
        ProgressStyle::Xp => style.palette.accent_primary,
        ProgressStyle::Accent => style.palette.accent_primary,
    }
}

// ---------------------------------------------------------------------------
// Real-Pixel Glyph & Contour-Normal Stroke-Ring Legibility Inspector
// ---------------------------------------------------------------------------

/// Detailed per-pixel legibility report separating standard solid contrast from game glyph quality.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlyphLegibilityReport {
    pub widget_id: String,
    pub font_px: f32,
    pub nominal_stroke_px: f32,
    pub shadow_dy_px: f32,
    pub face_pixel_count: usize,
    /// Per-pixel solid contrast (`face_fg` vs exact underlying pixel in `bg_only`).
    pub solid_wcag_min: f32,
    pub solid_wcag_p05: f32,
    pub solid_wcag_p10: f32,
    pub solid_wcag_median: f32,
    pub apca_lc_p10: f32,
    pub apca_lc_median: f32,
    /// Longest horizontal contiguous run of glyph pixels with solid WCAG < 4.5 (catches progress boundary crossings).
    pub longest_low_contrast_run_px: usize,
    /// Contour-normal stroke inspection (populated when `nominal_stroke_px > 0`).
    pub stroke_effective_coverage_pct: f32,
    pub stroke_longest_gap_px: usize,
    pub stroke_p10_fg_vs_stroke: f32,
    pub stroke_p10_stroke_vs_bg: f32,
    /// Diagnostic ONLY: darkest peak on ring (explicitly NOT used as pass criterion!).
    pub diag_darkest_peak_fg_vs_stroke: f32,
    /// Fixed-bbox inner-counter metrics (measured inside common unstroked glyph face bbox!).
    pub fixed_bbox_open_ratio_pct: f32,
    pub narrowest_inner_channel_p10_px: f32,
    /// Independent standard vs game-glyph verdicts.
    pub standard_solid_passed: bool,
    pub game_glyph_quality_passed: bool,
    pub recommend_fallback_dark_ink: bool,
}

#[inline]
fn rgba_px_color(img: &RgbaImage, x: u32, y: u32) -> Color {
    let p = img.get_pixel(x, y).0;
    Color::rgba(p[0], p[1], p[2], p[3])
}

#[inline]
fn quantile_sorted(sorted: &[f32], q: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len().saturating_sub(1)) as f32 * q.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Inspect real rendered glyph legibility from the exact same render path:
/// - `bg_only`: background image rendered WITHOUT the text
/// - `face_alpha`: unstroked glyph face alpha mask (`width * height`, `[0..=255]`)
/// - `final_img`: final rendered image WITH text (and optional stroke/shadow)
/// - `outer_stroke_px`: effective stroke width visible OUTSIDE the glyph face contour
///   (for SVG `paint-order="stroke fill"` centered stroke, this is `stroke_width * 0.5`).
#[allow(clippy::too_many_arguments)]
pub fn inspect_glyph_legibility_pixels(
    widget_id: &str,
    bg_only: &RgbaImage,
    face_alpha: &[u8],
    final_img: &RgbaImage,
    nominal_fg: Color,
    font_px: f32,
    outer_stroke_px: f32,
    shadow_dy_px: f32,
) -> GlyphLegibilityReport {
    let w = bg_only.width() as usize;
    let h = bg_only.height() as usize;
    let total = w * h;

    let mut solid_wcags: Vec<f32> = Vec::new();
    let mut apcas: Vec<f32> = Vec::new();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut longest_low_run = 0usize;

    let mut face_bin = vec![false; total];
    for y in 0..h {
        let mut cur_run = 0usize;
        for x in 0..w {
            let idx = y * w + x;
            let a = face_alpha.get(idx).copied().unwrap_or(0);
            if a >= 140 {
                face_bin[idx] = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                let bg_c = rgba_px_color(bg_only, x as u32, y as u32);
                let cr = contrast_ratio(nominal_fg, bg_c);
                solid_wcags.push(cr);
                apcas.push(apca_lc(nominal_fg, bg_c));
                if cr < 4.5 {
                    cur_run += 1;
                    longest_low_run = longest_low_run.max(cur_run);
                } else {
                    cur_run = 0;
                }
            } else {
                cur_run = 0;
            }
        }
    }

    if solid_wcags.is_empty() {
        return GlyphLegibilityReport {
            widget_id: widget_id.to_owned(),
            font_px,
            nominal_stroke_px: outer_stroke_px,
            shadow_dy_px,
            face_pixel_count: 0,
            solid_wcag_min: 0.0,
            solid_wcag_p05: 0.0,
            solid_wcag_p10: 0.0,
            solid_wcag_median: 0.0,
            apca_lc_p10: 0.0,
            apca_lc_median: 0.0,
            longest_low_contrast_run_px: 0,
            stroke_effective_coverage_pct: 0.0,
            stroke_longest_gap_px: 0,
            stroke_p10_fg_vs_stroke: 0.0,
            stroke_p10_stroke_vs_bg: 0.0,
            diag_darkest_peak_fg_vs_stroke: 0.0,
            fixed_bbox_open_ratio_pct: 0.0,
            narrowest_inner_channel_p10_px: 0.0,
            standard_solid_passed: false,
            game_glyph_quality_passed: false,
            recommend_fallback_dark_ink: false,
        };
    }

    solid_wcags.sort_by(f32::total_cmp);
    apcas.sort_by(|a, b| a.abs().total_cmp(&b.abs()));

    let solid_wcag_min = solid_wcags[0];
    let solid_wcag_p05 = quantile_sorted(&solid_wcags, 0.05);
    let solid_wcag_p10 = quantile_sorted(&solid_wcags, 0.10);
    let solid_wcag_median = quantile_sorted(&solid_wcags, 0.50);
    let apca_lc_p10 = quantile_sorted(&apcas, 0.10);
    let apca_lc_median = quantile_sorted(&apcas, 0.50);

    // Fixed unstroked face bounding box open-interior & narrowest-channel EDT check!
    let bw = max_x.saturating_sub(min_x) + 1;
    let bh = max_y.saturating_sub(min_y) + 1;
    let mut open_mask_f32 = vec![0.0_f32; bw * bh];
    let mut open_count = 0usize;
    for ly in 0..bh {
        let y = min_y + ly;
        for lx in 0..bw {
            let x = min_x + lx;
            let bg_c = rgba_px_color(bg_only, x as u32, y as u32);
            let fin_c = rgba_px_color(final_img, x as u32, y as u32);
            let delta = oklab_delta_e(bg_c, fin_c);
            let is_open = !face_bin[y * w + x] && delta < 0.055;
            if is_open {
                open_count += 1;
                open_mask_f32[ly * bw + lx] = 1.0;
            }
        }
    }
    let fixed_bbox_open_ratio_pct = (open_count as f32 / (bw * bh).max(1) as f32) * 100.0;

    // EDT on open pixels inside the fixed unstroked bbox -> measures narrowest inter-stroke channel!
    let mut ink_seeds = vec![false; bw * bh];
    for i in 0..(bw * bh) {
        ink_seeds[i] = open_mask_f32[i] < 0.5;
    }
    let edt_open = edt_2d(&ink_seeds, bw, bh);
    let mut open_widths: Vec<f32> = edt_open
        .iter()
        .enumerate()
        .filter(|(i, _)| !ink_seeds[*i])
        .map(|(_, &d)| d)
        .collect();
    open_widths.sort_by(f32::total_cmp);
    let narrowest_inner_channel_p10_px = quantile_sorted(&open_widths, 0.10);

    // Contour-normal stroke ring audit (only when stroke is active)
    let mut stroke_effective_coverage_pct = 0.0_f32;
    let mut stroke_longest_gap_px = 0usize;
    let mut stroke_p10_fg_vs_stroke = 0.0_f32;
    let mut stroke_p10_stroke_vs_bg = 0.0_f32;
    let mut diag_darkest_peak_fg_vs_stroke = 0.0_f32;

    if outer_stroke_px > 0.2 {
        // Compute signed distance outside the face contour for outward normal estimation
        let edt_out = edt_2d(&face_bin, w, h);
        let max_probe = outer_stroke_px.ceil().clamp(1.0, 6.0) as i32;
        let mut fg_vs_stroke_samples: Vec<f32> = Vec::new();
        let mut stroke_vs_bg_samples: Vec<f32> = Vec::new();
        let mut total_boundary = 0usize;
        let mut covered_boundary = 0usize;
        let mut uncovered_mask = vec![false; total];
        let mut uncovered_coords: Vec<(usize, usize)> = Vec::new();

        for y in min_y.saturating_sub(1)..=(max_y + 1).min(h - 1) {
            for x in min_x.saturating_sub(1)..=(max_x + 1).min(w - 1) {
                if !face_bin[y * w + x] {
                    continue;
                }
                // Boundary check: any 4-neighbor outside face_bin
                let is_boundary = (x > 0 && !face_bin[y * w + (x - 1)])
                    || (x + 1 < w && !face_bin[y * w + (x + 1)])
                    || (y > 0 && !face_bin[(y - 1) * w + x])
                    || (y + 1 < h && !face_bin[(y + 1) * w + x]);
                if !is_boundary {
                    continue;
                }
                // Estimate outward normal via gradient of edt_out.
                // On 1px thin strokes where opposing exterior neighbors cancel central diffs (`glen < 1e-4`),
                // fall back to probing all exterior 4-neighbor directions instead of dropping the boundary pixel.
                let gx = edt_out[y * w + (x + 1).min(w - 1)]
                    - edt_out[y * w + x.saturating_sub(1)];
                let gy = edt_out[(y + 1).min(h - 1) * w + x]
                    - edt_out[y.saturating_sub(1) * w + x];
                let glen = gx.hypot(gy);
                let mut probe_dirs = [(0.0_f32, 0.0_f32); 4];
                let mut dir_count = 0usize;
                if glen >= 1e-4 {
                    probe_dirs[0] = (gx / glen, gy / glen);
                    dir_count = 1;
                } else {
                    for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let nx_i = x as i32 + dx;
                        let ny_i = y as i32 + dy;
                        if nx_i >= 0
                            && ny_i >= 0
                            && nx_i < w as i32
                            && ny_i < h as i32
                            && !face_bin[ny_i as usize * w + nx_i as usize]
                        {
                            probe_dirs[dir_count] = (dx as f32, dy as f32);
                            dir_count += 1;
                        }
                    }
                    if dir_count == 0 {
                        continue;
                    }
                }
                total_boundary += 1;
                let bg_at_face = rgba_px_color(bg_only, x as u32, y as u32);
                let local_solid_cr = contrast_ratio(nominal_fg, bg_at_face);

                // Walk along each outward normal strictly within [1, max_probe] (actual outer stroke width).
                // When multiple exterior directions exist on a 1px thin stroke, require every exterior side
                // to be covered (tracking the worst-case exterior side) so one-sided stroke gaps are caught.
                let mut all_dirs_covered = true;
                let mut worst_dir_fg_strk = f32::INFINITY;
                let mut worst_dir_strk_bg = f32::INFINITY;
                let mut any_stroke_px = false;

                for &(nx, ny) in &probe_dirs[..dir_count] {
                    let mut best_local_fg_strk = 1.0_f32;
                    let mut best_local_strk_bg = 1.0_f32;
                    let mut found_stroke_px = false;
                    for step in 1..=max_probe {
                        let sx = (x as f32 + nx * step as f32).round() as i32;
                        let sy = (y as f32 + ny * step as f32).round() as i32;
                        if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
                            continue;
                        }
                        let su = sx as usize;
                        let sv = sy as usize;
                        if face_bin[sv * w + su] {
                            continue;
                        }
                        let bg_c = rgba_px_color(bg_only, su as u32, sv as u32);
                        let fin_c = rgba_px_color(final_img, su as u32, sv as u32);
                        // Must actually differ from bg to count as an effective rendered stroke pixel
                        if oklab_delta_e(bg_c, fin_c) < 0.04 {
                            continue;
                        }
                        let cr_fs = contrast_ratio(nominal_fg, fin_c);
                        let cr_sb = contrast_ratio(fin_c, bg_c);
                        if cr_fs > best_local_fg_strk {
                            best_local_fg_strk = cr_fs;
                            best_local_strk_bg = cr_sb;
                            found_stroke_px = true;
                        }
                    }
                    if found_stroke_px {
                        any_stroke_px = true;
                        diag_darkest_peak_fg_vs_stroke =
                            diag_darkest_peak_fg_vs_stroke.max(best_local_fg_strk);
                        worst_dir_fg_strk = worst_dir_fg_strk.min(best_local_fg_strk);
                        worst_dir_strk_bg = worst_dir_strk_bg.min(best_local_strk_bg);
                        if !(best_local_fg_strk >= 4.0
                            && (best_local_strk_bg >= 1.20 || local_solid_cr >= 4.5))
                        {
                            all_dirs_covered = false;
                        }
                    } else if local_solid_cr < 4.5 {
                        all_dirs_covered = false;
                    }
                }
                if any_stroke_px {
                    fg_vs_stroke_samples.push(worst_dir_fg_strk);
                    stroke_vs_bg_samples.push(worst_dir_strk_bg);
                }
                let is_covered = all_dirs_covered;
                if is_covered {
                    covered_boundary += 1;
                } else {
                    uncovered_mask[y * w + x] = true;
                    uncovered_coords.push((x, y));
                }
            }
        }

        if total_boundary > 0 {
            stroke_effective_coverage_pct =
                (covered_boundary as f32 / total_boundary as f32) * 100.0;
            // Exact 8-connected uncovered perimeter cluster length (rotation & glyph invariant!)
            let mut visited = vec![false; total];
            let mut queue: Vec<(usize, usize)> = Vec::new();
            for &(ux, uy) in &uncovered_coords {
                let start_idx = uy * w + ux;
                if visited[start_idx] {
                    continue;
                }
                visited[start_idx] = true;
                queue.clear();
                queue.push((ux, uy));
                let mut head = 0usize;
                while head < queue.len() {
                    let (cx, cy) = queue[head];
                    head += 1;
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx = cx as i32 + dx;
                            let ny = cy as i32 + dy;
                            if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                                let nidx = ny as usize * w + nx as usize;
                                if uncovered_mask[nidx] && !visited[nidx] {
                                    visited[nidx] = true;
                                    queue.push((nx as usize, ny as usize));
                                }
                            }
                        }
                    }
                }
                stroke_longest_gap_px = stroke_longest_gap_px.max(queue.len());
            }
        }
        fg_vs_stroke_samples.sort_by(f32::total_cmp);
        stroke_vs_bg_samples.sort_by(f32::total_cmp);
        stroke_p10_fg_vs_stroke = quantile_sorted(&fg_vs_stroke_samples, 0.10);
        stroke_p10_stroke_vs_bg = quantile_sorted(&stroke_vs_bg_samples, 0.10);
    }

    let solid_req = if font_px >= 24.0 { 3.0 } else { 4.5 };
    let standard_solid_passed = solid_wcag_p10 >= solid_req;
    let game_glyph_quality_passed = if outer_stroke_px > 0.2 {
        // Never pass on darkest peak alone; require high perimeter coverage, bounded gap,
        // solid p10 stroke contrast, and unchoked fixed-bbox inner counter space.
        stroke_effective_coverage_pct >= 72.0
            && stroke_longest_gap_px <= (font_px * 0.45).round().max(5.0) as usize
            && stroke_p10_fg_vs_stroke >= 3.8
            && fixed_bbox_open_ratio_pct >= 24.0
    } else {
        standard_solid_passed
    };

    GlyphLegibilityReport {
        widget_id: widget_id.to_owned(),
        font_px,
        nominal_stroke_px: outer_stroke_px,
        shadow_dy_px,
        face_pixel_count: solid_wcags.len(),
        solid_wcag_min,
        solid_wcag_p05,
        solid_wcag_p10,
        solid_wcag_median,
        apca_lc_p10,
        apca_lc_median,
        longest_low_contrast_run_px: longest_low_run,
        stroke_effective_coverage_pct,
        stroke_longest_gap_px,
        stroke_p10_fg_vs_stroke,
        stroke_p10_stroke_vs_bg,
        diag_darkest_peak_fg_vs_stroke,
        fixed_bbox_open_ratio_pct,
        narrowest_inner_channel_p10_px,
        standard_solid_passed,
        game_glyph_quality_passed,
        recommend_fallback_dark_ink: !game_glyph_quality_passed && outer_stroke_px > 0.2,
    }
}

// ---------------------------------------------------------------------------
// Milestone 2A: Hybrid Agent-Region + Pure-Rust Fallback OKLab Reference Extractor
// ---------------------------------------------------------------------------

/// Six orthogonal semantic roles for game UI color decomposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticColorRole {
    Backdrop,
    Anchor,
    Stage,
    AccentPrimary,
    AccentSecondary,
    AccentPositive,
    AccentDanger,
    Rarity,
    Ink,
    Unassigned,
}

/// Pixel bounding box `[x, y, width, height]` in source image coordinates.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Agent/VLM or manual semantic region annotation passed into `extract_palette_from_image`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticRegionSpec {
    #[serde(default)]
    pub label: String,
    pub role: SemanticColorRole,
    #[serde(default)]
    pub state: Option<String>,
    pub rect: PixelRect,
    #[serde(default = "default_confidence")]
    pub confidence: f32,
    #[serde(default)]
    pub exclude_rects: Vec<PixelRect>,
}

const fn default_confidence() -> f32 {
    0.9
}

/// Extracted color statistics for one semantic region or discovered cluster.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedRoleColor {
    pub label: String,
    pub role: SemanticColorRole,
    pub state: Option<String>,
    pub source_rect: PixelRect,
    pub sample_count: usize,
    pub coverage_pct: f32,
    pub representative_hex: String,
    pub gradient_top_hex: String,
    pub gradient_mid_hex: String,
    pub gradient_bot_hex: String,
    pub luma_srgb_med: f32,
    pub relative_y_med: f32,
    pub oklab_l_p10: f32,
    pub oklab_l_p50: f32,
    pub oklab_l_p90: f32,
    pub oklab_c_p50: f32,
    pub oklab_c_p90: f32,
    pub oklab_h_deg: f32,
    pub confidence: f32,
    pub low_confidence: bool,
}

/// Complete reference color extraction output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceExtractionReport {
    pub image_width: u32,
    pub image_height: u32,
    pub mode: String,
    pub detected_screen_rect: PixelRect,
    pub inferred_luminance_key: LuminanceKey,
    pub roles: Vec<ExtractedRoleColor>,
    pub warnings: Vec<String>,
}

fn rect_contains(r: PixelRect, x: u32, y: u32) -> bool {
    x >= r.x && x < r.x.saturating_add(r.w) && y >= r.y && y < r.y.saturating_add(r.h)
}

/// Detect the active game frame inside a stitched portfolio / Eagle canvas by trimming
/// near-uniform dark/white outer letterbox bands.
pub fn detect_inner_screen_rect(img: &RgbaImage) -> PixelRect {
    let w = img.width();
    let h = img.height();
    if w < 32 || h < 32 {
        return PixelRect { x: 0, y: 0, w, h };
    }
    let row_std = |y: u32| -> f32 {
        let mut sum = 0.0_f32;
        let mut sq = 0.0_f32;
        let step = (w / 64).max(1);
        let mut n = 0.0_f32;
        let mut x = 0u32;
        while x < w {
            let l = luma_srgb(rgba_px_color(img, x, y));
            sum += l;
            sq += l * l;
            n += 1.0;
            x += step;
        }
        let mean = sum / n.max(1.0);
        (sq / n.max(1.0) - mean * mean).max(0.0).sqrt()
    };
    let col_std = |x: u32| -> f32 {
        let mut sum = 0.0_f32;
        let mut sq = 0.0_f32;
        let step = (h / 64).max(1);
        let mut n = 0.0_f32;
        let mut y = 0u32;
        while y < h {
            let l = luma_srgb(rgba_px_color(img, x, y));
            sum += l;
            sq += l * l;
            n += 1.0;
            y += step;
        }
        let mean = sum / n.max(1.0);
        (sq / n.max(1.0) - mean * mean).max(0.0).sqrt()
    };

    let mut y0 = 0u32;
    while y0 < h / 4 && row_std(y0) < 0.025 {
        y0 += 1;
    }
    let mut y1 = h.saturating_sub(1);
    while y1 > h * 3 / 4 && row_std(y1) < 0.025 {
        y1 = y1.saturating_sub(1);
    }
    let mut x0 = 0u32;
    while x0 < w / 4 && col_std(x0) < 0.025 {
        x0 += 1;
    }
    let mut x1 = w.saturating_sub(1);
    while x1 > w * 3 / 4 && col_std(x1) < 0.025 {
        x1 = x1.saturating_sub(1);
    }
    PixelRect {
        x: x0,
        y: y0,
        w: x1.saturating_sub(x0) + 1,
        h: y1.saturating_sub(y0) + 1,
    }
}

/// Robustly cluster a list of OKLab samples into 2 clusters and return the dominant cluster center
/// (eliminates stray text / outline / icon contamination inside a region box).
fn dominant_oklab_cluster(samples: &[(Oklab, f32)]) -> (Oklab, usize) {
    if samples.is_empty() {
        return (Oklab { l: 0.5, a: 0.0, b: 0.0 }, 0);
    }
    if samples.len() < 8 {
        let mut l = 0.0;
        let mut a = 0.0;
        let mut b = 0.0;
        for &(s, _) in samples {
            l += s.l;
            a += s.a;
            b += s.b;
        }
        let n = samples.len() as f32;
        return (Oklab { l: l / n, a: a / n, b: b / n }, samples.len());
    }

    // Seed k=2 at 20th and 80th percentile of lightness (deterministic!)
    let mut by_l: Vec<Oklab> = samples.iter().map(|&(s, _)| s).collect();
    by_l.sort_by(|x, y| x.l.total_cmp(&y.l));
    let mut c0 = by_l[by_l.len() / 5];
    let mut c1 = by_l[(by_l.len() * 4) / 5];

    let mut count0 = 0usize;
    let mut count1 = 0usize;
    for _ in 0..8 {
        let mut s0 = [0.0_f32; 3];
        let mut s1 = [0.0_f32; 3];
        let mut w0 = 0.0_f32;
        let mut w1 = 0.0_f32;
        count0 = 0;
        count1 = 0;
        for &(s, wt) in samples {
            let d0 = (s.l - c0.l).powi(2) + (s.a - c0.a).powi(2) + (s.b - c0.b).powi(2);
            let d1 = (s.l - c1.l).powi(2) + (s.a - c1.a).powi(2) + (s.b - c1.b).powi(2);
            if d0 <= d1 {
                s0[0] += s.l * wt;
                s0[1] += s.a * wt;
                s0[2] += s.b * wt;
                w0 += wt;
                count0 += 1;
            } else {
                s1[0] += s.l * wt;
                s1[1] += s.a * wt;
                s1[2] += s.b * wt;
                w1 += wt;
                count1 += 1;
            }
        }
        if w0 > 1e-5 {
            c0 = Oklab { l: s0[0] / w0, a: s0[1] / w0, b: s0[2] / w0 };
        }
        if w1 > 1e-5 {
            c1 = Oklab { l: s1[0] / w1, a: s1[1] / w1, b: s1[2] / w1 };
        }
    }
    if count0 >= count1 {
        (c0, count0)
    } else {
        (c1, count1)
    }
}

fn summarize_region(
    img: &RgbaImage,
    spec: &SemanticRegionSpec,
    total_img_px: f32,
) -> ExtractedRoleColor {
    let w = img.width();
    let h = img.height();
    let rx0 = spec.rect.x.min(w.saturating_sub(1));
    let ry0 = spec.rect.y.min(h.saturating_sub(1));
    let rx1 = spec.rect.x.saturating_add(spec.rect.w).min(w);
    let ry1 = spec.rect.y.saturating_add(spec.rect.h).min(h);
    let rw = rx1.saturating_sub(rx0);
    let rh = ry1.saturating_sub(ry0);

    // Erode inward to dodge outer borders & anti-aliased strokes!
    let erode_x = ((rw as f32) * 0.06).round().clamp(1.0, 6.0) as u32;
    let erode_y = ((rh as f32) * 0.06).round().clamp(1.0, 6.0) as u32;
    let ix0 = (rx0 + erode_x).min(rx1);
    let iy0 = (ry0 + erode_y).min(ry1);
    let ix1 = rx1.saturating_sub(erode_x).max(ix0);
    let iy1 = ry1.saturating_sub(erode_y).max(iy0);

    let area_u64 = u64::from(rw).saturating_mul(u64::from(rh));
    let step = ((area_u64 / 4096).isqrt() as u32).max(1);
    let mut raw_samples: Vec<(Oklab, f32, f32)> = Vec::new(); // (lab, grad, rel_y_pos)

    let mut y = iy0;
    while y < iy1 {
        let rel_y = (y - iy0) as f32 / (iy1.saturating_sub(iy0)).max(1) as f32;
        let mut x = ix0;
        while x < ix1 {
            if spec.exclude_rects.iter().any(|ex| rect_contains(*ex, x, y)) {
                x += step;
                continue;
            }
            let c = rgba_px_color(img, x, y);
            if c.a == 0 {
                x += step;
                continue;
            }
            let lab = srgb_to_oklab(c);
            let cx_r = rgba_px_color(img, (x + 1).min(w - 1), y);
            let cy_d = rgba_px_color(img, x, (y + 1).min(h - 1));
            let grad = oklab_delta_e(c, cx_r).hypot(oklab_delta_e(c, cy_d));
            raw_samples.push((lab, grad, rel_y));
            x += step;
        }
        y += step;
    }

    // Keep low-gradient flat samples (below 70th percentile gradient) to reject text/ornaments!
    let mut grads: Vec<f32> = raw_samples.iter().map(|s| s.1).collect();
    grads.sort_by(f32::total_cmp);
    let grad_cut = quantile_sorted(&grads, 0.70).max(0.035);
    let filtered: Vec<(Oklab, f32)> = raw_samples
        .iter()
        .filter(|s| s.1 <= grad_cut)
        .map(|s| (s.0, 1.0))
        .collect();
    let active = if filtered.len() >= 16 {
        filtered
    } else {
        raw_samples.iter().map(|s| (s.0, 1.0)).collect()
    };

    let (center, dom_cnt) = dominant_oklab_cluster(&active);
    let c_center = center.a.hypot(center.b);
    let h_deg = wrap_deg(center.b.atan2(center.a).to_degrees());
    let rep_color = gamut_map_srgb(center.l, c_center, h_deg, 255).color;

    // Cross-section gradient top/mid/bot estimates
    let band_color = |lo: f32, hi: f32| -> Color {
        let sub: Vec<(Oklab, f32)> = raw_samples
            .iter()
            .filter(|s| s.1 <= grad_cut && s.2 >= lo && s.2 <= hi)
            .map(|s| (s.0, 1.0))
            .collect();
        if sub.is_empty() {
            return rep_color;
        }
        let (bc, _) = dominant_oklab_cluster(&sub);
        gamut_map_srgb(bc.l, bc.a.hypot(bc.b), wrap_deg(bc.b.atan2(bc.a).to_degrees()), 255).color
    };

    let mut ls: Vec<f32> = active.iter().map(|s| s.0.l).collect();
    let mut cs: Vec<f32> = active.iter().map(|s| s.0.a.hypot(s.0.b)).collect();
    ls.sort_by(f32::total_cmp);
    cs.sort_by(f32::total_cmp);

    let low_conf = active.len() < 40 || spec.confidence < 0.55 || dom_cnt < 20;
    let eff_conf = if low_conf {
        spec.confidence.min(0.45)
    } else {
        spec.confidence
    };

    ExtractedRoleColor {
        label: if spec.label.is_empty() {
            format!("{:?}", spec.role)
        } else {
            spec.label.clone()
        },
        role: spec.role,
        state: spec.state.clone(),
        source_rect: spec.rect,
        sample_count: active.len(),
        coverage_pct: (area_u64 as f32 / total_img_px.max(1.0)) * 100.0,
        representative_hex: rep_color.to_hex(),
        gradient_top_hex: band_color(0.0, 0.30).to_hex(),
        gradient_mid_hex: band_color(0.35, 0.65).to_hex(),
        gradient_bot_hex: band_color(0.70, 1.0).to_hex(),
        luma_srgb_med: luma_srgb(rep_color),
        relative_y_med: relative_luminance_y(rep_color),
        oklab_l_p10: quantile_sorted(&ls, 0.10),
        oklab_l_p50: quantile_sorted(&ls, 0.50),
        oklab_l_p90: quantile_sorted(&ls, 0.90),
        oklab_c_p50: quantile_sorted(&cs, 0.50),
        oklab_c_p90: quantile_sorted(&cs, 0.90),
        oklab_h_deg: h_deg,
        confidence: eff_conf,
        low_confidence: low_conf,
    }
}

/// Extract role-decoupled OKLab colors from a reference image.
/// - When `regions` is `Some` (Hybrid Agent/VLM or manual boxes): samples every explicit semantic region cleanly.
/// - When `regions` is `None` (Pure-Rust Fallback): detects inner game frame, separates outer 12% margin
///   (`Backdrop`), central low-gradient flat surface (`Stage`), mid-chroma border (`Anchor`), and small
///   high-chroma focal pops (`AccentPrimary` / `Unassigned`), flagging low-confidence roles honestly!
pub fn extract_palette_from_image(
    img: &RgbaImage,
    regions: Option<&[SemanticRegionSpec]>,
) -> ReferenceExtractionReport {
    let w = img.width();
    let h = img.height();
    let total_px = u64::from(w).saturating_mul(u64::from(h)).max(1) as f32;
    let screen_rect = detect_inner_screen_rect(img);
    let mut warnings = Vec::new();

    let (mode, roles) = if let Some(specs) = regions
        && !specs.is_empty()
    {
        let extracted: Vec<ExtractedRoleColor> = specs
            .iter()
            .map(|r| summarize_region(img, r, total_px))
            .collect();
        for e in &extracted {
            if e.low_confidence {
                warnings.push(format!(
                    "Low confidence on role `{}` ({} samples) — verify region bounds",
                    e.label, e.sample_count
                ));
            }
        }
        ("hybrid_semantic_regions".to_owned(), extracted)
    } else {
        // Pure-Rust Fallback spatial + gradient + chroma-saliency extractor
        let mx = (screen_rect.w as f32 * 0.12).round() as u32;
        let my = (screen_rect.h as f32 * 0.12).round() as u32;
        let fallback_specs = [
            SemanticRegionSpec {
                label: "fallback_outer_backdrop".to_owned(),
                role: SemanticColorRole::Backdrop,
                state: None,
                rect: PixelRect {
                    x: screen_rect.x,
                    y: screen_rect.y,
                    w: screen_rect.w,
                    h: my.max(8),
                },
                confidence: 0.65,
                exclude_rects: Vec::new(),
            },
            SemanticRegionSpec {
                label: "fallback_center_stage".to_owned(),
                role: SemanticColorRole::Stage,
                state: None,
                rect: PixelRect {
                    x: screen_rect.x + mx,
                    y: screen_rect.y + my,
                    w: screen_rect.w.saturating_sub(mx * 2).max(16),
                    h: screen_rect.h.saturating_sub(my * 2).max(16),
                },
                confidence: 0.55,
                exclude_rects: Vec::new(),
            },
            SemanticRegionSpec {
                label: "fallback_frame_anchor".to_owned(),
                role: SemanticColorRole::Anchor,
                state: None,
                rect: PixelRect {
                    x: screen_rect.x + mx / 2,
                    y: screen_rect.y + my,
                    w: (mx / 2).max(8),
                    h: screen_rect.h.saturating_sub(my * 2).max(16),
                },
                confidence: 0.48,
                exclude_rects: Vec::new(),
            },
        ];
        let mut extracted: Vec<ExtractedRoleColor> = fallback_specs
            .iter()
            .map(|r| summarize_region(img, r, total_px))
            .collect();

        // Discover small-area high-chroma focal accents (C > 0.11) inside screen_rect!
        type VividBinPts = Vec<(Oklab, u32, u32)>;
        let sr_area = u64::from(screen_rect.w).saturating_mul(u64::from(screen_rect.h));
        let step = ((sr_area / 6400).isqrt() as u32).max(1);
        let mut vivid_bins: BTreeMap<usize, VividBinPts> = BTreeMap::new();
        let mut y = screen_rect.y;
        while y < screen_rect.y + screen_rect.h {
            let mut x = screen_rect.x;
            while x < screen_rect.x + screen_rect.w {
                let c = rgba_px_color(img, x, y);
                if c.a == 0 {
                    x += step;
                    continue;
                }
                let lab = srgb_to_oklab(c);
                let ch = lab.a.hypot(lab.b);
                if ch > 0.11 && lab.l > 0.35 && lab.l < 0.94 {
                    let h_deg = wrap_deg(lab.b.atan2(lab.a).to_degrees());
                    let bin = ((h_deg / 30.0).floor() as usize).min(11);
                    vivid_bins.entry(bin).or_default().push((lab, x, y));
                }
                x += step;
            }
            y += step;
        }
        let mut bin_list: Vec<(usize, VividBinPts)> = vivid_bins.into_iter().collect();
        bin_list.sort_by_key(|a| std::cmp::Reverse(a.1.len()));
        for (rank, (_bin, pts)) in bin_list.into_iter().take(2).enumerate() {
            if pts.len() < 12 {
                continue;
            }
            let labs: Vec<(Oklab, f32)> = pts.iter().map(|&(l, _, _)| (l, 1.0)).collect();
            let (ctr, _) = dominant_oklab_cluster(&labs);
            let ch = ctr.a.hypot(ctr.b);
            let h_deg = wrap_deg(ctr.b.atan2(ctr.a).to_degrees());
            let rep = gamut_map_srgb(ctr.l, ch, h_deg, 255).color;
            let min_x = pts.iter().map(|p| p.1).min().unwrap_or(0);
            let min_y = pts.iter().map(|p| p.2).min().unwrap_or(0);
            let max_x = pts.iter().map(|p| p.1).max().unwrap_or(0);
            let max_y = pts.iter().map(|p| p.2).max().unwrap_or(0);
            extracted.push(ExtractedRoleColor {
                label: format!("fallback_vivid_accent_{}", rank + 1),
                role: if rank == 0 {
                    SemanticColorRole::AccentPrimary
                } else {
                    SemanticColorRole::Unassigned
                },
                state: None,
                source_rect: PixelRect {
                    x: min_x,
                    y: min_y,
                    w: max_x.saturating_sub(min_x) + 1,
                    h: max_y.saturating_sub(min_y) + 1,
                },
                sample_count: pts.len(),
                coverage_pct: ((pts.len() * (step as usize * step as usize)) as f32 / total_px)
                    * 100.0,
                representative_hex: rep.to_hex(),
                gradient_top_hex: rep.to_hex(),
                gradient_mid_hex: rep.to_hex(),
                gradient_bot_hex: rep.to_hex(),
                luma_srgb_med: luma_srgb(rep),
                relative_y_med: relative_luminance_y(rep),
                oklab_l_p10: ctr.l,
                oklab_l_p50: ctr.l,
                oklab_l_p90: ctr.l,
                oklab_c_p50: ch,
                oklab_c_p90: ch,
                oklab_h_deg: h_deg,
                confidence: 0.45,
                low_confidence: true,
            });
        }
        warnings.push(
            "Pure-Rust fallback used without semantic region annotations; verify Stage vs Backdrop vs Illustration roles."
                .to_owned(),
        );
        ("pure_rust_fallback".to_owned(), extracted)
    };

    // Infer LuminanceKey from Backdrop/Anchor structural contrast vs Stage OKLab L
    let backdrop_l = roles
        .iter()
        .find(|r| r.role == SemanticColorRole::Backdrop)
        .map_or(0.5, |r| r.oklab_l_p50);
    let anchor_l = roles
        .iter()
        .find(|r| r.role == SemanticColorRole::Anchor)
        .map_or(backdrop_l, |r| r.oklab_l_p50);
    let stage_l = roles
        .iter()
        .find(|r| r.role == SemanticColorRole::Stage)
        .map_or(0.7, |r| r.oklab_l_p50);
    let dark_context_l = backdrop_l.min(anchor_l);
    let inferred_key = if stage_l < 0.42 {
        LuminanceKey::LowKeyLuminous
    } else if stage_l - dark_context_l > 0.22 && dark_context_l < 0.52 {
        LuminanceKey::SplitChiaroscuro
    } else {
        LuminanceKey::HighKeySunlit
    };

    ReferenceExtractionReport {
        image_width: w,
        image_height: h,
        mode,
        detected_screen_rect: screen_rect,
        inferred_luminance_key: inferred_key,
        roles,
        warnings,
    }
}

// ---------------------------------------------------------------------------
// Milestone 2B: Intent-Driven Constrained Palette Synthesizer (Weighted Quadratic Cost)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HarmonyPreference {
    AnalogousWarm,
    #[default]
    SplitComplementary,
    TriadicArcade,
    MonochromeJewel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChromaEnergy {
    PastelCozy,
    #[default]
    StorybookGouache,
    HyperCasualCandy,
    GrittyAtmospheric,
}

/// Compact Agent intent specification driving deterministic Rust palette synthesis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorIntentSpec {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub luminance_key: LuminanceKey,
    /// Anchor structural hue in OKLCH degrees (`0..360`, e.g. `62` cedar wood, `262` sci-fi navy, `32` circus mahogany).
    pub anchor_hue_deg: f32,
    #[serde(default)]
    pub harmony: HarmonyPreference,
    #[serde(default)]
    pub chroma_energy: ChromaEnergy,
    #[serde(default)]
    pub shadow_material: MaterialShadowProfile,
    /// Light temperature `[-1.0 cool .. +1.0 warm]`.
    #[serde(default = "default_warm_temp")]
    pub shadow_temp: f32,
    /// Optional multi-modal surface variant hues (e.g. Circus Rules Purple `300°`, Gear Coral `28°`, Settings Cream `85°`).
    #[serde(default)]
    pub variant_surface_hues: Vec<(String, f32)>,
    /// Optional user-locked hex colors by role name (`"anchor"`, `"stage"`, `"accent_primary"`, etc.).
    #[serde(default)]
    pub locked_colors: BTreeMap<String, String>,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_num_candidates")]
    pub num_candidates: usize,
}

const fn default_warm_temp() -> f32 {
    0.35
}
const fn default_seed() -> u64 {
    2026
}
const fn default_num_candidates() -> usize {
    3
}

/// Synthesized 6-role game UI palette candidate with quadratic cost & multi-modal variants.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesizedPaletteCandidate {
    pub rank: usize,
    pub total_cost: f32,
    pub luminance_key: LuminanceKey,
    pub backdrop_hex: String,
    pub scrim_rgba: [u8; 4],
    pub anchor_hex: String,
    pub anchor_lip_hex: String,
    pub stage_hex: String,
    pub stage_secondary_hex: String,
    pub accent_primary_hex: String,
    pub accent_secondary_hex: String,
    pub accent_positive_hex: String,
    pub accent_danger_hex: String,
    pub ink_hex: String,
    pub text_primary_hex: String,
    pub text_secondary_hex: String,
    pub rarity_hexes: BTreeMap<String, String>,
    pub modal_variants: BTreeMap<String, String>,
    pub stage_text_wcag: f32,
    pub stage_text_apca: f32,
    pub anchor_stage_delta_l: f32,
    pub gamut_clipped_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaletteSynthesisReport {
    pub intent: ColorIntentSpec,
    pub candidates: Vec<SynthesizedPaletteCandidate>,
}

fn splitmix_f32(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32) / 16_777_216.0
}

fn role_quadratic_cost(
    actual: Oklch,
    l0: f32,
    sig_l: f32,
    c0: f32,
    sig_c: f32,
    h0: f32,
    w_h: f32,
) -> f32 {
    let dl = (actual.l - l0) / sig_l.max(1e-3);
    let dc = (actual.c - c0) / sig_c.max(1e-3);
    // Attenuate hue weight smoothly when chroma is low (neutral stages don't care about hue!)
    let c_gate = smoothstep(0.015, 0.055, actual.c);
    let dh_rad = signed_hue_delta_deg(h0, actual.h_deg).to_radians();
    dl * dl + dc * dc + (w_h * c_gate) * (1.0 - dh_rad.cos())
}

/// Deterministically synthesize ranked 6-role OKLCH palettes from compact game art intent.
pub fn synthesize_palettes_from_intent(intent: &ColorIntentSpec) -> PaletteSynthesisReport {
    let h0 = wrap_deg(intent.anchor_hue_deg);
    let (h_p1, h_p2) = match intent.harmony {
        HarmonyPreference::AnalogousWarm => (wrap_deg(h0 + 32.0), wrap_deg(h0 - 28.0)),
        HarmonyPreference::SplitComplementary => (wrap_deg(h0 + 148.0), wrap_deg(h0 + 30.0)),
        HarmonyPreference::TriadicArcade => (wrap_deg(h0 + 120.0), wrap_deg(h0 + 240.0)),
        HarmonyPreference::MonochromeJewel => (wrap_deg(h0 + 180.0), wrap_deg(h0 + 18.0)),
    };

    let c_scale = match intent.chroma_energy {
        ChromaEnergy::PastelCozy => 0.78,
        ChromaEnergy::StorybookGouache => 1.00,
        ChromaEnergy::HyperCasualCandy => 1.26,
        ChromaEnergy::GrittyAtmospheric => 0.64,
    };

    // Role target OKLab L bands per LuminanceKey
    let (l_bg, l_anchor, l_stage, l_accent, scrim_a) = match intent.luminance_key {
        LuminanceKey::HighKeySunlit => (0.80, 0.72, 0.965, 0.76, 36u8),
        LuminanceKey::SplitChiaroscuro => (0.28, 0.42, 0.905, 0.74, 138u8),
        LuminanceKey::LowKeyLuminous => (0.16, 0.30, 0.235, 0.72, 168u8),
    };

    let pool_n = intent.num_candidates.clamp(1, 8).max(6);
    let mut rng = intent.seed.wrapping_add(0xC010_0009);
    let mut pool: Vec<SynthesizedPaletteCandidate> = Vec::with_capacity(pool_n);

    for idx in 0..pool_n {
        let jitter = |amp: f32, r: &mut u64| -> f32 {
            if idx == 0 {
                0.0
            } else {
                (splitmix_f32(r) * 2.0 - 1.0) * amp
            }
        };
        let mut clipped = 0usize;
        let mut pick = |role_key: &str, l: f32, c: f32, h: f32| -> (Color, Oklch) {
            if let Some(hex) = intent.locked_colors.get(role_key)
                && let Ok(c_lock) = Color::from_hex(hex)
            {
                return (c_lock, rgb_to_oklch(c_lock));
            }
            let m = gamut_map_srgb(l, c, h, 255);
            if m.gamut_clipped {
                clipped += 1;
            }
            (m.color, rgb_to_oklch(m.color))
        };

        let (bg_col, bg_ok) = pick(
            "backdrop",
            (l_bg + jitter(0.05, &mut rng)).clamp(0.10, 0.92),
            (0.055_f32 * c_scale).clamp(0.015, 0.11),
            wrap_deg(h0 + if intent.luminance_key == LuminanceKey::HighKeySunlit { 145.0 } else { 0.0 } + jitter(10.0, &mut rng)),
        );
        let (anch_col, anch_ok) = pick(
            "anchor",
            (l_anchor + jitter(0.05, &mut rng)).clamp(0.20, 0.82),
            (0.115 * c_scale + jitter(0.015, &mut rng)).clamp(0.03, 0.19),
            wrap_deg(h0 + jitter(8.0, &mut rng)),
        );
        let (anch_lip, _) = shade_oklch(anch_col, -0.18, intent.shadow_material, intent.shadow_temp);

        let stage_c_cap = match intent.luminance_key {
            LuminanceKey::LowKeyLuminous => 0.032,
            _ => 0.030,
        };
        let (stg_col, stg_ok) = pick(
            "stage",
            (l_stage + jitter(0.025, &mut rng)).clamp(0.18, 0.985),
            (stage_c_cap * c_scale.min(1.1)).clamp(0.008, 0.042),
            wrap_deg(if intent.shadow_temp >= 0.0 { 82.0 } else { 255.0 } + jitter(12.0, &mut rng)),
        );
        let (stg_sec, _) = shade_oklch(
            stg_col,
            if intent.luminance_key == LuminanceKey::LowKeyLuminous { 0.05 } else { -0.045 },
            MaterialShadowProfile::ParchmentPaper,
            intent.shadow_temp,
        );

        let (acc1_col, acc1_ok) = pick(
            "accent_primary",
            (l_accent + 0.08 + jitter(0.04, &mut rng)).clamp(0.55, 0.88),
            (0.155 * c_scale + jitter(0.015, &mut rng)).clamp(0.08, 0.23),
            wrap_deg(h_p2 + jitter(10.0, &mut rng)),
        );
        let (acc2_col, acc2_ok) = pick(
            "accent_secondary",
            (l_accent - 0.02 + jitter(0.04, &mut rng)).clamp(0.52, 0.84),
            (0.135 * c_scale + jitter(0.015, &mut rng)).clamp(0.07, 0.21),
            wrap_deg(h_p1 + jitter(10.0, &mut rng)),
        );
        let (pos_col, _) = pick(
            "accent_positive",
            (0.78 + jitter(0.03, &mut rng)).clamp(0.62, 0.86),
            (0.165 * c_scale).clamp(0.09, 0.22),
            wrap_deg(136.0 + jitter(8.0, &mut rng)),
        );
        let (dng_col, _) = pick(
            "accent_danger",
            (0.63 + jitter(0.03, &mut rng)).clamp(0.52, 0.72),
            (0.185 * c_scale).clamp(0.11, 0.23),
            wrap_deg(25.0 + jitter(6.0, &mut rng)),
        );

        // Chromatic ink (never neutral #000000!)
        let ink_h = wrap_deg(h0 - if intent.shadow_temp >= 0.0 { 12.0 } else { -12.0 });
        let (ink_col, _) = pick("ink", 0.31, (0.062 * c_scale.min(1.1)).clamp(0.02, 0.085), ink_h);

        let (txt1, txt2) = if intent.luminance_key == LuminanceKey::LowKeyLuminous {
            (
                gamut_map_srgb(0.95, 0.018, 86.0, 255).color,
                gamut_map_srgb(0.76, 0.024, 82.0, 255).color,
            )
        } else {
            (
                gamut_map_srgb(0.28, 0.052, ink_h, 255).color,
                gamut_map_srgb(0.42, 0.055, ink_h, 255).color,
            )
        };

        // Equidistant OKLCH rarity spectrum (Common/Uncommon/Rare/Epic/Legendary)
        let mut rarity_hexes = BTreeMap::new();
        for (rname, rl, rc, rh) in [
            ("common", 0.78, 0.025, 250.0),
            ("uncommon", 0.78, 0.165 * c_scale.min(1.15), 140.0),
            ("rare", 0.73, 0.145 * c_scale.min(1.15), 232.0),
            ("epic", 0.68, 0.175 * c_scale.min(1.15), 305.0),
            ("legendary", 0.82, 0.165 * c_scale.min(1.15), 84.0),
        ] {
            let m = gamut_map_srgb(rl, rc, rh, 255);
            rarity_hexes.insert(rname.to_owned(), m.color.to_hex());
        }

        // Multi-modal theme variants (sharing ink, highlight, state semantics, and WCAG-safe lightness polarity!)
        let mut modal_variants = BTreeMap::new();
        for (vname, vhue) in &intent.variant_surface_hues {
            let vl = if (*vhue - 85.0).abs() < 30.0 {
                0.93 // Bright warm cream/parchment modal (dark ink >= 7:1)
            } else {
                0.42 // Rich velvet jewel modal (ivory white ink >= 6.0:1, avoids WCAG midtone dead-zone!)
            };
            let vc = if vl > 0.85 {
                0.042
            } else {
                (0.14 * c_scale).clamp(0.10, 0.17)
            };
            modal_variants.insert(vname.clone(), gamut_map_srgb(vl, vc, *vhue, 255).color.to_hex());
        }

        // Weighted quadratic cost (GPT formula + CTA focus separation)
        let mut cost = 0.0_f32;
        cost += role_quadratic_cost(bg_ok, l_bg, 0.10, 0.055 * c_scale, 0.05, bg_ok.h_deg, 1.0);
        cost += role_quadratic_cost(anch_ok, l_anchor, 0.08, 0.115 * c_scale, 0.04, h0, 4.0);
        cost += role_quadratic_cost(stg_ok, l_stage, 0.05, stage_c_cap, 0.02, stg_ok.h_deg, 0.5);
        cost += role_quadratic_cost(acc1_ok, l_accent + 0.04, 0.08, (0.165 * c_scale).max(0.14), 0.04, h_p2, 3.0);
        cost += role_quadratic_cost(acc2_ok, l_accent - 0.02, 0.08, (0.145 * c_scale).max(0.12), 0.04, h_p1, 3.0);

        let stg_wcag = contrast_ratio(txt1, stg_col);
        let stg_apca = apca_lc(txt1, stg_col);
        if stg_wcag < 7.0 {
            cost += (7.0 - stg_wcag) * 4.0;
        }
        let cta_de = oklab_delta_e(acc1_col, stg_col);
        if cta_de < 0.20 {
            cost += (0.20 - cta_de) * 28.0;
        }
        let anchor_stage_dl = (stg_ok.l - anch_ok.l).abs();
        if intent.luminance_key == LuminanceKey::SplitChiaroscuro && anchor_stage_dl < 0.28 {
            cost += (0.28 - anchor_stage_dl) * 18.0;
        }
        cost += clipped as f32 * 0.4;

        let scrim_col = gamut_map_srgb(
            if intent.luminance_key == LuminanceKey::HighKeySunlit { 0.72 } else { 0.16 },
            0.03,
            wrap_deg(h0 + 150.0),
            scrim_a,
        )
        .color;

        pool.push(SynthesizedPaletteCandidate {
            rank: 0,
            total_cost: (cost * 1000.0).round() / 1000.0,
            luminance_key: intent.luminance_key,
            backdrop_hex: bg_col.to_hex(),
            scrim_rgba: [scrim_col.r, scrim_col.g, scrim_col.b, scrim_col.a],
            anchor_hex: anch_col.to_hex(),
            anchor_lip_hex: anch_lip.to_hex(),
            stage_hex: stg_col.to_hex(),
            stage_secondary_hex: stg_sec.to_hex(),
            accent_primary_hex: acc1_col.to_hex(),
            accent_secondary_hex: acc2_col.to_hex(),
            accent_positive_hex: pos_col.to_hex(),
            accent_danger_hex: dng_col.to_hex(),
            ink_hex: ink_col.to_hex(),
            text_primary_hex: txt1.to_hex(),
            text_secondary_hex: txt2.to_hex(),
            rarity_hexes,
            modal_variants,
            stage_text_wcag: (stg_wcag * 100.0).round() / 100.0,
            stage_text_apca: (stg_apca * 10.0).round() / 10.0,
            anchor_stage_delta_l: (anchor_stage_dl * 1000.0).round() / 1000.0,
            gamut_clipped_count: clipped,
        });
    }

    pool.sort_by(|a, b| a.total_cost.total_cmp(&b.total_cost));
    pool.truncate(intent.num_candidates.clamp(1, 8));
    for (i, cand) in pool.iter_mut().enumerate() {
        cand.rank = i + 1;
    }

    PaletteSynthesisReport {
        intent: intent.clone(),
        candidates: pool,
    }
}

// ---------------------------------------------------------------------------
// Milestone 2C: 3 Aesthetic Color Guardrails (Reading Hierarchy, Visible Chroma Budget, Interactive Focus)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorGuardrailReport {
    pub luminance_key: LuminanceKey,
    pub stage_oklab_l: f32,
    pub stage_oklab_c: f32,
    pub anchor_oklab_l: f32,
    pub backdrop_oklab_l: f32,
    pub stage_anchor_delta_l: f32,
    pub visible_chroma_budget_score: f32,
    pub primary_cta_delta_e_vs_stage: f32,
    pub primary_cta_delta_l_vs_stage: f32,
    pub reading_hierarchy_ok: bool,
    pub chroma_budget_ok: bool,
    pub interactive_focus_ok: bool,
    pub warnings: Vec<String>,
}

/// Evaluate the 3 GPT-approved color aesthetic guardrails on a StyleDNA + optional backdrop color.
pub fn evaluate_color_guardrails(style: &StyleDNA, backdrop_override: Option<Color>) -> ColorGuardrailReport {
    let key = style.effective_luminance_key();
    let stage = rgb_to_oklch(style.palette.bg_primary);
    let anchor = rgb_to_oklch(style.palette.frame_outer);
    let backdrop = rgb_to_oklch(backdrop_override.unwrap_or(style.palette.bg_secondary));
    let cta = style.palette.accent_primary;
    let sec = rgb_to_oklch(style.palette.accent_secondary);

    let stage_anchor_dl = (stage.l - anchor.l).abs();
    let cta_de = oklab_delta_e(cta, style.palette.bg_primary);
    let cta_dl = (rgb_to_oklch(cta).l - stage.l).abs();

    // Normalized visible UI role chroma budget: Σ A_r * max(0, C - C_0r)
    // Approximate canonical UI area weights: Stage 0.58, Anchor 0.28, Primary CTA 0.08, Secondary Accent 0.06
    let budget = 0.58 * (stage.c - 0.045).max(0.0)
        + 0.28 * (anchor.c - 0.14).max(0.0)
        + 0.08 * (rgb_to_oklch(cta).c - 0.21).max(0.0)
        + 0.06 * (sec.c - 0.19).max(0.0);

    let mut warnings = Vec::new();
    let reading_hierarchy_ok = match key {
        LuminanceKey::HighKeySunlit => {
            if stage.l < 0.80 {
                warnings.push(format!(
                    "COLOR_OVER_DARKENED: HighKeySunlit Stage OKLab L={:.3} < 0.80",
                    stage.l
                ));
            }
            if stage.c > 0.065 {
                warnings.push(format!(
                    "STAGE_CHROMA_HIGH: HighKeySunlit Stage OKLab C={:.3} > 0.065",
                    stage.c
                ));
            }
            stage.l >= 0.80 && stage.c <= 0.065
        }
        LuminanceKey::SplitChiaroscuro => {
            if stage.l < 0.72 {
                warnings.push(format!(
                    "SPLIT_STAGE_TOO_DARK: SplitChiaroscuro Stage OKLab L={:.3} < 0.72",
                    stage.l
                ));
            }
            if stage_anchor_dl < 0.15 {
                warnings.push(format!(
                    "SPLIT_LOW_SEPARATION: |L_stage - L_anchor|={:.3} < 0.15",
                    stage_anchor_dl
                ));
            }
            stage.l >= 0.72 && stage_anchor_dl >= 0.15
        }
        LuminanceKey::LowKeyLuminous => {
            if stage.l > 0.42 {
                warnings.push(format!(
                    "LOW_KEY_TOO_BRIGHT: LowKeyLuminous Stage OKLab L={:.3} > 0.42",
                    stage.l
                ));
            }
            if stage.c > 0.055 {
                warnings.push(format!(
                    "LOW_KEY_STAGE_CHROMA_HIGH: LowKeyLuminous Stage OKLab C={:.3} > 0.055",
                    stage.c
                ));
            }
            stage.l <= 0.42 && stage.c <= 0.055
        }
    };

    let chroma_budget_ok = budget <= 0.032;
    if !chroma_budget_ok {
        warnings.push(format!(
            "CHROMA_BUDGET_EXCEEDED: visible UI excess chroma={:.4} > 0.032",
            budget
        ));
    }

    let cta_ok = rgb_to_oklch(style.palette.accent_primary);
    let interactive_focus_ok =
        cta_de >= 0.145 || (cta_ok.c - stage.c >= 0.11 && cta_de >= 0.135);
    if !interactive_focus_ok {
        warnings.push(format!(
            "WEAK_PRIMARY_CTA_FOCUS: Primary CTA ΔE_oklab vs Stage={:.3} < 0.145 (ΔC={:.3})",
            cta_de,
            cta_ok.c - stage.c
        ));
    }

    ColorGuardrailReport {
        luminance_key: key,
        stage_oklab_l: stage.l,
        stage_oklab_c: stage.c,
        anchor_oklab_l: anchor.l,
        backdrop_oklab_l: backdrop.l,
        stage_anchor_delta_l: stage_anchor_dl,
        visible_chroma_budget_score: budget,
        primary_cta_delta_e_vs_stage: cta_de,
        primary_cta_delta_l_vs_stage: cta_dl,
        reading_hierarchy_ok,
        chroma_budget_ok,
        interactive_focus_ok,
        warnings,
    }
}

impl ColorGuardrailReport {
    /// Returns `true` when all three perceptual color guardrails pass.
    #[inline]
    pub fn all_passed(&self) -> bool {
        self.reading_hierarchy_ok && self.chroma_budget_ok && self.interactive_focus_ok
    }
}

/// Load a reference image from disk and run [`extract_palette_from_image`].
pub fn extract_palette_from_path(
    image_path: &std::path::Path,
    regions: Option<&[SemanticRegionSpec]>,
) -> std::result::Result<ReferenceExtractionReport, String> {
    let img = image::open(image_path)
        .map_err(|e| format!("failed to load `{}`: {e}", image_path.display()))?
        .to_rgba8();
    Ok(extract_palette_from_image(&img, regions))
}

/// Load `(bg_only, face_only, final_img)` PNGs from disk and run [`inspect_glyph_legibility_pixels`].
#[allow(clippy::too_many_arguments)]
pub fn inspect_glyph_legibility_from_paths(
    widget_id: &str,
    bg_path: &std::path::Path,
    face_path: &std::path::Path,
    final_path: &std::path::Path,
    nominal_fg: Color,
    font_px: f32,
    outer_stroke_px: f32,
    shadow_dy_px: f32,
) -> std::result::Result<GlyphLegibilityReport, String> {
    let bg = image::open(bg_path)
        .map_err(|e| format!("failed to load bg `{}`: {e}", bg_path.display()))?
        .to_rgba8();
    let face = image::open(face_path)
        .map_err(|e| format!("failed to load face `{}`: {e}", face_path.display()))?
        .to_rgba8();
    let fin = image::open(final_path)
        .map_err(|e| format!("failed to load final `{}`: {e}", final_path.display()))?
        .to_rgba8();
    if bg.dimensions() != face.dimensions() || bg.dimensions() != fin.dimensions() {
        return Err(format!(
            "dimension mismatch: bg={:?}, face={:?}, final={:?}",
            bg.dimensions(),
            face.dimensions(),
            fin.dimensions()
        ));
    }
    let face_alpha: Vec<u8> = face.pixels().map(|p| p.0[3]).collect();
    Ok(inspect_glyph_legibility_pixels(
        widget_id,
        &bg,
        &face_alpha,
        &fin,
        nominal_fg,
        font_px,
        outer_stroke_px,
        shadow_dy_px,
    ))
}

// ============================================================================
// Function-First Visual Semantics & Chromatic Self-Tinted Outline Engine (v5.1)
// ============================================================================

/// Semantic functional intent of a game UI card, slot, or container.
///
/// Visual energy (sunburst radiance, outer glow, bezel mass, outline tinting) MUST be
/// governed by functional intent — never blindly applying reward-celebration effects to
/// high-frequency selection cursors, detail inspection frames, or multi-row settings panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FunctionalRole {
    /// Urgent claimable reward / ready daily gift (`可领取`, drives immediate click action).
    UrgentRewardClaim,
    /// Ultimate grand prize / featured limited bundle (`第7天 SSR / 限定大礼盒`).
    GrandPrizeAnchor,
    /// Current player progression milestone (`当前段位 / 活跃里程碑`).
    ActiveMilestone,
    /// High-frequency inventory / skill / list selection cursor (`仓库/背包选中格`).
    GridSelectionCursor,
    /// Calm item inspection showcase in a detail inspector (`右侧物品预览框`).
    DetailInspectShowcase,
    /// Standard day / item / action card (`普通卡片`).
    StandardCard,
    /// Claimed / completed / sold-out receded state (`已领取 / 已售罄`).
    RecededCompleted,
    /// Multi-row settings / form container (`设置/表单分组卡`).
    SettingsFormSection,
}

impl FunctionalRole {
    pub const ALL: [Self; 8] = [
        Self::UrgentRewardClaim,
        Self::GrandPrizeAnchor,
        Self::ActiveMilestone,
        Self::GridSelectionCursor,
        Self::DetailInspectShowcase,
        Self::StandardCard,
        Self::RecededCompleted,
        Self::SettingsFormSection,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::UrgentRewardClaim => "urgent_reward_claim",
            Self::GrandPrizeAnchor => "grand_prize_anchor",
            Self::ActiveMilestone => "active_milestone",
            Self::GridSelectionCursor => "grid_selection_cursor",
            Self::DetailInspectShowcase => "detail_inspect_showcase",
            Self::StandardCard => "standard_card",
            Self::RecededCompleted => "receded_completed",
            Self::SettingsFormSection => "settings_form_section",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UrgentRewardClaim => "可领取焦点 (Urgent Claim)",
            Self::GrandPrizeAnchor => "终极大奖锚点 (Grand Prize)",
            Self::ActiveMilestone => "当前段位/进度 (Active Milestone)",
            Self::GridSelectionCursor => "网格高频选中态 (Selection Cursor)",
            Self::DetailInspectShowcase => "详情预览橱窗 (Inspect Showcase)",
            Self::StandardCard => "常规功能卡 (Standard Card)",
            Self::RecededCompleted => "已领/售罄退后态 (Receded Done)",
            Self::SettingsFormSection => "多行设置表单区 (Settings Form)",
        }
    }
}

/// Deterministic visual-energy constraints derived from a widget's [`FunctionalRole`]
/// and the screen's [`LuminanceKey`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionalEnergyBudget {
    pub role: FunctionalRole,
    pub luminance_key: LuminanceKey,
    /// Whether radial sunburst rays or bright celebration backlights are permitted.
    pub allow_sunburst_rays: bool,
    /// Whether soft outer glow halos bleeding outside the control silhouette are permitted.
    pub allow_outer_glow: bool,
    /// True when the control should rely strictly on a crisp high-contrast rim over a calm well.
    pub selection_rim_only: bool,
    /// True when the interior must remain calm/pattern-free to protect reading or artwork clarity.
    pub calm_interior_required: bool,
    /// True when colored frames should derive chromatic self-tinted outlines instead of dark brown/black.
    pub use_chromatic_outline: bool,
    /// Recommended 4-sided bezel thickness in logical pixels (`0.0` for rim-only selection).
    pub bezel_thickness_px: f32,
    /// Recommended icon-to-slot occupancy ratio `[min, max]` (`0.82..0.88` for juicy game slots).
    pub icon_fill_ratio_range: [f32; 2],
    /// Concise UX rationale explaining the functional boundary.
    pub rationale_zh: String,
}

/// Resolve the Function-First Visual Energy Budget for a given widget role and luminance architecture.
pub fn resolve_functional_energy(
    role: FunctionalRole,
    luminance_key: LuminanceKey,
) -> FunctionalEnergyBudget {
    let cozy_chromatic = matches!(luminance_key, LuminanceKey::HighKeySunlit);
    match role {
        FunctionalRole::UrgentRewardClaim => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: true,
            allow_outer_glow: true,
            selection_rim_only: false,
            calm_interior_required: false,
            use_chromatic_outline: cozy_chromatic,
            bezel_thickness_px: 7.5,
            icon_fill_ratio_range: [0.82, 0.88],
            rationale_zh: "高优先领奖行动点：允许整卡放射光芒与外光晕，引导玩家第一时间点击领取。".to_owned(),
        },
        FunctionalRole::GrandPrizeAnchor => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: true,
            allow_outer_glow: true,
            selection_rim_only: false,
            calm_interior_required: false,
            use_chromatic_outline: cozy_chromatic,
            bezel_thickness_px: 7.5,
            icon_fill_ratio_range: [0.82, 0.88],
            rationale_zh: "终极大奖视觉锚点：使用最厚同色双层壳与聚光底，拉开与常规项的能量落差。".to_owned(),
        },
        FunctionalRole::ActiveMilestone => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: true,
            allow_outer_glow: true,
            selection_rim_only: false,
            calm_interior_required: false,
            use_chromatic_outline: cozy_chromatic,
            bezel_thickness_px: 6.5,
            icon_fill_ratio_range: [0.80, 0.88],
            rationale_zh: "当前段位/阶段里程碑：允许圆形径向光晕与状态小缎带，快速定位玩家所处位置。".to_owned(),
        },
        FunctionalRole::GridSelectionCursor => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: false,
            allow_outer_glow: false,
            selection_rim_only: true,
            calm_interior_required: true,
            use_chromatic_outline: false,
            bezel_thickness_px: 3.0,
            icon_fill_ratio_range: [0.80, 0.86],
            rationale_zh: "高频网格选中态：只用干脆高亮选框 + 沉稳暗底，禁止放射光与外溢强光，避免切换疲劳和语义混同。".to_owned(),
        },
        FunctionalRole::DetailInspectShowcase => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: false,
            allow_outer_glow: false,
            selection_rim_only: false,
            calm_interior_required: true,
            use_chromatic_outline: false,
            bezel_thickness_px: 4.0,
            icon_fill_ratio_range: [0.76, 0.84],
            rationale_zh: "详情检视展示框：采用沉稳哑光暗底橱窗与克制边饰，将焦点完整让给物品本体与下方说明。".to_owned(),
        },
        FunctionalRole::StandardCard => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: false,
            allow_outer_glow: false,
            selection_rim_only: false,
            calm_interior_required: true,
            use_chromatic_outline: cozy_chromatic,
            bezel_thickness_px: 6.5,
            icon_fill_ratio_range: [0.82, 0.88],
            rationale_zh: "常规功能卡：四季/同色系厚彩壳四周兜底 + 干净内窗，克制退让给焦点项与终极大奖。".to_owned(),
        },
        FunctionalRole::RecededCompleted => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: false,
            allow_outer_glow: false,
            selection_rim_only: false,
            calm_interior_required: true,
            use_chromatic_outline: cozy_chromatic,
            bezel_thickness_px: 5.5,
            icon_fill_ratio_range: [0.78, 0.84],
            rationale_zh: "已领取/已售罄退后态：整卡与槽位明显降明去饱和，配合破框完成印记主动退居视觉二线。".to_owned(),
        },
        FunctionalRole::SettingsFormSection => FunctionalEnergyBudget {
            role,
            luminance_key,
            allow_sunburst_rays: false,
            allow_outer_glow: false,
            selection_rim_only: false,
            calm_interior_required: true,
            use_chromatic_outline: cozy_chromatic,
            bezel_thickness_px: 6.0,
            icon_fill_ratio_range: [0.72, 0.80],
            rationale_zh: "多行设置/表单分组：保留同色系厚壳，但内部必须静谧无射线底纹，保障滑条开关与正文阅读舒适。".to_owned(),
        },
    }
}

/// Complete OKLCH-derived chromatic self-tinted outline and 4-sided thick bezel ramp for a card/button.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChromaticBezelSpec {
    pub input_hex: String,
    pub outline_hex: String,
    pub bezel_top_hex: String,
    pub bezel_mid_hex: String,
    pub bezel_lip_hex: String,
    pub inner_window_hex: String,
    pub outline_contrast_vs_fill: f32,
    pub outline_oklch: Oklch,
    pub material: MaterialShadowProfile,
}

/// Derive a perceptually self-tinted chromatic outline + 4-sided thick bezel ramp in OKLCH space.
///
/// Replaces uniform harsh dark-brown/black wireframe outlines (`#4A2C1B`) on high-key cozy colored
/// cards/buttons: preserves the surface's hue family via circular material hue-shifting (`shade_oklch`),
/// retains chromatic richness (`C`), and guarantees crisp boundary separation (`WCAG >= 3.2:1` vs fill).
pub fn derive_chromatic_outline(
    fill: Color,
    material: MaterialShadowProfile,
    is_high_key: bool,
) -> ChromaticBezelSpec {
    let base_lch = rgb_to_oklch(fill);
    let temp = if is_high_key { 0.35 } else { 0.15 };

    // Top gloss highlight & 2.5D bottom lip derived continuously via OKLCH material curves
    let (bezel_top, _) = shade_oklch(fill, 0.095, material, temp);
    let (bezel_lip, _) = shade_oklch(fill, -0.14, material, temp);

    // Target outline lightness: deep enough for crisp >= 3.2:1 separation while preserving vivid hue!
    let mut delta_l = if is_high_key { -0.36 } else { -0.44 };
    let mut outline_col = shade_oklch(fill, delta_l, material, temp).0;
    let mut ratio = contrast_ratio(outline_col, fill);

    // Iteratively deepen in OKLCH (with chroma preservation) until boundary separation >= 3.2:1
    for _ in 0..8 {
        if ratio >= 3.2 || delta_l <= -0.68 {
            break;
        }
        delta_l -= 0.04;
        outline_col = shade_oklch(fill, delta_l, material, temp).0;
        ratio = contrast_ratio(outline_col, fill);
    }

    // Softly tinted pale interior paper window sharing the same hue family
    let win_l = if is_high_key { 0.976 } else { 0.91 };
    let win_c = (base_lch.c * 0.14).clamp(0.008, 0.028);
    let inner_window = gamut_map_srgb(win_l, win_c, base_lch.h_deg, 255).color;

    let outline_oklch = rgb_to_oklch(outline_col);

    ChromaticBezelSpec {
        input_hex: fill.to_hex(),
        outline_hex: outline_col.to_hex(),
        bezel_top_hex: bezel_top.to_hex(),
        bezel_mid_hex: fill.to_hex(),
        bezel_lip_hex: bezel_lip.to_hex(),
        inner_window_hex: inner_window.to_hex(),
        outline_contrast_vs_fill: ratio,
        outline_oklch,
        material,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_roundtrip_and_gamut_map_preserve_srgb() {
        let samples = [
            Color::rgb(61, 185, 202),
            Color::rgb(248, 201, 74),
            Color::rgb(206, 142, 88),
            Color::rgb(108, 201, 78),
            Color::rgb(48, 58, 90),
        ];
        for c in samples {
            let ok = rgb_to_oklch(c);
            let mapped = gamut_map_srgb(ok.l, ok.c, ok.h_deg, 255);
            assert!(!mapped.gamut_clipped, "in-gamut color {c:?} should not clip");
            assert!((i16::from(mapped.color.r) - i16::from(c.r)).abs() <= 1);
            assert!((i16::from(mapped.color.g) - i16::from(c.g)).abs() <= 1);
            assert!((i16::from(mapped.color.b) - i16::from(c.b)).abs() <= 1);
        }
    }

    #[test]
    fn shade_oklch_shifts_yellow_toward_warm_amber_not_olive_and_preserves_chroma() {
        let gold = Color::rgb(248, 201, 74); // H ~ 88 deg
        let (shaded, trace) = shade_oklch(gold, -0.18, MaterialShadowProfile::CandyEnamel, 0.35);
        assert!(trace.delta_h_deg < -8.0, "gold shadow should shift negative toward orange/amber, got {}", trace.delta_h_deg);
        assert!(trace.output_oklch.c >= trace.input_oklch.c * 0.85, "OKLCH shadow should preserve chroma instead of losing 30% like RGB darken");
        assert!(shaded.r > shaded.g && shaded.g > shaded.b);
    }

    #[test]
    fn hybrid_v2_resolver_never_darkens_bright_fills_and_picks_clean_dark_for_badges() {
        let mut style = crate::presets::xianxia_chibi();
        style.hierarchy.color_policy_version = 2;
        style.hierarchy.luminance_key = Some(LuminanceKey::HighKeySunlit);

        // Compact 13px bright green badge -> MUST stay bright and use clean dark ink (no stroke!)
        let bright_green = Color::rgb(148, 212, 92);
        let badge = resolve_control_style_v2(
            ControlStyleKind::BadgeStatus,
            bright_green,
            13.0,
            true,
            InteractionState::Normal,
            &style,
        );
        assert_eq!(badge.fill_mid, bright_green);
        assert!(badge.text_stroke.is_none());
        assert!(badge.solid_wcag_med >= 6.0, "expected >=6.0, got {}", badge.solid_wcag_med);

        // 20px bright teal CTA -> stays bright, allows calibrated stroked white when requested
        let bright_teal = Color::rgb(24, 193, 214);
        let cta = resolve_control_style_v2(
            ControlStyleKind::ButtonSecondary,
            bright_teal,
            20.0,
            true,
            InteractionState::Normal,
            &style,
        );
        assert_eq!(cta.fill_mid, bright_teal);
        assert!(cta.text_stroke.is_some());
        assert!(contrast_ratio(cta.fallback_dark_ink, bright_teal) >= 6.0);
    }

    #[test]
    fn glyph_legibility_inspector_detects_clean_dark_and_stroked_white_separately() {
        let bg_col = Color::rgb(32, 190, 209);
        let bg = RgbaImage::from_pixel(64, 32, image::Rgba([bg_col.r, bg_col.g, bg_col.b, 255]));
        let mut fin = bg.clone();
        let mut alpha = vec![0u8; 64 * 32];
        // Draw two vertical bars separated by a 6px gap (unstroked clean dark ink)
        let dark = Color::rgb(28, 24, 20);
        for y in 6..26 {
            for x in [12u32, 13, 14, 21, 22, 23] {
                alpha[(y * 64 + x) as usize] = 255;
                fin.put_pixel(x, y, image::Rgba([dark.r, dark.g, dark.b, 255]));
            }
        }
        let rep = inspect_glyph_legibility_pixels("test_dark", &bg, &alpha, &fin, dark, 14.0, 0.0, 0.0);
        assert!(rep.standard_solid_passed);
        assert!(rep.game_glyph_quality_passed);
        assert!(rep.solid_wcag_p10 >= 6.5);
        assert!(rep.fixed_bbox_open_ratio_pct >= 45.0);
    }

    #[test]
    fn intent_synthesizer_produces_ranked_deterministic_palettes_for_all_three_keys() {
        for (key, hue) in [
            (LuminanceKey::HighKeySunlit, 62.0),
            (LuminanceKey::SplitChiaroscuro, 260.0),
            (LuminanceKey::LowKeyLuminous, 155.0),
        ] {
            let intent = ColorIntentSpec {
                name: format!("{key:?}"),
                luminance_key: key,
                anchor_hue_deg: hue,
                harmony: HarmonyPreference::SplitComplementary,
                chroma_energy: ChromaEnergy::StorybookGouache,
                shadow_material: MaterialShadowProfile::CandyEnamel,
                shadow_temp: 0.35,
                variant_surface_hues: vec![("rules".to_owned(), 300.0), ("gear".to_owned(), 28.0)],
                locked_colors: BTreeMap::new(),
                seed: 42,
                num_candidates: 3,
            };
            let rep = synthesize_palettes_from_intent(&intent);
            assert_eq!(rep.candidates.len(), 3);
            assert!(rep.candidates[0].stage_text_wcag >= 6.0);
            assert!(rep.candidates[0].total_cost <= rep.candidates[1].total_cost + 1e-4);
            assert_eq!(rep.candidates[0].modal_variants.len(), 2);
        }
    }

    #[test]
    fn stroke_inspector_catches_partial_gap_via_connected_perimeter_not_darkest_peak() {
        let bg_col = Color::rgb(32, 196, 214);
        let bg = RgbaImage::from_pixel(64, 48, image::Rgba([bg_col.r, bg_col.g, bg_col.b, 255]));
        let mut fin = bg.clone();
        let mut alpha = vec![0u8; 64 * 48];
        let white = Color::rgb(255, 255, 255);
        let dark_stroke = Color::rgb(10, 62, 74);
        // Draw a 20x16 white glyph block, with dark stroke ONLY on bottom edge (missing top/left/right!)
        for y in 16u32..32 {
            for x in 20u32..40 {
                alpha[(y * 64 + x) as usize] = 255;
                fin.put_pixel(x, y, image::Rgba([white.r, white.g, white.b, 255]));
            }
        }
        for y in 32u32..34 {
            for x in 20u32..40 {
                fin.put_pixel(x, y, image::Rgba([dark_stroke.r, dark_stroke.g, dark_stroke.b, 255]));
            }
        }
        let rep = inspect_glyph_legibility_pixels("partial_stroke", &bg, &alpha, &fin, white, 20.0, 2.0, 0.0);
        // Peak contrast is high (white vs dark_stroke > 10:1), YET coverage is low & gap is huge -> MUST FAIL!
        assert!(rep.diag_darkest_peak_fg_vs_stroke > 8.0);
        assert!(rep.stroke_effective_coverage_pct < 50.0);
        assert!(rep.stroke_longest_gap_px >= 20);
        assert!(!rep.game_glyph_quality_passed);
        assert!(rep.recommend_fallback_dark_ink);
    }

    #[test]
    fn color_policy_version_isolates_legacy_v0_and_enables_v2_guardrails() {
        let mut style_v0 = crate::presets::xianxia_chibi();
        style_v0.hierarchy.color_policy_version = 0;
        let spec = crate::presets::xianxia_chibi_dialog_spec(&style_v0);
        let out_v0 = crate::baker::compile_ui(&spec, &style_v0);
        assert!(out_v0.is_ok());
        if let Ok(r0) = out_v0 {
            let lint0 = crate::linter::evaluate_aesthetics(&spec, &style_v0, &r0.layout, &r0.contrast);
            assert!(lint0.color_guardrails.is_none());
        }

        let mut style_v2 = style_v0;
        style_v2.hierarchy.color_policy_version = 2;
        style_v2.hierarchy.luminance_key = Some(LuminanceKey::HighKeySunlit);
        let out_v2 = crate::baker::compile_ui(&spec, &style_v2);
        assert!(out_v2.is_ok());
        if let Ok(r2) = out_v2 {
            let lint2 = crate::linter::evaluate_aesthetics(&spec, &style_v2, &r2.layout, &r2.contrast);
            assert!(lint2.color_guardrails.is_some());
            assert!(r2.contrast.all_passed, "v2 contrast should pass cleanly: {:?}", r2.contrast.warnings);
        }
    }

    #[test]
    fn blank_glyph_fails_legibility_and_1px_stroke_is_audited() {
        let bg = RgbaImage::from_pixel(40, 24, image::Rgba([255, 255, 255, 255]));
        let blank_alpha = vec![0u8; 40 * 24];
        let blank_rep = inspect_glyph_legibility_pixels(
            "blank",
            &bg,
            &blank_alpha,
            &bg,
            Color::WHITE,
            16.0,
            0.0,
            0.0,
        );
        assert!(!blank_rep.standard_solid_passed, "blank glyph must NOT pass solid legibility");
        assert!(!blank_rep.game_glyph_quality_passed, "blank glyph must NOT pass game glyph legibility");
        assert_eq!(blank_rep.solid_wcag_p10, 0.0);

        // 1px-thin horizontal white stroke on white bg: central diff cancels vertically (glen == 0),
        // so 4-neighbor fallback must still audit every boundary pixel!
        let mut thin_alpha = vec![0u8; 40 * 24];
        let mut fin_unstroked = bg.clone();
        for x in 10u32..30 {
            thin_alpha[(12 * 40 + x) as usize] = 255;
            fin_unstroked.put_pixel(x, 12, image::Rgba([255, 255, 255, 255]));
        }
        let unstroked_rep = inspect_glyph_legibility_pixels(
            "thin_unstroked",
            &bg,
            &thin_alpha,
            &fin_unstroked,
            Color::WHITE,
            16.0,
            1.5,
            0.0,
        );
        assert!(!unstroked_rep.game_glyph_quality_passed, "unstroked 1px white stroke on white must fail");
        assert!(unstroked_rep.stroke_effective_coverage_pct < 5.0);

        // Now ring the 1px horizontal white stroke on ALL 4 sides with crisp dark ink.
        let mut fin_stroked = fin_unstroked;
        let dark = image::Rgba([20, 20, 26, 255]);
        for x in 9u32..=30 {
            fin_stroked.put_pixel(x, 11, dark);
            fin_stroked.put_pixel(x, 13, dark);
        }
        fin_stroked.put_pixel(9, 12, dark);
        fin_stroked.put_pixel(30, 12, dark);
        let stroked_rep = inspect_glyph_legibility_pixels(
            "thin_stroked",
            &bg,
            &thin_alpha,
            &fin_stroked,
            Color::WHITE,
            16.0,
            1.5,
            0.0,
        );
        assert!(
            stroked_rep.stroke_effective_coverage_pct >= 99.0,
            "fully stroked 1px glyph must have ~100% boundary coverage, got {}",
            stroked_rep.stroke_effective_coverage_pct
        );
    }

    #[test]
    fn low_key_luminous_high_chroma_stage_emits_explicit_warning() {
        let mut style = crate::presets::dark_fantasy_gold();
        style.hierarchy.color_policy_version = 2;
        style.hierarchy.luminance_key = Some(LuminanceKey::LowKeyLuminous);
        // Deliberately saturated dark magenta stage (chroma >> 0.055)
        style.palette.bg_primary = Color::rgb(92, 10, 86);
        let report = evaluate_color_guardrails(&style, None);
        assert!(!report.chroma_budget_ok, "high-chroma stage should fail chroma guardrail");
        assert!(!report.all_passed());
        assert!(
            !report.warnings.is_empty(),
            "all_passed() == false must never have empty warnings"
        );
        assert!(
            report.warnings.iter().any(|w| w.contains("LOW_KEY_STAGE_CHROMA_HIGH")),
            "expected LOW_KEY_STAGE_CHROMA_HIGH warning, got {:?}",
            report.warnings
        );
    }

    #[test]
    fn extract_palette_skips_fully_transparent_pixels() {
        let mut img = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                if x < 32 {
                    // Fully transparent bright red must be completely ignored!
                    img.put_pixel(x, y, image::Rgba([255, 0, 0, 0]));
                } else {
                    // Opaque cobalt blue
                    img.put_pixel(x, y, image::Rgba([38, 86, 178, 255]));
                }
            }
        }
        let regions = [SemanticRegionSpec {
            role: SemanticColorRole::Stage,
            label: "stage".to_owned(),
            state: None,
            rect: PixelRect { x: 0, y: 0, w: 64, h: 64 },
            confidence: 1.0,
            exclude_rects: Vec::new(),
        }];
        let report = extract_palette_from_image(&img, Some(&regions));
        assert_eq!(report.roles.len(), 1);
        let parsed = Color::from_hex(&report.roles[0].representative_hex);
        assert!(parsed.is_ok());
        if let Ok(col) = parsed {
            assert!(
                col.b > 140 && col.r < 80,
                "transparent red pixels must be ignored during extraction, got {col:?}"
            );
        }
    }

    #[test]
    fn chromatic_outline_preserves_hue_and_avoids_muddy_black_across_cozy_palette() {
        let samples = [
            ("lime_card", Color::rgb(0x84, 0xD8, 0x30)),
            ("gold_card", Color::rgb(0xFF, 0xC2, 0x26)),
            ("pink_ssr", Color::rgb(0xF6, 0x72, 0xAE)),
            ("coral_close", Color::rgb(0xF0, 0x6D, 0x4E)),
        ];
        for (name, col) in samples {
            let spec = derive_chromatic_outline(col, MaterialShadowProfile::CandyEnamel, true);
            assert!(
                spec.outline_contrast_vs_fill >= 3.2,
                "{name}: outline {} vs fill {} contrast too weak ({:.2})",
                spec.outline_hex,
                spec.input_hex,
                spec.outline_contrast_vs_fill
            );
            assert!(
                spec.outline_oklch.c >= 0.06,
                "{name}: chromatic outline {} collapsed toward muddy black (C={:.3})",
                spec.outline_hex,
                spec.outline_oklch.c
            );
            assert!(
                spec.outline_oklch.l < rgb_to_oklch(col).l - 0.25,
                "{name}: outline lightness must sit clearly deeper than fill"
            );
        }
    }

    #[test]
    fn functional_energy_forbids_sunburst_on_selection_inspect_and_settings() {
        for role in [
            FunctionalRole::GridSelectionCursor,
            FunctionalRole::DetailInspectShowcase,
            FunctionalRole::SettingsFormSection,
            FunctionalRole::StandardCard,
            FunctionalRole::RecededCompleted,
        ] {
            let b = resolve_functional_energy(role, LuminanceKey::SplitChiaroscuro);
            assert!(
                !b.allow_sunburst_rays && !b.allow_outer_glow,
                "role {:?} must strictly forbid celebration sunburst/glow",
                role
            );
            assert!(b.calm_interior_required);
        }
        let sel = resolve_functional_energy(
            FunctionalRole::GridSelectionCursor,
            LuminanceKey::SplitChiaroscuro,
        );
        assert!(sel.selection_rim_only);

        for role in [
            FunctionalRole::UrgentRewardClaim,
            FunctionalRole::GrandPrizeAnchor,
            FunctionalRole::ActiveMilestone,
        ] {
            let b = resolve_functional_energy(role, LuminanceKey::HighKeySunlit);
            assert!(b.allow_sunburst_rays && b.allow_outer_glow);
            assert!(b.use_chromatic_outline);
        }
    }
}
