//! Live 3D Cook-Torrance GGX PBR viewport, 2D node/channel inspector viewport, and
//! fast thumbnail/texture conversion utilities for the Material Node Graph Studio.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use craft_matgraph::{
    ColorBuf, GrayBuf, MaterialEvalReport, MaterialGraph, NodeOutput, PbrMaterialSet, Value,
};
use craft_pbr_preview::{
    PreviewOptions, render_pbr_sheet, render_pbr_sphere, render_pbr_tiled_plane,
};
use craft_seamless::ImageF32;
use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Rect, RichText, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, pos2, vec2,
};

use super::node_meta::{PbrChannel, node_display_title, output_ports};

/// Display mode of the Bottom-Left 3D Preview pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Preview3DMode {
    #[default]
    Sphere,
    TiledPlane,
    ContactSheet,
}

impl Preview3DMode {
    pub fn label(self) -> &'static str {
        match self {
            Preview3DMode::Sphere => "3D 材质球",
            Preview3DMode::TiledPlane => "2×2 斜视平铺",
            Preview3DMode::ContactSheet => "6通道联系表",
        }
    }
}

/// Self-contained parameters sent to [`super::worker::MaterialWorker`] for off-UI-thread GGX rendering.
#[derive(Clone, Copy, Debug)]
pub struct Preview3DJobParams {
    pub mode: Preview3DMode,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub parallax_depth: f32,
    pub dragging: bool,
    /// Hash of the view/camera parameters alone (combined with `eval_generation` on completion).
    pub key_without_gen: u64,
}

/// Persistent state for the Bottom-Left 3D GGX preview pane.
pub struct Preview3DState {
    pub mode: Preview3DMode,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub parallax_depth: f32,
    pub dragging: bool,
    pub texture: Option<TextureHandle>,
    pub last_key: u64,
    pub submitted_key: u64,
}

impl Default for Preview3DState {
    fn default() -> Self {
        Self {
            mode: Preview3DMode::Sphere,
            yaw_deg: -18.0,
            pitch_deg: 8.0,
            parallax_depth: 0.024,
            dragging: false,
            texture: None,
            last_key: 0,
            submitted_key: 0,
        }
    }
}

impl Preview3DState {
    /// Snapshot the current 3D viewport parameters for a background worker render job.
    pub fn job_params(&self) -> Preview3DJobParams {
        let key_without_gen = preview_3d_params_key(
            self.mode,
            self.yaw_deg,
            self.pitch_deg,
            self.parallax_depth,
            self.dragging,
        );
        Preview3DJobParams {
            mode: self.mode,
            yaw_deg: self.yaw_deg,
            pitch_deg: self.pitch_deg,
            parallax_depth: self.parallax_depth,
            dragging: self.dragging,
            key_without_gen,
        }
    }
}

/// Hash the 3D camera/mode/parallax parameters independently of `eval_generation`.
pub fn preview_3d_params_key(
    mode: Preview3DMode,
    yaw_deg: f32,
    pitch_deg: f32,
    parallax_depth: f32,
    dragging: bool,
) -> u64 {
    let mut h = DefaultHasher::new();
    mode.hash(&mut h);
    yaw_deg.to_bits().hash(&mut h);
    pitch_deg.to_bits().hash(&mut h);
    parallax_depth.to_bits().hash(&mut h);
    dragging.hash(&mut h);
    h.finish()
}

/// Combine `eval_generation` with `params_key` into a unique 3D texture cache key.
pub fn preview_3d_key(eval_gen: u64, params_key: u64) -> u64 {
    let mut h = DefaultHasher::new();
    eval_gen.hash(&mut h);
    params_key.hash(&mut h);
    h.finish()
}

