//! Pixel-level render audit.
//!
//! The structural linter only sees the `UISpec` tree and the `StyleDNA` flags, so CraftSVG skins,
//! painterly stamps, ornaments and procedural textures are invisible to it: a dark SVG skin under
//! a `bg_override: "#FFF8EA"` label still scores as a perfect WCAG pass. This module measures the
//! baked pixels instead:
//! - rendered WCAG contrast: the glyph face colour against exactly what is baked under every glyph
//!   face pixel (worst decile per text), and
//! - the share of the main modal lying in barren light expanses ("empty white form").

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::baker::{LayerBuffer, blend_over};
use crate::color::{Color, srgb_channel_to_linear};
use crate::layout::{ContrastReport, LayoutNode, LayoutTree, Rect};
use crate::spec::{UINode, UISpec};
use crate::style_dna::StyleDNA;

/// Typography-layer pixels below this alpha are anti-aliasing fringe, shadow or glow.
const GLYPH_ALPHA_MIN: f32 = 0.6;
/// Max per-channel distance (`0..1`) for a pixel to count as the check's face colour.
const FACE_COLOR_TOLERANCE: f32 = 0.10;
/// Fewer matching face pixels than this means the text was clipped or drawn elsewhere.
const MIN_GLYPH_SAMPLES: usize = 12;
/// Worst-decile contrast: textured backdrops are judged by their least legible tenth.
const CONTRAST_PERCENTILE: f32 = 0.10;
/// Upper bound of face pixels examined per text check (larger regions are sampled on a stride).
const MAX_FACE_PIXELS_PER_TEXT: usize = 6_000;
/// Share of a font box trimmed from its top and bottom to approximate where the ink sits.
const TEXT_INK_INSET: f32 = 0.15;
/// Two lines whose ink bands are closer than this share of the shorter band (or overlap) read as
/// one smeared line: a description jammed into the next row, a title spilling onto its subtitle.
const TEXT_MIN_INK_GAP: f32 = 0.12;
/// Flat-surface grid cell edge in logical (1×) pixels.
const FLAT_CELL_LOGICAL_PX: f32 = 12.0;
/// A cell whose luminance range stays below this reads as a flat, featureless fill.
const FLAT_LUMA_RANGE: f32 = 0.035;
/// Mean relative luminance from which a flat cell reads as a light (cream / white) surface.
const LIGHT_SURFACE_LUMINANCE: f32 = 0.55;
/// Cells in every direction that must also be flat and light for a cell to count as barren
/// (2 → a 5×5-cell, 60×60 logical px window).
const BARREN_NEIGHBOURHOOD: usize = 2;
/// Inside a HUD root, a panel covering at least this share of the canvas is a modal and is audited
/// (full-bleed panels above `HUD_BACKDROP_MIN_CANVAS_SHARE` are scene backdrops and are skipped).
const HUD_MODAL_MIN_CANVAS_SHARE: f32 = 0.30;
const HUD_BACKDROP_MIN_CANVAS_SHARE: f32 = 0.95;

/// Inputs the baker hands to [`audit_render`] right before typography is composited.
pub(crate) struct AuditInputs<'a> {
    pub spec: &'a UISpec,
    pub style: &'a StyleDNA,
    pub layout: &'a LayoutTree,
    pub contrast: &'a ContrastReport,
    pub root_bg: Color,
    pub scale: f32,
}

/// Rendered-pixel contrast measurement for one entry of the nominal [`ContrastReport`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderedTextCheck {
    pub node_id: String,
    pub text: String,
    pub role: String,
    /// Contrast the nominal (palette / `bg_override`) check computed.
    pub nominal_ratio: f32,
    /// Whether the nominal check passed.
    pub nominal_passed: bool,
    /// Worst-decile contrast between the glyph face colour and the baked backdrop under the glyph
    /// faces (`max`-ed with the calibrated stroke contrast when the text is stroked).
    pub rendered_ratio: f32,
    pub required_ratio: f32,
    /// Mean baked backdrop colour under the glyph faces.
    pub rendered_bg: Color,
    /// Face pixels found for this text.
    pub glyph_samples: usize,
    /// `false` when too few face pixels were found to judge (clipped text, text drawn on another layer).
    pub measured: bool,
    pub passed: bool,
}

/// Pixel-level audit of a baked screen (see module docs).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RenderAudit {
    /// Bake scale the audit was measured at.
    pub scale: f32,
    pub text_checks: Vec<RenderedTextCheck>,
    pub measured_texts: usize,
    /// Lowest rendered contrast across measured texts (`21.0` when nothing was measured).
    pub rendered_wcag_min_ratio: f32,
    /// Measured texts whose rendered contrast misses their requirement.
    pub rendered_wcag_failures: usize,
    /// Rendered failures the nominal check reported as passing (invisible to the structural lint).
    pub hidden_wcag_failures: usize,
    /// `false` for workspace (`DockSplit`) roots and for HUD (`AnchorOverlay`) roots without a
    /// modal panel, which keep their viewport open on purpose.
    pub barren_area_applicable: bool,
    /// Pairs of different text lines drawn over or jammed against each other (a box too short for
    /// its font, a description spilling into the next row).
    #[serde(default)]
    pub text_collisions: Vec<TextCollision>,
    /// Share of the main modal lying in barren light expanses: flat, featureless, light fill with no
    /// content within ~30 logical px (`0.0..=1.0`).
    pub barren_area_ratio: f32,
}

