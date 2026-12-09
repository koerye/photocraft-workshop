use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::color::{Color, contrast_ratio};
use crate::spec::{
    Align, AnchorPoint, ButtonVariant, InteractionState, Justify, LabelRole, PanelStyle,
    ProgressStyle, SizeSpec, SlotFrameStyle, SplitDirection, TextSpan, UINode, UISpec,
};
use crate::style_dna::{StrokeGrammar, StyleDNA};
use crate::text::FontEngine;

/// Pixel-space axis-aligned rectangle computed by the Auto-Layout solver.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    #[inline]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[inline]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    #[inline]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    #[inline]
    pub fn center_x(self) -> f32 {
        self.x + self.width * 0.5
    }

    #[inline]
    pub fn center_y(self) -> f32 {
        self.y + self.height * 0.5
    }

    #[inline]
    pub fn inset(self, top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            x: self.x + left,
            y: self.y + top,
            width: (self.width - left - right).max(0.0),
            height: (self.height - top - bottom).max(0.0),
        }
    }

    /// Returns `true` if two rectangles overlap by more than `epsilon` pixels on both axes.
    #[inline]
    pub fn overlaps(self, other: Self, epsilon: f32) -> bool {
        let ox = self.right().min(other.right()) - self.x.max(other.x);
        let oy = self.bottom().min(other.bottom()) - self.y.max(other.y);
        ox > epsilon && oy > epsilon
    }
}

/// Resolved layout node pairing deterministic coordinates with its child layouts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutNode {
    pub id: String,
    pub kind: String,
    pub rect: Rect,
    pub content_rect: Rect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_binding: Option<String>,
    pub children: Vec<LayoutNode>,
}

/// Complete resolved layout tree for a `UISpec`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutTree {
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub root: LayoutNode,
    pub warnings: Vec<String>,
}

impl LayoutTree {
    /// Find a layout node by its `id`.
    pub fn find_by_id(&self, id: &str) -> Option<&LayoutNode> {
        find_node_rec(&self.root, id)
    }

    /// Check whether all siblings inside `column`, `row`, and `grid` containers are strictly non-overlapping.
    pub fn has_sibling_overlaps(&self, epsilon: f32) -> bool {
        !collect_overlap_warnings(&self.root, epsilon).is_empty()
    }
}

fn find_node_rec<'a>(node: &'a LayoutNode, id: &str) -> Option<&'a LayoutNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node_rec(child, id) {
            return Some(found);
        }
    }
    None
}

/// Single WCAG 2.1 readability evaluation for a rendered text element.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastCheck {
    pub node_id: String,
    pub text: String,
    pub role: String,
    pub fg: Color,
    pub bg: Color,
    pub ratio: f32,
    pub required_ratio: f32,
    pub passed: bool,
    /// Optional calibrated chromatic stroke color (populated under `color_policy_version >= 2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<Color>,
    /// Contrast between glyph face `fg` and `stroke_color` (reported separately from solid `ratio`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_contrast_ratio: Option<f32>,
    /// Policy branch tag from `ResolvedControlStyle` (audit trail).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_branch: Option<String>,
}

/// Aggregated WCAG contrast report across all text nodes in a `UISpec`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastReport {
    pub checks: Vec<ContrastCheck>,
    pub min_ratio: f32,
    pub all_passed: bool,
    pub warnings: Vec<String>,
}

/// Solve deterministic Auto-Layout for `spec` using font measurements from `fonts`.
pub fn solve_layout(spec: &UISpec, style: &StyleDNA, fonts: &FontEngine) -> LayoutTree {
    let available = Rect::new(
        0.0,
        0.0,
        spec.canvas_width as f32,
        spec.canvas_height as f32,
    );
    let mut measure_memo: HashMap<usize, (f32, f32)> = HashMap::new();
    let root = arrange_node(&spec.root, available, style, fonts, &mut measure_memo);
    let warnings = collect_overlap_warnings(&root, 0.5);
    LayoutTree {
        canvas_width: spec.canvas_width,
        canvas_height: spec.canvas_height,
        root,
        warnings,
    }
}

/// Intrinsic panel title bar height when a `Panel` has a `title`.
pub fn panel_title_bar_height(style: &StyleDNA) -> f32 {
    (style.typography.title_size * 1.65 + 12.0).max(40.0)
}

/// Resolve font size for a semantic `LabelRole`.
pub fn label_font_size(role: LabelRole, style: &StyleDNA) -> f32 {
    match role {
        LabelRole::Title => style.typography.title_size,
        LabelRole::Subtitle => (style.typography.title_size * 0.78).max(style.typography.body_size + 2.0),
        LabelRole::Body => style.typography.body_size,
        LabelRole::Caption => style.typography.label_size,
    }
}

/// Measure total `(width, height)` for inline `RichText` spans including keycap pill padding.
pub fn measure_rich_text_spans(
    spans: &[TextSpan],
    role: LabelRole,
    style: &StyleDNA,
    fonts: &FontEngine,
) -> (f32, f32) {
    let fs = label_font_size(role, style);
    let use_title = role == LabelRole::Title;
    let mut total_w = 0.0_f32;
    let mut max_h = fs * 1.25;
    let mut any_keycap = false;

    for span in spans {
        let tm = fonts.measure_line_with_role(&span.text, fs, use_title);
        if span.keycap_bg.is_some() {
            any_keycap = true;
            // Pill interior padding (12px) + outer breathing margin (6px)
            total_w += tm.width + 18.0;
            max_h = max_h.max(tm.height + 10.0);
        } else {
            total_w += tm.width;
            max_h = max_h.max(tm.height + 4.0);
        }
    }

    let h = if any_keycap {
        max_h.max(fs * 1.55 + 4.0)
    } else {
        max_h.max(fs * 1.25)
    };
    (total_w + 4.0, h)
}