/// Render a 3D GGX sphere, 2×2 tiled plane, or 6-channel contact sheet to an `egui::ColorImage`.
/// Intended to run on [`super::worker::MaterialWorker`] off the UI thread.
pub fn render_3d_preview_image(
    mat: &PbrMaterialSet,
    params: &Preview3DJobParams,
) -> Result<ColorImage, String> {
    let high_q = !params.dragging;
    let opts = PreviewOptions {
        sphere_size: if high_q { 320 } else { 220 },
        tiling_sphere: 1.5,
        tiling_plane: 2.0,
        parallax_depth: params.parallax_depth,
        exposure: 1.18,
        msaa_2x2: high_q,
        material_name: Some(mat.name.clone()),
        sphere_yaw_deg: params.yaw_deg,
        sphere_pitch_deg: params.pitch_deg,
        ..PreviewOptions::default()
    };

    let rendered = match params.mode {
        Preview3DMode::Sphere => {
            let sz = if high_q { 320 } else { 220 };
            render_pbr_sphere(mat, sz, sz, &opts)
        }
        Preview3DMode::TiledPlane => {
            let (w, h_px) = if high_q { (384, 288) } else { (256, 192) };
            render_pbr_tiled_plane(mat, w, h_px, &opts)
        }
        Preview3DMode::ContactSheet => {
            let sheet_opts = PreviewOptions {
                sphere_size: 280,
                ..opts
            };
            render_pbr_sheet(mat, &sheet_opts)
        }
    };

    rendered
        .map(|img_f32| image_f32_to_color_image(&img_f32))
        .map_err(|e| e.to_string())
}

/// Upload a background-rendered 3D GGX preview image into the reused GPU texture handle.
pub fn apply_3d_preview_image(
    ctx: &egui::Context,
    state: &mut Preview3DState,
    key: u64,
    color_img: ColorImage,
) {
    match &mut state.texture {
        Some(handle) => handle.set(color_img, TextureOptions::LINEAR),
        None => {
            state.texture = Some(ctx.load_texture(
                "material_studio_3d_preview",
                color_img,
                TextureOptions::LINEAR,
            ));
        }
    }
    state.last_key = key;
}

/// Source currently inspected in the Bottom-Middle 2D Preview pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Preview2DSource {
    #[default]
    SelectedNode,
    Channel(PbrChannel),
}

/// Persistent state for the Bottom-Middle 2D texture & tiling inspector pane.
#[derive(Default)]
pub struct Preview2DState {
    pub source: Preview2DSource,
    pub tile_2x2: bool,
    pub texture: Option<TextureHandle>,
    pub last_key: u64,
    pub cached_dims: (u32, u32),
    pub cached_is_color: bool,
}

/// Stable pointer identity of a `Value`'s underlying `Arc` buffer, used to skip redundant uploads.
pub fn value_identity(val: &Value) -> usize {
    match val {
        Value::Gray(g) => Arc::as_ptr(g) as usize,
        Value::Color(c) => Arc::as_ptr(c) as usize,
        Value::Layout(l) => Arc::as_ptr(l) as usize,
    }
}

#[inline]
fn f32_to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Fast strided downsample of a `Value` into a crisp square `side × side` `ColorImage`
/// for live per-node thumbnails inside the Node Graph canvas.
pub fn value_to_thumb_image(val: &Value, side: usize) -> ColorImage {
    let side = side.max(1);
    let mut pixels = vec![Color32::BLACK; side * side];
    match val {
        Value::Gray(g) => fill_thumb_gray(g, side, &mut pixels),
        Value::Color(c) => fill_thumb_color(c, side, &mut pixels),
        Value::Layout(l) => fill_thumb_gray(&l.to_random_gray(), side, &mut pixels),
    }
    ColorImage {
        size: [side, side],
        source_size: vec2(side as f32, side as f32),
        pixels,
    }
}

fn fill_thumb_gray(buf: &GrayBuf, side: usize, out: &mut [Color32]) {
    let w = buf.width.max(1) as usize;
    let h = buf.height.max(1) as usize;
    for ty in 0..side {
        let sy = (ty * h) / side;
        let src_row = sy * w;
        let dst_row = ty * side;
        for tx in 0..side {
            let sx = (tx * w) / side;
            let v = buf.data.get(src_row + sx).copied().unwrap_or(0.0);
            let b = f32_to_u8(v);
            if let Some(dst) = out.get_mut(dst_row + tx) {
                *dst = Color32::from_rgb(b, b, b);
            }
        }
    }
}

fn fill_thumb_color(buf: &ColorBuf, side: usize, out: &mut [Color32]) {
    let w = buf.width.max(1) as usize;
    let h = buf.height.max(1) as usize;
    for ty in 0..side {
        let sy = (ty * h) / side;
        let src_row = sy * w;
        let dst_row = ty * side;
        for tx in 0..side {
            let sx = (tx * w) / side;
            let p = buf
                .data
                .get(src_row + sx)
                .copied()
                .unwrap_or([0.0, 0.0, 0.0, 1.0]);
            if let Some(dst) = out.get_mut(dst_row + tx) {
                *dst = Color32::from_rgb(f32_to_u8(p[0]), f32_to_u8(p[1]), f32_to_u8(p[2]));
            }
        }
    }
}