/// Two different text lines drawn over each other.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextCollision {
    pub first: String,
    pub second: String,
    /// Vertical ink overlap as a share of the shorter line's ink band (negative: a gap too small).
    pub overlap_ratio: f32,
}

impl RenderAudit {
    /// Measured texts whose rendered contrast misses their requirement.
    pub fn failing_checks(&self) -> impl Iterator<Item = &RenderedTextCheck> {
        self.text_checks.iter().filter(|c| c.measured && !c.passed)
    }
}

/// Measure rendered contrast and barren expanses. `under` is the composite of every layer below
/// `07_typography`; both buffers are at `inputs.scale`, while `inputs.layout` stays logical (1×).
pub(crate) fn audit_render(
    inputs: &AuditInputs<'_>,
    under: &LayerBuffer,
    typography: &LayerBuffer,
) -> RenderAudit {
    let mut nodes: HashMap<&str, &LayoutNode> = HashMap::new();
    index_layout(&inputs.layout.root, &mut nodes);
    let px = Pixels {
        under,
        typography,
        root_bg: inputs.root_bg.with_alpha(255).to_rgba_f32(),
        scale: inputs.scale,
    };

    let text_checks: Vec<RenderedTextCheck> = inputs
        .contrast
        .checks
        .iter()
        .map(|chk| {
            let sample = nodes
                .get(chk.node_id.as_str())
                .map(|node| {
                    let region = scale_rect(
                        if chk.role == "panel_title" {
                            title_band(node, inputs.style.typography.title_size)
                        } else {
                            node.rect
                        },
                        inputs.scale,
                    );
                    // Attribute glyph pixels through the text marks the renderer recorded, so a
                    // badge's outline never counts as the neighbouring label's face (or vice versa).
                    let boxes: Vec<Rect> = typography
                        .text_marks
                        .iter()
                        .filter(|m| m.color == chk.fg && intersects(m.rect, region))
                        .map(|m| m.rect)
                        .collect();
                    px.sample_text_backdrop(&boxes, chk.fg)
                })
                .unwrap_or_default();
            let measured = sample.face_pixels >= MIN_GLYPH_SAMPLES;
            let nominal_ratio = chk.stroke_contrast_ratio.unwrap_or(chk.ratio);
            let rendered_ratio = if measured {
                chk.stroke_contrast_ratio
                    .map_or(sample.worst_decile, |s| s.max(sample.worst_decile))
            } else {
                nominal_ratio
            };
            RenderedTextCheck {
                node_id: chk.node_id.clone(),
                text: chk.text.clone(),
                role: chk.role.clone(),
                nominal_ratio,
                nominal_passed: chk.passed,
                rendered_ratio,
                required_ratio: chk.required_ratio,
                rendered_bg: sample.mean_bg,
                glyph_samples: sample.face_pixels,
                measured,
                passed: !measured || rendered_ratio + 1e-3 >= chk.required_ratio,
            }
        })
        .collect();

    let measured_texts = text_checks.iter().filter(|c| c.measured).count();
    let rendered_wcag_min_ratio = text_checks
        .iter()
        .filter(|c| c.measured)
        .map(|c| c.rendered_ratio)
        .fold(21.0_f32, f32::min);
    let rendered_wcag_failures = text_checks
        .iter()
        .filter(|c| c.measured && !c.passed)
        .count();
    let hidden_wcag_failures = text_checks
        .iter()
        .filter(|c| c.measured && !c.passed && c.nominal_passed)
        .count();

    let text_collisions = find_text_collisions(&typography.text_marks, inputs.scale);
    let barren_region = main_modal_rect(&inputs.spec.root, inputs.layout);
    let barren_area_ratio = barren_region.map_or(0.0, |r| px.barren_area_ratio(r));

    RenderAudit {
        scale: inputs.scale,
        text_checks,
        measured_texts,
        rendered_wcag_min_ratio,
        rendered_wcag_failures,
        hidden_wcag_failures,
        text_collisions,
        barren_area_applicable: barren_region.is_some(),
        barren_area_ratio,
    }
}

#[derive(Default)]
struct BackdropSample {
    face_pixels: usize,
    worst_decile: f32,
    mean_bg: Color,
}

struct Pixels<'a> {
    /// Composite of every layer below `07_typography`.
    under: &'a LayerBuffer,
    typography: &'a LayerBuffer,
    root_bg: [f32; 4],
    scale: f32,
}

