//! Live four-way seamless diagnostic overlay (`View › Seam Heatmap` / `ui.set {"seamHeatmap": true}`).
//!
//! Computes `craft_seamless::analyze_seams` once per `(doc.id, revision)` (cached in egui temp data,
//! never re-evaluated per frame), draws color-coded Green → Yellow → Red error ribbons along all
//! four document edges, and displays a compact status pill showing live seam metrics.

use std::sync::Arc;

use craft::behavior::kurbo::Point;
use craft::behavior::{Input, Metrics};
use craft::ui::canvas::canvas_space;
use craft::ui::contract::{Common, Component, Cx, MeasureCx, PaintUi, Props, Role, Show as _};
use craft::ui::primitives::{HAlign, PaintShape, StrokeWidth, TextRun};
use craft::ui::runtime::env::Label;
use craft::ui::style::{ComponentStyle, DataColor, StyleColor, StyleCx, TypeRole};
use craft_seamless::{ImageF32, SeamReport, TileAxis, analyze_seams};
use egui::{Color32, Pos2, Rect, Response, Vec2};
use photocraft_geom::Rect as DRect;

use crate::PhotocraftApp;

const SEGMENTS: usize = 64;
const RIBBON_PX: f32 = 5.0;

#[derive(Clone)]
struct Cached {
    revision: u64,
    report: Arc<SeamReport>,
}

#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub struct SeamOverlayStyle {
    #[style(metrics)]
    metrics: Metrics,
    label: StyleColor,
    halo: StyleColor,
}

#[derive(Component, Props)]
#[component(canvas_control, content_painter, sample = SeamOverlay::sample)]
pub struct SeamOverlay<'a> {
    #[common]
    common: Common,
    report: &'a SeamReport,
    bounds: DRect,
}

impl<'a> SeamOverlay<'a> {
    pub fn new(label: impl Into<Label>, report: &'a SeamReport, bounds: DRect) -> Self {
        SeamOverlay { common: Common::new(), report, bounds }.label(label)
    }

    fn sample() -> Self {
        static SAMPLE: std::sync::LazyLock<SeamReport> = std::sync::LazyLock::new(|| {
            let img = ImageF32::new(8, 8, [0.5, 0.5, 0.5, 1.0]).unwrap_or_else(|_| ImageF32 {
                width: 4,
                height: 4,
                pixels: vec![[0.5; 4]; 16],
            });
            analyze_seams(&img, TileAxis::Both, true)
        });
        SeamOverlay::new("Seam heatmap", &SAMPLE, DRect::new(0, 0, 256, 256))
    }
}