/// Convert a `Value` into a 2D preview `ColorImage` (either `1×1` or periodic `2×2` tiled).
pub fn value_to_preview_image(val: &Value, tile_2x2: bool) -> ColorImage {
    let (src_w, src_h) = val.dimensions();
    let max_side = 512usize;
    let target_w = if tile_2x2 {
        ((src_w as usize) * 2).min(max_side).max(64)
    } else {
        (src_w as usize).min(max_side).max(16)
    };
    let target_h = if tile_2x2 {
        ((src_h as usize) * 2).min(max_side).max(64)
    } else {
        (src_h as usize).min(max_side).max(16)
    };
    let repeats = if tile_2x2 { 2usize } else { 1usize };
    let mut pixels = vec![Color32::BLACK; target_w * target_h];
    match val {
        Value::Gray(g) => fill_tiled_gray(g, target_w, target_h, repeats, &mut pixels),
        Value::Color(c) => fill_tiled_color(c, target_w, target_h, repeats, &mut pixels),
        Value::Layout(l) => {
            fill_tiled_gray(&l.to_random_gray(), target_w, target_h, repeats, &mut pixels);
        }
    }
    ColorImage {
        size: [target_w, target_h],
        source_size: vec2(target_w as f32, target_h as f32),
        pixels,
    }
}

fn fill_tiled_gray(
    buf: &GrayBuf,
    tw: usize,
    th: usize,
    repeats: usize,
    out: &mut [Color32],
) {
    let sw = buf.width.max(1) as usize;
    let sh = buf.height.max(1) as usize;
    for y in 0..th {
        let sy = ((y * repeats * sh) / th) % sh;
        let src_row = sy * sw;
        let dst_row = y * tw;
        for x in 0..tw {
            let sx = ((x * repeats * sw) / tw) % sw;
            let b = f32_to_u8(buf.data.get(src_row + sx).copied().unwrap_or(0.0));
            if let Some(dst) = out.get_mut(dst_row + x) {
                *dst = Color32::from_rgb(b, b, b);
            }
        }
    }
}

fn fill_tiled_color(
    buf: &ColorBuf,
    tw: usize,
    th: usize,
    repeats: usize,
    out: &mut [Color32],
) {
    let sw = buf.width.max(1) as usize;
    let sh = buf.height.max(1) as usize;
    for y in 0..th {
        let sy = ((y * repeats * sh) / th) % sh;
        let src_row = sy * sw;
        let dst_row = y * tw;
        for x in 0..tw {
            let sx = ((x * repeats * sw) / tw) % sw;
            let p = buf
                .data
                .get(src_row + sx)
                .copied()
                .unwrap_or([0.0, 0.0, 0.0, 1.0]);
            if let Some(dst) = out.get_mut(dst_row + x) {
                *dst = Color32::from_rgb(f32_to_u8(p[0]), f32_to_u8(p[1]), f32_to_u8(p[2]));
            }
        }
    }
}

/// Convert a `craft_seamless::ImageF32` (from `craft-pbr-preview`) to an `egui::ColorImage`.
pub fn image_f32_to_color_image(img: &ImageF32) -> ColorImage {
    let w = img.width as usize;
    let h = img.height as usize;
    let pixels = img
        .pixels
        .iter()
        .map(|p| Color32::from_rgb(f32_to_u8(p[0]), f32_to_u8(p[1]), f32_to_u8(p[2])))
        .collect();
    ColorImage {
        size: [w, h],
        source_size: vec2(w as f32, h as f32),
        pixels,
    }
}

/// Resolve a PBR channel buffer from `PbrMaterialSet` as a `Value`.
pub fn pbr_channel_value(mat: &PbrMaterialSet, ch: PbrChannel) -> Value {
    match ch {
        PbrChannel::BaseColor => Value::Color(Arc::clone(&mat.base_color)),
        PbrChannel::Normal => Value::Color(Arc::clone(&mat.normal)),
        PbrChannel::Roughness => Value::Gray(Arc::clone(&mat.roughness)),
        PbrChannel::Metallic => Value::Gray(Arc::clone(&mat.metallic)),
        PbrChannel::Ao => Value::Gray(Arc::clone(&mat.ao)),
        PbrChannel::Height => Value::Gray(Arc::clone(&mat.height)),
    }
}

