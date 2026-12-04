//! Pane 2 (Center): Interactive Live UI Canvas (`实时交互画布`) with wheel zoom, middle/right-drag
//! pan, subtle checkerboard transparency backdrop, direct click-to-select widget hit-testing on the
//! solved `LayoutTree`, glowing gold selection handles, dashed cyan hover preview, and optional
//! live 9-Slice cut guides overlay.

use craft_ui_composer::{
    LayoutTree, Rect as UiRect, StyleDNA, UINode, compute_nine_slice_border,
};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureFilter, TextureHandle, TextureOptions, TextureWrapMode, Vec2, pos2, vec2,
};

use super::ops::{
    PreviewMode, find_nine_slice_target, hit_test_layout, layout_at, node_at, node_display_label,
    node_type_badge,
};

const STUDIO_BG: Color32 = Color32::from_rgb(0x1E, 0x20, 0x24);
const CHECKER_A: Color32 = Color32::from_rgb(0x2B, 0x2E, 0x34);
const CHECKER_B: Color32 = Color32::from_rgb(0x23, 0x26, 0x2B);
const HOVER_CYAN: Color32 = Color32::from_rgb(0x4D, 0xD0, 0xE1);
const SELECT_GOLD: Color32 = Color32::from_rgb(0xFF, 0xB7, 0x4D);
const SLICE_CYAN: Color32 = Color32::from_rgb(0x26, 0xC6, 0xDA);

/// Mutable viewport camera state for the center canvas.
#[derive(Clone, Debug)]
pub struct CanvasCamera {
    pub zoom: f32,
    pub pan: Vec2,
    pub fit_requested: bool,
}

impl Default for CanvasCamera {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Vec2::ZERO,
            fit_requested: true,
        }
    }
}

/// Allocate the 2×2 repeating checkerboard backdrop texture once on the GPU.
pub fn create_checkerboard_texture(ctx: &egui::Context) -> TextureHandle {
    let a = CHECKER_A.to_srgba_unmultiplied();
    let b = CHECKER_B.to_srgba_unmultiplied();
    let raw = [
        a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3],
        b[0], b[1], b[2], b[3], a[0], a[1], a[2], a[3],
    ];
    let img = ColorImage::from_rgba_unmultiplied([2, 2], &raw);
    let opts = TextureOptions {
        magnification: TextureFilter::Nearest,
        minification: TextureFilter::Nearest,
        wrap_mode: TextureWrapMode::Repeat,
        mipmap_mode: None,
    };
    ctx.load_texture("ui_studio_checkerboard_2x2", img, opts)
}

/// Read-only frame inputs for [`show_canvas`].
pub struct CanvasInput<'a> {
    pub root: &'a UINode,
    pub style: &'a StyleDNA,
    pub layout: Option<&'a LayoutTree>,
    pub active_texture: Option<&'a TextureHandle>,
    pub checker_texture: Option<&'a TextureHandle>,
    pub preview_mode: PreviewMode,
    pub selected_path: &'a [usize],
    pub tree_hovered_path: Option<&'a [usize]>,
    pub show_selection_overlay: bool,
    pub show_nine_slice_guides: bool,
    pub last_bake_ms: f32,
    pub is_fast_preview: bool,
    pub is_baking: bool,
    pub last_error: Option<&'a str>,
}

/// Interaction output emitted by [`show_canvas`].
#[derive(Default)]
pub struct CanvasOutput {
    pub clicked_path: Option<Vec<usize>>,
    pub step_to_parent: bool,
    pub hovered_path: Option<Vec<usize>>,
}