fn heat_color(err: f32, alpha: u8) -> Color32 {
    let t = err.clamp(0.0, 1.0);
    let (r, g, b) = if t < 0.5 {
        let k = t * 2.0;
        (0.12 + 0.85 * k, 0.84 + 0.06 * k, 0.28 * (1.0 - k))
    } else {
        let k = (t - 0.5) * 2.0;
        (0.97, 0.90 * (1.0 - k) + 0.16 * k, 0.12)
    };
    Color32::from_rgba_unmultiplied((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, alpha)
}

fn sample_profile_bin(profile: &[f32], seg: usize, total: usize) -> f32 {
    if profile.is_empty() || total == 0 {
        return 0.0;
    }
    let start = (seg * profile.len()) / total;
    let end = (((seg + 1) * profile.len()) / total).max(start + 1).min(profile.len());
    let mut peak = 0.0f32;
    let mut sum = 0.0f32;
    for &v in &profile[start..end] {
        peak = peak.max(v);
        sum += v;
    }
    let mean = sum / (end - start) as f32;
    0.55 * mean + 0.45 * peak
}

fn edge_ribbon_quads(
    p0: Pos2,
    p1: Pos2,
    inward: Vec2,
    profile: &[f32],
) -> Vec<(Vec<Pos2>, Color32)> {
    let segs = SEGMENTS.min(profile.len().max(1));
    let delta = p1 - p0;
    let mut out = Vec::with_capacity(segs);
    for i in 0..segs {
        let t0 = i as f32 / segs as f32;
        let t1 = (i + 1) as f32 / segs as f32;
        let a = p0 + delta * t0;
        let b = p0 + delta * t1;
        let err = sample_profile_bin(profile, i, segs);
        out.push((vec![a, b, b + inward, a + inward], heat_color(err, 215)));
    }
    out
}

fn inward_normal(a: Pos2, b: Pos2, center: Pos2) -> Vec2 {
    let dir = b - a;
    let len = dir.length();
    if len <= 1e-3 {
        return Vec2::ZERO;
    }
    let perp = Vec2::new(-dir.y / len, dir.x / len);
    let mid = a + dir * 0.5;
    let to_center = center - mid;
    if perp.dot(to_center) >= 0.0 {
        perp * RIBBON_PX
    } else {
        -perp * RIBBON_PX
    }
}

impl Component for SeamOverlay<'_> {
    const ROLE: Role = Role::GRAPHICS_OBJECT;
    const ALT_ROLES: &'static [Role] = &[Role::None];
    const INPUT: Input = Input::Display;
    const PARTS: bool = false;
    const STOPS: bool = false;
    const OVERLAYS: bool = false;
    type Style = SeamOverlayStyle;
    type Output = Response;

    fn style(cx: &StyleCx<'_>, _: SeamOverlayStyleKey) -> SeamOverlayStyle {
        SeamOverlayStyle {
            metrics: Metrics::new(),
            label: cx.color(cx.tokens.color.text.on_strong),
            halo: cx.color(cx.tokens.color.overlay.halo),
        }
    }

    fn measure(&mut self, _: &MeasureCx<'_, Self>) -> Vec2 {
        Vec2::ZERO
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let Some(space) = canvas_space(&cx.env) else { return };
        let view = space.view;
        let b = self.bounds;
        let tl = view.to_screen(Point::new(f64::from(b.x0), f64::from(b.y0)));
        let tr = view.to_screen(Point::new(f64::from(b.x1), f64::from(b.y0)));
        let br = view.to_screen(Point::new(f64::from(b.x1), f64::from(b.y1)));
        let bl = view.to_screen(Point::new(f64::from(b.x0), f64::from(b.y1)));
        let center = Pos2::new((tl.x + tr.x + br.x + bl.x) * 0.25, (tl.y + tr.y + br.y + bl.y) * 0.25);

        let draw = ui.draw();
        draw.clipped(cx.rect, |draw| {
            // Left & right edges carry horizontal wrap seam errors; top & bottom carry vertical wrap errors.
            let ribbons = [
                edge_ribbon_quads(tl, bl, inward_normal(tl, bl, center), &self.report.horizontal.profile),
                edge_ribbon_quads(tr, br, inward_normal(tr, br, center), &self.report.horizontal.profile),
                edge_ribbon_quads(tl, tr, inward_normal(tl, tr, center), &self.report.vertical.profile),
                edge_ribbon_quads(bl, br, inward_normal(bl, br, center), &self.report.vertical.profile),
            ];
            for ribbon in ribbons {
                for (quad, col) in ribbon {
                    draw.data_fill(&PaintShape::Polygon(quad), DataColor::new(col));
                }
            }

            // Compact live metrics badge pinned near top-left of viewport.
            let badge_col = heat_color(self.report.overall_seam_score, 235);
            let verdict_label = crate::menus::workshop::localized_verdict(&self.report.verdict);
            let status_text = crate::i18n::fmt(
                tl!("Seam: {verdict} ({score}) | H:{h} V:{v} ΔE"),
                &[
                    ("verdict", verdict_label),
                    ("score", &format!("{:.2}", self.report.overall_seam_score)),
                    ("h", &format!("{:.1}", self.report.horizontal.edge_delta_e_mean)),
                    ("v", &format!("{:.1}", self.report.vertical.edge_delta_e_mean)),
                ],
            );
            let visual_px: f32 = status_text.chars().map(|c| if c.is_ascii() { 7.8 } else { 13.5 }).sum();
            let pill_w = (visual_px + 38.0).clamp(240.0, (cx.rect.width() - 24.0).max(240.0));
            let pill = Rect::from_min_size(cx.rect.min + Vec2::new(12.0, 12.0), Vec2::new(pill_w, 24.0));
            let pill_poly = vec![
                pill.left_top(),
                pill.right_top(),
                pill.right_bottom(),
                pill.left_bottom(),
            ];
            draw.data_fill(&PaintShape::Polygon(pill_poly.clone()), DataColor::new(Color32::from_rgba_unmultiplied(18, 20, 24, 215)));
            draw.stroke(&PaintShape::Polygon(pill_poly), StrokeWidth::Hairline, DataColor::new(badge_col));

            // Status dot on the left of the pill.
            let dot_rect = Rect::from_min_size(pill.min + Vec2::new(8.0, 7.0), Vec2::splat(10.0));
            let dot_poly = vec![
                dot_rect.left_top(),
                dot_rect.right_top(),
                dot_rect.right_bottom(),
                dot_rect.left_bottom(),
            ];
            draw.data_fill(&PaintShape::Polygon(dot_poly), DataColor::new(badge_col));

            let text_rect = Rect::from_min_max(pill.min + Vec2::new(22.0, 3.0), pill.max - Vec2::new(6.0, 2.0));
            let run = |color: StyleColor| TextRun::new(status_text.as_str()).role(TypeRole::Label).align(HAlign::Center).color(color);
            draw.text(text_rect.translate(Vec2::splat(1.0)), &run(cx.style.halo));
            draw.text(text_rect, &run(cx.style.label));
        });
    }

    fn finish(self, cx: Cx<'_, Self>) -> Response {
        cx.response.clone()
    }
}