/// Render Pane 2: Bottom-Left `3D 预览 (3D VIEW)` with interactive orbit & non-blocking render requests.
/// Returns `Some((cache_key, params))` when the background worker should render a fresh 3D frame.
pub fn show_3d_pane(
    ui: &mut Ui,
    rect: Rect,
    state: &mut Preview3DState,
    mat: Option<&PbrMaterialSet>,
    eval_gen: u64,
    is_rendering: bool,
) -> Option<(u64, Preview3DJobParams)> {
    let header_h = 28.0;
    let header_rect = Rect::from_min_max(rect.min, pos2(rect.max.x, (rect.min.y + header_h).min(rect.max.y)));
    let body_rect = Rect::from_min_max(pos2(rect.min.x, header_rect.max.y), rect.max);

    paint_pane_chrome(ui, rect, header_rect);
    draw_3d_header(ui, header_rect, state);

    if mat.is_none() {
        ui.painter().text(
            body_rect.center(),
            Align2::CENTER_CENTER,
            if is_rendering { "正在后台求值与渲染 3D 预览..." } else { "暂无 3D 预览数据" },
            FontId::proportional(13.0),
            Color32::from_rgb(140, 145, 154),
        );
        return None;
    }

    let resp = ui.interact(body_rect, ui.scope_id().with("mat_3d_orbit"), Sense::click_and_drag());
    if resp.dragged() {
        let d = resp.drag_delta();
        state.yaw_deg = (state.yaw_deg + d.x * 0.7).rem_euclid(360.0);
        state.pitch_deg = (state.pitch_deg + d.y * 0.55).clamp(-65.0, 65.0);
        state.dragging = true;
    } else if state.dragging {
        state.dragging = false;
    }

    let params = state.job_params();
    let key = preview_3d_key(eval_gen, params.key_without_gen);
    let pending_job = if (state.last_key != key || state.texture.is_none()) && state.submitted_key != key {
        Some((key, params))
    } else {
        None
    };

    ui.painter()
        .rect_filled(body_rect, CornerRadius::ZERO, Color32::from_rgb(0x16, 0x17, 0x1A));
    if let Some(tex) = &state.texture {
        draw_fitted_texture(ui, body_rect.shrink(6.0), tex);
    } else {
        ui.painter().text(
            body_rect.center(),
            Align2::CENTER_CENTER,
            "正在后台渲染 3D GGX 预览...",
            FontId::proportional(12.5),
            Color32::from_rgb(160, 168, 180),
        );
    }

    let hint = match state.mode {
        Preview3DMode::Sphere => format!(
            "拖拽旋转视角 · 偏航 {:.0}° 俯仰 {:.0}°",
            state.yaw_deg, state.pitch_deg
        ),
        Preview3DMode::TiledPlane => "2×2 斜视高光平铺（检查四方接缝）".to_string(),
        Preview3DMode::ContactSheet => "3D 材质球 + 2×2 平铺 + 6通道联系表".to_string(),
    };
    let badge_pos = pos2(body_rect.min.x + 8.0, body_rect.max.y - 18.0);
    ui.painter().text(
        badge_pos,
        Align2::LEFT_TOP,
        hint,
        FontId::proportional(11.0),
        Color32::from_rgba_unmultiplied(205, 210, 220, 185),
    );
    pending_job
}

