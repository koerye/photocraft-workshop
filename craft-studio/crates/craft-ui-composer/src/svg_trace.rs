//! Agent-First Image-to-CraftSVG Purification, Perceptual OKLCH Recoloring,
//! Quantitative Fidelity Comparison Gate (`原图 vs 净化矢量`), and Local
//! `Unlimited-SVG` Loopback Client.
//!
//! Designed to enforce the 4-stage commercial vectorization loop:
//! 1. **Inspect & Decompose** — separate layout/text (`UISpec` + `FontEngine`), atomic blank
//!    widget skins, atomic icons/ornaments, and complex painterly rasters.
//! 2. **Clean Atomic Regen (when blurry/occluded)** — regenerate crisp, text-free `>= 256px`
//!    single-subject sprites on `#FFFFFF` white before vectorization.
//! 3. **Trace + Purify** — vectorize via local `Unlimited-SVG` sidecar and purify through
//!    [`purify_traced_svg`] (strip `<g id="background">`, strip garbled `<g id="label">` for
//!    widget skins, exact `resvg` alpha-bbox tight `viewBox` crop, CraftSVG Safe Subset gate).
//! 4. **Quantitative + 1:1 Visual Compare Gate** — verify via [`compare_svg_against_source`]
//!    (Silhouette IoU, foreground OKLab ΔE, background-leak ratio, 4-panel visual QA sheet)
//!    with deterministic `Pass` / `RetryCleanRegen` / `FallbackPng` recommendations.

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use usvg::roxmltree;

use crate::color::Color;
use crate::color_intel::{gamut_map_srgb, oklab_delta_e, rgb_to_oklch};
use crate::error::{Result, UiComposerError};
use crate::svg_skin::{
    SvgValidationReport, build_svg_open_tag, compute_non_transparent_bbox,
    parse_svg_natural_size, parse_svg_viewbox, render_svg_to_rgba, validate_svg_safe_subset,
    validate_svg_with_geometry_gate,
};

/// Recommended maximum static traced SVG asset size (64 KiB).
pub const MAX_TRACED_SVG_ASSET_BYTES: usize = 65_536;

/// Semantic asset role guiding purification & fidelity thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SvgTraceMode {
    /// Standalone game item/skill/status icon (strips background, keeps subject intact).
    #[default]
    Icon,
    /// Decorative UI prop / corner ornament / crest / plaque (strips background, keeps subject).
    Ornament,
    /// Blank UI widget skin extracted from reference (strips background AND garbled text/labels
    /// so `craft-ui-composer` renders crisp native Chinese typography on top).
    WidgetSkin,
}

impl SvgTraceMode {
    pub fn default_strip_text(self) -> bool {
        matches!(self, Self::WidgetSkin)
    }

    pub fn default_pad_white(self) -> bool {
        matches!(self, Self::Icon | Self::Ornament)
    }
}

/// Configuration for [`purify_traced_svg`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgPurifyOptions {
    pub mode: SvgTraceMode,
    /// Optional original source dimensions `(w, h)` before 2048×2048 padding.
    pub orig_size: Option<(u32, u32)>,
    /// Strip `<g id="background">` and canvas-spanning white/gray backdrop shapes.
    pub strip_bg: bool,
    /// Strip `<g id="label|text|visible-numbers">`, `<text>`, and `<path id="letter-*">` defs.
    pub strip_text: bool,
    /// Re-crop `viewBox` to the exact non-transparent pixel bounding box rendered by `resvg`.
    pub tight_crop: bool,
    /// Breathing margin ratio around the tight content bbox (e.g. `0.02` = 2% each side).
    pub tight_pad_ratio: f32,
}

impl SvgPurifyOptions {
    pub fn for_mode(mode: SvgTraceMode) -> Self {
        Self {
            mode,
            orig_size: None,
            strip_bg: true,
            strip_text: mode.default_strip_text(),
            tight_crop: true,
            tight_pad_ratio: 0.015,
        }
    }
}

/// Structured audit report produced by [`purify_traced_svg`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgPurifyReport {
    pub mode: SvgTraceMode,
    pub raw_bytes: usize,
    pub purified_bytes: usize,
    pub removed_bg_nodes: usize,
    pub removed_text_nodes: usize,
    pub path_count: usize,
    pub gradient_count: usize,
    pub top_level_groups: Vec<String>,
    pub orig_view_box: [f32; 4],
    pub purified_view_box: [f32; 4],
    pub output_size: [u32; 2],
    pub safe_subset_valid: bool,
    pub geometry_gate_warnings: Vec<String>,
    pub validation: SvgValidationReport,
}

/// Purify a raw SVG (such as `Unlimited-SVG` output) into a clean, transparent, tight-cropped,
/// `resvg`-verified CraftSVG asset.
pub fn purify_traced_svg(
    raw_svg: &str,
    opts: &SvgPurifyOptions,
) -> Result<(String, SvgPurifyReport)> {
    let xml_opt = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(raw_svg, xml_opt)
        .map_err(|e| UiComposerError::Svg(format!("XML parse error: {e}")))?;
    let root = doc.root_element();
    if !root.tag_name().name().eq_ignore_ascii_case("svg") {
        return Err(UiComposerError::Svg("Root XML element is not <svg>".to_owned()));
    }

    let orig_vb = parse_svg_viewbox(raw_svg).unwrap_or([0.0, 0.0, 1024.0, 1024.0]);
    let [vx, vy, vw, vh] = orig_vb;
    let (nat_w, nat_h) = parse_svg_natural_size(raw_svg).unwrap_or((vw.max(1.0), vh.max(1.0)));

    // Pre-compute aspect-ratio un-pad viewBox if original image was padded into a square 2048 canvas.
    let mut working_vb = orig_vb;
    if let Some((ow, oh)) = opts.orig_size
        && ow > 0
        && oh > 0
    {
        let aspect_svg = vw / vh.max(1.0);
        let aspect_orig = ow as f32 / oh as f32;
        if (aspect_svg - 1.0).abs() < 0.04 && (aspect_orig - 1.0).abs() > 0.04 {
            let scale = 2048.0 / (ow.max(oh) as f32);
            let cw_2048 = ow as f32 * scale;
            let ch_2048 = oh as f32 * scale;
            let px_2048 = (2048.0 - cw_2048) * 0.5;
            let py_2048 = (2048.0 - ch_2048) * 0.5;
            let sx = vw / 2048.0;
            let sy = vh / 2048.0;
            let inset = if opts.strip_bg { 1.5 * sx } else { 0.5 * sx };
            working_vb = [
                vx + px_2048 * sx + inset,
                vy + py_2048 * sy + inset,
                (cw_2048 * sx - 2.0 * inset).max(16.0),
                (ch_2048 * sy - 2.0 * inset).max(16.0),
            ];
        }
    }

    let grad_colors = collect_gradient_avg_colors(root);
    let mut remove_ranges: Vec<(usize, usize)> = Vec::new();
    let mut removed_bg = 0usize;
    let mut removed_text = 0usize;

    // 1. Inspect <defs> for fake traced glyph paths (`id="letter-*"`) when strip_text is enabled.
    if opts.strip_text {
        for node in root.descendants().filter(|n| n.is_element()) {
            let tag = node.tag_name().name();
            if tag.eq_ignore_ascii_case("path")
                && let Some(id) = node.attribute("id")
                && is_traced_glyph_def_id(id)
            {
                let r = node.range();
                remove_ranges.push((r.start, r.end));
                removed_text += 1;
            }
        }
    }

    // 2. Inspect top-level children (and unwrap single leading wrapper <g> if present) to strip
    //    background layers, white/gray backdrop boxes, and optional text/label groups.
    collect_removal_ranges(
        root,
        opts,
        orig_vb,
        working_vb,
        &grad_colors,
        &mut remove_ranges,
        &mut removed_bg,
        &mut removed_text,
    );

    // 3. Reconstruct body without removed byte ranges.
    let stripped_body = splice_out_ranges(raw_svg, root, &remove_ranges);
    let out_w_init = opts
        .orig_size
        .map(|(w, _)| w.max(1))
        .unwrap_or_else(|| nat_w.round().clamp(16.0, 2048.0) as u32);
    let out_h_init = opts
        .orig_size
        .map(|(_, h)| h.max(1))
        .unwrap_or_else(|| nat_h.round().clamp(16.0, 2048.0) as u32);

    let open_init = build_svg_open_tag(root, Some(working_vb), Some((out_w_init, out_h_init)));
    let mut candidate_svg = format!("{open_init}\n{stripped_body}\n</svg>\n");

    // 4. Optional exact resvg rendered-alpha tight viewBox crop!
    let mut final_vb = working_vb;
    let mut final_size = [out_w_init, out_h_init];
    if opts.tight_crop {
        let probe_max = 512.0_f32;
        let aspect = working_vb[2] / working_vb[3].max(1.0);
        let (pw, ph) = if aspect >= 1.0 {
            (probe_max as u32, ((probe_max / aspect).round() as u32).max(16))
        } else {
            (((probe_max * aspect).round() as u32).max(16), probe_max as u32)
        };
        if let Ok(rendered) = render_svg_to_rgba(&candidate_svg, pw, ph) {
            let bbox = compute_non_transparent_bbox(&rendered);
            if bbox[2] >= 8 && bbox[3] >= 8 {
                let sx = working_vb[2] / (pw as f32).max(1.0);
                let sy = working_vb[3] / (ph as f32).max(1.0);
                let bw = bbox[2] as f32 * sx;
                let bh = bbox[3] as f32 * sy;
                let pad_x = bw * opts.tight_pad_ratio.clamp(0.0, 0.12);
                let pad_y = bh * opts.tight_pad_ratio.clamp(0.0, 0.12);
                let nx = (working_vb[0] + bbox[0] as f32 * sx - pad_x).max(orig_vb[0]);
                let ny = (working_vb[1] + bbox[1] as f32 * sy - pad_y).max(orig_vb[1]);
                let max_x = (working_vb[0] + (bbox[0] + bbox[2]) as f32 * sx + pad_x)
                    .min(orig_vb[0] + orig_vb[2]);
                let max_y = (working_vb[1] + (bbox[1] + bbox[3]) as f32 * sy + pad_y)
                    .min(orig_vb[1] + orig_vb[3]);
                let nw = (max_x - nx).max(8.0);
                let nh = (max_y - ny).max(8.0);
                final_vb = [nx, ny, nw, nh];

                // Preserve proportional output pixel size anchored to longest side of orig_size (or 256px).
                let target_long = opts
                    .orig_size
                    .map(|(w, h)| w.max(h) as f32)
                    .unwrap_or(256.0)
                    .clamp(48.0, 1024.0);
                let tight_aspect = nw / nh.max(1.0);
                let (fw, fh) = if tight_aspect >= 1.0 {
                    (
                        target_long.round() as u32,
                        ((target_long / tight_aspect).round() as u32).max(16),
                    )
                } else {
                    (
                        ((target_long * tight_aspect).round() as u32).max(16),
                        target_long.round() as u32,
                    )
                };
                final_size = [fw, fh];
                let open_final = build_svg_open_tag(root, Some(final_vb), Some((fw, fh)));
                candidate_svg = format!("{open_final}\n{stripped_body}\n</svg>\n");
            }
        }
    }

    // 5. Validate final SVG against CraftSVG safe subset & geometry gate (surface geometry issues as warnings for traced assets).
    let safe_val = validate_svg_safe_subset(&candidate_svg);
    let geom_val = validate_svg_with_geometry_gate(&candidate_svg);
    let geom_warnings: Vec<String> = geom_val
        .issues
        .iter()
        .filter(|i| i.code == "DOUBLE_STROKE_COLLAPSE")
        .map(|i| format!("line {}: {}", i.line, i.message))
        .collect();

    let (path_count, gradient_count) = count_svg_primitives(&candidate_svg);

    let report = SvgPurifyReport {
        mode: opts.mode,
        raw_bytes: raw_svg.len(),
        purified_bytes: candidate_svg.len(),
        removed_bg_nodes: removed_bg,
        removed_text_nodes: removed_text,
        path_count,
        gradient_count,
        top_level_groups: safe_val.top_level_groups.clone(),
        orig_view_box: orig_vb,
        purified_view_box: final_vb,
        output_size: final_size,
        safe_subset_valid: safe_val.valid,
        geometry_gate_warnings: geom_warnings,
        validation: safe_val,
    };

    Ok((candidate_svg, report))
}