impl Pixels<'_> {
    /// What lies under the text at `idx`, opaque (transparent canvas reads as the root backdrop).
    #[inline]
    fn under_opaque(&self, idx: usize) -> [f32; 4] {
        let px = self.under.pixels[idx];
        if px[3] >= 0.999 {
            px
        } else {
            blend_over(px, self.root_bg)
        }
    }

    /// Final screen pixel at `idx` (typography over everything else).
    #[inline]
    fn final_px(&self, idx: usize) -> [f32; 4] {
        blend_over(self.typography.pixels[idx], self.under.pixels[idx])
    }

    /// Contrast of the glyph faces inside `boxes` (tight glyph boxes in layer pixels) against
    /// exactly what is baked underneath each face pixel.
    fn sample_text_backdrop(&self, boxes: &[Rect], fg: Color) -> BackdropSample {
        let (w, h) = (self.under.width, self.under.height);
        let face = fg.to_rgba_f32();
        let fg_lum = fg.relative_luminance();

        let mut faces = Vec::new();
        for b in boxes {
            let Some((x0, y0, x1, y1)) = pixel_bounds(*b, 1.0, w, h) else {
                continue;
            };
            for y in y0..y1 {
                let row = (y * w) as usize;
                for x in x0..x1 {
                    let t = self.typography.pixels[row + x as usize];
                    if t[3] >= GLYPH_ALPHA_MIN && is_face(t, face) {
                        faces.push(row + x as usize);
                    }
                }
            }
        }
        faces.sort_unstable();
        faces.dedup();
        if faces.is_empty() {
            return BackdropSample::default();
        }
        let step = faces.len().div_ceil(MAX_FACE_PIXELS_PER_TEXT).max(1);

        let mut ratios = Vec::with_capacity(faces.len() / step + 1);
        let mut bg_sum = [0.0_f64; 3];
        for &idx in faces.iter().step_by(step) {
            let bg = self.under_opaque(idx);
            let bg_lum = luminance(bg);
            let (hi, lo) = if fg_lum >= bg_lum {
                (fg_lum, bg_lum)
            } else {
                (bg_lum, fg_lum)
            };
            ratios.push((hi + 0.05) / (lo + 0.05));
            for c in 0..3 {
                bg_sum[c] += f64::from(bg[c]);
            }
        }
        let n = ratios.len();
        let k = ((n as f32 * CONTRAST_PERCENTILE) as usize).min(n - 1);
        let (_, worst_decile, _) = ratios.select_nth_unstable_by(k, f32::total_cmp);
        let inv = 1.0 / n as f64;
        BackdropSample {
            face_pixels: faces.len(),
            worst_decile: *worst_decile,
            mean_bg: Color::from_rgba_f32([
                (bg_sum[0] * inv) as f32,
                (bg_sum[1] * inv) as f32,
                (bg_sum[2] * inv) as f32,
                1.0,
            ]),
        }
    }
    /// Share of `region` lying in barren light expanses: flat, opaque, light grid cells whose whole
    /// `BARREN_NEIGHBOURHOOD` is flat and light too. Gutters between widgets and dark recessed
    /// wells do not count; a big empty cream card does.
    fn barren_area_ratio(&self, region: Rect) -> f32 {
        let w = self.under.width;
        let Some((x0, y0, x1, y1)) = pixel_bounds(region, self.scale, w, self.under.height) else {
            return 0.0;
        };
        let cell = ((FLAT_CELL_LOGICAL_PX * self.scale).round() as u32).max(4);
        let stride = (self.scale.round() as usize).max(1);
        let gw = ((x1 - x0) / cell) as usize;
        let gh = ((y1 - y0) / cell) as usize;
        if gw == 0 || gh == 0 {
            return 0.0;
        }
        let mut flat_light = vec![false; gw * gh];
        for gy in 0..gh {
            for gx in 0..gw {
                let (cx, cy) = (x0 + gx as u32 * cell, y0 + gy as u32 * cell);
                let (mut lo, mut hi, mut sum, mut n) = (f32::MAX, f32::MIN, 0.0_f32, 0usize);
                let mut opaque = true;
                'cell: for y in (cy..cy + cell).step_by(stride) {
                    let row = (y * w) as usize;
                    for x in (cx..cx + cell).step_by(stride) {
                        let px = self.final_px(row + x as usize);
                        if px[3] < 0.95 {
                            opaque = false;
                            break 'cell;
                        }
                        let l = luminance(px);
                        lo = lo.min(l);
                        hi = hi.max(l);
                        sum += l;
                        n += 1;
                    }
                }
                flat_light[gy * gw + gx] = opaque
                    && n > 0
                    && hi - lo < FLAT_LUMA_RANGE
                    && sum / n as f32 >= LIGHT_SURFACE_LUMINANCE;
            }
        }
        let r = BARREN_NEIGHBOURHOOD as isize;
        let barren = (0..gh)
            .flat_map(|gy| (0..gw).map(move |gx| (gx, gy)))
            .filter(|&(gx, gy)| {
                (-r..=r).all(|dy| {
                    (-r..=r).all(|dx| {
                        let (nx, ny) = (gx as isize + dx, gy as isize + dy);
                        nx >= 0
                            && ny >= 0
                            && (nx as usize) < gw
                            && (ny as usize) < gh
                            && flat_light[ny as usize * gw + nx as usize]
                    })
                })
            })
            .count();
        barren as f32 / (gw * gh) as f32
    }
}
#[inline]
fn is_face(px: [f32; 4], face: [f32; 4]) -> bool {
    (px[0] - face[0]).abs() <= FACE_COLOR_TOLERANCE
        && (px[1] - face[1]).abs() <= FACE_COLOR_TOLERANCE
        && (px[2] - face[2]).abs() <= FACE_COLOR_TOLERANCE
}