/// Pass 1: Measure intrinsic `(width, height)` for a node (memoized per `solve_layout` pass -> O(N)).
fn measure_node(
    node: &UINode,
    style: &StyleDNA,
    fonts: &FontEngine,
    memo: &mut HashMap<usize, (f32, f32)>,
) -> (f32, f32) {
    let key = (node as *const UINode) as usize;
    if let Some(&cached) = memo.get(&key) {
        return cached;
    }

    let lp = node.layout_props();
    let (auto_w, auto_h) = match node {
        UINode::Column { children, .. } => {
            let mut max_w = 0.0_f32;
            let mut total_h = 0.0_f32;
            for (i, ch) in children.iter().enumerate() {
                let (cw, ch_h) = measure_node(ch, style, fonts, memo);
                max_w = max_w.max(cw);
                total_h += ch_h;
                if i > 0 {
                    total_h += lp.gap;
                }
            }
            (max_w + lp.padding.horizontal(), total_h + lp.padding.vertical())
        }
        UINode::Row { children, .. } => {
            let mut total_w = 0.0_f32;
            let mut max_h = 0.0_f32;
            for (i, ch) in children.iter().enumerate() {
                let (cw, ch_h) = measure_node(ch, style, fonts, memo);
                total_w += cw;
                max_h = max_h.max(ch_h);
                if i > 0 {
                    total_w += lp.gap;
                }
            }
            (total_w + lp.padding.horizontal(), max_h + lp.padding.vertical())
        }
        UINode::Stack { children, .. } => {
            let mut max_w = 0.0_f32;
            let mut max_h = 0.0_f32;
            for ch in children {
                let (cw, ch_h) = measure_node(ch, style, fonts, memo);
                max_w = max_w.max(cw);
                max_h = max_h.max(ch_h);
            }
            (max_w + lp.padding.horizontal(), max_h + lp.padding.vertical())
        }
        UINode::Grid {
            columns, children, ..
        } => {
            let cols = (*columns).max(1);
            let rows = children.len().div_ceil(cols);
            let mut col_w = vec![0.0_f32; cols];
            let mut row_h = vec![0.0_f32; rows];
            for (idx, ch) in children.iter().enumerate() {
                let (cw, ch_h) = measure_node(ch, style, fonts, memo);
                let c = idx % cols;
                let r = idx / cols;
                col_w[c] = col_w[c].max(cw);
                row_h[r] = row_h[r].max(ch_h);
            }
            let sum_w: f32 = col_w.iter().sum::<f32>() + lp.gap * (cols.saturating_sub(1) as f32);
            let sum_h: f32 = row_h.iter().sum::<f32>() + lp.gap * (rows.saturating_sub(1) as f32);
            (sum_w + lp.padding.horizontal(), sum_h + lp.padding.vertical())
        }
        UINode::Panel {
            title,
            panel_style,
            children,
            ..
        } => {
            let frame_pad = panel_frame_pad(*panel_style, style);
            let title_h = if title.is_some() {
                panel_title_bar_height(style)
            } else {
                0.0
            };
            let title_w = title.as_deref().map_or(0.0, |t| {
                fonts
                    .measure_line_with_role(t, style.typography.title_size, true)
                    .width
                    + 48.0
            });
            let mut max_w = title_w;
            let mut total_h = 0.0_f32;
            for (i, ch) in children.iter().enumerate() {
                let (cw, ch_h) = measure_node(ch, style, fonts, memo);
                max_w = max_w.max(cw);
                total_h += ch_h;
                if i > 0 {
                    total_h += lp.gap;
                }
            }
            (
                max_w + lp.padding.horizontal() + frame_pad * 2.0,
                total_h + lp.padding.vertical() + frame_pad * 2.0 + title_h,
            )
        }
        UINode::Button { label, .. } => {
            let tm = fonts.measure_line(label, style.typography.body_size);
            let w = (tm.width + 44.0).max(112.0);
            let h = (tm.height + 22.0).max(44.0);
            (w, h)
        }
        UINode::ProgressBar { label, .. } => {
            let text_w = label
                .as_deref()
                .map_or(0.0, |t| fonts.measure_line(t, style.typography.label_size).width + 24.0);
            let w = text_w.max(180.0);
            let h = (style.typography.label_size + 14.0).max(26.0);
            (w, h)
        }
        UINode::IconSlot { label, .. } => {
            let extra_h = if label.is_some() {
                style.typography.label_size + 6.0
            } else {
                0.0
            };
            (84.0, 84.0 + extra_h)
        }
        UINode::TabBar { tabs, .. } => {
            let mut sum_w = 0.0_f32;
            for (i, t) in tabs.iter().enumerate() {
                let tw = fonts.measure_line(t, style.typography.body_size).width + 32.0;
                sum_w += tw.max(88.0);
                if i > 0 {
                    sum_w += lp.gap.max(4.0);
                }
            }
            (sum_w.max(120.0), (style.typography.body_size + 20.0).max(38.0))
        }
        UINode::Badge { text, .. } => {
            let tm = fonts.measure_line(text, style.typography.label_size);
            ((tm.width + 22.0).max(52.0), (tm.height + 10.0).max(24.0))
        }
        UINode::Divider { title, .. } => {
            if let Some(t) = title {
                let tw = fonts.measure_line(t, style.typography.label_size).width + 44.0;
                (tw.max(120.0), (style.typography.label_size + 14.0).max(26.0))
            } else {
                (80.0, 14.0)
            }
        }
        UINode::Label { text, role, .. } => {
            let fs = label_font_size(*role, style);
            let tm = fonts.measure_line_with_role(text, fs, *role == LabelRole::Title);
            (tm.width + 4.0, (tm.height + 4.0).max(fs * 1.25))
        }
        UINode::ToggleSwitch {
            label, description, ..
        } => {
            let lw = fonts.measure_line(label, style.typography.body_size).width;
            let dw = description.as_deref().map_or(0.0, |d| {
                fonts.measure_line(d, style.typography.label_size).width
            });
            let h = if description.is_some() {
                (style.typography.body_size + style.typography.label_size + 18.0).max(48.0)
            } else {
                (style.typography.body_size + 18.0).max(38.0)
            };
            ((lw.max(dw) + 92.0).max(200.0), h)
        }
        UINode::Slider {
            label, value_text, ..
        } => {
            let lw = fonts.measure_line(label, style.typography.body_size).width;
            let vw = value_text.as_deref().map_or(48.0, |v| {
                fonts.measure_line(v, style.typography.label_size).width + 18.0
            });
            let h = (style.typography.body_size + 32.0).max(50.0);
            ((lw + vw + 44.0).max(210.0), h)
        }
        UINode::ListItem {
            title,
            subtitle,
            badge_text,
            action_label,
            ..
        } => {
            let tw = fonts.measure_line(title, style.typography.body_size).width;
            let sw = subtitle.as_deref().map_or(0.0, |s| {
                fonts.measure_line(s, style.typography.label_size).width
            });
            let right_w = badge_text.as_deref().map_or(0.0, |b| {
                fonts.measure_line(b, style.typography.label_size).width + 24.0
            }) + action_label.as_deref().map_or(0.0, |a| {
                fonts.measure_line(a, style.typography.label_size).width + 32.0
            });
            let h = if subtitle.is_some() {
                (style.typography.body_size + style.typography.label_size + 26.0).max(58.0)
            } else {
                (style.typography.body_size + 24.0).max(46.0)
            };
            ((tw.max(sw) + right_w + 78.0).max(210.0), h)
        }
        UINode::HeroStage {
            title,
            subtitle,
            power_text,
            max_stars,
            ..
        } => {
            let tw = fonts
                .measure_line_with_role(title, style.typography.title_size * 0.85, true)
                .width;
            let sw = subtitle.as_deref().map_or(0.0, |s| {
                fonts.measure_line(s, style.typography.label_size).width
            });
            let extra_stars = if *max_stars > 0 { 26.0 } else { 0.0 };
            let extra_pow = if power_text.is_some() { 26.0 } else { 0.0 };
            ((tw.max(sw) + 64.0).max(200.0), (180.0_f32 + extra_stars + extra_pow).max(210.0))
        }
        UINode::AnchorOverlay { items, .. } => {
            let mut max_w = 0.0_f32;
            let mut max_h = 0.0_f32;
            for item in items {
                let (mw, mh) = measure_node(&item.node, style, fonts, memo);
                let iw = match item.width {
                    SizeSpec::Fixed(v) => v.max(0.0),
                    SizeSpec::Auto | SizeSpec::Fill => mw,
                };
                let ih = match item.height {
                    SizeSpec::Fixed(v) => v.max(0.0),
                    SizeSpec::Auto | SizeSpec::Fill => mh,
                };
                max_w = max_w.max(iw + item.offset_x.abs());
                max_h = max_h.max(ih + item.offset_y.abs());
            }
            (
                (max_w + lp.padding.horizontal()).max(240.0),
                (max_h + lp.padding.vertical()).max(160.0),
            )
        }
        UINode::DockSplit {
            direction,
            divider_width,
            panes,
            ..
        } => {
            let div_total = divider_width.max(0.0) * (panes.len().saturating_sub(1) as f32);
            match direction {
                SplitDirection::Horizontal => {
                    let mut sum_w = div_total;
                    let mut max_h = 0.0_f32;
                    for pane in panes {
                        let (pw, ph) = measure_node(&pane.node, style, fonts, memo);
                        sum_w += pw.max(pane.min_size.max(0.0));
                        max_h = max_h.max(ph);
                    }
                    (sum_w + lp.padding.horizontal(), max_h + lp.padding.vertical())
                }
                SplitDirection::Vertical => {
                    let mut max_w = 0.0_f32;
                    let mut sum_h = div_total;
                    for pane in panes {
                        let (pw, ph) = measure_node(&pane.node, style, fonts, memo);
                        max_w = max_w.max(pw);
                        sum_h += ph.max(pane.min_size.max(0.0));
                    }
                    (max_w + lp.padding.horizontal(), sum_h + lp.padding.vertical())
                }
            }
        }
        UINode::RichText { spans, role, .. } => measure_rich_text_spans(spans, *role, style, fonts),
        UINode::TimelineTrack {
            name, show_ruler, ..
        } => {
            let nw = fonts.measure_line(name, style.typography.label_size).width;
            let header_w = (nw + 78.0).clamp(136.0, 200.0);
            let ruler_extra = if *show_ruler { 18.0 } else { 0.0 };
            let h = (style.typography.body_size + 28.0).max(46.0) + ruler_extra;
            ((header_w + 240.0).max(380.0), h)
        }
        UINode::MiniRadar { .. } => (188.0, 188.0),
        UINode::HeroStat {
            value_text,
            unit_text,
            caption,
            accent,
            ..
        } => {
            let val_fs = (style.typography.title_size * 1.48).clamp(28.0, 38.0);
            let unit_fs = (val_fs * 0.44).clamp(12.0, 16.5);
            let cap_fs = (style.typography.label_size * 0.90).clamp(10.0, 12.5);
            let vw = fonts.measure_line_with_role(value_text, val_fs, true).width;
            let uw = unit_text.as_deref().map_or(0.0, |u| {
                fonts.measure_line(u, unit_fs).width + 6.0
            });
            let cw = caption.as_deref().map_or(0.0, |c| {
                fonts.measure_line(c, cap_fs).width
            });
            let bar_extra = if accent.is_some() { 12.0 } else { 0.0 };
            let w = ((vw + uw).max(cw) + 16.0 + bar_extra).max(72.0);
            let cap_h = if caption.is_some() { cap_fs * 1.35 + 4.0 } else { 0.0 };
            let h = (val_fs * 1.15 + cap_h + 8.0).max(46.0);
            (w, h)
        }
        UINode::EqCurve { title, .. } => {
            let h = if title.is_some() { 148.0 } else { 132.0 };
            (260.0, h)
        }
    };

    let w = match lp.width {
        SizeSpec::Fixed(v) => v.max(0.0),
        SizeSpec::Auto | SizeSpec::Fill => auto_w,
    }
    .max(lp.min_width);

    let h = match lp.height {
        SizeSpec::Fixed(v) => v.max(0.0),
        SizeSpec::Auto | SizeSpec::Fill => auto_h,
    }
    .max(lp.min_height);

    memo.insert(key, (w, h));
    (w, h)
}