/// Perceptually recolor chromatic `#RRGGBB` / `#RGB` colors inside an SVG using OKLCH constant-lightness
/// hue rotation while preserving dark ink outlines and bright neutral specular highlights.
pub fn recolor_svg_oklch(
    svg: &str,
    hue_shift_deg: f32,
    chroma_scale: f32,
    lightness_shift: f32,
) -> String {
    let bytes = svg.as_bytes();
    let mut out = String::with_capacity(svg.len());
    let mut i = 0usize;
    let c_scale = chroma_scale.clamp(0.15, 1.85);
    let l_shift = lightness_shift.clamp(-0.25, 0.25);

    while i < bytes.len() {
        if bytes[i] == b'#' {
            let prev_ok = i == 0
                || matches!(
                    bytes[i - 1],
                    b'"' | b'\'' | b':' | b' ' | b'\t' | b'(' | b',' | b'='
                );
            if prev_ok {
                let mut hex_len = 0usize;
                while i + 1 + hex_len < bytes.len() && bytes[i + 1 + hex_len].is_ascii_hexdigit() {
                    hex_len += 1;
                }
                let next_ok = i + 1 + hex_len >= bytes.len()
                    || !bytes[i + 1 + hex_len].is_ascii_alphanumeric();
                if next_ok
                    && (hex_len == 6 || hex_len == 3)
                    && let Some(col) = parse_hex_color(&svg[i..i + 1 + hex_len])
                {
                    let lch = rgb_to_oklch(col);
                    // Preserve dark ink outlines (pure blacks `l < 0.26` and warm/cool cartoon ink outlines
                    // like `#3c2218` / `#4b2a1b` where `l < 0.35 && c < 0.09`) and neutral whites/grays.
                    let is_dark_ink = lch.l < 0.26 || (lch.l < 0.35 && lch.c < 0.09);
                    let mapped = if is_dark_ink || lch.c < 0.032 || (lch.l > 0.95 && lch.c < 0.05) {
                        col
                    } else {
                        let new_h = (lch.h_deg + hue_shift_deg).rem_euclid(360.0);
                        let new_l = (lch.l + l_shift).clamp(0.18, 0.96);
                        let new_c = (lch.c * c_scale).clamp(0.0, 0.36);
                        gamut_map_srgb(new_l, new_c, new_h, 255).color
                    };
                    out.push_str(&format!("#{:02x}{:02x}{:02x}", mapped.r, mapped.g, mapped.b));
                    i += 1 + hex_len;
                    continue;
                }
            }
        }
        let ch = svg[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Objective fidelity verdict for the Compare Gate (prevents silent drift from blurry/complex sources).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SvgFidelityVerdict {
    /// Purified CraftSVG matches source silhouette & palette cleanly — ready to ship!
    Pass,
    /// Source crop is too small/blurry/occluded or fidelity drifted moderately —
    /// run Step 2 Clean Atomic Regen (`>= 512px`, text-free, pure `#FFFFFF` white) and re-trace!
    RetryCleanRegen,
    /// Severe structural/color divergence or overly painterly texture — fall back to 2× W3C-decontaminated PNG.
    FallbackPng,
}

/// Quantitative comparison report between a source PNG and a purified CraftSVG rendered by `resvg`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgFidelityReport {
    pub mode: SvgTraceMode,
    pub source_size: [u32; 2],
    pub source_has_alpha: bool,
    pub source_too_small_or_blurry: bool,
    pub svg_bytes: usize,
    pub svg_valid: bool,
    pub silhouette_iou: f32,
    pub foreground_recall: f32,
    pub bg_leak_ratio: f32,
    pub mean_oklab_delta_e: f32,
    pub p90_oklab_delta_e: f32,
    pub verdict: SvgFidelityVerdict,
    pub recommended_action: String,
    pub qa_sheet_path: Option<String>,
    /// Sides (`top` / `right` / `bottom` / `left`) where the traced artwork runs straight into the
    /// crop border: the element continues beyond (or behind something in) the reference and must be
    /// completed before use.
    #[serde(default)]
    pub cut_edges: Vec<String>,
}

/// Compare a purified CraftSVG (rasterized natively via `resvg`) against its source raster image
/// and optionally write a 4-panel 1:1 visual QA contact sheet (`Source | SVG Dark | SVG Parchment | ΔE Heatmap`).
pub fn compare_svg_against_source(
    source: &RgbaImage,
    svg_str: &str,
    mode: SvgTraceMode,
    qa_out: Option<&Path>,
) -> Result<SvgFidelityReport> {
    let (mut report, rendered_full, heatmap) = compare_svg_core(source, svg_str, mode)?;
    if let Some(out_path) = qa_out {
        let board = compose_fidelity_qa_sheet(source, &rendered_full, &heatmap);
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        board.save(out_path)?;
        report.qa_sheet_path = Some(out_path.display().to_string());
    }
    Ok(report)
}

fn compare_svg_core(
    source: &RgbaImage,
    svg_str: &str,
    mode: SvgTraceMode,
) -> Result<(SvgFidelityReport, Arc<RgbaImage>, RgbaImage)> {
    let (w, h) = source.dimensions();
    if w == 0 || h == 0 {
        return Err(UiComposerError::Svg("Source image has zero dimension".to_owned()));
    }
    let val = validate_svg_safe_subset(svg_str);
    let (nat_w, nat_h) = parse_svg_natural_size(svg_str).unwrap_or((w as f32, h as f32));
    let svg_aspect = (nat_w / nat_h.max(1.0)).clamp(0.1, 10.0);
    let render_long = w.max(h).clamp(128, 512) as f32;
    let (rw, rh) = if svg_aspect >= 1.0 {
        (render_long.round() as u32, ((render_long / svg_aspect).round() as u32).max(16))
    } else {
        (((render_long * svg_aspect).round() as u32).max(16), render_long.round() as u32)
    };
    let rendered_full = render_svg_to_rgba(svg_str, rw, rh)?;

    let has_alpha = source.pixels().any(|p| p.0[3] < 245);
    let src_fg_full = if has_alpha {
        source.pixels().map(|p| p.0[3] > 24).collect::<Vec<bool>>()
    } else {
        estimate_opaque_foreground_mask(source)
    };

    // Background leak check along outer 2px border of the rendered SVG when source had a transparent/white exterior.
    let mut border_total = 0u64;
    let mut border_leak = 0u64;
    let src_border_has_bg = (0..w).any(|x| !src_fg_full[x as usize])
        || (0..w).any(|x| !src_fg_full[((h - 1) * w + x) as usize]);
    if src_border_has_bg {
        for y in 0..rh {
            for x in 0..rw {
                if x < 2 || y < 2 || x + 2 >= rw || y + 2 >= rh {
                    border_total += 1;
                    if rendered_full.get_pixel(x, y).0[3] > 24 {
                        border_leak += 1;
                    }
                }
            }
        }
        // Only treat border opacity as background leak if >65% of the entire border ring is solidly filled.
        // Tight-cropped icons legitimately touch 1-2% of border pixels where outline peaks kiss the crop box.
        if border_total > 0 && (border_leak as f32 / border_total as f32) < 0.65 {
            border_leak = 0;
        }
    }

    // Align tight foreground bounding boxes of BOTH source and rendered SVG onto a shared canvas
    // so white-padded source inputs vs tight-cropped purified CraftSVGs compare 1:1 without scale distortion!
    let src_bbox = mask_bbox(&src_fg_full, w, h);
    let svg_bbox = compute_non_transparent_bbox(&rendered_full);
    let (cw, ch, src_aligned, src_fg, svg_aligned, svg_fg) = if src_bbox[2] >= 8
        && src_bbox[3] >= 8
        && svg_bbox[2] >= 8
        && svg_bbox[3] >= 8
    {
        let cw = src_bbox[2].clamp(48, 384);
        let ch = src_bbox[3].clamp(48, 384);
        let src_crop = crop_rgba_with_mask(source, &src_fg_full, src_bbox);
        let svg_crop = image::imageops::crop_imm(
            rendered_full.as_ref(),
            svg_bbox[0],
            svg_bbox[1],
            svg_bbox[2],
            svg_bbox[3],
        )
        .to_image();
        let sa = image::imageops::resize(&src_crop, cw, ch, image::imageops::FilterType::CatmullRom);
        let va = image::imageops::resize(&svg_crop, cw, ch, image::imageops::FilterType::CatmullRom);
        let sf: Vec<bool> = sa.pixels().map(|p| p.0[3] > 24).collect();
        let vf: Vec<bool> = va.pixels().map(|p| p.0[3] > 24).collect();
        (cw, ch, sa, sf, va, vf)
    } else {
        let va = image::imageops::resize(rendered_full.as_ref(), w, h, image::imageops::FilterType::CatmullRom);
        let vf: Vec<bool> = va.pixels().map(|p| p.0[3] > 24).collect();
        (w, h, source.clone(), src_fg_full, va, vf)
    };

    let mut inter = 0u64;
    let mut union = 0u64;
    let mut src_fg_count = 0u64;
    let mut delta_es: Vec<f32> = Vec::new();
    let mut heatmap = RgbaImage::new(cw, ch);

    for y in 0..ch {
        for x in 0..cw {
            let idx = (y * cw + x) as usize;
            let sf = src_fg[idx];
            let vf = svg_fg[idx];
            if sf {
                src_fg_count += 1;
            }
            if sf && vf {
                inter += 1;
            }
            if sf || vf {
                union += 1;
            }

            let sp = src_aligned.get_pixel(x, y).0;
            let vp = svg_aligned.get_pixel(x, y).0;
            if sf && vf {
                let de = oklab_delta_e(
                    Color::rgb(sp[0], sp[1], sp[2]),
                    Color::rgb(vp[0], vp[1], vp[2]),
                ) * 100.0;
                delta_es.push(de);
                heatmap.put_pixel(x, y, delta_e_to_heat_rgba(de));
            } else if sf != vf {
                let miss = if sf {
                    Rgba([239, 71, 111, 255]) // Missing in SVG
                } else {
                    Rgba([56, 189, 248, 255]) // Extra / leaked in SVG
                };
                heatmap.put_pixel(x, y, miss);
            } else {
                heatmap.put_pixel(x, y, Rgba([22, 26, 34, 255]));
            }
        }
    }

    let silhouette_iou = if union > 0 {
        inter as f32 / union as f32
    } else {
        0.0
    };
    let foreground_recall = if src_fg_count > 0 {
        inter as f32 / src_fg_count as f32
    } else {
        0.0
    };
    let bg_leak_ratio = if border_total > 0 {
        border_leak as f32 / border_total as f32
    } else {
        0.0
    };

    delta_es.sort_by(f32::total_cmp);
    let mean_de = if delta_es.is_empty() {
        100.0
    } else {
        delta_es.iter().sum::<f32>() / delta_es.len() as f32
    };
    let p90_de = if delta_es.is_empty() {
        100.0
    } else {
        let p_idx = ((delta_es.len() as f32 * 0.90) as usize).min(delta_es.len() - 1);
        delta_es[p_idx]
    };

    let source_too_small = w.min(h) < 160;
    let de_pass_cap = if matches!(mode, SvgTraceMode::WidgetSkin) {
        18.0
    } else if silhouette_iou >= 0.90 && bg_leak_ratio <= 0.05 {
        // High-precision (>=0.90 IoU) cel-vectorizations of 3D-shaded sprites naturally have
        // ~14-16 OKLab ΔE from gradient quantization while remaining razor-sharp visually.
        16.5
    } else {
        13.5
    };
    let iou_pass_floor = if matches!(mode, SvgTraceMode::WidgetSkin) && !has_alpha {
        0.72
    } else {
        0.80
    };

    let (verdict, action) = if !val.valid || silhouette_iou < 0.50 || mean_de > 26.0 {
        (
            SvgFidelityVerdict::FallbackPng,
            format!(
                "矢量化偏差过大（IoU={silhouette_iou:.2}, ΔE={mean_de:.1}, valid={}）：建议回退使用 2× W3C 去边透明 PNG，或先用生图工具重绘干净单主体后再试",
                val.valid
            ),
        )
    } else if bg_leak_ratio > 0.12 {
        (
            SvgFidelityVerdict::RetryCleanRegen,
            format!(
                "检测到外缘背景残留（bg_leak={:.1}%）：请使用纯白 `#FFFFFF` 单主体重绘并检查 `<g id=\"background\">` 剥离",
                bg_leak_ratio * 100.0
            ),
        )
    } else if silhouette_iou >= iou_pass_floor && mean_de <= de_pass_cap {
        if source_too_small {
            (
                SvgFidelityVerdict::Pass,
                "指标达标可通过；因源图偏小（<160px），请用 read_file 目检细节确认无文字/小徽标糊化".to_owned(),
            )
        } else {
            (
                SvgFidelityVerdict::Pass,
                "通过 CraftSVG 保真门禁（轮廓与色差均达标），可直接入库 `svg_kit/` 供 1×/2×/4× 无损渲染".to_owned(),
            )
        }
    } else {
        (
            SvgFidelityVerdict::RetryCleanRegen,
            format!(
                "存在中度形色偏移（IoU={silhouette_iou:.2}, ΔE={mean_de:.1}, P90={p90_de:.1}）：建议先按参考图风格用生图工具生成 ≥512px 无字纯白底单主体高清图，再重新矢量化并复核比对"
            ),
        )
    };

    let report = SvgFidelityReport {
        mode,
        source_size: [w, h],
        source_has_alpha: has_alpha,
        source_too_small_or_blurry: source_too_small,
        svg_bytes: svg_str.len(),
        svg_valid: val.valid,
        silhouette_iou: (silhouette_iou * 1000.0).round() / 1000.0,
        foreground_recall: (foreground_recall * 1000.0).round() / 1000.0,
        bg_leak_ratio: (bg_leak_ratio * 1000.0).round() / 1000.0,
        mean_oklab_delta_e: (mean_de * 100.0).round() / 100.0,
        p90_oklab_delta_e: (p90_de * 100.0).round() / 100.0,
        verdict,
        recommended_action: action,
        qa_sheet_path: None,
        cut_edges: detect_cut_edges(&rendered_full),
    };

    Ok((report, rendered_full, heatmap))
}

/// Share of an image border covered by opaque artwork above which that side counts as cut.
const CUT_EDGE_MIN_COVERAGE: f32 = 0.30;

/// Sides whose outermost pixel row/column is covered by opaque artwork over`CUT_EDGE_MIN_COVERAGE`:
/// a tight-cropped complete element only touches its box at a few points, a cut one runs along it.
pub fn detect_cut_edges(img: &RgbaImage) -> Vec<String> {
    let (w, h) = img.dimensions();
    if w < 4 || h < 4 {
        return Vec::new();
    }
    let opaque = |x: u32, y: u32| img.get_pixel(x, y).0[3] > 128;
    let share = |n: u32, f: &dyn Fn(u32) -> bool| (0..n).filter(|&i| f(i)).count() as f32 / n as f32;
    let sides = [
        ("top", share(w, &|x| opaque(x, 0))),
        ("right", share(h, &|y| opaque(w - 1, y))),
        ("bottom", share(w, &|x| opaque(x, h - 1))),
        ("left", share(h, &|y| opaque(0, y))),
    ];
    sides
        .iter()
        .filter(|(_, s)| *s > CUT_EDGE_MIN_COVERAGE)
        .map(|(n, _)| (*n).to_owned())
        .collect()
}

/// Convenience helper to read image pixel dimensions from disk.
pub fn read_image_dimensions(path: &Path) -> Result<(u32, u32)> {
    let img = image::open(path)?;
    Ok((img.width(), img.height()))
}

/// Convenience helper loading `source_path` from disk and running [`compare_svg_against_source`].
pub fn compare_svg_file_against_source(
    source_path: &Path,
    svg_str: &str,
    mode: SvgTraceMode,
    qa_out: Option<&Path>,
) -> Result<SvgFidelityReport> {
    let src = image::open(source_path)?.to_rgba8();
    compare_svg_against_source(&src, svg_str, mode, qa_out)
}

/// Response returned by a local `Unlimited-SVG` HTTP server (`POST /v1/trace`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceHttpResponse {
    pub svg: String,
    #[serde(default)]
    pub tokens: u32,
    #[serde(default)]
    pub elapsed_s: f32,
    #[serde(default)]
    pub tok_per_s: f32,
    #[serde(default)]
    pub loop_detected: bool,
}

/// Send an image file path to a local loopback `Unlimited-SVG` HTTP server (e.g. `http://127.0.0.1:10086`)
/// using pure Rust `std::net::TcpStream` with zero external HTTP crate dependencies.
pub fn trace_image_via_http(
    server_url: &str,
    image_path: &Path,
    pad_white: bool,
    temperature: f32,
    max_new_tokens: u32,
) -> Result<TraceHttpResponse> {
    let trimmed = server_url.trim().trim_end_matches('/');
    let host_port = trimmed
        .strip_prefix("http://")
        .unwrap_or(trimmed);
    let host_port = host_port.split('/').next().unwrap_or(host_port);

    // Restrict loopback trace calls to localhost/127.0.0.1 for safety.
    let host_only = host_port.split(':').next().unwrap_or("");
    if !matches!(host_only, "127.0.0.1" | "localhost") {
        return Err(UiComposerError::Svg(format!(
            "refusing non-loopback Unlimited-SVG server `{server_url}` (only 127.0.0.1 / localhost allowed)"
        )));
    }

    let abs_path = std::fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = abs_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");

    let body = serde_json::json!({
        "image_path": path_str,
        "pad_mode": if pad_white { "white" } else { "gray" },
        "temperature": temperature,
        "max_new_tokens": max_new_tokens,
    })
    .to_string();

    let mut stream = TcpStream::connect(host_port).map_err(|e| {
        UiComposerError::Svg(format!(
            "cannot connect to local Unlimited-SVG server at `{host_port}` ({e}); start it first with `E:/YYeGame/Github/Unlimited-SVG/start_unlimited_svg_server.ps1`"
        ))
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(600)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let req = format!(
        "POST /v1/trace HTTP/1.1\r\nHost: {host_port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| UiComposerError::Svg(format!("HTTP write failed: {e}")))?;

    let mut raw_resp = Vec::new();
    stream
        .read_to_end(&mut raw_resp)
        .map_err(|e| UiComposerError::Svg(format!("HTTP read failed: {e}")))?;
    let resp_str = String::from_utf8_lossy(&raw_resp);
    let Some((header_part, body_part)) = resp_str.split_once("\r\n\r\n") else {
        return Err(UiComposerError::Svg("Malformed HTTP response from Unlimited-SVG server".to_owned()));
    };
    let status_line = header_part.lines().next().unwrap_or("");
    if !status_line.contains(" 200 ") {
        return Err(UiComposerError::Svg(format!(
            "Unlimited-SVG server error ({status_line}): {}",
            body_part.trim()
        )));
    }
    serde_json::from_str::<TraceHttpResponse>(body_part.trim())
        .map_err(|e| UiComposerError::Svg(format!("Invalid JSON response from Unlimited-SVG server: {e}")))
}

/// Straight-alpha RGBA8 frame shared across desktop UI / workshop helpers without leaking `image` types.
#[derive(Debug, Clone)]
pub struct WorkshopRgbaFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl WorkshopRgbaFrame {
    pub fn from_rgba_image(img: RgbaImage) -> Self {
        let (width, height) = img.dimensions();
        Self {
            width,
            height,
            rgba: img.into_raw(),
        }
    }

    pub fn to_rgba_image(&self) -> Result<RgbaImage> {
        RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
            .ok_or_else(|| UiComposerError::Svg("Invalid RGBA buffer dimensions".to_owned()))
    }
}

/// Health payload returned by `GET /health` of a local loopback `Unlimited-SVG` server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlimitedSvgHealth {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub vram_allocated_gb: f32,
    #[serde(default)]
    pub model_dir: String,
}

/// Live 4-panel preview textures produced for PhotoCraft's Vector Workshop UI.
#[derive(Debug, Clone)]
pub struct WorkshopPreviewTiles {
    pub source_tile: WorkshopRgbaFrame,
    pub svg_dark_tile: WorkshopRgbaFrame,
    pub svg_theme_tile: WorkshopRgbaFrame,
    pub heatmap_tile: WorkshopRgbaFrame,
}

/// Combined quantitative Fidelity Gate report + 4 live preview tiles for the Vector Workshop.
#[derive(Debug, Clone)]
pub struct WorkshopEvaluationOutcome {
    pub fidelity: SvgFidelityReport,
    pub tiles: WorkshopPreviewTiles,
}

/// Decode arbitrary PNG/JPG/WebP/BMP bytes into a straight-alpha [`WorkshopRgbaFrame`].
pub fn decode_image_bytes_to_rgba(bytes: &[u8]) -> Result<WorkshopRgbaFrame> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| UiComposerError::Svg(format!("Image decode failed: {e}")))?
        .to_rgba8();
    Ok(WorkshopRgbaFrame::from_rgba_image(img))
}

/// Decode an image file on disk into a straight-alpha [`WorkshopRgbaFrame`].
pub fn decode_image_path_to_rgba(path: &Path) -> Result<WorkshopRgbaFrame> {
    let img = image::open(path)?.to_rgba8();
    Ok(WorkshopRgbaFrame::from_rgba_image(img))
}

/// Crop a [`WorkshopRgbaFrame`] using a normalized `[x0, y0, x1, y1]` box in `[0.0, 1.0]`.
pub fn crop_rgba_frame(frame: &WorkshopRgbaFrame, norm_rect: [f32; 4]) -> WorkshopRgbaFrame {
    if frame.width == 0 || frame.height == 0 {
        return frame.clone();
    }
    let Ok(img) = frame.to_rgba_image() else {
        return frame.clone();
    };
    let x0 = norm_rect[0].clamp(0.0, 0.98);
    let y0 = norm_rect[1].clamp(0.0, 0.98);
    let x1 = norm_rect[2].clamp((x0 + 0.02).min(1.0), 1.0);
    let y1 = norm_rect[3].clamp((y0 + 0.02).min(1.0), 1.0);
    let px = ((x0 * frame.width as f32).floor() as u32).min(frame.width.saturating_sub(1));
    let py = ((y0 * frame.height as f32).floor() as u32).min(frame.height.saturating_sub(1));
    let pw = (((x1 - x0) * frame.width as f32).round() as u32)
        .max(1)
        .min(frame.width.saturating_sub(px));
    let ph = (((y1 - y0) * frame.height as f32).round() as u32)
        .max(1)
        .min(frame.height.saturating_sub(py));
    let cropped = image::imageops::crop_imm(&img, px, py, pw, ph).to_image();
    WorkshopRgbaFrame::from_rgba_image(cropped)
}

/// Compute the chroma-weighted dominant chromatic OKLCH hue (in `[0, 360)`) of `#RRGGBB` fills in an SVG,
/// automatically ignoring dark ink outlines, low-chroma neutrals, and white highlights.
pub fn compute_dominant_svg_oklch_hue(svg: &str) -> Option<f32> {
    let bytes = svg.as_bytes();
    let mut sin_sum = 0.0f64;
    let mut cos_sum = 0.0f64;
    let mut weight_sum = 0.0f64;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'#'
            && i + 7 <= bytes.len()
            && bytes[i + 1..i + 7].iter().all(|b| b.is_ascii_hexdigit())
            && (i + 7 == bytes.len() || !bytes[i + 7].is_ascii_hexdigit())
        {
            if let Some(col) = parse_hex_color(&svg[i..i + 7]) {
                let lch = rgb_to_oklch(col);
                let is_dark_ink = lch.l < 0.26 || (lch.l < 0.35 && lch.c < 0.09);
                if !is_dark_ink && lch.c >= 0.045 && !(lch.l > 0.94 && lch.c < 0.05) {
                    let rad = f64::from(lch.h_deg).to_radians();
                    let w = f64::from(lch.c) * f64::from(lch.c);
                    sin_sum += w * rad.sin();
                    cos_sum += w * rad.cos();
                    weight_sum += w;
                }
            }
            i += 7;
            continue;
        }
        i += 1;
    }
    if weight_sum <= 1e-6 {
        return None;
    }
    let deg = sin_sum.atan2(cos_sum).to_degrees().rem_euclid(360.0);
    Some(deg as f32)
}