fn index_layout<'a>(node: &'a LayoutNode, out: &mut HashMap<&'a str, &'a LayoutNode>) {
    if !node.id.is_empty() {
        out.entry(node.id.as_str()).or_insert(node);
    }
    for ch in &node.children {
        index_layout(ch, out);
    }
}

/// Panel titles sit in the header band above `content_rect`, and crown plaques may straddle the
/// panel's top edge, so the band reaches above the panel rect.
fn title_band(node: &LayoutNode, title_size: f32) -> Rect {
    let top = node.rect.y - title_size * 1.6;
    let bottom = node.content_rect.y.max(node.rect.y + title_size * 1.4);
    Rect::new(node.rect.x, top, node.rect.width, (bottom - top).max(1.0))
}

/// Different text lines whose ink bands overlap or come closer than `TEXT_MIN_INK_GAP` of the shorter
/// band. The same
/// string drawn twice is an extrusion or emboss effect, not a collision.
fn find_text_collisions(marks: &[crate::baker::TextMark], scale: f32) -> Vec<TextCollision> {
    let min_dx = 2.0 * scale;
    let mut out = Vec::new();
    for (i, a) in marks.iter().enumerate() {
        for b in &marks[i + 1..] {
            if a.text == b.text {
                continue;
            }
            if a.overlap_group.is_some()
                && a.overlap_group == b.overlap_group
                && a.owner_item != b.owner_item
            {
                continue;
            }
            // The font box (ascent + descent) is ~1.3 em; CJK and Latin ink sits in its middle ~70%.
            let (a_top, a_bot) = ink_band(a.rect);
            let (b_top, b_bot) = ink_band(b.rect);
            let dx =
                (a.rect.x + a.rect.width).min(b.rect.x + b.rect.width) - a.rect.x.max(b.rect.x);
            let dy = a_bot.min(b_bot) - a_top.max(b_top);
            let shorter = (a_bot - a_top).min(b_bot - b_top).max(1.0);
            if dx > min_dx && dy / shorter > -TEXT_MIN_INK_GAP {
                out.push(TextCollision {
                    first: a.text.clone(),
                    second: b.text.clone(),
                    overlap_ratio: dy / shorter,
                });
            }
        }
    }
    out
}

fn ink_band(r: Rect) -> (f32, f32) {
    let inset = r.height * TEXT_INK_INSET;
    (r.y + inset, r.y + r.height - inset)
}

fn scale_rect(r: Rect, scale: f32) -> Rect {
    Rect::new(r.x * scale, r.y * scale, r.width * scale, r.height * scale)
}

fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// Physical pixel bounds `[x0, x1) × [y0, y1)` of a logical rect, clamped to the buffer.
fn pixel_bounds(r: Rect, scale: f32, w: u32, h: u32) -> Option<(u32, u32, u32, u32)> {
    let x0 = (r.x * scale).floor().max(0.0) as u32;
    let y0 = (r.y * scale).floor().max(0.0) as u32;
    let x1 = (((r.x + r.width) * scale).ceil().max(0.0) as u32).min(w);
    let y1 = (((r.y + r.height) * scale).ceil().max(0.0) as u32).min(h);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

#[inline]
fn luminance(rgb: [f32; 4]) -> f32 {
    0.2126 * srgb_channel_to_linear(rgb[0])
        + 0.7152 * srgb_channel_to_linear(rgb[1])
        + 0.0722 * srgb_channel_to_linear(rgb[2])
}

#[derive(PartialEq)]
enum RootKind {
    Modal,
    Hud,
    Workspace,
}

/// Mirrors the linter's root-level detection: an `AnchorOverlay` / `DockSplit` reached before any
/// `Panel` makes the screen a HUD or a workspace.
fn root_kind(node: &UINode) -> RootKind {
    match node {
        UINode::AnchorOverlay { .. } => RootKind::Hud,
        UINode::DockSplit { .. } => RootKind::Workspace,
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. } => children
            .iter()
            .map(root_kind)
            .find(|k| *k != RootKind::Modal)
            .unwrap_or(RootKind::Modal),
        _ => RootKind::Modal,
    }
}