/// Render the center interactive Game UI studio canvas.
pub fn show_canvas(
    ui: &mut egui::Ui,
    camera: &mut CanvasCamera,
    input: CanvasInput<'_>,
) -> CanvasOutput {
    let mut output = CanvasOutput::default();
    let viewport = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(viewport, Sense::click_and_drag());
    let painter = ui.painter_at(viewport);

    // Dark neutral studio backdrop
    painter.rect_filled(viewport, CornerRadius::ZERO, STUDIO_BG);

    let Some(tex) = input.active_texture else {
        draw_empty_notice(&painter, viewport, input.preview_mode, input.last_error);
        return output;
    };

    // CRITICAL: Always derive the canvas screen rect from full-scale logical layout dimensions
    // (not the backing texture's pixel size) so 0.5× FastHalf previews stretch smoothly across
    // the exact same screen rect with ZERO size jump, ZERO camera shift, and 100% exact picking.
    let logical_px = match input.preview_mode {
        PreviewMode::StressSheet => tex.size_vec2(),
        PreviewMode::MainCanvas | PreviewMode::Playtest | PreviewMode::SingleLayer(_) => {
            if let Some(layout) = input.layout {
                vec2(layout.canvas_width as f32, layout.canvas_height as f32)
            } else {
                tex.size_vec2()
            }
        }
    };
    if logical_px.x < 1.0 || logical_px.y < 1.0 {
        return output;
    }

    if camera.fit_requested {
        fit_camera(camera, viewport, logical_px);
    }

    handle_pan_and_zoom(ui, &response, viewport, camera);

    let img_rect = image_screen_rect(viewport, logical_px, camera);
    draw_checkerboard(&painter, img_rect, input.checker_texture);

    // Subtle canvas border frame
    painter.rect_stroke(
        img_rect.expand(1.0),
        CornerRadius::same(2),
        Stroke::new(1.0, Color32::from_rgb(0x38, 0x3D, 0x47)),
        StrokeKind::Outside,
    );

    // Draw baked UI / layer / stress sheet texture (stretched seamlessly to logical canvas rect)
    painter.image(
        tex.id(),
        img_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );

    // Interactive widget picking & overlays (disabled in StressSheet mode)
    let mut cursor_ui_px: Option<(f32, f32)> = None;
    if !matches!(input.preview_mode, PreviewMode::StressSheet)
        && let Some(layout) = input.layout
    {
        cursor_ui_px = handle_widget_picking(
            ui,
            &response,
            img_rect,
            camera.zoom,
            layout,
            &mut output,
        );

        let effective_hover = output
            .hovered_path
            .as_deref()
            .or(input.tree_hovered_path);

        if input.show_selection_overlay {
            if let Some(hover_p) = effective_hover
                && hover_p != input.selected_path
            {
                draw_hover_overlay(&painter, viewport, img_rect, camera.zoom, input.root, layout, hover_p);
            }
            draw_selection_overlay(
                &painter,
                viewport,
                img_rect,
                camera.zoom,
                layout,
                input.selected_path,
            );
        }

        if input.show_nine_slice_guides {
            draw_nine_slice_overlay(
                &painter,
                img_rect,
                camera.zoom,
                input.root,
                input.style,
                layout,
                input.selected_path,
            );
        }
    }

    draw_canvas_hud(
        &painter,
        viewport,
        HudInfo {
            logical_px,
            zoom: camera.zoom,
            mode: input.preview_mode,
            cursor_ui_px,
            last_bake_ms: input.last_bake_ms,
            is_fast_preview: input.is_fast_preview,
            is_baking: input.is_baking,
        },
    );
    output
}

fn fit_camera(camera: &mut CanvasCamera, viewport: Rect, tex_px: Vec2) {
    let pad = 44.0;
    let avail_w = (viewport.width() - pad).max(64.0);
    let avail_h = (viewport.height() - pad).max(64.0);
    let sx = avail_w / tex_px.x.max(1.0);
    let sy = avail_h / tex_px.y.max(1.0);
    camera.zoom = sx.min(sy).clamp(0.4, 2.5);
    camera.pan = Vec2::ZERO;
    camera.fit_requested = false;
}

fn handle_pan_and_zoom(
    ui: &egui::Ui,
    response: &egui::Response,
    viewport: Rect,
    camera: &mut CanvasCamera,
) {
    // Middle-drag or right-drag pans smoothly
    let pan_drag = response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary);
    if pan_drag {
        camera.pan += response.drag_delta();
    }

    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.1 {
            let old_zoom = camera.zoom;
            let factor = (1.0 + scroll_y * 0.0018).clamp(0.75, 1.35);
            let new_zoom = (old_zoom * factor).clamp(0.4, 2.5);
            if let Some(pointer) = response.hover_pos() {
                let rel = pointer - (viewport.center() + camera.pan);
                let ratio = new_zoom / old_zoom.max(0.01);
                camera.pan -= rel * (ratio - 1.0);
            }
            camera.zoom = new_zoom;
        }
    }
}

#[inline]
fn image_screen_rect(viewport: Rect, tex_px: Vec2, camera: &CanvasCamera) -> Rect {
    let size = tex_px * camera.zoom;
    let center = viewport.center() + camera.pan;
    Rect::from_center_size(center, size)
}