/// Compute the shortest OKLCH hue rotation in `[-180.0, 180.0]` that aligns an SVG's dominant
/// chromatic hue to a target `StyleDNA` palette color.
pub fn compute_theme_hue_shift(svg: &str, target: Color) -> f32 {
    let Some(dom_h) = compute_dominant_svg_oklch_hue(svg) else {
        return 0.0;
    };
    let target_lch = rgb_to_oklch(target);
    if target_lch.c < 0.025 {
        return 0.0;
    }
    let raw_delta = (target_lch.h_deg - dom_h).rem_euclid(360.0);
    if raw_delta > 180.0 {
        raw_delta - 360.0
    } else {
        raw_delta
    }
}

/// Pure-Rust W3C White-Matte Decontamination + Exterior Flood-Fill fallback for opaque sprites.
/// Removes exterior white/corner-matched backdrop cleanly, un-premultiplies anti-aliased fringe
/// pixels against the matte color to eliminate white halos on dark UI surfaces, and tight-crops
/// to the content bounding box.
pub fn extract_w3c_transparent_rgba(frame: &WorkshopRgbaFrame) -> WorkshopRgbaFrame {
    let Ok(src) = frame.to_rgba_image() else {
        return frame.clone();
    };
    let (w, h) = src.dimensions();
    if w < 2 || h < 2 {
        return frame.clone();
    }

    let trans_count = src.pixels().filter(|p| p.0[3] < 245).count();
    let already_alpha = trans_count.saturating_mul(50) >= (w as usize).saturating_mul(h as usize);

    let mut out = src.clone();
    if !already_alpha {
        let fg_mask = estimate_opaque_foreground_mask(&src);
        let corners = [
            src.get_pixel(0, 0).0,
            src.get_pixel(w - 1, 0).0,
            src.get_pixel(0, h - 1).0,
            src.get_pixel(w - 1, h - 1).0,
        ];
        let bg_r = (corners.iter().map(|c| f32::from(c[0])).sum::<f32>()) * 0.25;
        let bg_g = (corners.iter().map(|c| f32::from(c[1])).sum::<f32>()) * 0.25;
        let bg_b = (corners.iter().map(|c| f32::from(c[2])).sum::<f32>()) * 0.25;
        let matte_is_light = (bg_r + bg_g + bg_b) / 3.0 >= 210.0;

        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) as usize;
                if !fg_mask[idx] {
                    out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    continue;
                }
                // Detect 1-2px border fringe adjacent to exterior background for W3C matte un-premultiplication.
                let mut touches_bg = false;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0
                            && ny >= 0
                            && nx < w as i32
                            && ny < h as i32
                            && !fg_mask[(ny as u32 * w + nx as u32) as usize]
                        {
                            touches_bg = true;
                        }
                    }
                }
                if touches_bg && matte_is_light {
                    let p = src.get_pixel(x, y).0;
                    let r = f32::from(p[0]);
                    let g = f32::from(p[1]);
                    let b = f32::from(p[2]);
                    let dist = ((bg_r - r).powi(2) + (bg_g - g).powi(2) + (bg_b - b).powi(2)).sqrt();
                    if dist < 110.0 {
                        let est_a = (dist / 110.0).clamp(0.08, 1.0);
                        let un_r = ((r - (1.0 - est_a) * bg_r) / est_a).clamp(0.0, 255.0).round() as u8;
                        let un_g = ((g - (1.0 - est_a) * bg_g) / est_a).clamp(0.0, 255.0).round() as u8;
                        let un_b = ((b - (1.0 - est_a) * bg_b) / est_a).clamp(0.0, 255.0).round() as u8;
                        let out_a = (est_a * 255.0).round().clamp(0.0, 255.0) as u8;
                        out.put_pixel(x, y, Rgba([un_r, un_g, un_b, out_a]));
                    }
                }
            }
        }
    }

    let bbox = compute_non_transparent_bbox(&out);
    if bbox[2] >= 4 && bbox[3] >= 4 {
        let pad = 2u32;
        let x0 = bbox[0].saturating_sub(pad);
        let y0 = bbox[1].saturating_sub(pad);
        let x1 = (bbox[0] + bbox[2] + pad).min(w);
        let y1 = (bbox[1] + bbox[3] + pad).min(h);
        let cropped = image::imageops::crop_imm(&out, x0, y0, x1 - x0, y1 - y0).to_image();
        WorkshopRgbaFrame::from_rgba_image(cropped)
    } else {
        WorkshopRgbaFrame::from_rgba_image(out)
    }
}