/// The surface judged for barren expanses: the first panel of a modal screen, or the largest
/// panel of a HUD screen when it is big enough to be a modal laid over the viewport.
fn main_modal_rect(root: &UINode, layout: &LayoutTree) -> Option<Rect> {
    let canvas = Rect::new(
        0.0,
        0.0,
        layout.canvas_width as f32,
        layout.canvas_height as f32,
    );
    match root_kind(root) {
        RootKind::Workspace => None,
        RootKind::Modal => Some(find_first_panel(&layout.root).map_or(canvas, |p| p.rect)),
        RootKind::Hud => {
            let canvas_area = canvas.width * canvas.height;
            let mut largest: Option<Rect> = None;
            largest_panel(
                &layout.root,
                HUD_BACKDROP_MIN_CANVAS_SHARE * canvas_area,
                &mut largest,
            );
            largest.filter(|r| r.width * r.height >= HUD_MODAL_MIN_CANVAS_SHARE * canvas_area)
        }
    }
}

fn find_first_panel(node: &LayoutNode) -> Option<&LayoutNode> {
    if node.kind == "panel" {
        return Some(node);
    }
    node.children.iter().find_map(find_first_panel)
}

fn largest_panel(node: &LayoutNode, max_area: f32, best: &mut Option<Rect>) {
    let area = node.rect.width * node.rect.height;
    if node.kind == "panel" && area < max_area && best.is_none_or(|b| area > b.width * b.height) {
        *best = Some(node.rect);
    }
    for ch in &node.children {
        largest_panel(ch, max_area, best);
    }
}

#[cfg(test)]
mod tests {
    use crate::linter::{LintSeverity, evaluate_rendered_aesthetics};
    use crate::presets::chibi_cartoon_pop;
    use crate::{UISpec, UiComposerError, compile_ui};

    fn required<T>(value: Option<T>, what: &str) -> crate::Result<T> {
        value.ok_or_else(|| UiComposerError::InvalidSpec {
            node_id: what.to_owned(),
            reason: "missing from the render audit".to_owned(),
        })
    }