#[inline]
fn ui_rect_to_screen(img_rect: Rect, zoom: f32, r: UiRect) -> Rect {
    Rect::from_min_size(
        pos2(img_rect.left() + r.x * zoom, img_rect.top() + r.y * zoom),
        vec2(r.width * zoom, r.height * zoom),
    )
}

fn handle_widget_picking(
    ui: &egui::Ui,
    response: &egui::Response,
    img_rect: Rect,
    zoom: f32,
    layout: &LayoutTree,
    output: &mut CanvasOutput,
) -> Option<(f32, f32)> {
    let pointer = response.hover_pos()?;
    let ux = (pointer.x - img_rect.left()) / zoom.max(0.01);
    let uy = (pointer.y - img_rect.top()) / zoom.max(0.01);

    let inside = ux >= 0.0
        && uy >= 0.0
        && ux <= layout.canvas_width as f32
        && uy <= layout.canvas_height as f32;
    if !inside {
        return None;
    }

    let hit = hit_test_layout(&layout.root, ux, uy);
    output.hovered_path = hit.clone();

    let alt_held = ui.input(|i| i.modifiers.alt);
    if response.double_clicked() || (response.clicked() && alt_held) {
        output.step_to_parent = true;
    } else if response.clicked()
        && let Some(hit_path) = hit
    {
        output.clicked_path = Some(hit_path);
    }

    Some((ux, uy))
}

fn draw_hover_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    img_rect: Rect,
    zoom: f32,
    root: &UINode,
    layout: &LayoutTree,
    path: &[usize],
) {
    let Some(ln) = layout_at(&layout.root, path) else {
        return;
    };
    let screen_r = ui_rect_to_screen(img_rect, zoom, ln.rect);
    draw_dashed_rect(painter, screen_r, 5.0, 3.5, Stroke::new(1.5, HOVER_CYAN));

    if let Some(node) = node_at(root, path) {
        let (badge, _) = node_type_badge(node);
        let label = node_display_label(node);
        let tip = format!(
            "[{badge}] {label} ({:.0}×{:.0})",
            ln.rect.width, ln.rect.height
        );
        draw_floating_pill(
            painter,
            viewport,
            screen_r,
            &tip,
            Color32::from_rgba_unmultiplied(0x14, 0x26, 0x2D, 232),
            HOVER_CYAN,
            Color32::from_rgb(0xE0, 0xF7, 0xFA),
            true,
        );
    }
}