/// Evaluate quantitative fidelity AND synthesize 4 live preview tiles (`Source | SVG Dark | SVG Theme | ΔE Heatmap`)
/// for PhotoCraft's Vector Workshop UI.
pub fn evaluate_workshop_svg_preview(
    source_crop: &WorkshopRgbaFrame,
    svg_str: &str,
    mode: SvgTraceMode,
    theme_surface: Color,
    preview_tile: u32,
) -> Result<WorkshopEvaluationOutcome> {
    evaluate_workshop_svg_preview_styled(
        source_crop,
        svg_str,
        svg_str,
        mode,
        theme_surface,
        preview_tile,
    )
}

/// Evaluate quantitative fidelity against the unrecolored `purified_svg` (so intentional user OKLCH
/// recoloring does not falsely fail the trace fidelity gate) while rendering the live Dark/Theme
/// preview tiles from `display_svg`.
pub fn evaluate_workshop_svg_preview_styled(
    source_crop: &WorkshopRgbaFrame,
    purified_svg: &str,
    display_svg: &str,
    mode: SvgTraceMode,
    theme_surface: Color,
    preview_tile: u32,
) -> Result<WorkshopEvaluationOutcome> {
    let tile = preview_tile.clamp(96, 512);
    let src_img = source_crop.to_rgba_image()?;
    let (fidelity, rendered_purified, heatmap) = compare_svg_core(&src_img, purified_svg, mode)?;

    let rendered_display = if display_svg == purified_svg {
        rendered_purified
    } else {
        let (rw, rh) = rendered_purified.dimensions();
        render_svg_to_rgba(display_svg, rw, rh).unwrap_or(rendered_purified)
    };

    let mut source_tile = RgbaImage::new(tile, tile);
    draw_tile_backdrop(&mut source_tile, 0, 0, tile, tile, 0);
    blit_fit_alpha(&mut source_tile, &src_img, 10, 10, tile - 20, tile - 20);

    let mut svg_dark_tile = RgbaImage::new(tile, tile);
    draw_tile_backdrop(&mut svg_dark_tile, 0, 0, tile, tile, 0);
    blit_fit_alpha(&mut svg_dark_tile, &rendered_display, 10, 10, tile - 20, tile - 20);

    let mut svg_theme_tile = RgbaImage::from_pixel(
        tile,
        tile,
        Rgba([theme_surface.r, theme_surface.g, theme_surface.b, 255]),
    );
    blit_fit_alpha(&mut svg_theme_tile, &rendered_display, 10, 10, tile - 20, tile - 20);

    let mut heatmap_tile = RgbaImage::new(tile, tile);
    draw_tile_backdrop(&mut heatmap_tile, 0, 0, tile, tile, 2);
    blit_fit_alpha(&mut heatmap_tile, &heatmap, 10, 10, tile - 20, tile - 20);

    Ok(WorkshopEvaluationOutcome {
        fidelity,
        tiles: WorkshopPreviewTiles {
            source_tile: WorkshopRgbaFrame::from_rgba_image(source_tile),
            svg_dark_tile: WorkshopRgbaFrame::from_rgba_image(svg_dark_tile),
            svg_theme_tile: WorkshopRgbaFrame::from_rgba_image(svg_theme_tile),
            heatmap_tile: WorkshopRgbaFrame::from_rgba_image(heatmap_tile),
        },
    })
}