    fn spec_json(svg_fill: &str, label: &str) -> String {
        format!(
            r##"{{
  "canvas_width": 480, "canvas_height": 320, "backdrop_color": "#E8F0FF",
  "root": {{ "type": "column", "id": "root", "layout": {{ "width": "fill", "height": "fill", "padding": {{ "top": 24, "right": 24, "bottom": 24, "left": 24 }} }},
    "children": [
      {{ "type": "panel", "id": "card", "panel_style": "section_card",
         "skin": {{ "bg_override": "#FFF8EA",
                    "svg_template": "<svg xmlns='http://www.w3.org/2000/svg' width='{{{{w}}}}' height='{{{{h}}}}'><rect width='{{{{w}}}}' height='{{{{h}}}}' rx='12' fill='{svg_fill}'/></svg>" }},
         "layout": {{ "width": "fill", "height": "fill", "padding": {{ "top": 20, "right": 20, "bottom": 20, "left": 20 }} }},
         "children": [ {{ "type": "label", "id": "copy", "text": "{label}", "role": "body", "color_override": "#2B1D14" }} ] }}
    ] }} }}"##
        )
    }

    #[test]
    fn dark_svg_skin_under_light_bg_override_is_a_hidden_wcag_failure() -> crate::Result<()> {
        let style = chibi_cartoon_pop();
        let honest = UISpec::from_json_str(&spec_json("#FFF8EA", "星海旅人的冒险日志"))?;
        let lying = UISpec::from_json_str(&spec_json("#241A14", "星海旅人的冒险日志"))?;

        let honest_out = compile_ui(&honest, &style)?;
        let lying_out = compile_ui(&lying, &style)?;
        // The nominal check only sees `bg_override`, so it cannot tell the two apart.
        assert_eq!(
            honest_out.contrast.all_passed,
            lying_out.contrast.all_passed
        );

        let honest_audit = required(honest_out.render_audit.as_ref(), "audit")?;
        let lying_audit = required(lying_out.render_audit.as_ref(), "audit")?;
        let honest_copy = required(
            honest_audit
                .text_checks
                .iter()
                .find(|c| c.node_id == "copy"),
            "copy",
        )?;
        let lying_copy = required(
            lying_audit.text_checks.iter().find(|c| c.node_id == "copy"),
            "copy",
        )?;
        assert!(honest_copy.measured && lying_copy.measured);
        assert!(honest_copy.passed);
        assert!(!lying_copy.passed);
        assert!(lying_copy.rendered_ratio < honest_copy.rendered_ratio);
        assert!(lying_audit.hidden_wcag_failures > honest_audit.hidden_wcag_failures);

        let honest_lint = evaluate_rendered_aesthetics(&honest, &style, &honest_out);
        let lying_lint = evaluate_rendered_aesthetics(&lying, &style, &lying_out);
        assert!(lying_lint.overall_score < honest_lint.overall_score);
        assert!(!lying_lint.wcag_all_passed);
        assert!(
            lying_lint
                .issues
                .iter()
                .any(|i| i.code == "RENDER_WCAG_FAIL" && i.severity == LintSeverity::Error)
        );
        Ok(())
    }

    #[test]
    fn empty_modal_reads_flatter_than_a_dense_one() -> crate::Result<()> {
        let style = chibi_cartoon_pop();
        let empty = UISpec::from_json_str(&spec_json("#FFF8EA", "空"))?;
        let dense_json = spec_json("#FFF8EA", "空").replace(
            r##""role": "body", "color_override": "#2B1D14" }"##,
            r##""role": "body", "color_override": "#2B1D14" },
               { "type": "grid", "id": "g", "columns": 4, "layout": { "width": "fill", "gap": 10 }, "children": [
                 { "type": "icon_slot", "id": "s0", "rarity": "epic" }, { "type": "icon_slot", "id": "s1", "rarity": "rare" },
                 { "type": "icon_slot", "id": "s2", "rarity": "legendary" }, { "type": "icon_slot", "id": "s3" },
                 { "type": "icon_slot", "id": "s4", "rarity": "rare" }, { "type": "icon_slot", "id": "s5" },
                 { "type": "icon_slot", "id": "s6", "rarity": "epic" }, { "type": "icon_slot", "id": "s7" } ] }"##,
        );
        let dense = UISpec::from_json_str(&dense_json)?;
        let empty_audit = required(compile_ui(&empty, &style)?.render_audit, "audit")?;
        let dense_audit = required(compile_ui(&dense, &style)?.render_audit, "audit")?;
        assert!(empty_audit.barren_area_applicable && dense_audit.barren_area_applicable);
        assert!(empty_audit.barren_area_ratio > dense_audit.barren_area_ratio);
        Ok(())
    }
    #[test]
    fn debug_copy_and_version_strings_lower_the_score_but_settings_labels_do_not()
    -> crate::Result<()> {
        let style = chibi_cartoon_pop();
        let lint_for = |label: &str| -> crate::Result<crate::AestheticLintReport> {
            let spec = UISpec::from_json_str(&spec_json("#FFF8EA", label))?;
            let out = compile_ui(&spec, &style)?;
            Ok(evaluate_rendered_aesthetics(&spec, &style, &out))
        };
        let has =
            |l: &crate::AestheticLintReport, code: &str| l.issues.iter().any(|i| i.code == code);

        let clean = lint_for("高帧率 60FPS")?;
        let leak = lint_for("DeepSeek 已连接 (701ms)")?;
        let version = lint_for("星游星系 v2.7.0")?;
        assert!(!has(&clean, "DEBUG_TEXT_LEAK") && !has(&clean, "VERSION_TEXT"));
        assert!(has(&leak, "DEBUG_TEXT_LEAK"));
        assert!(has(&version, "VERSION_TEXT"));
        assert!(leak.overall_score < clean.overall_score);
        assert!(version.overall_score < clean.overall_score);
        Ok(())
    }
    #[test]
    fn overlapping_text_lines_are_reported_as_collisions() -> crate::Result<()> {
        let style = chibi_cartoon_pop();
        // Two 22px body lines squeezed into 6px boxes: their glyph boxes overlap.
        let json = spec_json("#FFF8EA", "第一行说明文字").replace(
            r##""role": "body", "color_override": "#2B1D14" }"##,
            r##""role": "body", "color_override": "#2B1D14", "layout": { "height": { "fixed": 6 } } },
               { "type": "label", "id": "copy2", "text": "第二行被压住的文字", "role": "body", "layout": { "height": { "fixed": 6 } } }"##,
        );
        let crowded = UISpec::from_json_str(&json)?;
        let clean = UISpec::from_json_str(&spec_json("#FFF8EA", "第一行说明文字"))?;
        let crowded_out = compile_ui(&crowded, &style)?;
        let clean_out = compile_ui(&clean, &style)?;
        let crowded_audit = required(crowded_out.render_audit.as_ref(), "audit")?;
        let clean_audit = required(clean_out.render_audit.as_ref(), "audit")?;
        assert!(clean_audit.text_collisions.is_empty());
        assert!(!crowded_audit.text_collisions.is_empty());
        let lint = evaluate_rendered_aesthetics(&crowded, &style, &crowded_out);
        assert!(lint.issues.iter().any(|i| i.code == "TEXT_COLLISION"));
        Ok(())
    }
    #[test]
    fn skinned_button_stays_a_cta_with_a_legible_label() -> crate::Result<()> {
        let style = chibi_cartoon_pop();
        let spec = UISpec::from_json_str(
            r##"{ "canvas_width": 480, "canvas_height": 240, "backdrop_color": "#E8F0FF",
              "root": { "type": "column", "id": "root", "layout": { "width": "fill", "height": "fill",
                "padding": { "top": 40, "right": 40, "bottom": 40, "left": 40 } },
                "children": [ { "type": "button", "id": "cta", "label": "开启礼盒", "variant": "primary",
                  "skin": { "bg_override": "#3B2F8F",
                    "svg_template": "<svg xmlns='http://www.w3.org/2000/svg' width='{{w}}' height='{{h}}'><rect width='{{w}}' height='{{h}}' rx='20' fill='#3B2F8F'/></svg>" },
                  "layout": { "width": { "fixed": 240 }, "height": { "fixed": 72 } } } ] } }"##,
        )?;
        let out = compile_ui(&spec, &style)?;
        let lint = evaluate_rendered_aesthetics(&spec, &style, &out);
        assert_eq!(lint.primary_cta_count, 1);
        let audit = required(out.render_audit.as_ref(), "audit")?;
        let cta = required(audit.text_checks.iter().find(|c| c.node_id == "cta"), "cta")?;
        assert!(cta.measured && cta.passed);
        Ok(())
    }
    #[test]
    fn reference_styles_require_traced_and_completed_ornaments() -> crate::Result<()> {
        let mut style = chibi_cartoon_pop();
        style.reference_images = vec!["ref.png".to_owned()];
        let spec = UISpec::from_json_str(&spec_json("#FFF8EA", "星海"))?;
        let out = compile_ui(&spec, &style)?;
        let untraced = evaluate_rendered_aesthetics(&spec, &style, &out);
        assert!(untraced.issues.iter().any(|i| i.code == "UNTRACED_ORNAMENT"));

        let mut traced = spec.clone();
        if let crate::UINode::Column { children, .. } = &mut traced.root
            && let Some(crate::UINode::Panel { skin: Some(sk), .. }) = children.first_mut()
        {
            sk.provenance = Some(crate::TraceProvenance {
                source: "ref.png".into(),
                cut_edges: vec!["left".into()],
                ..Default::default()
            });
        }
        let cut = evaluate_rendered_aesthetics(&traced, &style, &compile_ui(&traced, &style)?);
        assert!(cut.issues.iter().any(|i| i.code == "TRACE_INCOMPLETE"));
        assert!(!cut.issues.iter().any(|i| i.code == "UNTRACED_ORNAMENT"));
        Ok(())
    }
    #[test]
    fn traced_fixed_artwork_skin_is_fitted_into_its_widget() -> crate::Result<()> {
        let style = chibi_cartoon_pop();
        // A traced SVG keeps its own viewBox units (offset, ~6x larger than the slot).
        let spec = UISpec::from_json_str(
            r##"{ "canvas_width": 400, "canvas_height": 400, "backdrop_color": "#FFFFFF",
              "root": { "type": "column", "id": "root", "layout": { "width": "fill", "height": "fill",
                "padding": { "top": 100, "right": 100, "bottom": 100, "left": 100 } },
                "children": [ { "type": "panel", "id": "card", "panel_style": "frameless",
                  "skin": { "svg_template": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='500 500 600 600' width='93' height='93'><rect x='500' y='500' width='600' height='600' fill='#E0102A'/></svg>" },
                  "layout": { "width": "fill", "height": "fill" } } ] } }"##,
        )?;
        let out = compile_ui(&spec, &style)?;
        let inside = out.composite.get_pixel(200, 200).0;
        let outside = out.composite.get_pixel(50, 50).0;
        assert!(inside[0] > 180 && inside[1] < 80, "artwork fills the widget: {inside:?}");
        assert!(outside[1] > 180, "nothing bleeds outside it: {outside:?}");
        Ok(())
    }

    #[test]
    fn image_skin_button_with_hidden_label_and_panel_preserves_layer_order() -> crate::Result<()> {
        let dir = std::env::temp_dir().join("craft_ui_image_skin_test");
        std::fs::create_dir_all(&dir)?;
        let png_path = dir.join("jade_shield.png");
        let mut img = image::RgbaImage::new(64, 64);
        for p in img.pixels_mut() {
            *p = image::Rgba([38, 125, 102, 255]);
        }
        img.save(&png_path)?;
        let path_str = png_path.to_string_lossy().replace('\\', "/");

        let style = chibi_cartoon_pop();
        let spec_str = format!(
            r##"{{
              "canvas_width": 320, "canvas_height": 200, "backdrop_color": "#101815",
              "root": {{
                "type": "anchor_overlay", "id": "root",
                "layout": {{ "width": "fill", "height": "fill" }},
                "items": [
                  {{ "anchor": "top_left", "offset_x": 20, "offset_y": 20, "width": {{ "fixed": 120 }}, "height": {{ "fixed": 120 }},
                    "node": {{ "type": "panel", "id": "p1", "panel_style": "section_card",
                      "skin": {{ "image_skin": {{ "path": "{path_str}", "fit": "contain" }}, "bg_override": "#267D66" }},
                      "layout": {{ "width": "fill", "height": "fill" }}, "children": [] }} }},
                  {{ "anchor": "top_left", "offset_x": 160, "offset_y": 40, "width": {{ "fixed": 96 }}, "height": {{ "fixed": 96 }},
                    "node": {{ "type": "button", "id": "icon_btn", "label": "设置", "visible_label": false, "variant": "primary",
                      "skin": {{ "image_skin": {{ "path": "{path_str}", "fit": "contain" }}, "bg_override": "#267D66" }},
                      "layout": {{ "width": "fill", "height": "fill" }} }} }}
                ]
              }}
            }}"##
        );
        let spec = UISpec::from_json_str(&spec_str)?;
        let out = compile_ui(&spec, &style)?;
        let lint = evaluate_rendered_aesthetics(&spec, &style, &out);
        assert_eq!(lint.primary_cta_count, 1);
        // Panel image_skin draws to base_surface (layer 2), icon button draws to components_overlay (layer 6) with no text drawn
        let p_px = out.layers.base_surface.get_pixel(80, 80).0;
        let b_px = out.layers.components_overlay.get_pixel(208, 88).0;
        let t_px = out.layers.typography.get_pixel(208, 88).0;
        assert!(p_px[1] > 100 && p_px[3] > 200, "panel image_skin should paint onto base_surface: {p_px:?}");
        assert!(b_px[1] > 100 && b_px[3] > 200, "button image_skin should paint onto components_overlay: {b_px:?}");
        assert_eq!(t_px[3], 0, "hidden-label icon button must not paint text pixels");
        assert!(lint.wcag_all_passed, "icon-only button should not fail text WCAG");
        Ok(())
    }

    #[test]
    fn rotated_overlap_group_cards_prevent_rear_text_bleed_through() -> crate::Result<()> {
        let style = chibi_cartoon_pop();
        let spec = UISpec::from_json_str(
            r##"{
              "canvas_width": 480, "canvas_height": 300, "backdrop_color": "#14221C",
              "root": {
                "type": "anchor_overlay", "id": "root",
                "layout": { "width": "fill", "height": "fill" },
                "items": [
                  { "anchor": "top_left", "offset_x": 90, "offset_y": 50, "width": { "fixed": 180 }, "height": { "fixed": 200 },
                    "rotation_deg": -8.0, "overlap_group": "hand_fan",
                    "node": { "type": "panel", "id": "card_back", "panel_style": "section_card",
                      "skin": { "bg_override": "#EAD9B1", "svg_template": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {{w}} {{h}}'><rect width='{{w}}' height='{{h}}' fill='#EAD9B1'/></svg>" },
                      "layout": { "width": "fill", "height": "fill", "padding": { "top": 70, "right": 10, "bottom": 10, "left": 10 } },
                      "children": [ { "type": "label", "id": "lbl_back", "text": "后牌暗字", "color_override": "#1A120A", "layout": { "width": "fill", "height": { "fixed": 40 } } } ] } },
                  { "anchor": "top_left", "offset_x": 160, "offset_y": 50, "width": { "fixed": 180 }, "height": { "fixed": 200 },
                    "rotation_deg": 6.0, "overlap_group": "hand_fan",
                    "node": { "type": "panel", "id": "card_front", "panel_style": "section_card",
                      "skin": { "bg_override": "#1E5448", "svg_template": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {{w}} {{h}}'><rect width='{{w}}' height='{{h}}' fill='#1E5448'/></svg>" },
                      "layout": { "width": "fill", "height": "fill", "padding": { "top": 12, "right": 10, "bottom": 10, "left": 10 } },
                      "children": [ { "type": "label", "id": "lbl_front", "text": "前牌主标题", "color_override": "#F6E7BE", "layout": { "width": "fill", "height": { "fixed": 36 } } } ] } }
                ]
              }
            }"##,
        )?;
        let out = compile_ui(&spec, &style)?;
        // Inside the overlap region (x=220, y=140: covered solidly by front dark-jade card),
        // rear card's typography must have been masked out so front card's jade surface stays clean!
        let ty_overlap = out.layers.typography.get_pixel(220, 140).0;
        let comp_overlap = out.composite.get_pixel(220, 140).0;
        assert_eq!(ty_overlap[3], 0, "rear card text must not bleed over front card body: {ty_overlap:?}");
        assert!(comp_overlap[1] > comp_overlap[0] + 20, "front jade card surface should dominate overlap pixel: {comp_overlap:?}");
        Ok(())
    }

    #[test]
    fn generated_raster_provenance_requires_source_and_sha256() {
        let incomplete = crate::TraceProvenance {
            kind: crate::ProvenanceKind::GeneratedRaster,
            source: "ref_mayan.jpg".into(),
            sha256: None,
            ..Default::default()
        };
        assert!(!incomplete.is_complete(), "generated_raster without sha256 must fail completeness");

        let complete = crate::TraceProvenance {
            kind: crate::ProvenanceKind::GeneratedRaster,
            source: "ref_mayan.jpg".into(),
            model: Some("nanobanana3".into()),
            sha256: Some("a1b2c3d4e5f60718293a4b5c6d7e8f90".into()),
            operations: vec!["nanobanana3:sculpted-part".into(), "w3c:decontaminate".into()],
            ..Default::default()
        };
        assert!(complete.is_complete(), "generated_raster with source + sha256 must pass cleanly");
    }
}