/// Pass 2: Arrange `node` into `bounds` and recursively assign child rects.
fn arrange_node(
    node: &UINode,
    bounds: Rect,
    style: &StyleDNA,
    fonts: &FontEngine,
    memo: &mut HashMap<usize, (f32, f32)>,
) -> LayoutNode {
    let lp = node.layout_props();
    let snapped = Rect::new(
        bounds.x.round(),
        bounds.y.round(),
        bounds.width.max(0.0).round(),
        bounds.height.max(0.0).round(),
    );

    let semantic_id = lp.semantic_id.clone();
    let data_binding = lp.data_binding.clone();

    match node {
        UINode::Column { id, children, .. } => {
            let content = snapped.inset(
                lp.padding.top,
                lp.padding.right,
                lp.padding.bottom,
                lp.padding.left,
            );
            let arranged = arrange_linear(
                children, content, false, lp.gap, lp.align, lp.justify, style, fonts, memo,
            );
            LayoutNode {
                id: id.clone(),
                kind: "column".to_owned(),
                rect: snapped,
                content_rect: content,
                semantic_id,
                data_binding,
                children: arranged,
            }
        }
        UINode::Row { id, children, .. } => {
            let content = snapped.inset(
                lp.padding.top,
                lp.padding.right,
                lp.padding.bottom,
                lp.padding.left,
            );
            let arranged = arrange_linear(
                children, content, true, lp.gap, lp.align, lp.justify, style, fonts, memo,
            );
            LayoutNode {
                id: id.clone(),
                kind: "row".to_owned(),
                rect: snapped,
                content_rect: content,
                semantic_id,
                data_binding,
                children: arranged,
            }
        }
        UINode::Stack { id, children, .. } => {
            let content = snapped.inset(
                lp.padding.top,
                lp.padding.right,
                lp.padding.bottom,
                lp.padding.left,
            );
            let mut arranged = Vec::with_capacity(children.len());
            for ch in children {
                let (mw, mh) = measure_node(ch, style, fonts, memo);
                let clp = ch.layout_props();
                let cw = match clp.width {
                    SizeSpec::Fill => content.width,
                    SizeSpec::Fixed(v) => v.min(content.width),
                    SizeSpec::Auto => {
                        if lp.align == Align::Stretch {
                            content.width
                        } else {
                            mw.min(content.width)
                        }
                    }
                };
                let ch_h = match clp.height {
                    SizeSpec::Fill => content.height,
                    SizeSpec::Fixed(v) => v.min(content.height),
                    SizeSpec::Auto => {
                        if lp.align == Align::Stretch {
                            content.height
                        } else {
                            mh.min(content.height)
                        }
                    }
                };
                let cx = align_offset(content.x, content.width, cw, lp.align);
                let cy = align_offset(content.y, content.height, ch_h, lp.align);
                arranged.push(arrange_node(
                    ch,
                    Rect::new(cx, cy, cw, ch_h),
                    style,
                    fonts,
                    memo,
                ));
            }
            LayoutNode {
                id: id.clone(),
                kind: "stack".to_owned(),
                rect: snapped,
                content_rect: content,
                semantic_id,
                data_binding,
                children: arranged,
            }
        }
        UINode::Grid {
            id,
            columns,
            children,
            ..
        } => {
            let content = snapped.inset(
                lp.padding.top,
                lp.padding.right,
                lp.padding.bottom,
                lp.padding.left,
            );
            let cols = (*columns).max(1);
            let rows = children.len().div_ceil(cols).max(1);
            let total_gx = lp.gap * (cols.saturating_sub(1) as f32);
            let total_gy = lp.gap * (rows.saturating_sub(1) as f32);
            let cell_w = ((content.width - total_gx) / cols as f32).max(1.0);
            let cell_h = ((content.height - total_gy) / rows as f32).max(1.0);

            let mut arranged = Vec::with_capacity(children.len());
            for (idx, ch) in children.iter().enumerate() {
                let c = idx % cols;
                let r = idx / cols;
                let cx = content.x + c as f32 * (cell_w + lp.gap);
                let cy = content.y + r as f32 * (cell_h + lp.gap);
                let (mw, mh) = measure_node(ch, style, fonts, memo);
                let clp = ch.layout_props();
                let w = match clp.width {
                    SizeSpec::Fill => cell_w,
                    SizeSpec::Fixed(v) => v.min(cell_w),
                    SizeSpec::Auto => {
                        if lp.align == Align::Stretch {
                            cell_w
                        } else {
                            mw.min(cell_w)
                        }
                    }
                };
                let h = match clp.height {
                    SizeSpec::Fill => cell_h,
                    SizeSpec::Fixed(v) => v.min(cell_h),
                    SizeSpec::Auto => {
                        if lp.align == Align::Stretch {
                            cell_h
                        } else {
                            mh.min(cell_h)
                        }
                    }
                };
                let ox = align_offset(cx, cell_w, w, lp.align);
                let oy = align_offset(cy, cell_h, h, lp.align);
                arranged.push(arrange_node(ch, Rect::new(ox, oy, w, h), style, fonts, memo));
            }

            LayoutNode {
                id: id.clone(),
                kind: "grid".to_owned(),
                rect: snapped,
                content_rect: content,
                semantic_id,
                data_binding,
                children: arranged,
            }
        }
        UINode::Panel {
            id,
            title,
            panel_style,
            children,
            ..
        } => {
            let frame_pad = panel_frame_pad(*panel_style, style);
            let title_h = if title.is_some() {
                panel_title_bar_height(style)
            } else {
                0.0
            };
            let content = snapped.inset(
                frame_pad + title_h + lp.padding.top,
                frame_pad + lp.padding.right,
                frame_pad + lp.padding.bottom,
                frame_pad + lp.padding.left,
            );
            let arranged = arrange_linear(
                children,
                content,
                false,
                lp.gap,
                lp.align,
                lp.justify,
                style,
                fonts,
                memo,
            );
            LayoutNode {
                id: id.clone(),
                kind: "panel".to_owned(),
                rect: snapped,
                content_rect: content,
                semantic_id,
                data_binding,
                children: arranged,
            }
        }
        UINode::AnchorOverlay { id, items, .. } => {
            let content = snapped.inset(
                lp.padding.top,
                lp.padding.right,
                lp.padding.bottom,
                lp.padding.left,
            );
            let mut arranged = Vec::with_capacity(items.len());
            for item in items {
                let (mw, mh) = measure_node(&item.node, style, fonts, memo);
                let clp = item.node.layout_props();
                let raw_w = match item.width {
                    SizeSpec::Fixed(v) => v.max(0.0),
                    SizeSpec::Fill => content.width,
                    SizeSpec::Auto => match clp.width {
                        SizeSpec::Fixed(v) => v.max(0.0),
                        SizeSpec::Fill => content.width,
                        SizeSpec::Auto => mw,
                    },
                };
                let raw_h = match item.height {
                    SizeSpec::Fixed(v) => v.max(0.0),
                    SizeSpec::Fill => content.height,
                    SizeSpec::Auto => match clp.height {
                        SizeSpec::Fixed(v) => v.max(0.0),
                        SizeSpec::Fill => content.height,
                        SizeSpec::Auto => mh,
                    },
                };
                let cw = if content.width > 0.0 {
                    raw_w.min(content.width)
                } else {
                    raw_w
                };
                let ch = if content.height > 0.0 {
                    raw_h.min(content.height)
                } else {
                    raw_h
                };

                let ax = match item.anchor {
                    AnchorPoint::TopLeft | AnchorPoint::CenterLeft | AnchorPoint::BottomLeft => {
                        content.x + item.offset_x
                    }
                    AnchorPoint::TopCenter | AnchorPoint::Center | AnchorPoint::BottomCenter => {
                        content.center_x() - cw * 0.5 + item.offset_x
                    }
                    AnchorPoint::TopRight | AnchorPoint::CenterRight | AnchorPoint::BottomRight => {
                        content.right() - cw + item.offset_x
                    }
                };
                let ay = match item.anchor {
                    AnchorPoint::TopLeft | AnchorPoint::TopCenter | AnchorPoint::TopRight => {
                        content.y + item.offset_y
                    }
                    AnchorPoint::CenterLeft | AnchorPoint::Center | AnchorPoint::CenterRight => {
                        content.center_y() - ch * 0.5 + item.offset_y
                    }
                    AnchorPoint::BottomLeft
                    | AnchorPoint::BottomCenter
                    | AnchorPoint::BottomRight => content.bottom() - ch + item.offset_y,
                };

                let max_x = (content.right() - cw).max(content.x);
                let max_y = (content.bottom() - ch).max(content.y);
                let cx = ax.clamp(content.x, max_x);
                let cy = ay.clamp(content.y, max_y);
                arranged.push(arrange_node(
                    &item.node,
                    Rect::new(cx, cy, cw, ch),
                    style,
                    fonts,
                    memo,
                ));
            }
            LayoutNode {
                id: id.clone(),
                kind: "anchor_overlay".to_owned(),
                rect: snapped,
                content_rect: content,
                semantic_id,
                data_binding,
                children: arranged,
            }
        }
        UINode::DockSplit {
            id,
            direction,
            divider_width,
            panes,
            ..
        } => {
            let content = snapped.inset(
                lp.padding.top,
                lp.padding.right,
                lp.padding.bottom,
                lp.padding.left,
            );
            let n = panes.len();
            let horizontal = *direction == SplitDirection::Horizontal;
            let div_w = divider_width.max(0.0);
            let total_div = div_w * (n.saturating_sub(1) as f32);
            let main_avail = (if horizontal { content.width } else { content.height } - total_div).max(0.0);

            let mut sizes = vec![0.0_f32; n];
            if n > 0 {
                let mins: Vec<f32> = panes.iter().map(|p| p.min_size.max(0.0)).collect();
                let ratios: Vec<f32> = panes.iter().map(|p| p.ratio.max(0.01)).collect();
                let min_sum: f32 = mins.iter().sum();

                if min_sum >= main_avail && min_sum > 1e-4 {
                    let scale = main_avail / min_sum;
                    for i in 0..n {
                        sizes[i] = mins[i] * scale;
                    }
                } else {
                    let mut locked = vec![false; n];
                    for _ in 0..=n {
                        let locked_sum: f32 = (0..n).filter(|&i| locked[i]).map(|i| sizes[i]).sum();
                        let rem_space = (main_avail - locked_sum).max(0.0);
                        let rem_ratio: f32 = (0..n).filter(|&i| !locked[i]).map(|i| ratios[i]).sum();
                        if rem_ratio <= 1e-6 {
                            break;
                        }
                        let mut any_clamped = false;
                        for i in 0..n {
                            if !locked[i] {
                                let candidate = rem_space * (ratios[i] / rem_ratio);
                                if candidate < mins[i] {
                                    sizes[i] = mins[i];
                                    locked[i] = true;
                                    any_clamped = true;
                                }
                            }
                        }
                        if !any_clamped {
                            for i in 0..n {
                                if !locked[i] {
                                    sizes[i] = rem_space * (ratios[i] / rem_ratio);
                                }
                            }
                            break;
                        }
                    }
                }
            }

            let mut cursor = if horizontal { content.x } else { content.y };
            let mut arranged = Vec::with_capacity(n);
            for (idx, pane) in panes.iter().enumerate() {
                let sz = sizes.get(idx).copied().unwrap_or(0.0).max(0.0);
                let pane_rect = if horizontal {
                    Rect::new(cursor, content.y, sz, content.height)
                } else {
                    Rect::new(content.x, cursor, content.width, sz)
                };
                arranged.push(arrange_node(&pane.node, pane_rect, style, fonts, memo));
                cursor += sz + div_w;
            }

            LayoutNode {
                id: id.clone(),
                kind: "dock_split".to_owned(),
                rect: snapped,
                content_rect: content,
                semantic_id,
                data_binding,
                children: arranged,
            }
        }
        leaf => LayoutNode {
            id: leaf.id().to_owned(),
            kind: node_kind_name(leaf).to_owned(),
            rect: snapped,
            content_rect: snapped,
            semantic_id,
            data_binding,
            children: Vec::new(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn arrange_linear(
    children: &[UINode],
    content: Rect,
    horizontal: bool,
    gap: f32,
    align: Align,
    justify: Justify,
    style: &StyleDNA,
    fonts: &FontEngine,
    memo: &mut HashMap<usize, (f32, f32)>,
) -> Vec<LayoutNode> {
    if children.is_empty() {
        return Vec::new();
    }
    let main_avail = if horizontal {
        content.width
    } else {
        content.height
    };
    let cross_avail = if horizontal {
        content.height
    } else {
        content.width
    };
    let total_gap = gap * (children.len().saturating_sub(1) as f32);
    let usable_main = (main_avail - total_gap).max(0.0);

    let mut measured = Vec::with_capacity(children.len());
    let mut main_mins = Vec::with_capacity(children.len());
    let mut base_nonfill = Vec::with_capacity(children.len());
    let mut is_fill = Vec::with_capacity(children.len());
    let mut fixed_main_sum = 0.0_f32;
    let mut fixed_min_sum = 0.0_f32;
    let mut fill_min_sum = 0.0_f32;
    let mut fill_weight_sum = 0.0_f32;

    for ch in children {
        let (mw, mh) = measure_node(ch, style, fonts, memo);
        let lp = ch.layout_props();
        let main_spec = if horizontal { lp.width } else { lp.height };
        let main_min = (if horizontal { lp.min_width } else { lp.min_height }).max(0.0);
        main_mins.push(main_min);
        match main_spec {
            SizeSpec::Fill => {
                fill_weight_sum += lp.weight.max(0.01);
                fill_min_sum += main_min;
                base_nonfill.push(0.0);
                is_fill.push(true);
            }
            SizeSpec::Fixed(v) => {
                let sz = v.max(main_min);
                fixed_main_sum += sz;
                fixed_min_sum += main_min;
                base_nonfill.push(sz);
                is_fill.push(false);
            }
            SizeSpec::Auto => {
                let sz = (if horizontal { mw } else { mh }).max(main_min);
                fixed_main_sum += sz;
                fixed_min_sum += main_min;
                base_nonfill.push(sz);
                is_fill.push(false);
            }
        }
        measured.push((mw, mh));
    }

    let n = children.len();
    let mut child_main_sizes = vec![0.0_f32; n];

    if fixed_main_sum + fill_min_sum <= usable_main {
        // Non-overflow path: non-fill siblings keep exact desired sizes; Fill siblings share
        // remaining space with iterative min_width/min_height locking.
        for i in 0..n {
            if !is_fill[i] {
                child_main_sizes[i] = base_nonfill[i];
            }
        }
        if fill_weight_sum > 0.0 {
            let fill_budget = (usable_main - fixed_main_sum).max(0.0);
            let mut locked = vec![false; n];
            for _ in 0..=n {
                let locked_sum: f32 = (0..n)
                    .filter(|&i| is_fill[i] && locked[i])
                    .map(|i| child_main_sizes[i])
                    .sum();
                let rem_space = (fill_budget - locked_sum).max(0.0);
                let rem_weight: f32 = (0..n)
                    .filter(|&i| is_fill[i] && !locked[i])
                    .map(|i| children[i].layout_props().weight.max(0.01))
                    .sum();
                if rem_weight <= 1e-6 {
                    break;
                }
                let mut any_clamped = false;
                for i in 0..n {
                    if is_fill[i] && !locked[i] {
                        let w_i = children[i].layout_props().weight.max(0.01);
                        let candidate = rem_space * (w_i / rem_weight);
                        if candidate < main_mins[i] {
                            child_main_sizes[i] = main_mins[i];
                            locked[i] = true;
                            any_clamped = true;
                        }
                    }
                }
                if !any_clamped {
                    for i in 0..n {
                        if is_fill[i] && !locked[i] {
                            let w_i = children[i].layout_props().weight.max(0.01);
                            child_main_sizes[i] = rem_space * (w_i / rem_weight);
                        }
                    }
                    break;
                }
            }
        }
    } else {
        // Overflow path: shrink non-fill siblings proportionally down toward their `min_width`/`min_height`
        // even when a `Fill` sibling is present, preventing overflow while honoring minimum bounds.
        for i in 0..n {
            if is_fill[i] {
                child_main_sizes[i] = main_mins[i];
            }
        }
        let avail_for_fixed = (usable_main - fill_min_sum).max(0.0);
        if fixed_min_sum <= avail_for_fixed {
            let slack_avail = (avail_for_fixed - fixed_min_sum).max(0.0);
            let excess_sum: f32 = (0..n)
                .filter(|&i| !is_fill[i])
                .map(|i| (base_nonfill[i] - main_mins[i]).max(0.0))
                .sum();
            let shrink = if excess_sum > 1e-4 {
                (slack_avail / excess_sum).clamp(0.0, 1.0)
            } else {
                0.0
            };
            for i in 0..n {
                if !is_fill[i] {
                    let excess = (base_nonfill[i] - main_mins[i]).max(0.0);
                    child_main_sizes[i] = main_mins[i] + excess * shrink;
                }
            }
        } else {
            // Even the declared minimums exceed `avail_for_fixed`: honor every child's declared min floor.
            for i in 0..n {
                if !is_fill[i] {
                    child_main_sizes[i] = main_mins[i];
                }
            }
        }
    }

    let used_main: f32 = child_main_sizes.iter().sum::<f32>() + total_gap;
    let free_main = (main_avail - used_main).max(0.0);

    let (start_offset, extra_gap) = match justify {
        Justify::Start => (0.0, 0.0),
        Justify::Center => (free_main * 0.5, 0.0),
        Justify::End => (free_main, 0.0),
        Justify::SpaceBetween => {
            if children.len() > 1 {
                (0.0, free_main / (children.len() - 1) as f32)
            } else {
                (0.0, 0.0)
            }
        }
    };

    let mut cursor = (if horizontal { content.x } else { content.y }) + start_offset;
    let mut out = Vec::with_capacity(children.len());

    for (idx, ch) in children.iter().enumerate() {
        let (mw, mh) = measured[idx];
        let lp = ch.layout_props();
        let main_sz = child_main_sizes[idx];
        let cross_spec = if horizontal { lp.height } else { lp.width };
        let cross_intrinsic = if horizontal { mh } else { mw };
        let cross_min = (if horizontal { lp.min_height } else { lp.min_width }).max(0.0);
        let cross_sz = match cross_spec {
            SizeSpec::Fill => cross_avail.max(cross_min),
            SizeSpec::Fixed(v) => v.max(cross_min).min(cross_avail.max(cross_min)),
            SizeSpec::Auto => {
                if align == Align::Stretch {
                    cross_avail.max(cross_min)
                } else {
                    cross_intrinsic.max(cross_min).min(cross_avail.max(cross_min))
                }
            }
        };

        let child_rect = if horizontal {
            let cy = align_offset(content.y, content.height, cross_sz, align);
            Rect::new(cursor, cy, main_sz, cross_sz)
        } else {
            let cx = align_offset(content.x, content.width, cross_sz, align);
            Rect::new(cx, cursor, cross_sz, main_sz)
        };

        out.push(arrange_node(ch, child_rect, style, fonts, memo));
        cursor += main_sz + gap + extra_gap;
    }

    out
}

#[inline]
fn align_offset(origin: f32, avail: f32, size: f32, align: Align) -> f32 {
    match align {
        Align::Start | Align::Stretch => origin,
        Align::Center => origin + (avail - size) * 0.5,
        Align::End => origin + (avail - size),
    }
}

fn node_kind_name(node: &UINode) -> &'static str {
    match node {
        UINode::Column { .. } => "column",
        UINode::Row { .. } => "row",
        UINode::Stack { .. } => "stack",
        UINode::Grid { .. } => "grid",
        UINode::Panel { .. } => "panel",
        UINode::Button { .. } => "button",
        UINode::ProgressBar { .. } => "progress_bar",
        UINode::IconSlot { .. } => "icon_slot",
        UINode::TabBar { .. } => "tab_bar",
        UINode::Badge { .. } => "badge",
        UINode::Divider { .. } => "divider",
        UINode::Label { .. } => "label",
        UINode::ToggleSwitch { .. } => "toggle_switch",
        UINode::Slider { .. } => "slider",
        UINode::ListItem { .. } => "list_item",
        UINode::HeroStage { .. } => "hero_stage",
        UINode::AnchorOverlay { .. } => "anchor_overlay",
        UINode::DockSplit { .. } => "dock_split",
        UINode::RichText { .. } => "rich_text",
        UINode::TimelineTrack { .. } => "timeline_track",
        UINode::MiniRadar { .. } => "mini_radar",
        UINode::HeroStat { .. } => "hero_stat",
        UINode::EqCurve { .. } => "eq_curve",
    }
}

/// Resolve frame inset padding for a `Panel` according to its visual elevation tier.
pub fn panel_frame_pad(panel_style: PanelStyle, style: &StyleDNA) -> f32 {
    match panel_style {
        PanelStyle::Elevated => match style.geometry.stroke_grammar {
            StrokeGrammar::None => 0.0,
            StrokeGrammar::Hairline => 1.5,
            _ => (style.geometry.ink_outline_width
                + style.geometry.outer_border_width
                + style.geometry.inner_inset
                + 4.0)
                .max(8.0),
        },
        PanelStyle::Recessed => match style.geometry.stroke_grammar {
            StrokeGrammar::None => 0.0,
            StrokeGrammar::Hairline => 1.5,
            _ => {
                let border = style.geometry.outer_border_width
                    * style.hierarchy.subpanel_border_scale.clamp(0.15, 1.0);
                let ink = style.geometry.ink_outline_width
                    * style.hierarchy.subpanel_ink_scale.clamp(0.0, 1.0);
                (border + ink + 4.0).max(5.0)
            }
        },
        PanelStyle::SectionCard => match style.geometry.stroke_grammar {
            StrokeGrammar::None => 0.0,
            StrokeGrammar::Hairline => 2.0,
            _ => 5.0,
        },
        PanelStyle::HeroBanner => 6.0,
        PanelStyle::Frameless => 0.0,
        PanelStyle::Hairline => 1.0,
        PanelStyle::FloatingPill => {
            if style.has_ink_outline() {
                (style.effective_ink_outline_width() + 3.0).clamp(4.0, 9.0)
            } else {
                3.0
            }
        }
        PanelStyle::SpeechBubble => {
            if style.has_ink_outline() {
                (style.effective_ink_outline_width() + 5.0).clamp(5.0, 11.0)
            } else {
                5.0
            }
        }
        PanelStyle::ToolbarStrip => 1.0,
    }
}

/// Resolve effective flat surface color for a `Panel` tier over `parent_bg`.
pub fn panel_surface_color(panel_style: PanelStyle, parent_bg: Color, style: &StyleDNA) -> Color {
    match panel_style {
        PanelStyle::Elevated => style.palette.bg_primary.over(parent_bg),
        PanelStyle::Recessed => style.palette.bg_secondary.over(parent_bg),
        PanelStyle::SectionCard => {
            if style.is_light_theme() {
                // Soft luminous paper/cream card (like `110905.png` / `110514.png`), never muddy
                style.palette.bg_primary.brighten(0.045).over(parent_bg)
            } else {
                style
                    .palette
                    .bg_secondary
                    .lerp(style.palette.bg_primary, 0.55)
                    .over(parent_bg)
            }
        }
        PanelStyle::HeroBanner => {
            if style.is_light_theme() {
                style
                    .palette
                    .bg_primary
                    .lerp(style.palette.accent_glow, 0.16)
                    .over(parent_bg)
            } else {
                style
                    .palette
                    .bg_secondary
                    .lerp(style.palette.surface_elevated, 0.36)
                    .over(parent_bg)
            }
        }
        PanelStyle::Frameless => parent_bg,
        PanelStyle::Hairline => style.palette.bg_secondary.over(parent_bg),
        PanelStyle::FloatingPill => style.palette.bg_primary.over(parent_bg),
        PanelStyle::SpeechBubble => style.palette.bg_primary.over(parent_bg),
        PanelStyle::ToolbarStrip => style.palette.bg_secondary.over(parent_bg),
    }
}

fn collect_overlap_warnings(node: &LayoutNode, epsilon: f32) -> Vec<String> {
    let mut warnings = Vec::new();
    if matches!(
        node.kind.as_str(),
        "column" | "row" | "grid" | "panel" | "dock_split"
    ) {
        for i in 0..node.children.len() {
            for j in (i + 1)..node.children.len() {
                let a = &node.children[i];
                let b = &node.children[j];
                if a.rect.overlaps(b.rect, epsilon) {
                    warnings.push(format!(
                        "sibling overlap in `{}` between `{}` and `{}`",
                        node.id, a.id, b.id
                    ));
                }
            }
        }
    }
    for ch in &node.children {
        warnings.extend(collect_overlap_warnings(ch, epsilon));
    }
    warnings
}

/// Evaluate WCAG 2.1 readability contrast across every text-bearing element in `spec`.
///
/// Thresholds:
/// - Normal text (`Body`, `Caption`, buttons, tabs, badges, progress labels): `>= 4.5:1`
/// - Large titles (`Title`, `Subtitle`, Panel header titles): `>= 3.0:1`
pub fn evaluate_contrast(spec: &UISpec, style: &StyleDNA) -> ContrastReport {
    let mut checks = Vec::new();
    let root_bg = spec
        .backdrop_color
        .unwrap_or(style.palette.bg_primary)
        .with_alpha(255);
    collect_contrast_checks(&spec.root, root_bg, style, &mut checks);

    let mut min_ratio = 21.0_f32;
    let mut warnings = Vec::new();
    for chk in &checks {
        let eff_ratio = chk.stroke_contrast_ratio.unwrap_or(chk.ratio);
        if eff_ratio < min_ratio {
            min_ratio = eff_ratio;
        }
        if !chk.passed {
            warnings.push(format!(
                "WCAG contrast warning on `{}` ({}): {:.2}:1 < {:.1}:1 (fg={}, bg={})",
                chk.node_id,
                chk.role,
                eff_ratio,
                chk.required_ratio,
                chk.fg.to_hex(),
                chk.bg.to_hex()
            ));
        }
    }
    if checks.is_empty() {
        min_ratio = 21.0;
    }
    let all_passed = warnings.is_empty();
    ContrastReport {
        checks,
        min_ratio,
        all_passed,
        warnings,
    }
}

fn collect_contrast_checks(
    node: &UINode,
    parent_bg: Color,
    style: &StyleDNA,
    out: &mut Vec<ContrastCheck>,
) {
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. } => {
            for ch in children {
                collect_contrast_checks(ch, parent_bg, style, out);
            }
        }
        UINode::Panel {
            id,
            title,
            panel_style,
            skin,
            children,
            ..
        } => {
            let panel_surface = skin
                .as_ref()
                .and_then(|s| s.bg_override)
                .map_or_else(
                    || panel_surface_color(*panel_style, parent_bg, style),
                    |c| c.over(parent_bg),
                );
            if let Some(title_text) = title {
                if style.uses_color_policy_v2() {
                    let res = effective_title_style_v2(panel_surface, style);
                    push_check_v2(id, title_text, "panel_title", &res, 3.0, out);
                } else {
                    let (header_bg, fg) = effective_title_colors(panel_surface, style);
                    push_check(id, title_text, "panel_title", fg, header_bg, 3.0, out);
                }
            }
            for ch in children {
                collect_contrast_checks(ch, panel_surface, style, out);
            }
        }
        UINode::Button {
            id,
            label,
            variant,
            state,
            widget_state,
            surface_edge,
            skin,
            visible_label,
            ..
        } => {
            if *visible_label == Some(false) || label.trim().is_empty() {
                return;
            }
            let eff_legacy = widget_state.map_or(*state, |ws| ws.to_legacy());
            // Disabled / Cooldown controls are exempt from strict 4.5:1 per WCAG 2.1 SC 1.4.3,
            // though we still report them with a generous 2.2:1 legibility floor.
            let req = if eff_legacy == InteractionState::Disabled {
                2.2
            } else {
                4.5
            };
            if let Some(sk) = skin.as_ref().filter(|s| s.has_custom_skin()) {
                let bg = sk.bg_override.map_or_else(
                    || effective_button_colors(*variant, eff_legacy, parent_bg, style).0,
                    |c| c.over(parent_bg),
                );
                let fg = skinned_button_text_color(*variant, eff_legacy, sk, parent_bg, style);
                push_check(id, label, "button", fg, bg, req, out);
            } else if style.uses_color_policy_v2() && surface_edge.is_none() {
                let res =
                    crate::color_intel::resolve_button_style_v2(*variant, eff_legacy, parent_bg, style);
                push_check_v2(id, label, "button", &res, req, out);
            } else {
                let (base_bg, base_fg) = effective_button_colors(*variant, eff_legacy, parent_bg, style);
                let (bg, fg) = if let Some(edge) = surface_edge
                    && let Some([_, bot]) = edge.fill_gradient
                {
                    let fg_eff = if contrast_ratio(base_fg, bot) >= 4.5 {
                        base_fg
                    } else {
                        best_text_on(bot, style)
                    };
                    (bot, fg_eff)
                } else {
                    (base_bg, base_fg)
                };
                push_check(id, label, "button", fg, bg, req, out);
            }
        }
        UINode::ProgressBar {
            id,
            label,
            fill_style,
            ..
        } => {
            if let Some(text) = label {
                let fill = progress_fill_color(*fill_style, style);
                let trough = progress_trough_color(parent_bg, style);
                if style.uses_color_policy_v2() {
                    let res = effective_progress_style_v2(fill, trough, style);
                    push_check_v2(id, text, "progress_label", &res, 4.5, out);
                } else {
                    let fg = effective_progress_text_color(fill, trough, style);
                    // Check against both trough and filled region, reporting the tighter ratio.
                    let r_trough = contrast_ratio(fg, trough);
                    let r_fill = contrast_ratio(fg, fill);
                    let worst_bg = if r_fill < r_trough { fill } else { trough };
                    push_check(id, text, "progress_label", fg, worst_bg, 4.5, out);
                }
            }
        }
        UINode::IconSlot {
            id,
            badge,
            label,
            frame_style,
            contour,
            surface_edge,
            ..
        } => {
            if let Some(b) = badge {
                let (badge_bg, badge_fg) = effective_slot_badge_colors(parent_bg, style);
                push_check(id, b, "slot_badge", badge_fg, badge_bg, 4.5, out);
            }
            if let Some(lbl) = label {
                let use_card_bg = contour.is_some()
                    || surface_edge.is_some()
                    || *frame_style == SlotFrameStyle::ArchTab;
                let (lbl_fg, lbl_bg) = if use_card_bg {
                    let card_bg = surface_edge
                        .as_ref()
                        .and_then(|e| e.fill_gradient.map(|g| g[1]))
                        .unwrap_or_else(|| {
                            if *frame_style == SlotFrameStyle::ArchTab || style.is_light_theme() {
                                Color::rgb(0xF5, 0xDF, 0xC0)
                            } else {
                                style.palette.bg_secondary.darken(0.18)
                            }
                        });
                    let fg = if contrast_ratio(style.palette.text_primary, card_bg) >= 4.5 {
                        style.palette.text_primary
                    } else {
                        best_text_on(card_bg, style)
                    };
                    (fg, card_bg)
                } else {
                    (style.palette.text_secondary, parent_bg)
                };
                push_check(id, lbl, "slot_label", lbl_fg, lbl_bg, 4.5, out);
            }
        }
        UINode::TabBar {
            id,
            tabs,
            active_index,
            ..
        } => {
            for (idx, t) in tabs.iter().enumerate() {
                let active = idx == *active_index;
                if style.uses_color_policy_v2() {
                    let res = effective_tab_style_v2(active, parent_bg, style);
                    push_check_v2(
                        &format!("{id}[{idx}]"),
                        t,
                        if active { "tab_active" } else { "tab_inactive" },
                        &res,
                        4.5,
                        out,
                    );
                } else {
                    let (bg, fg) = effective_tab_colors(active, parent_bg, style);
                    push_check(
                        &format!("{id}[{idx}]"),
                        t,
                        if active { "tab_active" } else { "tab_inactive" },
                        fg,
                        bg,
                        4.5,
                        out,
                    );
                }
            }
        }
        UINode::Badge {
            id, text, accent, ..
        } => {
            if style.uses_color_policy_v2() {
                let res = effective_badge_style_v2(*accent, parent_bg, style);
                push_check_v2(id, text, "badge", &res, 4.5, out);
            } else {
                let (bg, _border, fg) = effective_badge_colors(*accent, parent_bg, style);
                push_check(id, text, "badge", fg, bg, 4.5, out);
            }
        }
        UINode::Label {
            id,
            text,
            role,
            color_override,
            ..
        } => {
            let fg = color_override.unwrap_or_else(|| match role {
                LabelRole::Title | LabelRole::Subtitle => style.palette.text_primary,
                LabelRole::Body => style.palette.text_primary,
                LabelRole::Caption => style.palette.text_secondary,
            });
            let req = match role {
                LabelRole::Title | LabelRole::Subtitle => 3.0,
                LabelRole::Body | LabelRole::Caption => 4.5,
            };
            push_check(id, text, &format!("label_{role:?}").to_lowercase(), fg, parent_bg, req, out);
        }
        UINode::Divider { id, title, .. } => {
            if let Some(t) = title {
                let (bg, _border, fg) = effective_divider_pill_colors(parent_bg, style);
                push_check(id, t, "divider_title", fg, bg, 4.5, out);
            }
        }
        UINode::ToggleSwitch {
            id,
            label,
            description,
            ..
        } => {
            push_check(
                id,
                label,
                "toggle_label",
                style.palette.text_primary,
                parent_bg,
                4.5,
                out,
            );
            if let Some(desc) = description {
                push_check(
                    id,
                    desc,
                    "toggle_desc",
                    style.palette.text_secondary,
                    parent_bg,
                    4.5,
                    out,
                );
            }
        }
        UINode::Slider {
            id,
            label,
            value_text,
            ..
        } => {
            push_check(
                id,
                label,
                "slider_label",
                style.palette.text_primary,
                parent_bg,
                4.5,
                out,
            );
            if let Some(vt) = value_text {
                let (pill_bg, _border, pill_fg) = effective_badge_colors(None, parent_bg, style);
                push_check(id, vt, "slider_value", pill_fg, pill_bg, 4.5, out);
            }
        }
        UINode::ListItem {
            id,
            title,
            subtitle,
            badge_text,
            action_label,
            selected,
            accent,
            pill_style,
            ..
        } => {
            let pill_cream_bg = Color::rgb(0xFA, 0xE5, 0xC6);
            let row_bg = if *pill_style {
                pill_cream_bg
            } else {
                effective_list_item_bg(*selected, parent_bg, style)
            };
            let (title_fg, sub_fg) = if *pill_style {
                let p = if contrast_ratio(style.palette.text_primary, pill_cream_bg) >= 4.5 {
                    style.palette.text_primary
                } else {
                    Color::rgb(0x4A, 0x25, 0x11)
                };
                let s = if contrast_ratio(style.palette.text_secondary, pill_cream_bg) >= 4.5 {
                    style.palette.text_secondary
                } else {
                    Color::rgb(0x6E, 0x43, 0x22)
                };
                (p, s)
            } else {
                (style.palette.text_primary, style.palette.text_secondary)
            };
            push_check(id, title, "list_title", title_fg, row_bg, 4.5, out);
            if let Some(sub) = subtitle {
                push_check(id, sub, "list_subtitle", sub_fg, row_bg, 4.5, out);
            }
            if let Some(b) = badge_text {
                let (bg, _, fg) = effective_badge_colors(*accent, row_bg, style);
                push_check(id, b, "list_badge", fg, bg, 4.5, out);
            }
            if let Some(act) = action_label {
                let (bg, fg) = effective_button_colors(
                    if *selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    InteractionState::Normal,
                    row_bg,
                    style,
                );
                push_check(id, act, "list_action", fg, bg, 4.5, out);
            }
        }
        UINode::HeroStage {
            id,
            title,
            subtitle,
            level_badge,
            power_text,
            ..
        } => {
            let stage_bg = effective_hero_stage_bg(parent_bg, style);
            push_check(
                id,
                title,
                "hero_title",
                style.palette.text_primary,
                stage_bg,
                3.0,
                out,
            );
            if let Some(sub) = subtitle {
                push_check(
                    id,
                    sub,
                    "hero_subtitle",
                    style.palette.text_secondary,
                    stage_bg,
                    4.5,
                    out,
                );
            }
            if let Some(lvl) = level_badge {
                let (bg, _, fg) = effective_badge_colors(Some(style.palette.accent_primary), stage_bg, style);
                push_check(id, lvl, "hero_level", fg, bg, 4.5, out);
            }
            if let Some(pow) = power_text {
                let (bg, fg) = effective_slot_badge_colors(stage_bg, style);
                push_check(id, pow, "hero_power", fg, bg, 4.5, out);
            }
        }
        UINode::AnchorOverlay { items, .. } => {
            for item in items {
                collect_contrast_checks(&item.node, parent_bg, style, out);
            }
        }
        UINode::DockSplit { panes, .. } => {
            for pane in panes {
                collect_contrast_checks(&pane.node, parent_bg, style, out);
            }
        }
        UINode::RichText {
            id, spans, role, ..
        } => {
            let req = match role {
                LabelRole::Title | LabelRole::Subtitle => 3.0,
                LabelRole::Body | LabelRole::Caption => 4.5,
            };
            for (idx, span) in spans.iter().enumerate() {
                if span.text.trim().is_empty() {
                    continue;
                }
                if let Some(kbg) = span.keycap_bg {
                    let bg = kbg.over(parent_bg);
                    let fg = span.color.unwrap_or_else(|| best_text_on(bg, style));
                    push_check(
                        &format!("{id}[{idx}]"),
                        &span.text,
                        "richtext_keycap",
                        fg,
                        bg,
                        req,
                        out,
                    );
                } else {
                    let fg = span.color.unwrap_or(match role {
                        LabelRole::Caption => style.palette.text_secondary,
                        _ => style.palette.text_primary,
                    });
                    push_check(
                        &format!("{id}[{idx}]"),
                        &span.text,
                        "richtext_span",
                        fg,
                        parent_bg,
                        req,
                        out,
                    );
                }
            }
        }
        UINode::TimelineTrack {
            id,
            name,
            accent,
            clips,
            ..
        } => {
            let header_bg = effective_timeline_header_bg(parent_bg, style);
            let name_fg = best_text_on(header_bg, style);
            if !name.trim().is_empty() {
                push_check(id, name, "timeline_track_name", name_fg, header_bg, 4.5, out);
            }
            let lane_bg = effective_timeline_lane_bg(parent_bg, style);
            for (idx, clip) in clips.iter().enumerate() {
                if clip.label.trim().is_empty() {
                    continue;
                }
                let (clip_bg, _border, clip_fg) =
                    effective_timeline_clip_colors(clip.color, *accent, lane_bg, style);
                push_check(
                    &format!("{id}.clip[{idx}]"),
                    &clip.label,
                    "timeline_clip_label",
                    clip_fg,
                    clip_bg,
                    4.5,
                    out,
                );
            }
        }
        UINode::MiniRadar {
            id,
            zone_label,
            ping_text,
            accent,
            ..
        } => {
            let (footer_bg, zone_fg, ping_fg) = effective_mini_radar_footer_colors(*accent, style);
            if !zone_label.trim().is_empty() {
                push_check(id, zone_label, "radar_zone", zone_fg, footer_bg, 4.5, out);
            }
            if let Some(ping) = ping_text
                && !ping.trim().is_empty()
            {
                push_check(id, ping, "radar_ping", ping_fg, footer_bg, 4.5, out);
            }
        }
        UINode::HeroStat {
            id,
            value_text,
            unit_text,
            caption,
            ..
        } => {
            let (val_fg, sec_fg) = effective_hero_stat_colors(parent_bg, style);
            if !value_text.trim().is_empty() {
                push_check(id, value_text, "hero_stat_value", val_fg, parent_bg, 3.0, out);
            }
            if let Some(unit) = unit_text
                && !unit.trim().is_empty()
            {
                push_check(id, unit, "hero_stat_unit", sec_fg, parent_bg, 4.5, out);
            }
            if let Some(cap) = caption
                && !cap.trim().is_empty()
            {
                push_check(id, cap, "hero_stat_caption", sec_fg, parent_bg, 4.5, out);
            }
        }
        UINode::EqCurve {
            id, title, accent, ..
        } => {
            let (card_bg, title_fg, _axis_fg, _curve_accent) =
                effective_eq_curve_colors(*accent, style);
            if let Some(t) = title
                && !t.trim().is_empty()
            {
                push_check(id, t, "eq_curve_title", title_fg, card_bg, 4.5, out);
            }
        }
    }
}

fn push_check(
    node_id: &str,
    text: &str,
    role: &str,
    fg: Color,
    bg: Color,
    required_ratio: f32,
    out: &mut Vec<ContrastCheck>,
) {
    let ratio = contrast_ratio(fg, bg);
    out.push(ContrastCheck {
        node_id: node_id.to_owned(),
        text: text.to_owned(),
        role: role.to_owned(),
        fg,
        bg,
        ratio,
        required_ratio,
        passed: ratio >= required_ratio,
        stroke_color: None,
        stroke_contrast_ratio: None,
        policy_branch: None,
    });
}

fn push_check_v2(
    node_id: &str,
    text: &str,
    role: &str,
    res: &crate::color_intel::ResolvedControlStyle,
    required_ratio: f32,
    out: &mut Vec<ContrastCheck>,
) {
    let ratio = contrast_ratio(res.text_fg, res.fill_mid);
    let stroke_cr = res.text_stroke.map(|sc| contrast_ratio(res.text_fg, sc));
    let passed = ratio >= required_ratio
        || stroke_cr.is_some_and(|sc_r| sc_r >= 4.5 && res.text_stroke_px >= 2.0);
    out.push(ContrastCheck {
        node_id: node_id.to_owned(),
        text: text.to_owned(),
        role: role.to_owned(),
        fg: res.text_fg,
        bg: res.fill_mid,
        ratio,
        required_ratio,
        passed,
        stroke_color: res.text_stroke,
        stroke_contrast_ratio: stroke_cr,
        policy_branch: Some(res.policy_branch.clone()),
    });
}

/// Label colour of a CraftSVG-skinned button: the most legible ink on the skin's declared fill
/// (`bg_override`), else the variant's own label colour.
pub fn skinned_button_text_color(
    variant: ButtonVariant,
    state: InteractionState,
    skin: &crate::node_skin::NodeSkin,
    parent_bg: Color,
    style: &StyleDNA,
) -> Color {
    skin.bg_override.map_or_else(
        || effective_button_colors(variant, state, parent_bg, style).1,
        |bg| best_text_on(bg.over(parent_bg), style),
    )
}

/// Choose highest-contrast legible text color on a colored fill (for buttons, badges, bars, plaques).
pub fn best_text_on(bg: Color, style: &StyleDNA) -> Color {
    let primary = style.palette.text_primary.with_alpha(255);
    let pure_light = if style.is_light_theme() || style.has_ink_outline() {
        Color::rgb(255, 253, 245) // Warm ivory silk for ink-wash / light themes
    } else {
        Color::rgb(248, 250, 255)
    };
    let dark = if style.is_light_theme() || style.has_ink_outline() {
        Color::rgb(43, 35, 27) // Warm brush-ink dark sepia
    } else {
        Color::rgb(12, 16, 24)
    };
    let c_primary = contrast_ratio(primary, bg);
    let c_light = contrast_ratio(pure_light, bg);
    let c_dark = contrast_ratio(dark, bg);

    if c_light >= c_dark {
        if primary.relative_luminance() > 0.45 && c_primary >= 4.5 {
            primary
        } else {
            pure_light
        }
    } else if primary.relative_luminance() < 0.15 && c_primary >= 4.5 {
        primary
    } else {
        dark
    }
}

/// Unified v2 style resolver for a `Panel` title plaque (shared by `layout`, `baker`, and `linter`).
pub fn effective_title_style_v2(
    panel_surface: Color,
    style: &StyleDNA,
) -> crate::color_intel::ResolvedControlStyle {
    effective_title_style_v2_scaled(panel_surface, style, 1.0)
}

/// HiDPI-aware v2 style resolver for a `Panel` title plaque (evaluates logical `title_size / preview_scale`).
pub fn effective_title_style_v2_scaled(
    panel_surface: Color,
    style: &StyleDNA,
    preview_scale: f32,
) -> crate::color_intel::ResolvedControlStyle {
    let ps = preview_scale.clamp(0.25, 3.0);
    let raw = style.palette.surface_elevated.over(panel_surface);
    crate::color_intel::resolve_control_style_v2(
        crate::color_intel::ControlStyleKind::TitlePlaque,
        raw,
        style.typography.title_size / ps,
        true,
        InteractionState::Normal,
        style,
    )
}

/// Unified v2 style resolver for an active or inactive `TabBar` tab.
pub fn effective_tab_style_v2(
    active: bool,
    parent_bg: Color,
    style: &StyleDNA,
) -> crate::color_intel::ResolvedControlStyle {
    effective_tab_style_v2_scaled(active, parent_bg, style, 1.0)
}

/// HiDPI-aware v2 style resolver for an active or inactive `TabBar` tab.
pub fn effective_tab_style_v2_scaled(
    active: bool,
    parent_bg: Color,
    style: &StyleDNA,
    preview_scale: f32,
) -> crate::color_intel::ResolvedControlStyle {
    let ps = preview_scale.clamp(0.25, 3.0);
    let (kind, raw, prefer_white) = if active {
        (
            crate::color_intel::ControlStyleKind::TabActive,
            style.palette.surface_elevated.over(parent_bg),
            true,
        )
    } else {
        (
            crate::color_intel::ControlStyleKind::TabInactive,
            style.palette.bg_secondary.over(parent_bg),
            false,
        )
    };
    crate::color_intel::resolve_control_style_v2(
        kind,
        raw,
        (style.typography.body_size * 0.96) / ps,
        prefer_white,
        InteractionState::Normal,
        style,
    )
}

/// Unified v2 style resolver for a `Badge` (preserves bright pastel/jewel fill with clean dark chromatic ink).
pub fn effective_badge_style_v2(
    accent: Option<Color>,
    parent_bg: Color,
    style: &StyleDNA,
) -> crate::color_intel::ResolvedControlStyle {
    effective_badge_style_v2_scaled(accent, parent_bg, style, 1.0)
}

/// HiDPI-aware v2 style resolver for a `Badge`.
pub fn effective_badge_style_v2_scaled(
    accent: Option<Color>,
    parent_bg: Color,
    style: &StyleDNA,
    preview_scale: f32,
) -> crate::color_intel::ResolvedControlStyle {
    let ps = preview_scale.clamp(0.25, 3.0);
    let raw = accent.unwrap_or(style.palette.surface_elevated).over(parent_bg);
    crate::color_intel::resolve_control_style_v2(
        crate::color_intel::ControlStyleKind::BadgeStatus,
        raw,
        style.typography.label_size / ps,
        false,
        InteractionState::Normal,
        style,
    )
}

/// Unified v2 style resolver for `ProgressBar` overlay text across both filled and unfilled regions.
///
/// - When both fill and trough share bright luminance (e.g. sunlit green bar on warm sand trough),
///   resolves to clean unstroked dark chromatic ink (`v2_progress_clean_dark`, Hybrid V1).
/// - When both share dark luminance, resolves to clean unstroked warm white (`v2_progress_clean_white`).
/// - Only when fill and trough span opposite luminance polarities (or midtone vermilion where no
///   unstroked ink clears 4.5:1 across both halves) does it apply a calibrated chromatic stroke.
pub fn effective_progress_style_v2(
    fill: Color,
    trough: Color,
    style: &StyleDNA,
) -> crate::color_intel::ResolvedControlStyle {
    effective_progress_style_v2_scaled(fill, trough, style, 1.0)
}

/// HiDPI-aware v2 style resolver for `ProgressBar` overlay text.
pub fn effective_progress_style_v2_scaled(
    fill: Color,
    trough: Color,
    style: &StyleDNA,
    preview_scale: f32,
) -> crate::color_intel::ResolvedControlStyle {
    let ps = preview_scale.clamp(0.25, 3.0);
    let dark_ink = crate::color_intel::theme_chromatic_dark_ink(fill, style);
    let light_ink = Color::rgb(255, 253, 246);
    let dark_fill = contrast_ratio(dark_ink, fill);
    let dark_trough = contrast_ratio(dark_ink, trough);
    let dark_worst = dark_fill.min(dark_trough);

    let light_fill = contrast_ratio(light_ink, fill);
    let light_trough = contrast_ratio(light_ink, trough);
    let light_worst = light_fill.min(light_trough);

    let worst_bg_dark = if dark_fill < dark_trough { fill } else { trough };
    let worst_bg_light = if light_fill < light_trough { fill } else { trough };
    let (thick_lip, lip_trace) = crate::color_intel::shade_oklch(
        fill,
        -0.18,
        style.effective_shadow_material(),
        0.35,
    );

    if dark_worst >= 4.5 && dark_worst >= light_worst {
        crate::color_intel::ResolvedControlStyle {
            kind: crate::color_intel::ControlStyleKind::ProgressBar,
            fill_top: fill,
            fill_mid: worst_bg_dark,
            fill_bot: trough,
            thick_lip,
            border: thick_lip,
            text_fg: dark_ink,
            text_stroke: None,
            text_stroke_px: 0.0,
            text_shadow_dy: 0.0,
            fallback_dark_ink: dark_ink,
            solid_wcag_med: (dark_fill + dark_trough) * 0.5,
            solid_wcag_worst: dark_worst,
            apca_lc_med: crate::color_intel::apca_lc(dark_ink, worst_bg_dark),
            policy_branch: "v2_progress_clean_dark".to_owned(),
            lip_trace,
        }
    } else if light_worst >= 4.5 {
        crate::color_intel::ResolvedControlStyle {
            kind: crate::color_intel::ControlStyleKind::ProgressBar,
            fill_top: fill,
            fill_mid: worst_bg_light,
            fill_bot: trough,
            thick_lip,
            border: thick_lip,
            text_fg: light_ink,
            text_stroke: None,
            text_stroke_px: 0.0,
            text_shadow_dy: 0.0,
            fallback_dark_ink: dark_ink,
            solid_wcag_med: (light_fill + light_trough) * 0.5,
            solid_wcag_worst: light_worst,
            apca_lc_med: crate::color_intel::apca_lc(light_ink, worst_bg_light),
            policy_branch: "v2_progress_clean_white".to_owned(),
            lip_trace,
        }
    } else {
        // Cross-polarity progress bar (e.g. bright fill over dark trough or midtone crimson):
        // apply crisp calibrated dark-espresso chromatic stroke around white digits so both halves read clearly.
        let stroke_col = Color::rgb(34, 22, 16);
        let sw = ((style.typography.label_size / ps) * 0.14).clamp(2.0, 4.0);
        crate::color_intel::ResolvedControlStyle {
            kind: crate::color_intel::ControlStyleKind::ProgressBar,
            fill_top: fill,
            fill_mid: worst_bg_light,
            fill_bot: trough,
            thick_lip,
            border: thick_lip,
            text_fg: light_ink,
            text_stroke: Some(stroke_col),
            text_stroke_px: sw,
            text_shadow_dy: 1.0,
            fallback_dark_ink: dark_ink,
            solid_wcag_med: (light_fill + light_trough) * 0.5,
            solid_wcag_worst: light_worst,
            apca_lc_med: crate::color_intel::apca_lc(light_ink, worst_bg_light),
            policy_branch: "v2_progress_cross_polarity_stroked".to_owned(),
            lip_trace,
        }
    }
}

/// Resolve `ProgressBar` overlay label ink cleanly across both filled and unfilled regions.
pub fn effective_progress_text_color(fill: Color, trough: Color, style: &StyleDNA) -> Color {
    if !style.uses_color_policy_v2() {
        return best_text_on(trough.lerp(fill, 0.5), style);
    }
    effective_progress_style_v2(fill, trough, style).text_fg
}

/// Resolve effective header plaque `(bg, fg)` for a `Panel` title bar.
pub fn effective_title_colors(panel_surface: Color, style: &StyleDNA) -> (Color, Color) {
    if style.uses_color_policy_v2() {
        let res = effective_title_style_v2(panel_surface, style);
        return (res.fill_mid, res.text_fg);
    }
    let bg = style.palette.surface_elevated.over(panel_surface);
    let fg = if style.is_light_theme() {
        best_text_on(bg, style)
    } else {
        style.palette.text_primary
    };
    (bg, fg)
}

/// Resolve effective `(bg, fg)` for an active or inactive `TabBar` tab.
pub fn effective_tab_colors(active: bool, parent_bg: Color, style: &StyleDNA) -> (Color, Color) {
    if style.uses_color_policy_v2() {
        let res = effective_tab_style_v2(active, parent_bg, style);
        return (res.fill_mid, res.text_fg);
    }
    let bg = if active {
        style.palette.surface_elevated.over(parent_bg)
    } else {
        style.palette.bg_secondary.over(parent_bg)
    };
    let fg = if style.is_light_theme() {
        if active {
            best_text_on(bg, style)
        } else {
            style.palette.text_secondary
        }
    } else if active {
        style.palette.text_primary
    } else {
        style.palette.text_secondary
    };
    (bg, fg)
}

/// Resolve effective `(bg, fg)` for the corner count/rank pill on an `IconSlot`.
pub fn effective_slot_badge_colors(parent_bg: Color, style: &StyleDNA) -> (Color, Color) {
    if style.is_light_theme() {
        let bg = style.effective_ink_outline_color().with_alpha(236);
        let fg = Color::rgb(255, 253, 245);
        (bg, fg)
    } else {
        let bg = style.palette.bg_secondary.darken(0.45).with_alpha(232).over(parent_bg);
        (bg, style.palette.text_primary)
    }
}

/// Resolve effective trough color for `ProgressBar`.
pub fn progress_trough_color(parent_bg: Color, style: &StyleDNA) -> Color {
    if let Some(custom) = style.hierarchy.warm_trough_color {
        return custom.over(parent_bg);
    }
    if style.uses_color_policy_v2() {
        return match style.effective_luminance_key() {
            // Sunlit sand-cream trough keeps cross-color progress labels cleanly legible with dark ink across 0..100%!
            crate::color_intel::LuminanceKey::HighKeySunlit => Color::rgb(232, 214, 184),
            crate::color_intel::LuminanceKey::SplitChiaroscuro => Color::rgb(218, 200, 170),
            crate::color_intel::LuminanceKey::LowKeyLuminous => {
                crate::color_intel::shade_oklch(
                    style.palette.bg_secondary.over(parent_bg),
                    -0.12,
                    style.effective_shadow_material(),
                    -0.25,
                )
                .0
            }
        };
    }
    if style.is_light_theme() {
        // Warm toasted caramel-umber trough (softer & warmer than harsh dark gray, WCAG >= 5.4:1 with ivory text).
        Color::rgb(122, 92, 68)
    } else {
        style.palette.bg_secondary.darken(0.32).over(parent_bg)
    }
}

/// Resolve effective `(bg, border, fg)` for a section divider title pill (`技能介绍 ••••▸`).
pub fn effective_divider_pill_colors(parent_bg: Color, style: &StyleDNA) -> (Color, Color, Color) {
    if style.is_light_theme() {
        let bg = style.palette.bg_secondary.lerp(style.palette.accent_glow, 0.22).over(parent_bg);
        let border = style.palette.frame_inner.with_alpha(190);
        let fg = best_text_on(bg, style);
        (bg, border, fg)
    } else {
        let bg = style.palette.surface_elevated.darken(0.18).over(parent_bg);
        let border = style.palette.frame_inner.with_alpha(180);
        let fg = best_text_on(bg, style);
        (bg, border, fg)
    }
}

/// Resolve effective row background for a `ListItem`.
pub fn effective_list_item_bg(selected: bool, parent_bg: Color, style: &StyleDNA) -> Color {
    if style.is_light_theme() {
        if selected {
            style
                .palette
                .bg_primary
                .lerp(style.palette.accent_glow, 0.26)
                .over(parent_bg)
        } else {
            style
                .palette
                .bg_secondary
                .lerp(style.palette.bg_primary, 0.52)
                .over(parent_bg)
        }
    } else if selected {
        style
            .palette
            .bg_primary
            .lerp(style.palette.surface_elevated, 0.35)
            .darken(0.14)
            .over(parent_bg)
    } else {
        style
            .palette
            .bg_secondary
            .lerp(style.palette.surface_elevated, 0.18)
            .over(parent_bg)
    }
}

/// Resolve effective background tone for a `HeroStage` visual spotlight.
pub fn effective_hero_stage_bg(parent_bg: Color, style: &StyleDNA) -> Color {
    if style.is_light_theme() {
        style
            .palette
            .bg_primary
            .lerp(style.palette.accent_glow, 0.18)
            .over(parent_bg)
    } else {
        style
            .palette
            .bg_secondary
            .lerp(style.palette.surface_elevated, 0.28)
            .over(parent_bg)
    }
}

/// Resolve effective button surface and text colors across variants and states.
pub fn effective_button_colors(
    variant: ButtonVariant,
    state: InteractionState,
    parent_bg: Color,
    style: &StyleDNA,
) -> (Color, Color) {
    if style.uses_color_policy_v2() {
        let res = crate::color_intel::resolve_button_style_v2(variant, state, parent_bg, style);
        return (res.fill_mid, res.text_fg);
    }
    if style.is_light_theme() {
        let base_surface = match variant {
            ButtonVariant::Primary => {
                let raw = style.palette.accent_primary;
                let lum = raw.relative_luminance();
                if lum > 0.34 {
                    raw
                } else if lum > 0.15 {
                    raw.darken(0.24)
                } else {
                    raw
                }
            }
            ButtonVariant::Secondary => style.palette.surface_elevated,
            ButtonVariant::Danger => {
                let d = style.palette.danger;
                if d.relative_luminance() > 0.12 {
                    d.darken(0.14)
                } else {
                    d
                }
            }
            ButtonVariant::Ghost => style.palette.bg_secondary.with_alpha(215).over(parent_bg),
        };
        let surface = match state {
            InteractionState::Normal => base_surface,
            InteractionState::Hover => {
                if base_surface.relative_luminance() > 0.34 {
                    base_surface.brighten(0.08)
                } else {
                    base_surface.brighten(0.07)
                }
            }
            InteractionState::Pressed => base_surface.darken(0.14),
            InteractionState::Disabled => style.palette.bg_secondary.desaturate(0.55).darken(0.10),
        }
        .over(parent_bg);

        let text = if state == InteractionState::Disabled {
            style.palette.text_disabled
        } else {
            best_text_on(surface, style)
        };
        return (surface, text);
    }

    let base_surface = match variant {
        ButtonVariant::Primary => {
            // Avoid the WCAG midtone dead-zone: keep dark jewel fills deep for crisp light ink,
            // or vivid bright fills bright for crisp dark ink.
            let raw = style.palette.accent_primary;
            let lum = raw.relative_luminance();
            if lum > 0.42 {
                // Vivid high-luminance accent (e.g. neon cyan/gold): darken richly for metallic depth
                raw.darken(0.56)
            } else if lum > 0.14 {
                raw.darken(0.42)
            } else {
                raw
            }
        }
        ButtonVariant::Secondary => style.palette.surface_elevated,
        ButtonVariant::Danger => style.palette.danger.darken(0.36),
        ButtonVariant::Ghost => style.palette.bg_secondary.with_alpha(180).over(parent_bg),
    };
    let surface = match state {
        InteractionState::Normal => base_surface,
        InteractionState::Hover => base_surface.brighten(0.11),
        InteractionState::Pressed => base_surface.darken(0.18),
        InteractionState::Disabled => base_surface.desaturate(0.70).darken(0.22),
    }
    .over(parent_bg);

    let text = if state == InteractionState::Disabled {
        style.palette.text_disabled
    } else {
        best_text_on(surface, style)
    };
    (surface, text)
}

/// Resolve rich jewel-enamel badge `(fill_bg, border_color, text_fg)` with guaranteed WCAG >= 4.5:1.
pub fn effective_badge_colors(
    accent: Option<Color>,
    parent_bg: Color,
    style: &StyleDNA,
) -> (Color, Color, Color) {
    if style.uses_color_policy_v2() {
        let res = effective_badge_style_v2(accent, parent_bg, style);
        return (res.fill_mid, res.border, res.text_fg);
    }
    let base = accent.unwrap_or(style.palette.surface_elevated);
    if style.is_light_theme() {
        let lum = base.relative_luminance();
        let fill = if lum > 0.38 {
            base
        } else if lum > 0.14 {
            // Avoid WCAG midtone dead-zone: deepen into rich jewel enamel so ivory text clears >= 5:1.
            base.darken(0.36)
        } else {
            base
        }
        .over(parent_bg);
        let border = if style.has_ink_outline() {
            style.effective_ink_outline_color()
        } else {
            base.darken(0.25)
        };
        let fg = best_text_on(fill, style);
        return (fill, border, fg);
    }

    let fill = if base.relative_luminance() > 0.14 {
        base.darken(0.58)
    } else {
        base.darken(0.32)
    }
    .over(parent_bg);
    let border = base.brighten(0.24);
    let fg = best_text_on(fill, style);
    (fill, border, fg)
}

/// Semantic jewel-toned fill color for `ProgressBar` (rich depth + WCAG >= 4.5:1 legibility).
pub fn progress_fill_color(fill_style: ProgressStyle, style: &StyleDNA) -> Color {
    if style.uses_color_policy_v2() {
        return crate::color_intel::resolve_progress_fill_v2(fill_style, style);
    }
    if style.is_light_theme() {
        return match fill_style {
            ProgressStyle::Health => Color::rgb(184, 58, 46), // Cinnabar Vermilion
            ProgressStyle::Mana => Color::rgb(42, 114, 126),  // Glaze-Tile Turquoise
            ProgressStyle::Energy => Color::rgb(46, 116, 86), // Bamboo Celadon Jade
            ProgressStyle::Xp => Color::rgb(148, 98, 22),     // Imperial Burnished Amber
            ProgressStyle::Accent => {
                let c = style.palette.accent_primary;
                if c.relative_luminance() > 0.15 {
                    c.darken(0.45)
                } else {
                    c
                }
            }
        };
    }
    match fill_style {
        ProgressStyle::Health => Color::rgb(168, 30, 46),
        ProgressStyle::Mana => Color::rgb(28, 84, 166),
        ProgressStyle::Energy => Color::rgb(14, 108, 128),
        ProgressStyle::Xp => Color::rgb(30, 114, 68),
        ProgressStyle::Accent => {
            let c = style.palette.accent_primary;
            if c.relative_luminance() > 0.16 {
                c.darken(0.48)
            } else {
                c
            }
        }
    }
}

/// Resolve studio track header background color for `TimelineTrack`.
pub fn effective_timeline_header_bg(parent_bg: Color, style: &StyleDNA) -> Color {
    if style.is_light_theme() {
        style.palette.bg_secondary.over(parent_bg)
    } else {
        style
            .palette
            .surface_elevated
            .lerp(style.palette.bg_secondary, 0.45)
            .over(parent_bg)
    }
}

/// Resolve recessed timeline lane grid background color for `TimelineTrack`.
pub fn effective_timeline_lane_bg(parent_bg: Color, style: &StyleDNA) -> Color {
    if style.is_light_theme() {
        style.palette.bg_secondary.darken(0.06).over(parent_bg)
    } else {
        style.palette.bg_primary.darken(0.24).over(parent_bg)
    }
}

/// Resolve `(fill_bg, border_col, text_fg)` for a `TimelineTrack` MIDI/audio clip block
/// with guaranteed WCAG >= 4.5:1 legibility.
pub fn effective_timeline_clip_colors(
    clip_color: Option<Color>,
    track_accent: Option<Color>,
    lane_bg: Color,
    style: &StyleDNA,
) -> (Color, Color, Color) {
    let base = clip_color
        .or(track_accent)
        .unwrap_or(style.palette.accent_primary);
    let lum = base.relative_luminance();
    // Avoid WCAG midtone dead-zone so clip label text always achieves >= 4.5:1!
    let fill = if style.is_light_theme() {
        if lum > 0.40 {
            base
        } else if lum > 0.15 {
            base.darken(0.32)
        } else {
            base
        }
    } else if lum > 0.36 {
        base.darken(0.44)
    } else if lum > 0.15 {
        base.darken(0.30)
    } else {
        base
    }
    .over(lane_bg);
    let border = base.brighten(0.22);
    let fg = best_text_on(fill, style);
    (fill, border, fg)
}

/// Resolve `(footer_bg, zone_fg, ping_fg)` for `MiniRadar` footer readout with guaranteed WCAG >= 4.5:1.
pub fn effective_mini_radar_footer_colors(
    accent: Option<Color>,
    _style: &StyleDNA,
) -> (Color, Color, Color) {
    let footer_bg = Color::rgb(9, 13, 21);
    let zone_fg = Color::rgb(236, 244, 255);
    let ping_fg = match accent {
        Some(a) => {
            let lifted = a.brighten(0.18).with_alpha(255);
            if contrast_ratio(lifted, footer_bg) >= 5.0 {
                lifted
            } else {
                Color::rgb(82, 232, 168)
            }
        }
        None => Color::rgb(82, 232, 168),
    };
    (footer_bg, zone_fg, ping_fg)
}

/// Resolve `(value_fg, secondary_fg)` for `HeroStat` over `parent_bg` with WCAG readability.
pub fn effective_hero_stat_colors(parent_bg: Color, style: &StyleDNA) -> (Color, Color) {
    let val_fg = if contrast_ratio(style.palette.text_primary, parent_bg) >= 4.5 {
        style.palette.text_primary
    } else {
        best_text_on(parent_bg, style)
    };
    let sec_fg = if contrast_ratio(style.palette.text_secondary, parent_bg) >= 4.5 {
        style.palette.text_secondary
    } else {
        best_text_on(parent_bg, style)
    };
    (val_fg, sec_fg)
}

/// Resolve `(card_bg, title_fg, axis_fg, curve_accent)` for `EqCurve` pro-audio analyzer card.
pub fn effective_eq_curve_colors(
    accent: Option<Color>,
    style: &StyleDNA,
) -> (Color, Color, Color, Color) {
    let card_bg = Color::rgb(14, 18, 26);
    let title_fg = Color::rgb(226, 236, 248);
    let axis_fg = Color::rgb(154, 170, 194);
    let curve_accent = accent.unwrap_or_else(|| {
        if style.palette.accent_primary.relative_luminance() > 0.14 {
            style.palette.accent_primary
        } else {
            Color::rgb(64, 214, 255)
        }
    });
    (card_bg, title_fg, axis_fg, curve_accent)
}