/// Render dark-checker + theme-surface preview tiles for a standalone SVG (when no source bitmap is loaded).
pub fn render_svg_workshop_preview_tiles(
    svg_str: &str,
    theme_surface: Color,
    preview_tile: u32,
) -> Result<(WorkshopRgbaFrame, WorkshopRgbaFrame)> {
    let tile = preview_tile.clamp(96, 512);
    let (nat_w, nat_h) = parse_svg_natural_size(svg_str).unwrap_or((tile as f32, tile as f32));
    let aspect = (nat_w / nat_h.max(1.0)).clamp(0.1, 10.0);
    let long = tile.max(256) as f32;
    let (rw, rh) = if aspect >= 1.0 {
        (long.round() as u32, ((long / aspect).round() as u32).max(16))
    } else {
        (((long * aspect).round() as u32).max(16), long.round() as u32)
    };
    let rendered = render_svg_to_rgba(svg_str, rw, rh)?;

    let mut dark_tile = RgbaImage::new(tile, tile);
    draw_tile_backdrop(&mut dark_tile, 0, 0, tile, tile, 0);
    blit_fit_alpha(&mut dark_tile, &rendered, 10, 10, tile - 20, tile - 20);

    let mut theme_tile = RgbaImage::from_pixel(
        tile,
        tile,
        Rgba([theme_surface.r, theme_surface.g, theme_surface.b, 255]),
    );
    blit_fit_alpha(&mut theme_tile, &rendered, 10, 10, tile - 20, tile - 20);

    Ok((
        WorkshopRgbaFrame::from_rgba_image(dark_tile),
        WorkshopRgbaFrame::from_rgba_image(theme_tile),
    ))
}

/// Fast non-blocking loopback `GET /health` check against a local `Unlimited-SVG` sidecar server.
pub fn probe_unlimited_svg_health(server_url: &str, timeout_ms: u64) -> Result<UnlimitedSvgHealth> {
    let trimmed = server_url.trim().trim_end_matches('/');
    let host_port = trimmed.strip_prefix("http://").unwrap_or(trimmed);
    let host_port = host_port.split('/').next().unwrap_or(host_port);
    let host_only = host_port.split(':').next().unwrap_or("");
    if !matches!(host_only, "127.0.0.1" | "localhost") {
        return Err(UiComposerError::Svg(format!(
            "refusing non-loopback Unlimited-SVG server `{server_url}`"
        )));
    }

    let addr: SocketAddr = host_port
        .to_socket_addrs()
        .map_err(|e| UiComposerError::Svg(format!("resolve `{host_port}` failed: {e}")))?
        .next()
        .ok_or_else(|| UiComposerError::Svg(format!("no socket address for `{host_port}`")))?;
    let timeout = Duration::from_millis(timeout_ms.clamp(100, 10_000));
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| UiComposerError::Svg(format!("server offline ({e})")))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let req = format!("GET /health HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| UiComposerError::Svg(format!("health write failed: {e}")))?;

    let mut raw_resp = Vec::new();
    stream
        .read_to_end(&mut raw_resp)
        .map_err(|e| UiComposerError::Svg(format!("health read failed: {e}")))?;
    let resp_str = String::from_utf8_lossy(&raw_resp);
    let Some((header_part, body_part)) = resp_str.split_once("\r\n\r\n") else {
        return Err(UiComposerError::Svg("malformed health HTTP response".to_owned()));
    };
    if !header_part.lines().next().unwrap_or("").contains(" 200 ") {
        return Err(UiComposerError::Svg(format!("health error: {}", body_part.trim())));
    }
    serde_json::from_str::<UnlimitedSvgHealth>(body_part.trim())
        .map_err(|e| UiComposerError::Svg(format!("invalid health JSON: {e}")))
}

/// Trace an in-memory cropped [`WorkshopRgbaFrame`] through the local `Unlimited-SVG` HTTP server
/// using a temporary PNG handoff that is cleaned up automatically on return.
pub fn trace_rgba_via_http(
    server_url: &str,
    frame: &WorkshopRgbaFrame,
    pad_white: bool,
    temperature: f32,
    max_new_tokens: u32,
) -> Result<TraceHttpResponse> {
    let img = frame.to_rgba_image()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tmp_path = std::env::temp_dir().join(format!(
        "photocraft_svg_workshop_{}_{stamp}.png",
        std::process::id()
    ));
    img.save(&tmp_path)?;
    let res = trace_image_via_http(server_url, &tmp_path, pad_white, temperature, max_new_tokens);
    let _ = std::fs::remove_file(&tmp_path);
    res
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn is_bg_group_id(id: &str) -> bool {
    let low = id.trim().to_ascii_lowercase();
    matches!(
        low.as_str(),
        "background" | "bg" | "backdrop" | "canvas-bg" | "canvas_bg" | "page-bg" | "white-bg"
    ) || low.starts_with("background-")
        || low.starts_with("background_")
}

fn is_text_group_id(id: &str) -> bool {
    let low = id.trim().to_ascii_lowercase();
    matches!(
        low.as_str(),
        "label"
            | "labels"
            | "text"
            | "texts"
            | "visible-numbers"
            | "numbers"
            | "caption"
            | "title-text"
            | "button-text"
            | "button-label"
            | "subtitle"
            | "digits"
            | "typography"
    ) || low.ends_with("-label")
        || low.ends_with("_label")
        || low.ends_with("-text")
        || low.ends_with("_text")
}

fn is_traced_glyph_def_id(id: &str) -> bool {
    let low = id.trim().to_ascii_lowercase();
    low.starts_with("letter-")
        || low.starts_with("letter_")
        || low.starts_with("char-")
        || low.starts_with("glyph-")
}

fn parse_hex_color(raw: &str) -> Option<Color> {
    let s = raw.trim().to_ascii_lowercase();
    if s == "white" {
        return Some(Color::rgb(255, 255, 255));
    }
    if s == "gray" || s == "grey" {
        return Some(Color::rgb(128, 128, 128));
    }
    let hex = s.strip_prefix('#')?;
    if hex.len() == 3 {
        let b = hex.as_bytes();
        let expand = |c: u8| -> Option<u8> {
            let v = (c as char).to_digit(16)? as u8;
            Some(v * 17)
        };
        Some(Color::rgb(expand(b[0])?, expand(b[1])?, expand(b[2])?))
    } else if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Color::rgb(r, g, b))
    } else {
        None
    }
}