fn draw_selection_overlay(
    painter: &egui::Painter,
    viewport: Rect,
    img_rect: Rect,
    zoom: f32,
    layout: &LayoutTree,
    selected_path: &[usize],
) {
    let Some(ln) = layout_at(&layout.root, selected_path) else {
        return;
    };
    let r = ui_rect_to_screen(img_rect, zoom, ln.rect);

    // Outer soft golden halo + crisp 2px border
    painter.rect_stroke(
        r.expand(2.5),
        CornerRadius::same(2),
        Stroke::new(3.0, Color32::from_rgba_unmultiplied(0xFF, 0xB7, 0x4D, 76)),
        StrokeKind::Outside,
    );
    painter.rect_stroke(
        r,
        CornerRadius::same(1),
        Stroke::new(2.0, SELECT_GOLD),
        StrokeKind::Outside,
    );

    // Four solid corner handles
    let corners = [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()];
    for pt in corners {
        let handle = Rect::from_center_size(pt, vec2(7.0, 7.0));
        painter.rect_filled(handle, CornerRadius::same(1), SELECT_GOLD);
        painter.rect_stroke(
            handle,
            CornerRadius::same(1),
            Stroke::new(1.0, Color32::from_rgb(0x1E, 0x1A, 0x12)),
            StrokeKind::Inside,
        );
    }

    // Compact dimension pill
    let dim = format!(
        "X:{:.0} Y:{:.0} · {:.0}×{:.0} px",
        ln.rect.x, ln.rect.y, ln.rect.width, ln.rect.height
    );
    draw_floating_pill(
        painter,
        viewport,
        r,
        &dim,
        Color32::from_rgba_unmultiplied(0x2B, 0x21, 0x12, 238),
        SELECT_GOLD,
        Color32::from_rgb(0xFF, 0xEC, 0xC7),
        false,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_floating_pill(
    painter: &egui::Painter,
    viewport: Rect,
    anchor: Rect,
    text: &str,
    bg: Color32,
    border: Color32,
    fg: Color32,
    prefer_bottom: bool,
) {
    let font = FontId::proportional(11.0);
    let galley = painter.layout_no_wrap(text.to_owned(), font, fg);
    let pad = vec2(7.0, 3.0);
    let size = galley.size() + pad * 2.0;

    let mut x = anchor.left();
    let mut y = if prefer_bottom {
        anchor.bottom() + 6.0
    } else {
        anchor.top() - size.y - 6.0
    };

    if y < viewport.top() + 6.0 {
        y = anchor.bottom() + 6.0;
    }
    if y + size.y > viewport.bottom() - 28.0 {
        y = (anchor.top() - size.y - 6.0).max(viewport.top() + 6.0);
    }
    x = x.clamp(viewport.left() + 6.0, (viewport.right() - size.x - 6.0).max(viewport.left() + 6.0));

    let pill = Rect::from_min_size(pos2(x, y), size);
    painter.rect_filled(pill, CornerRadius::same(4), bg);
    painter.rect_stroke(pill, CornerRadius::same(4), Stroke::new(1.0, border), StrokeKind::Inside);
    painter.galley(pill.min + pad, galley, fg);
}

fn draw_nine_slice_overlay(
    painter: &egui::Painter,
    img_rect: Rect,
    zoom: f32,
    root: &UINode,
    style: &StyleDNA,
    layout: &LayoutTree,
    selected_path: &[usize],
) {
    let panel_rect = find_nine_slice_target(root, &layout.root, selected_path);
    let w = (panel_rect.width.round() as u32).max(16);
    let h = (panel_rect.height.round() as u32).max(16);
    let border = compute_nine_slice_border(style, w, h);
    let sr = ui_rect_to_screen(img_rect, zoom, panel_rect);
    let stroke = Stroke::new(1.4, SLICE_CYAN);

    let x_l = sr.left() + border.left as f32 * zoom;
    let x_r = sr.right() - border.right as f32 * zoom;
    let y_t = sr.top() + border.top as f32 * zoom;
    let y_b = sr.bottom() - border.bottom as f32 * zoom;

    draw_dashed_line(painter, pos2(x_l, sr.top()), pos2(x_l, sr.bottom()), 6.0, 4.0, stroke);
    draw_dashed_line(painter, pos2(x_r, sr.top()), pos2(x_r, sr.bottom()), 6.0, 4.0, stroke);
    draw_dashed_line(painter, pos2(sr.left(), y_t), pos2(sr.right(), y_t), 6.0, 4.0, stroke);
    draw_dashed_line(painter, pos2(sr.left(), y_b), pos2(sr.right(), y_b), 6.0, 4.0, stroke);

    // Compact margin tags
    let tag_font = FontId::proportional(10.0);
    let tag_bg = Color32::from_rgba_unmultiplied(0x0D, 0x26, 0x2C, 220);
    let tags = [
        (pos2(x_l + 3.0, sr.top() + 3.0), format!("L:{}", border.left)),
        (pos2(x_r - 32.0, sr.top() + 3.0), format!("R:{}", border.right)),
        (pos2(sr.left() + 4.0, y_t + 2.0), format!("T:{}", border.top)),
        (pos2(sr.left() + 4.0, y_b - 15.0), format!("B:{}", border.bottom)),
    ];
    for (p, txt) in tags {
        let g = painter.layout_no_wrap(txt, tag_font.clone(), SLICE_CYAN);
        let r = Rect::from_min_size(p, g.size() + vec2(6.0, 2.0));
        painter.rect_filled(r, CornerRadius::same(2), tag_bg);
        painter.galley(p + vec2(3.0, 1.0), g, SLICE_CYAN);
    }
}

fn draw_checkerboard(
    painter: &egui::Painter,
    rect: Rect,
    checker_tex: Option<&TextureHandle>,
) {
    if let Some(tex) = checker_tex {
        // One single textured GPU quad with repeating 2×2 nearest-neighbor UVs (12px per cell -> 24px period).
        let uv = Rect::from_min_max(
            pos2(0.0, 0.0),
            pos2(rect.width() / 24.0, rect.height() / 24.0),
        );
        painter.image(tex.id(), rect, uv, Color32::WHITE);
    } else {
        painter.rect_filled(rect, CornerRadius::ZERO, CHECKER_A);
    }
}

fn draw_dashed_rect(painter: &egui::Painter, r: Rect, dash: f32, gap: f32, stroke: Stroke) {
    draw_dashed_line(painter, r.left_top(), r.right_top(), dash, gap, stroke);
    draw_dashed_line(painter, r.right_top(), r.right_bottom(), dash, gap, stroke);
    draw_dashed_line(painter, r.right_bottom(), r.left_bottom(), dash, gap, stroke);
    draw_dashed_line(painter, r.left_bottom(), r.left_top(), dash, gap, stroke);
}

fn draw_dashed_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    dash: f32,
    gap: f32,
    stroke: Stroke,
) {
    let delta = b - a;
    let len = delta.length();
    if len < 0.5 {
        return;
    }
    let dir = delta / len;
    let period = (dash + gap).max(1.0);
    let mut dist = 0.0_f32;
    while dist < len {
        let end = (dist + dash).min(len);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += period;
    }
}

struct HudInfo {
    logical_px: Vec2,
    zoom: f32,
    mode: PreviewMode,
    cursor_ui_px: Option<(f32, f32)>,
    last_bake_ms: f32,
    is_fast_preview: bool,
    is_baking: bool,
}

fn draw_canvas_hud(painter: &egui::Painter, viewport: Rect, info: HudInfo) {
    let mode_tag = match info.mode {
        PreviewMode::MainCanvas => "主界面编辑".to_owned(),
        PreviewMode::Playtest => "实机体验".to_owned(),
        PreviewMode::StressSheet => "4态与9-Slice压力表".to_owned(),
        PreviewMode::SingleLayer(slot) => format!("独立图层 · {}", slot.label_zh()),
    };
    let status_tag = if info.last_bake_ms > 0.0 {
        let quality = if info.is_fast_preview {
            "快速预览"
        } else if info.is_baking {
            "更新中…"
        } else {
            "高清"
        };
        format!("  |  {:.0} ms · {quality}", info.last_bake_ms)
    } else if info.is_baking {
        "  |  后台烘焙中…".to_owned()
    } else {
        String::new()
    };
    let coord_tag = match info.cursor_ui_px {
        Some((x, y)) => format!("  |  指针 {:.0},{:.0}", x, y),
        None => String::new(),
    };
    let tip = if matches!(info.mode, PreviewMode::StressSheet) {
        "滚轮缩放 · 右/中键平移"
    } else {
        "左键点选控件 · 双击/Alt+点击选父级 · 滚轮缩放 · 右/中键平移"
    };
    let text = format!(
        "{mode_tag}  |  {:.0}×{:.0} px  |  {:.0}%{status_tag}{coord_tag}  |  {tip}",
        info.logical_px.x,
        info.logical_px.y,
        info.zoom * 100.0
    );

    let font = FontId::proportional(11.0);
    let fg = Color32::from_rgb(0xB8, 0xC2, 0xD2);
    let galley = painter.layout_no_wrap(text, font, fg);
    let pad = vec2(10.0, 4.0);
    let size = galley.size() + pad * 2.0;
    let pill = Rect::from_min_size(
        pos2(viewport.left() + 10.0, viewport.bottom() - size.y - 8.0),
        size,
    );
    painter.rect_filled(
        pill,
        CornerRadius::same(5),
        Color32::from_rgba_unmultiplied(0x14, 0x16, 0x1A, 215),
    );
    painter.rect_stroke(
        pill,
        CornerRadius::same(5),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 20)),
        StrokeKind::Inside,
    );
    painter.galley(pill.min + pad, galley, fg);
}

fn draw_empty_notice(
    painter: &egui::Painter,
    viewport: Rect,
    mode: PreviewMode,
    err: Option<&str>,
) {
    let (msg, color) = match err {
        Some(e) => (e, Color32::from_rgb(0xE0, 0xA0, 0x80)),
        None => {
            let loading = match mode {
                PreviewMode::MainCanvas => "正在后台烘焙商业游戏 UI 预览…",
                PreviewMode::Playtest => "正在准备实机体验画面…",
                PreviewMode::StressSheet => "正在后台渲染 4 态与 9-Slice 压力表…",
                PreviewMode::SingleLayer(_) => "正在后台烘焙 7 层独立 RGBA 图层…",
            };
            (loading, Color32::from_rgb(0xB4, 0xBE, 0xCE))
        }
    };
    painter.text(
        viewport.center(),
        Align2::CENTER_CENTER,
        msg,
        FontId::proportional(14.0),
        color,
    );
}