fn draw_3d_header(ui: &mut Ui, header_rect: Rect, state: &mut Preview3DState) {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect.shrink2(vec2(8.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 5.0;
    child.label(
        RichText::new("3D 预览")
            .strong()
            .size(12.0)
            .color(Color32::from_rgb(232, 235, 240)),
    );
    child.separator();
    for mode in [
        Preview3DMode::Sphere,
        Preview3DMode::TiledPlane,
        Preview3DMode::ContactSheet,
    ] {
        let active = state.mode == mode;
        if pill_button(&mut child, mode.label(), active).clicked() {
            state.mode = mode;
        }
    }
    if compact_button(&mut child, "重置视角").clicked() {
        state.yaw_deg = -18.0;
        state.pitch_deg = 8.0;
    }
    child.label(
        RichText::new("视差")
            .size(11.0)
            .color(Color32::from_rgb(175, 180, 190)),
    );
    child.add(
        egui::DragValue::new(&mut state.parallax_depth)
            .range(0.0..=0.06)
            .speed(0.001)
            .fixed_decimals(3),
    );
}

/// Selection context passed into the 2D Preview pane.
pub struct Preview2DContext<'a> {
    pub graph: &'a MaterialGraph,
    pub mat: Option<&'a PbrMaterialSet>,
    pub report: Option<&'a MaterialEvalReport>,
    pub node_outputs: &'a HashMap<String, NodeOutput>,
    pub eval_generation: u64,
    pub selected_node_id: Option<&'a str>,
    pub selected_sink: Option<PbrChannel>,
    pub selected_port: &'a mut Option<String>,
}

/// Render Pane 3: Bottom-Middle `2D 预览 (2D VIEW)` with channel tabs, port picker, and 2×2 tiling.
pub fn show_2d_pane(ui: &mut Ui, rect: Rect, state: &mut Preview2DState, mut ctx_2d: Preview2DContext<'_>) {
    let header_h = 28.0;
    let footer_h = 22.0;
    let header_rect =
        Rect::from_min_max(rect.min, pos2(rect.max.x, (rect.min.y + header_h).min(rect.max.y)));
    let footer_rect = Rect::from_min_max(
        pos2(rect.min.x, (rect.max.y - footer_h).max(header_rect.max.y)),
        rect.max,
    );
    let body_rect = Rect::from_min_max(
        pos2(rect.min.x, header_rect.max.y),
        pos2(rect.max.x, footer_rect.min.y),
    );

    paint_pane_chrome(ui, rect, header_rect);

    let title = resolve_2d_title(state, &ctx_2d);
    draw_2d_header(ui, header_rect, state, &title);

    let (body_inner, port_bar_drawn) = draw_2d_port_bar_if_needed(ui, body_rect, state, &mut ctx_2d);
    let _ = port_bar_drawn;
    let resolved = resolve_2d_value(state, &ctx_2d);

    ui.painter()
        .rect_filled(body_inner, CornerRadius::ZERO, Color32::from_rgb(0x14, 0x15, 0x17));

    if let Some(val) = resolved {
        ensure_2d_texture(ui.ctx(), state, &val, ctx_2d.eval_generation);
        if let Some(tex) = &state.texture {
            let img_rect = draw_fitted_texture(ui, body_inner.shrink(8.0), tex);
            if state.tile_2x2 {
                draw_seam_margin_ticks(ui, img_rect);
            }
        }
    } else {
        ui.painter().text(
            body_inner.center(),
            Align2::CENTER_CENTER,
            "当前节点缺少输入或尚未求值",
            FontId::proportional(12.5),
            Color32::from_rgb(145, 150, 160),
        );
    }

    draw_2d_footer(ui, footer_rect, state, ctx_2d.report);
}

fn resolve_2d_title(state: &Preview2DState, ctx_2d: &Preview2DContext<'_>) -> String {
    match state.source {
        Preview2DSource::Channel(ch) => format!("{} - 2D 预览", ch.title_zh()),
        Preview2DSource::SelectedNode => {
            if let Some(ch) = ctx_2d.selected_sink {
                return format!("{} - 2D 预览", ch.card_header());
            }
            if let Some(nid) = ctx_2d.selected_node_id
                && let Some(node) = ctx_2d.graph.nodes.iter().find(|n| n.id == nid)
            {
                return format!("{} ({}) - 2D 预览", node_display_title(&node.op), node.id);
            }
            "2D 预览".to_string()
        }
    }
}

fn draw_2d_header(ui: &mut Ui, header_rect: Rect, state: &mut Preview2DState, _title: &str) {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect.shrink2(vec2(6.0, 2.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 3.0;
    child.label(
        RichText::new("2D")
            .strong()
            .size(11.5)
            .color(Color32::from_rgb(232, 235, 240)),
    );
    child.separator();
    if pill_button(
        &mut child,
        "当前",
        state.source == Preview2DSource::SelectedNode,
    )
    .clicked()
    {
        state.source = Preview2DSource::SelectedNode;
    }
    for ch in PbrChannel::ALL {
        let short = match ch {
            PbrChannel::BaseColor => "固有色",
            PbrChannel::Normal => "法线",
            PbrChannel::Roughness => "粗糙",
            PbrChannel::Metallic => "金属",
            PbrChannel::Ao => "AO",
            PbrChannel::Height => "高度",
        };
        if pill_button(&mut child, short, state.source == Preview2DSource::Channel(ch)).clicked() {
            state.source = Preview2DSource::Channel(ch);
        }
    }
    child.separator();
    let tile_label = if state.tile_2x2 { "2×2" } else { "1×1" };
    if pill_button(&mut child, tile_label, state.tile_2x2).clicked() {
        state.tile_2x2 = !state.tile_2x2;
    }
}

fn draw_2d_port_bar_if_needed(
    ui: &mut Ui,
    body_rect: Rect,
    state: &Preview2DState,
    ctx_2d: &mut Preview2DContext<'_>,
) -> (Rect, bool) {
    if state.source != Preview2DSource::SelectedNode {
        return (body_rect, false);
    }
    let Some(nid) = ctx_2d.selected_node_id else {
        return (body_rect, false);
    };
    let Some(node) = ctx_2d.graph.nodes.iter().find(|n| n.id == nid) else {
        return (body_rect, false);
    };
    let ports = output_ports(&node.op);
    if ports.len() <= 1 {
        return (body_rect, false);
    }

    let bar_h = 22.0;
    let bar_rect = Rect::from_min_max(
        body_rect.min,
        pos2(body_rect.max.x, (body_rect.min.y + bar_h).min(body_rect.max.y)),
    );
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::ZERO, Color32::from_rgb(0x20, 0x22, 0x26));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar_rect.shrink2(vec2(8.0, 1.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 4.0;
    child.label(
        RichText::new("输出端口:")
            .size(10.5)
            .color(Color32::from_rgb(160, 165, 175)),
    );
    for port in ports {
        let is_active = match ctx_2d.selected_port.as_deref() {
            Some(sel) => sel == port.key,
            None => port.is_default,
        };
        if pill_button(&mut child, port.label, is_active).clicked() {
            *ctx_2d.selected_port = Some(port.key.to_string());
        }
    }
    let remaining = Rect::from_min_max(pos2(body_rect.min.x, bar_rect.max.y), body_rect.max);
    (remaining, true)
}

fn resolve_2d_value(state: &Preview2DState, ctx_2d: &Preview2DContext<'_>) -> Option<Value> {
    match state.source {
        Preview2DSource::Channel(ch) => ctx_2d.mat.map(|m| pbr_channel_value(m, ch)),
        Preview2DSource::SelectedNode => {
            if let Some(ch) = ctx_2d.selected_sink {
                return ctx_2d.mat.map(|m| pbr_channel_value(m, ch));
            }
            if let Some(nid) = ctx_2d.selected_node_id
                && let Some(out) = ctx_2d.node_outputs.get(nid)
            {
                let port_req = ctx_2d.selected_port.as_deref();
                if let Ok(v) = out.resolve(nid, port_req) {
                    return Some(v.clone());
                }
                if let Ok(v) = out.resolve(nid, None) {
                    return Some(v.clone());
                }
            }
            ctx_2d
                .mat
                .map(|m| pbr_channel_value(m, PbrChannel::BaseColor))
        }
    }
}

/// Cache key for the 2D preview texture incorporating `eval_generation` to prevent `Arc::as_ptr` ABA collisions.
pub fn preview_2d_cache_key(eval_gen: u64, val: &Value, tile_2x2: bool) -> u64 {
    let mut h = DefaultHasher::new();
    eval_gen.hash(&mut h);
    value_identity(val).hash(&mut h);
    tile_2x2.hash(&mut h);
    h.finish()
}

fn ensure_2d_texture(
    ctx: &egui::Context,
    state: &mut Preview2DState,
    val: &Value,
    eval_gen: u64,
) {
    let key = preview_2d_cache_key(eval_gen, val, state.tile_2x2);
    if state.last_key == key && state.texture.is_some() {
        return;
    }

    state.cached_dims = val.dimensions();
    state.cached_is_color = val.is_color();
    let img = value_to_preview_image(val, state.tile_2x2);
    match &mut state.texture {
        Some(handle) => handle.set(img, TextureOptions::LINEAR),
        None => {
            state.texture = Some(ctx.load_texture(
                "material_studio_2d_preview",
                img,
                TextureOptions::LINEAR,
            ));
        }
    }
    state.last_key = key;
}

fn draw_2d_footer(
    ui: &mut Ui,
    footer_rect: Rect,
    state: &Preview2DState,
    report: Option<&MaterialEvalReport>,
) {
    ui.painter()
        .rect_filled(footer_rect, CornerRadius::ZERO, Color32::from_rgb(0x23, 0x25, 0x29));
    ui.painter().line_segment(
        [footer_rect.left_top(), footer_rect.right_top()],
        Stroke::new(1.0, Color32::from_rgb(0x18, 0x19, 0x1C)),
    );

    let (w, h) = state.cached_dims;
    let fmt_str = if state.cached_is_color { "RGBA 色彩" } else { "单通道灰度" };
    let seam_score = report.map_or(0.0, |r| {
        r.base_color_seam
            .overall_seam_score
            .max(r.height_seam.overall_seam_score)
    });
    let seam_tag = if seam_score < 0.05 {
        "四方无缝"
    } else if seam_score < 0.12 {
        "轻微接缝"
    } else {
        "存在接缝"
    };
    let text = format!(
        "{w} × {h} | 32f 环面 · {fmt_str} | 接缝分: {seam_score:.3} ({seam_tag})"
    );
    ui.painter().text(
        pos2(footer_rect.min.x + 8.0, footer_rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.0),
        if seam_score < 0.05 {
            Color32::from_rgb(132, 212, 165)
        } else {
            Color32::from_rgb(235, 190, 105)
        },
    );
}

fn draw_fitted_texture(ui: &mut Ui, bounds: Rect, tex: &TextureHandle) -> Rect {
    let sz = tex.size_vec2();
    let avail = bounds.size();
    if sz.x <= 0.0 || sz.y <= 0.0 || avail.x <= 2.0 || avail.y <= 2.0 {
        return bounds;
    }
    let scale = (avail.x / sz.x).min(avail.y / sz.y);
    let draw_sz = sz * scale;
    let img_rect = Rect::from_center_size(bounds.center(), draw_sz);
    ui.painter().image(
        tex.id(),
        img_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    ui.painter().rect_stroke(
        img_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_rgb(0x36, 0x39, 0x42)),
        StrokeKind::Outside,
    );
    img_rect
}

fn draw_seam_margin_ticks(ui: &mut Ui, img_rect: Rect) {
    let c = img_rect.center();
    let tick = Stroke::new(2.0, Color32::from_rgb(0xF0, 0x7A, 0x40));
    let p = ui.painter();
    p.line_segment([pos2(c.x, img_rect.min.y - 6.0), pos2(c.x, img_rect.min.y - 1.0)], tick);
    p.line_segment([pos2(c.x, img_rect.max.y + 1.0), pos2(c.x, img_rect.max.y + 6.0)], tick);
    p.line_segment([pos2(img_rect.min.x - 6.0, c.y), pos2(img_rect.min.x - 1.0, c.y)], tick);
    p.line_segment([pos2(img_rect.max.x + 1.0, c.y), pos2(img_rect.max.x + 6.0, c.y)], tick);
}

fn paint_pane_chrome(ui: &mut Ui, rect: Rect, header_rect: Rect) {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x1C, 0x1D, 0x21));
    p.rect_filled(header_rect, CornerRadius::ZERO, Color32::from_rgb(0x2B, 0x2D, 0x30));
    p.line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(1.0, Color32::from_rgb(0x17, 0x18, 0x1B)),
    );
    p.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_rgb(0x16, 0x17, 0x1A)),
        StrokeKind::Inside,
    );
}

fn pill_button(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active {
        Color32::from_rgb(0x3B, 0x67, 0xA8)
    } else {
        Color32::from_rgb(0x36, 0x38, 0x3E)
    };
    let text_col = if active {
        Color32::WHITE
    } else {
        Color32::from_rgb(205, 210, 218)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(11.0).color(text_col))
            .fill(fill)
            .corner_radius(CornerRadius::same(3))
            .min_size(vec2(0.0, 18.0)),
    )
}

fn compact_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(11.0)
                .color(Color32::from_rgb(218, 222, 230)),
        )
        .fill(Color32::from_rgb(0x3A, 0x3D, 0x44))
        .corner_radius(CornerRadius::same(3))
        .min_size(vec2(0.0, 18.0)),
    )
}