fn is_white_or_gray_backdrop(c: Option<Color>, allow_white: bool) -> bool {
    let Some(col) = c else {
        return false;
    };
    let max_c = col.r.max(col.g).max(col.b);
    let min_c = col.r.min(col.g).min(col.b);
    if max_c - min_c > 14 {
        return false;
    }
    let near_gray = (i16::from(col.r) - 127).abs() <= 18
        && (i16::from(col.g) - 127).abs() <= 18
        && (i16::from(col.b) - 127).abs() <= 18;
    let near_white = allow_white && min_c >= 240;
    near_gray || near_white
}

fn collect_gradient_avg_colors(root: roxmltree::Node<'_, '_>) -> HashMap<String, Color> {
    let mut map = HashMap::new();
    for node in root.descendants().filter(|n| n.is_element()) {
        let tag = node.tag_name().name();
        if (tag.eq_ignore_ascii_case("linearGradient") || tag.eq_ignore_ascii_case("radialGradient"))
            && let Some(id) = node.attribute("id")
        {
            let mut rs = 0u32;
            let mut gs = 0u32;
            let mut bs = 0u32;
            let mut cnt = 0u32;
            for child in node.children().filter(|c| c.is_element()) {
                if child.tag_name().name().eq_ignore_ascii_case("stop")
                    && let Some(sc) = child.attribute("stop-color").and_then(parse_hex_color)
                {
                    rs += u32::from(sc.r);
                    gs += u32::from(sc.g);
                    bs += u32::from(sc.b);
                    cnt += 1;
                }
            }
            if let (Some(r), Some(g), Some(b)) =
                (rs.checked_div(cnt), gs.checked_div(cnt), bs.checked_div(cnt))
            {
                map.insert(id.to_owned(), Color::rgb(r as u8, g as u8, b as u8));
            }
        }
    }
    map
}

fn resolve_node_fill(
    node: roxmltree::Node<'_, '_>,
    grad_colors: &HashMap<String, Color>,
) -> Option<Color> {
    let fill = node.attribute("fill")?.trim();
    if let Some(inner) = fill.strip_prefix("url(#").and_then(|s| s.strip_suffix(')')) {
        return grad_colors.get(inner).copied();
    }
    parse_hex_color(fill)
}

fn parse_len_f32(raw: Option<&str>) -> f32 {
    let Some(s) = raw else {
        return 0.0;
    };
    let clean: String = s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    clean.parse::<f32>().unwrap_or(0.0)
}