/// Removes cached seam-analysis reports from egui temp data for any closed documents.
pub(crate) fn prune_closed(ctx: &egui::Context, closed: &[photocraft_doc::DocId]) {
    if closed.is_empty() {
        return;
    }
    ctx.data_mut(|d| {
        for id in closed {
            let mem = egui::Id::unique(("pc-seam-overlay", id.0));
            d.remove::<Cached>(mem);
        }
    });
}

/// Shows the revision-cached live seam heatmap overlay over document `idx`.
pub(crate) fn show(ui: &mut egui::Ui, app: &PhotocraftApp, idx: usize) {
    let Some(st) = app.session.documents().get(idx) else { return };
    let bounds = st.doc.bounds();
    if bounds.width() < 4 || bounds.height() < 4 {
        return;
    }
    let revision = st.revision;
    let ctx = ui.ctx().clone();
    let mem = egui::Id::unique(("pc-seam-overlay", st.doc.id.0));
    let cached = ctx.data(|d| d.get_temp::<Cached>(mem)).filter(|c| c.revision == revision);
    let report = match cached {
        Some(c) => c.report,
        None => {
            let flat = photocraft_compose::flatten(&st.doc);
            let w = flat.rect.width();
            let h = flat.rect.height();
            let Ok(img) = ImageF32::from_pixels(w, h, flat.px.clone()) else { return };
            let rep = Arc::new(analyze_seams(&img, TileAxis::Both, true));
            ctx.data_mut(|d| d.insert_temp(mem, Cached { revision, report: rep.clone() }));
            rep
        }
    };
    let rect = ui.max_rect();
    SeamOverlay::new(tl!("Seam heatmap").to_owned(), &report, st.doc.bounds()).show_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use craft_seamless::{ImageF32, TileAxis, analyze_seams};
    use photocraft_doc::DocId;

    use super::{Cached, prune_closed};

    #[test]
    fn prune_closed_removes_only_closed_doc_entries() {
        let ctx = egui::Context::default();
        let img = ImageF32::new(4, 4, [0.5; 4]).ok();
        assert!(img.is_some());
        let Some(img) = img else { return };
        let rep = Arc::new(analyze_seams(&img, TileAxis::Both, true));

        let open_id = DocId(10);
        let closed_id = DocId(11);
        let open_mem = egui::Id::unique(("pc-seam-overlay", open_id.0));
        let closed_mem = egui::Id::unique(("pc-seam-overlay", closed_id.0));
        ctx.data_mut(|d| {
            d.insert_temp(open_mem, Cached { revision: 1, report: rep.clone() });
            d.insert_temp(closed_mem, Cached { revision: 1, report: rep });
        });

        prune_closed(&ctx, &[closed_id]);
        assert!(ctx.data(|d| d.get_temp::<Cached>(open_mem)).is_some());
        assert!(ctx.data(|d| d.get_temp::<Cached>(closed_mem)).is_none());
    }
}