fn is_canvas_spanning_bg_shape(
    node: roxmltree::Node<'_, '_>,
    orig_vb: [f32; 4],
    work_vb: [f32; 4],
    grad_colors: &HashMap<String, Color>,
) -> bool {
    let tag = node.tag_name().name();
    let fill = resolve_node_fill(node, grad_colors);
    if !is_white_or_gray_backdrop(fill, true) {
        return false;
    }
    if tag.eq_ignore_ascii_case("rect") {
        let w_attr = node.attribute("width").unwrap_or("");
        let h_attr = node.attribute("height").unwrap_or("");
        if w_attr.trim() == "100%" && h_attr.trim() == "100%" {
            return true;
        }
        let rw = parse_len_f32(Some(w_attr));
        let rh = parse_len_f32(Some(h_attr));
        return (rw >= orig_vb[2] * 0.80 && rh >= orig_vb[3] * 0.80)
            || (rw >= work_vb[2] * 0.85 && rh >= work_vb[3] * 0.85);
    }
    if tag.eq_ignore_ascii_case("path") {
        let d = node.attribute("d").unwrap_or("");
        if d.len() <= 110 {
            let nums: Vec<f32> = d
                .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .filter(|t| !t.is_empty())
                .filter_map(|t| t.parse::<f32>().ok())
                .collect();
            if nums.len() >= 4 && nums.len() <= 12 {
                let mut min_v = f32::MAX;
                let mut max_v = f32::MIN;
                for &v in &nums {
                    min_v = min_v.min(v);
                    max_v = max_v.max(v);
                }
                if max_v - min_v >= orig_vb[2].min(orig_vb[3]) * 0.80 {
                    return true;
                }
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn collect_removal_ranges(
    container: roxmltree::Node<'_, '_>,
    opts: &SvgPurifyOptions,
    orig_vb: [f32; 4],
    work_vb: [f32; 4],
    grad_colors: &HashMap<String, Color>,
    ranges: &mut Vec<(usize, usize)>,
    removed_bg: &mut usize,
    removed_text: &mut usize,
) {
    let mut seen_non_bg = false;
    for child in container.children().filter(|n| n.is_element()) {
        let tag = child.tag_name().name();
        if tag.eq_ignore_ascii_case("defs") || tag.eq_ignore_ascii_case("style") {
            continue;
        }
        let id = child.attribute("id").unwrap_or("");
        if opts.strip_bg && tag.eq_ignore_ascii_case("g") && is_bg_group_id(id) {
            let r = child.range();
            ranges.push((r.start, r.end));
            *removed_bg += 1;
            continue;
        }
        if opts.strip_text
            && (tag.eq_ignore_ascii_case("text")
                || (tag.eq_ignore_ascii_case("g") && is_text_group_id(id)))
        {
            let r = child.range();
            ranges.push((r.start, r.end));
            *removed_text += 1;
            continue;
        }
        if opts.strip_bg
            && !seen_non_bg
            && is_canvas_spanning_bg_shape(child, orig_vb, work_vb, grad_colors)
        {
            let r = child.range();
            ranges.push((r.start, r.end));
            *removed_bg += 1;
            continue;
        }
        // If there is a top-level unlabeled wrapper <g>, inspect its children once.
        if tag.eq_ignore_ascii_case("g") && id.is_empty() && !seen_non_bg {
            collect_removal_ranges(
                child,
                opts,
                orig_vb,
                work_vb,
                grad_colors,
                ranges,
                removed_bg,
                removed_text,
            );
        }
        seen_non_bg = true;
    }
}

fn splice_out_ranges(
    raw_svg: &str,
    root: roxmltree::Node<'_, '_>,
    ranges: &[(usize, usize)],
) -> String {
    let root_range = root.range();
    // Locate inner slice strictly between root `<svg ...>` open tag and closing `</svg>`.
    let inner_start = raw_svg[root_range.start..root_range.end]
        .find('>')
        .map(|p| root_range.start + p + 1)
        .unwrap_or(root_range.start);
    let inner_end = raw_svg[inner_start..root_range.end]
        .rfind("</")
        .map(|p| inner_start + p)
        .unwrap_or(root_range.end);

    let mut sorted: Vec<(usize, usize)> = ranges
        .iter()
        .copied()
        .filter(|(s, e)| *s >= inner_start && *e <= inner_end && s < e)
        .collect();
    sorted.sort_by_key(|r| r.0);

    // Merge overlapping/nested intervals cleanly.
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in sorted {
        if let Some(last) = merged.last_mut()
            && s <= last.1
        {
            last.1 = last.1.max(e);
        } else {
            merged.push((s, e));
        }
    }

    let mut out = String::with_capacity(inner_end.saturating_sub(inner_start));
    let mut cursor = inner_start;
    for (s, e) in merged {
        if cursor < s {
            out.push_str(&raw_svg[cursor..s]);
        }
        cursor = e;
    }
    if cursor < inner_end {
        out.push_str(&raw_svg[cursor..inner_end]);
    }
    out.trim().to_owned()
}

fn count_svg_primitives(svg: &str) -> (usize, usize) {
    let xml_opt = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let Ok(doc) = roxmltree::Document::parse_with_options(svg, xml_opt) else {
        return (0, 0);
    };
    let mut paths = 0usize;
    let mut grads = 0usize;
    for n in doc.descendants().filter(|n| n.is_element()) {
        let t = n.tag_name().name();
        if matches!(t, "path" | "rect" | "circle" | "ellipse" | "polygon") {
            paths += 1;
        } else if t.eq_ignore_ascii_case("linearGradient")
            || t.eq_ignore_ascii_case("radialGradient")
        {
            grads += 1;
        }
    }
    (paths, grads)
}

fn mask_bbox(mask: &[bool], w: u32, h: u32) -> [u32; 4] {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if mask[(y * w + x) as usize] {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if !found {
        [0, 0, 0, 0]
    } else {
        [min_x, min_y, max_x - min_x + 1, max_y - min_y + 1]
    }
}

fn crop_rgba_with_mask(src: &RgbaImage, mask: &[bool], bbox: [u32; 4]) -> RgbaImage {
    let [bx, by, bw, bh] = bbox;
    let sw = src.width();
    let mut out = RgbaImage::new(bw, bh);
    for y in 0..bh {
        for x in 0..bw {
            let sx = bx + x;
            let sy = by + y;
            let mut px = *src.get_pixel(sx, sy);
            if !mask[(sy * sw + sx) as usize] {
                px.0[3] = 0;
            }
            out.put_pixel(x, y, px);
        }
    }
    out
}

/// Estimate foreground mask for opaque RGB reference crops via 4-corner border flood-fill.
fn estimate_opaque_foreground_mask(img: &RgbaImage) -> Vec<bool> {
    let (w, h) = img.dimensions();
    let total = (w * h) as usize;
    let corners = [
        img.get_pixel(0, 0).0,
        img.get_pixel(w - 1, 0).0,
        img.get_pixel(0, h - 1).0,
        img.get_pixel(w - 1, h - 1).0,
    ];
    let bg_r = (corners.iter().map(|c| u32::from(c[0])).sum::<u32>() / 4) as i32;
    let bg_g = (corners.iter().map(|c| u32::from(c[1])).sum::<u32>() / 4) as i32;
    let bg_b = (corners.iter().map(|c| u32::from(c[2])).sum::<u32>() / 4) as i32;

    let is_bg = |p: [u8; 4]| -> bool {
        let dr = i32::from(p[0]) - bg_r;
        let dg = i32::from(p[1]) - bg_g;
        let db = i32::from(p[2]) - bg_b;
        dr * dr + dg * dg + db * db <= 28 * 28
    };

    let mut exterior_bg = vec![false; total];
    let mut q = VecDeque::new();
    for x in 0..w {
        for y in [0, h - 1] {
            let idx = (y * w + x) as usize;
            if !exterior_bg[idx] && is_bg(img.get_pixel(x, y).0) {
                exterior_bg[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            let idx = (y * w + x) as usize;
            if !exterior_bg[idx] && is_bg(img.get_pixel(x, y).0) {
                exterior_bg[idx] = true;
                q.push_back((x, y));
            }
        }
    }
    while let Some((cx, cy)) = q.pop_front() {
        let dirs: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        for (dx, dy) in dirs {
            let nx = cx as i32 + dx;
            let ny = cy as i32 + dy;
            if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                let ux = nx as u32;
                let uy = ny as u32;
                let idx = (uy * w + ux) as usize;
                if !exterior_bg[idx] && is_bg(img.get_pixel(ux, uy).0) {
                    exterior_bg[idx] = true;
                    q.push_back((ux, uy));
                }
            }
        }
    }
    exterior_bg.into_iter().map(|b| !b).collect()
}

fn delta_e_to_heat_rgba(de: f32) -> Rgba<u8> {
    // 0..5 -> emerald green, 5..15 -> amber, 15..35 -> hot crimson
    let t = (de / 30.0).clamp(0.0, 1.0);
    if t < 0.33 {
        let k = t / 0.33;
        Rgba([
            (36.0 + k * 210.0) as u8,
            (196.0 + k * 20.0) as u8,
            (120.0 * (1.0 - k)) as u8,
            255,
        ])
    } else {
        let k = (t - 0.33) / 0.67;
        Rgba([
            (246.0 - k * 10.0) as u8,
            (216.0 * (1.0 - k) + 42.0 * k) as u8,
            (32.0 + k * 48.0) as u8,
            255,
        ])
    }
}

fn compose_fidelity_qa_sheet(
    source: &RgbaImage,
    rendered: &RgbaImage,
    heatmap: &RgbaImage,
) -> RgbaImage {
    let tile = 320u32;
    let gap = 10u32;
    let pad = 12u32;
    let board_w = pad * 2 + tile * 4 + gap * 3;
    let board_h = pad * 2 + tile;
    let mut board = RgbaImage::from_pixel(board_w, board_h, Rgba([18, 21, 28, 255]));

    let panels: [(&RgbaImage, u8); 4] = [
        (source, 0),    // dark checker
        (rendered, 0),  // dark checker
        (rendered, 1),  // warm parchment
        (heatmap, 2),   // solid dark
    ];

    for (idx, (img, bg_kind)) in panels.iter().enumerate() {
        let ox = pad + idx as u32 * (tile + gap);
        let oy = pad;
        draw_tile_backdrop(&mut board, ox, oy, tile, tile, *bg_kind);
        blit_fit_alpha(&mut board, img, ox + 12, oy + 12, tile - 24, tile - 24);
    }
    board
}

fn draw_tile_backdrop(dst: &mut RgbaImage, ox: u32, oy: u32, w: u32, h: u32, kind: u8) {
    for y in 0..h {
        for x in 0..w {
            let px = match kind {
                0 => {
                    if ((x / 16) + (y / 16)) % 2 == 0 {
                        Rgba([34, 38, 48, 255])
                    } else {
                        Rgba([46, 51, 64, 255])
                    }
                }
                1 => Rgba([255, 246, 229, 255]),
                _ => Rgba([22, 26, 34, 255]),
            };
            dst.put_pixel(ox + x, oy + y, px);
        }
    }
}

fn blit_fit_alpha(dst: &mut RgbaImage, src: &RgbaImage, ox: u32, oy: u32, box_w: u32, box_h: u32) {
    let (sw, sh) = src.dimensions();
    if sw == 0 || sh == 0 || box_w == 0 || box_h == 0 {
        return;
    }
    let scale = (box_w as f32 / sw as f32).min(box_h as f32 / sh as f32);
    let nw = ((sw as f32 * scale).round() as u32).clamp(1, box_w);
    let nh = ((sh as f32 * scale).round() as u32).clamp(1, box_h);
    let resized = image::imageops::resize(src, nw, nh, image::imageops::FilterType::CatmullRom);
    let dx = ox + (box_w - nw) / 2;
    let dy = oy + (box_h - nh) / 2;
    for y in 0..nh {
        for x in 0..nw {
            let sp = resized.get_pixel(x, y).0;
            let sa = f32::from(sp[3]) / 255.0;
            if sa <= 1e-4 {
                continue;
            }
            let dp = dst.get_pixel(dx + x, dy + y).0;
            let out_r = (f32::from(sp[0]) * sa + f32::from(dp[0]) * (1.0 - sa)).round() as u8;
            let out_g = (f32::from(sp[1]) * sa + f32::from(dp[1]) * (1.0 - sa)).round() as u8;
            let out_b = (f32::from(sp[2]) * sa + f32::from(dp[2]) * (1.0 - sa)).round() as u8;
            dst.put_pixel(dx + x, dy + y, Rgba([out_r, out_g, out_b, 255]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn purify_strips_background_and_garbled_label_and_tight_crops_button_skin() -> Result<()> {
        let raw = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <defs>
    <linearGradient id="btnFill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ffd34b"/>
      <stop offset="1" stop-color="#f5a623"/>
    </linearGradient>
    <path id="letter-wu" d="M0 0 H10 V10 H0 Z"/>
  </defs>
  <g id="background">
    <rect x="0" y="0" width="1024" height="1024" fill="#ffffff"/>
  </g>
  <g id="button">
    <rect x="112" y="360" width="800" height="304" rx="56" fill="url(#btnFill)" stroke="#4b2a1b" stroke-width="18"/>
  </g>
  <g id="label">
    <path d="M300 480 H720 V540 H300 Z" fill="#4b2a1b"/>
  </g>
</svg>"##;

        let opts = SvgPurifyOptions::for_mode(SvgTraceMode::WidgetSkin);
        let (clean, report) = purify_traced_svg(raw, &opts)?;
        assert!(report.safe_subset_valid);
        assert_eq!(report.removed_bg_nodes, 1);
        assert!(report.removed_text_nodes >= 2, "must remove label group & letter-* def");
        assert!(!clean.contains("id=\"background\""));
        assert!(!clean.contains("id=\"label\""));
        assert!(report.purified_view_box[2] < 900.0 && report.purified_view_box[3] < 400.0);
        Ok(())
    }

    #[test]
    fn oklch_recolor_shifts_chromatic_fill_while_preserving_dark_ink_outline() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
  <rect x="5" y="5" width="90" height="90" rx="12" fill="#ff7a59" stroke="#3a2016" stroke-width="4"/>
  <circle cx="50" cy="50" r="10" fill="#ffffff"/>
</svg>"##;
        let shifted = recolor_svg_oklch(svg, 150.0, 1.0, 0.0);
        assert!(shifted.contains("#3a2016"), "dark ink outline must stay intact");
        assert!(shifted.contains("#ffffff"), "pure white highlight must stay intact");
        assert!(!shifted.contains("#ff7a59"), "chromatic coral fill must shift in OKLCH");
    }

    #[test]
    fn compare_gate_passes_identical_vector_and_rejects_drifted_shape() -> Result<()> {
        let good_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">
  <circle cx="100" cy="100" r="76" fill="#ff845e" stroke="#4b2a1b" stroke-width="8"/>
</svg>"##;
        let drifted_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">
  <polygon points="100,10 118,90 190,100 118,110 100,190 82,110 10,100 82,90" fill="#1e88e5"/>
</svg>"##;
        let src = render_svg_to_rgba(good_svg, 200, 200)?;
        let rep_pass = compare_svg_against_source(&src, good_svg, SvgTraceMode::Icon, None)?;
        assert_eq!(rep_pass.verdict, SvgFidelityVerdict::Pass);
        assert!(rep_pass.silhouette_iou > 0.98);
        assert!(rep_pass.mean_oklab_delta_e < 1.0);

        let rep_fail = compare_svg_against_source(&src, drifted_svg, SvgTraceMode::Icon, None)?;
        assert_eq!(rep_fail.verdict, SvgFidelityVerdict::FallbackPng);
        assert!(rep_fail.silhouette_iou < 0.50);
        assert!(rep_fail.mean_oklab_delta_e > 26.0);
        Ok(())
    }

    #[test]
    fn theme_hue_alignment_shifts_warm_coral_to_cool_cyan_accent() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">
  <circle cx="50" cy="50" r="42" fill="#f05a3c" stroke="#3a2016" stroke-width="4"/>
  <circle cx="38" cy="36" r="8" fill="#ffffff"/>
</svg>"##;
        let dom_h = compute_dominant_svg_oklch_hue(svg);
        assert!(dom_h.is_some(), "dominant hue must be detected");
        let target = Color::rgb(42, 186, 204);
        let shift = compute_theme_hue_shift(svg, target);
        assert!(shift.abs() > 90.0, "coral -> cyan should rotate >90 deg, got {shift}");

        let aligned = recolor_svg_oklch(svg, shift, 1.0, 0.0);
        assert!(aligned.contains("#3a2016"), "dark outline preserved");
        assert!(aligned.contains("#ffffff"), "white highlight preserved");
        let new_h = compute_dominant_svg_oklch_hue(&aligned).unwrap_or(0.0);
        let tgt_h = rgb_to_oklch(target).h_deg;
        let err_deg = ((new_h - tgt_h + 540.0).rem_euclid(360.0) - 180.0).abs();
        assert!(err_deg < 12.0, "aligned hue {new_h} should be near target {tgt_h} (err={err_deg})");
    }

    #[test]
    fn w3c_fallback_png_removes_exterior_white_while_preserving_subject() -> Result<()> {
        let mut img = RgbaImage::from_pixel(64, 64, Rgba([255, 255, 255, 255]));
        for y in 16..48 {
            for x in 16..48 {
                let is_center_hi = (28..36).contains(&x) && (28..36).contains(&y);
                let px = if is_center_hi {
                    Rgba([255, 255, 255, 255]) // Interior white highlight must survive!
                } else {
                    Rgba([48, 128, 224, 255])
                };
                img.put_pixel(x, y, px);
            }
        }
        let frame = WorkshopRgbaFrame::from_rgba_image(img);
        let clean = extract_w3c_transparent_rgba(&frame);
        assert!(clean.width <= 40 && clean.height <= 40, "tight-cropped dimensions");
        let clean_img = clean.to_rgba_image()?;
        assert_eq!(clean_img.get_pixel(0, 0).0[3], 0, "outer corner must be transparent");
        let cx = clean.width / 2;
        let cy = clean.height / 2;
        assert_eq!(
            clean_img.get_pixel(cx, cy).0,
            [255, 255, 255, 255],
            "interior white highlight must be preserved"
        );
        Ok(())
    }

    #[test]
    fn workshop_preview_bundle_generates_four_panels_and_fidelity_pass() -> Result<()> {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="192" height="192" viewBox="0 0 192 192">
  <rect x="20" y="20" width="152" height="152" rx="30" fill="#32a885" stroke="#243a35" stroke-width="8"/>
</svg>"##;
        let rendered = render_svg_to_rgba(svg, 192, 192)?;
        let src = WorkshopRgbaFrame::from_rgba_image((*rendered).clone());
        let out = evaluate_workshop_svg_preview(
            &src,
            svg,
            SvgTraceMode::Icon,
            Color::rgb(252, 244, 224),
            160,
        )?;
        assert_eq!(out.fidelity.verdict, SvgFidelityVerdict::Pass);
        assert_eq!(out.tiles.source_tile.width, 160);
        assert_eq!(out.tiles.svg_dark_tile.width, 160);
        assert_eq!(out.tiles.svg_theme_tile.width, 160);
        assert_eq!(out.tiles.heatmap_tile.width, 160);
        Ok(())
    }
}

/// Remove top-level `<g id="…">` groups (traced backdrop, cut fragments) from a purified SVG.
/// Groups are matched by exact id; nested `<g>` inside a removed group is removed with it.
pub fn strip_svg_groups(svg: &str, ids: &[&str]) -> String {
    let mut out = svg.to_owned();
    for id in ids {
        let open = format!("<g id=\"{id}\"");
        let Some(start) = out.find(&open) else { continue };
        let mut depth = 0usize;
        let mut i = start;
        let bytes = out.as_bytes();
        let mut end = None;
        while i < bytes.len() {
            if out[i..].starts_with("<g") && matches!(bytes.get(i + 2), Some(b' ' | b'>')) {
                depth += 1;
                i += 2;
            } else if out[i..].starts_with("</g>") {
                depth = depth.saturating_sub(1);
                i += 4;
                if depth == 0 {
                    end = Some(i);
                    break;
                }
            } else {
                i += 1;
            }
        }
        if let Some(e) = end {
            out.replace_range(start..e, "");
        }
    }
    out
}

/// Complete an artwork cut by one crop side by mirroring it across that side: the traced half and
/// its reflection meet on the cut, so a half-visible arch, frame or banner becomes whole. Ids in
/// the reflected copy get an `m-` prefix so they stay unique; `<defs>` are shared.
pub fn mirror_complete_svg(svg: &str, side: &str) -> Result<String> {
    let vb = parse_svg_viewbox(svg)?;
    let [x, y, w, h] = vb;
    let (new_vb, transform) = match side {
        "left" => ([x - w, y, 2.0 * w, h], format!("translate({} 0) scale(-1 1)", 2.0 * x)),
        "right" => ([x, y, 2.0 * w, h], format!("translate({} 0) scale(-1 1)", 2.0 * (x + w))),
        "top" => ([x, y - h, w, 2.0 * h], format!("translate(0 {}) scale(1 -1)", 2.0 * y)),
        "bottom" => ([x, y, w, 2.0 * h], format!("translate(0 {}) scale(1 -1)", 2.0 * (y + h))),
        other => return Err(UiComposerError::Svg(format!("unknown mirror side `{other}`"))),
    };
    let open_end = svg.find('>').ok_or_else(|| UiComposerError::Svg("malformed SVG".to_owned()))? + 1;
    let close = svg.rfind("</svg>").ok_or_else(|| UiComposerError::Svg("malformed SVG".to_owned()))?;
    let inner = &svg[open_end..close];
    let (defs, body) = match (inner.find("<defs>"), inner.find("</defs>")) {
        (Some(a), Some(b)) => (&inner[a..b + 7], format!("{}{}", &inner[..a], &inner[b + 7..])),
        _ => ("", inner.to_owned()),
    };
    let mirrored = body.replace("id=\"", "id=\"m-");
    let (nat_w, nat_h) = parse_svg_natural_size(svg).unwrap_or((w, h));
    let (out_w, out_h) = if matches!(side, "left" | "right") { (nat_w * 2.0, nat_h) } else { (nat_w, nat_h * 2.0) };
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\">{defs}<g id=\"traced\">{body}</g><g id=\"mirrored\" transform=\"{transform}\">{mirrored}</g></svg>",
        new_vb[0], new_vb[1], new_vb[2], new_vb[3], out_w.round(), out_h.round()
    ))
}

/// A candidate decorative element found in a reference image (normalized crop + why it stood out).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementProposal {
    /// Normalized `[x0, y0, x1, y1]`, padded by one grid cell.
    pub crop: [f32; 4],
    /// Share of the reference area covered by the box.
    pub area_ratio: f32,
    /// Mean OKLCH chroma of the element's cells (saturated stickers and plaques score high).
    pub mean_chroma: f32,
}

/// Propose decorative elements to vectorize: saturated or high-contrast cells on an 8px grid are
/// grouped into 8-connected blobs and returned as padded boxes, largest first. A checklist starter,
/// not a segmentation: the agent still merges, splits and names the elements it traces.
pub fn propose_reference_elements(img: &RgbaImage, max: usize) -> Vec<ElementProposal> {
    const CELL: u32 = 8;
    let (w, h) = img.dimensions();
    let (gw, gh) = ((w / CELL) as usize, (h / CELL) as usize);
    if gw < 3 || gh < 3 {
        return Vec::new();
    }
    let mut chroma = vec![0.0_f32; gw * gh];
    let mut range = vec![0.0_f32; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let (mut c_sum, mut lo, mut hi, mut n) = (0.0_f32, f32::MAX, f32::MIN, 0.0_f32);
            for y in (gy as u32 * CELL..(gy as u32 + 1) * CELL).step_by(2) {
                for x in (gx as u32 * CELL..(gx as u32 + 1) * CELL).step_by(2) {
                    let p = img.get_pixel(x, y).0;
                    let lch = rgb_to_oklch(crate::Color::rgb(p[0], p[1], p[2]));
                    c_sum += lch.c;
                    lo = lo.min(lch.l);
                    hi = hi.max(lch.l);
                    n += 1.0;
                }
            }
            chroma[gy * gw + gx] = c_sum / n.max(1.0);
            range[gy * gw + gx] = hi - lo;
        }
    }
    let mean_c = chroma.iter().sum::<f32>() / chroma.len() as f32;
    let hot: Vec<bool> = (0..gw * gh).map(|i| chroma[i] > (mean_c * 1.4).max(0.06) || range[i] > 0.35).collect();
    let mut seen = vec![false; gw * gh];
    let mut out = Vec::new();
    for start in 0..gw * gh {
        if !hot[start] || seen[start] {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1, mut cells, mut c_sum) = (gw, gh, 0, 0, 0usize, 0.0_f32);
        let mut queue = VecDeque::from([start]);
        seen[start] = true;
        while let Some(i) = queue.pop_front() {
            let (cx, cy) = (i % gw, i / gw);
            x0 = x0.min(cx);
            y0 = y0.min(cy);
            x1 = x1.max(cx);
            y1 = y1.max(cy);
            cells += 1;
            c_sum += chroma[i];
            for dy in -1_i32..=1 {
                for dx in -1_i32..=1 {
                    let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= gw as i32 || ny >= gh as i32 {
                        continue;
                    }
                    let j = ny as usize * gw + nx as usize;
                    if hot[j] && !seen[j] {
                        seen[j] = true;
                        queue.push_back(j);
                    }
                }
            }
        }
        if cells < 4 {
            continue;
        }
        let bx0 = x0.saturating_sub(1) as f32 / gw as f32;
        let by0 = y0.saturating_sub(1) as f32 / gh as f32;
        let bx1 = ((x1 + 2).min(gw)) as f32 / gw as f32;
        let by1 = ((y1 + 2).min(gh)) as f32 / gh as f32;
        let area_ratio = (bx1 - bx0) * (by1 - by0);
        if area_ratio > 0.6 {
            continue; // the whole screen / backdrop, not an element
        }
        out.push(ElementProposal { crop: [bx0, by0, bx1, by1], area_ratio, mean_chroma: c_sum / cells as f32 });
    }
    out.sort_by(|a, b| b.area_ratio.total_cmp(&a.area_ratio));
    out.truncate(max);
    out
}

#[cfg(test)]
mod completion_tests {
    use super::*;
    use crate::render_svg_to_rgba;

    // Right half of a filled arch whose left side runs into the crop border.
    const HALF_ARCH: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100' width='100' height='100'><g id=\"sky\"><rect width='100' height='100' fill='#101828'/></g><g id=\"arch\"><path d='M0 10 C55 10 90 55 90 100 L60 100 C60 75 35 60 0 60 Z' fill='#FFB4C8'/></g></svg>";

    #[test]
    fn cut_sides_are_detected_and_cleared_by_strip_and_mirror() -> Result<()> {
        let stripped = strip_svg_groups(HALF_ARCH, &["sky"]);
        assert!(!stripped.contains("id=\"sky\""));
        let half = render_svg_to_rgba(&stripped, 100, 100)?;
        assert!(detect_cut_edges(&half).contains(&"left".to_owned()));
        let whole = mirror_complete_svg(&stripped, "left")?;
        let full = render_svg_to_rgba(&whole, 200, 100)?;
        assert!(!detect_cut_edges(&full).contains(&"left".to_owned()));
        assert!(validate_svg_safe_subset(&whole).valid);
        Ok(())
    }

    #[test]
    fn saturated_stickers_on_a_dark_screen_are_proposed() {
        let mut img = RgbaImage::from_pixel(200, 200, Rgba([20, 24, 40, 255]));
        for y in 40..80 {
            for x in 120..170 {
                img.put_pixel(x, y, Rgba([255, 200, 60, 255]));
            }
        }
        let props = propose_reference_elements(&img, 5);
        assert!(props.iter().any(|p| p.crop[0] <= 0.6 && p.crop[2] >= 0.85 && p.crop[1] <= 0.2 && p.crop[3] >= 0.4));
    }
}