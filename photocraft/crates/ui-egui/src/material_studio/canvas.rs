//! Substance-Designer-class interactive Node Graph canvas (`节点图 GRAPH`):
//! - Pan & cursor-anchored zoom on dark calibrated grid
//! - Category-colored cards with live 64×64 pixel thumbnails & metadata footer
//! - Rightmost 6 PBR Output Sink cards (`BaseColor`, `Normal`, `Roughness`, `Metallic`, `AO`, `Height`)
//! - Smooth cubic Bézier wires with bright amber/white active selection glow
//! - Drag-from-output-to-input interactive wiring (with cycle check) & right-click disconnect

use std::collections::HashMap;

use craft_matgraph::{MaterialGraph, NodeDef, NodeOp, NodeOutput, PbrMaterialSet};
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::studio_bridge::{BridgeAction, BridgeViewSnapshot};

use super::layout::{
    NODE_FOOTER_H, NODE_HEADER_H, NODE_THUMB_SIZE, NODE_WIDTH, connect_node_wire, connect_sink_wire,
    delete_node, disconnect_node_slot, duplicate_node, graph_bounds, input_port_pos,
    node_card_height, node_rect, output_cluster_bounds, output_port_pos, sink_card_size, sink_rect,
};
use super::node_meta::{
    PBR_SINK_HEADER_COLOR, PbrChannel, category_of, default_output_port, input_slots,
    node_display_title, output_ports,
};
use super::preview::{pbr_channel_value, value_identity, value_to_thumb_image};

const BG_COLOR: Color32 = Color32::from_rgb(0x22, 0x23, 0x26);
const MINOR_GRID: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x30);
const MAJOR_GRID: Color32 = Color32::from_rgb(0x33, 0x36, 0x3C);
const CARD_BODY: Color32 = Color32::from_rgb(0x1B, 0x1C, 0x1F);
const WIRE_NORMAL: Color32 = Color32::from_rgb(0x9A, 0x9F, 0xA8);
const WIRE_ACTIVE_WHITE: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
const WIRE_ACTIVE_AMBER: Color32 = Color32::from_rgb(0xF0, 0xA8, 0x40);
const WIRE_GLOW: Color32 = Color32::from_rgba_premultiplied(0xF0, 0xA8, 0x40, 0x48);

/// Currently selected item inside the Material Studio.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    None,
    Node(String),
    OutputSink(PbrChannel),
}

/// Active output-port rubber-band drag gesture.
#[derive(Clone, Debug)]
pub struct ActiveWire {
    pub src_node: String,
    pub src_port: String,
    pub is_color: bool,
}

/// Active node drag gesture.
#[derive(Clone, Debug)]
pub struct DragNodeState {
    pub id: String,
    pub grab_offset_graph: Vec2,
}

/// Target of an open right-click context menu on the Node Graph canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanvasContextMenuTarget {
    Sink(PbrChannel),
    Node(String),
}

/// Floating context menu state anchored to a screen-space right-click position.
#[derive(Clone, Debug)]
pub struct CanvasContextMenu {
    pub target: CanvasContextMenuTarget,
    pub screen_pos: Pos2,
    pub last_rect: Option<Rect>,
}

/// Viewport transform and interaction state for the Node Graph canvas.
pub struct GraphCanvasState {
    pub pan: Vec2,
    pub zoom: f32,
    pub needs_initial_frame: bool,
    pub fit_all_requested: bool,
    pub focus_outputs_requested: bool,
    pub last_canvas_rect: Rect,
    pub wiring: Option<ActiveWire>,
    pub dragging_node: Option<DragNodeState>,
    pub context_menu: Option<CanvasContextMenu>,
    /// Per-node & sink GPU thumbnails keyed by `(eval_generation, Arc pointer identity)` to avoid ABA collisions.
    pub thumb_cache: HashMap<String, ((u64, usize), TextureHandle)>,
}

impl Default for GraphCanvasState {
    fn default() -> Self {
        Self {
            pan: vec2(40.0, 200.0),
            zoom: 0.85,
            needs_initial_frame: true,
            fit_all_requested: false,
            focus_outputs_requested: false,
            last_canvas_rect: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 420.0)),
            wiring: None,
            dragging_node: None,
            context_menu: None,
            thumb_cache: HashMap::new(),
        }
    }
}

impl GraphCanvasState {
    pub fn graph_to_screen(&self, origin: Pos2, p: Pos2) -> Pos2 {
        pos2(origin.x + self.pan.x + p.x * self.zoom, origin.y + self.pan.y + p.y * self.zoom)
    }

    pub fn screen_to_graph(&self, origin: Pos2, p: Pos2) -> Pos2 {
        pos2((p.x - origin.x - self.pan.x) / self.zoom, (p.y - origin.y - self.pan.y) / self.zoom)
    }

    /// Center graph-space `bounds` inside a viewport of `size`, clamping zoom to `min_z..=max_z`.
    pub fn frame_rect(&mut self, viewport_size: Vec2, bounds: Rect, min_z: f32, max_z: f32) {
        let pad = 44.0;
        let avail_w = (viewport_size.x - pad * 2.0).max(80.0);
        let avail_h = (viewport_size.y - pad * 2.0).max(80.0);
        let bw = bounds.width().max(NODE_WIDTH);
        let bh = bounds.height().max(120.0);
        let z = (avail_w / bw).min(avail_h / bh).clamp(min_z, max_z);
        self.zoom = z;
        let center_g = bounds.center();
        self.pan = vec2(
            viewport_size.x * 0.5 - center_g.x * z,
            viewport_size.y * 0.5 - center_g.y * z,
        );
    }

    /// Evict cached thumbnails belonging to node IDs that no longer exist in `graph`.
    pub fn prune_thumb_cache(&mut self, graph: &MaterialGraph) {
        self.thumb_cache.retain(|key, _| {
            PbrChannel::ALL.iter().any(|ch| ch.sink_id() == key)
                || graph.nodes.iter().any(|n| n.id == *key)
        });
    }
}

/// Output events produced by the Node Graph canvas during a frame.
#[derive(Default)]
pub struct CanvasEvents {
    pub graph_dirty: bool,
    pub node_moved: bool,
    pub selection_changed: bool,
    pub warning: Option<String>,
    pub bridge_action: Option<BridgeAction>,
}

/// Mutable bundle passed into [`show_graph_canvas`].
pub struct CanvasContext<'a> {
    pub graph: &'a mut MaterialGraph,
    pub positions: &'a mut HashMap<String, Pos2>,
    pub node_outputs: &'a HashMap<String, NodeOutput>,
    pub material: Option<&'a PbrMaterialSet>,
    pub eval_generation: u64,
    pub selected: &'a mut Selection,
    pub canvas: &'a mut GraphCanvasState,
    pub bridge: &'a BridgeViewSnapshot,
}

#[derive(Clone)]
enum HitTarget {
    OutputPort {
        node_id: String,
        port_key: String,
        is_color: bool,
    },
    InputPort {
        node_id: String,
        slot_key: String,
    },
    SinkInputPort {
        channel: PbrChannel,
    },
    NodeCard {
        node_id: String,
    },
    SinkCard {
        channel: PbrChannel,
    },
}

/// Render Pane 1: Top-Left Substance-Designer-style Node Graph canvas.
pub fn show_graph_canvas(ui: &mut Ui, rect: Rect, ctx: &mut CanvasContext<'_>) -> CanvasEvents {
    let mut events = CanvasEvents::default();
    let header_h = 26.0;
    let header_rect =
        Rect::from_min_max(rect.min, pos2(rect.max.x, (rect.min.y + header_h).min(rect.max.y)));
    let body_rect = Rect::from_min_max(pos2(rect.min.x, header_rect.max.y), rect.max);

    draw_graph_header(ui, header_rect, ctx.graph);
    ctx.canvas.last_canvas_rect = body_rect;
    apply_pending_framing(ctx, body_rect.size());

    let resp = ui.interact(body_rect, ui.scope_id().with("mat_graph_canvas"), Sense::click_and_drag());
    let origin = body_rect.min;
    handle_zoom(ui, &resp, body_rect, ctx.canvas);
    handle_keyboard_delete(ui, ctx, &mut events);

    let pointer = ui.input(|i| i.pointer.hover_pos());
    let hovered = pointer
        .filter(|p| body_rect.contains(*p))
        .and_then(|p| hit_test(p, origin, ctx));

    handle_pointer_interactions(ui, &resp, origin, pointer, hovered.as_ref(), ctx, &mut events);

    if ctx.canvas.thumb_cache.len() > ctx.graph.nodes.len() + PbrChannel::ALL.len() {
        ctx.canvas.prune_thumb_cache(ctx.graph);
    }

    let painter = ui.painter().with_clip_rect(body_rect);
    draw_grid(&painter, body_rect, ctx.canvas);
    draw_all_wires(&painter, origin, ctx);
    draw_all_nodes(ui.ctx(), &painter, body_rect, hovered.as_ref(), ctx);
    draw_all_sinks(ui.ctx(), &painter, body_rect, hovered.as_ref(), ctx);
    draw_rubber_band_wire(&painter, origin, pointer, ctx);
    if ctx.canvas.context_menu.is_none() {
        draw_port_tooltip(ui, hovered.as_ref(), ctx.graph);
    }
    draw_canvas_hud(&painter, body_rect, ctx.graph.nodes.len(), ctx.canvas.zoom);
    show_canvas_context_menu(ui, ctx, &mut events);

    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_rgb(0x16, 0x17, 0x1A)),
        StrokeKind::Inside,
    );
    events
}

fn draw_graph_header(ui: &mut Ui, header_rect: Rect, graph: &MaterialGraph) {
    let p = ui.painter();
    p.rect_filled(header_rect, CornerRadius::ZERO, Color32::from_rgb(0x2B, 0x2D, 0x30));
    p.line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(1.0, Color32::from_rgb(0x17, 0x18, 0x1B)),
    );
    let title = format!("节点图 (GRAPH) — {}", graph.name);
    p.text(
        pos2(header_rect.min.x + 10.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.0),
        Color32::from_rgb(232, 235, 240),
    );
}

fn apply_pending_framing(ctx: &mut CanvasContext<'_>, size: Vec2) {
    if size.x < 180.0 || size.y < 120.0 {
        return;
    }
    if ctx.canvas.needs_initial_frame {
        ctx.canvas.needs_initial_frame = false;
        if ctx.graph.nodes.len() > 45
            && let Some(bounds) = output_cluster_bounds(ctx.graph, ctx.positions)
        {
            ctx.canvas.frame_rect(size, bounds, 0.58, 0.88);
            return;
        }
        if let Some(bounds) = graph_bounds(ctx.graph, ctx.positions) {
            ctx.canvas.frame_rect(size, bounds, 0.30, 0.95);
        }
    } else if ctx.canvas.fit_all_requested {
        ctx.canvas.fit_all_requested = false;
        if let Some(bounds) = graph_bounds(ctx.graph, ctx.positions) {
            ctx.canvas.frame_rect(size, bounds, 0.28, 1.05);
        }
    } else if ctx.canvas.focus_outputs_requested {
        ctx.canvas.focus_outputs_requested = false;
        if let Some(bounds) = output_cluster_bounds(ctx.graph, ctx.positions) {
            ctx.canvas.frame_rect(size, bounds, 0.55, 0.92);
        }
    }
}

fn handle_zoom(ui: &Ui, resp: &egui::Response, body_rect: Rect, canvas: &mut GraphCanvasState) {
    if !resp.hovered() {
        return;
    }
    let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
    if scroll_y.abs() <= 0.1 {
        return;
    }
    let factor = (scroll_y * 0.0022).exp();
    let old_zoom = canvas.zoom;
    let new_zoom = (old_zoom * factor).clamp(0.18, 2.2);
    if (new_zoom - old_zoom).abs() < 1e-5 {
        return;
    }
    let anchor = ui
        .input(|i| i.pointer.hover_pos())
        .unwrap_or_else(|| body_rect.center());
    let g_before = canvas.screen_to_graph(body_rect.min, anchor);
    canvas.zoom = new_zoom;
    canvas.pan = vec2(
        anchor.x - body_rect.min.x - g_before.x * new_zoom,
        anchor.y - body_rect.min.y - g_before.y * new_zoom,
    );
}

fn handle_keyboard_delete(ui: &Ui, ctx: &mut CanvasContext<'_>, events: &mut CanvasEvents) {
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    let pressed = ui.input(|i| i.key_pressed(egui::Key::Delete));
    if !pressed {
        return;
    }
    if let Selection::Node(id) = ctx.selected.clone()
        && delete_node(ctx.graph, ctx.positions, &id)
    {
        *ctx.selected = Selection::None;
        events.graph_dirty = true;
        events.selection_changed = true;
    }
}

fn handle_pointer_interactions(
    ui: &Ui,
    resp: &egui::Response,
    origin: Pos2,
    pointer: Option<Pos2>,
    hovered: Option<&HitTarget>,
    ctx: &mut CanvasContext<'_>,
    events: &mut CanvasEvents,
) {
    let (primary_pressed, primary_down, primary_released, secondary_clicked, middle_down, delta) =
        ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.secondary_clicked(),
                i.pointer.middle_down(),
                i.pointer.delta(),
            )
        });

    // Middle-mouse drag always pans smoothly.
    if resp.hovered() && middle_down {
        ctx.canvas.pan += delta;
    }

    // Right-click on an input port immediately disconnects it; on a node/sink card opens the
    // context menu for PS live refinement, PBR assignment, duplicate & delete.
    if secondary_clicked && resp.hovered() {
        handle_secondary_click(pointer, hovered, ctx, events);
    }

    let pointer_in_menu = pointer.is_some_and(|p| {
        ctx.canvas
            .context_menu
            .as_ref()
            .and_then(|m| m.last_rect)
            .is_some_and(|r| r.contains(p))
    });

    // Primary press begins wiring, node dragging, selection, or canvas panning.
    if primary_pressed && !pointer_in_menu {
        ctx.canvas.context_menu = None;
        if resp.hovered()
            && let Some(p) = pointer
        {
            handle_primary_press(p, origin, hovered, ctx, events);
        }
    }

    // Ongoing drags
    if primary_down {
        if let Some(drag) = &ctx.canvas.dragging_node {
            if let Some(p) = pointer {
                let g = ctx.canvas.screen_to_graph(origin, p);
                let next_pos = g - drag.grab_offset_graph;
                let prev = ctx.positions.insert(drag.id.clone(), next_pos);
                if prev != Some(next_pos) {
                    events.node_moved = true;
                }
            }
        } else if ctx.canvas.wiring.is_none() && resp.dragged_by(egui::PointerButton::Primary) {
            ctx.canvas.pan += delta;
        }
    }

    // Release finishes wiring or node drag.
    if primary_released {
        ctx.canvas.dragging_node = None;
        if let Some(wire) = ctx.canvas.wiring.take() {
            finish_wire_drop(&wire, hovered, ctx, events);
        }
    }
}

fn handle_secondary_click(
    pointer: Option<Pos2>,
    hovered: Option<&HitTarget>,
    ctx: &mut CanvasContext<'_>,
    events: &mut CanvasEvents,
) {
    match hovered {
        Some(HitTarget::InputPort { node_id, slot_key }) => {
            ctx.canvas.context_menu = None;
            if disconnect_node_slot(ctx.graph, node_id, slot_key) {
                events.graph_dirty = true;
            }
        }
        Some(HitTarget::SinkInputPort { channel }) => {
            ctx.canvas.context_menu = None;
            let slot = channel.get_mut(&mut ctx.graph.outputs);
            if slot.take().is_some() {
                events.graph_dirty = true;
            }
        }
        Some(HitTarget::SinkCard { channel }) => {
            if *ctx.selected != Selection::OutputSink(*channel) {
                *ctx.selected = Selection::OutputSink(*channel);
                events.selection_changed = true;
            }
            if let Some(p) = pointer {
                ctx.canvas.context_menu = Some(CanvasContextMenu {
                    target: CanvasContextMenuTarget::Sink(*channel),
                    screen_pos: p,
                    last_rect: None,
                });
            }
        }
        Some(HitTarget::NodeCard { node_id }) => {
            if *ctx.selected != Selection::Node(node_id.clone()) {
                *ctx.selected = Selection::Node(node_id.clone());
                events.selection_changed = true;
            }
            if let Some(p) = pointer {
                ctx.canvas.context_menu = Some(CanvasContextMenu {
                    target: CanvasContextMenuTarget::Node(node_id.clone()),
                    screen_pos: p,
                    last_rect: None,
                });
            }
        }
        _ => {
            ctx.canvas.context_menu = None;
        }
    }
}

fn handle_primary_press(
    pointer: Pos2,
    origin: Pos2,
    hovered: Option<&HitTarget>,
    ctx: &mut CanvasContext<'_>,
    events: &mut CanvasEvents,
) {
    match hovered {
        Some(HitTarget::OutputPort {
            node_id,
            port_key,
            is_color,
        }) => {
            ctx.canvas.wiring = Some(ActiveWire {
                src_node: node_id.clone(),
                src_port: port_key.clone(),
                is_color: *is_color,
            });
            if *ctx.selected != Selection::Node(node_id.clone()) {
                *ctx.selected = Selection::Node(node_id.clone());
                events.selection_changed = true;
            }
        }
        Some(HitTarget::NodeCard { node_id }) => {
            let g_ptr = ctx.canvas.screen_to_graph(origin, pointer);
            let card_pos = ctx.positions.get(node_id).copied().unwrap_or(Pos2::ZERO);
            ctx.canvas.dragging_node = Some(DragNodeState {
                id: node_id.clone(),
                grab_offset_graph: g_ptr - card_pos,
            });
            if *ctx.selected != Selection::Node(node_id.clone()) {
                *ctx.selected = Selection::Node(node_id.clone());
                events.selection_changed = true;
            }
        }
        Some(HitTarget::SinkCard { channel }) => {
            let sink_id = channel.sink_id().to_string();
            let g_ptr = ctx.canvas.screen_to_graph(origin, pointer);
            let card_pos = ctx.positions.get(&sink_id).copied().unwrap_or(Pos2::ZERO);
            ctx.canvas.dragging_node = Some(DragNodeState {
                id: sink_id,
                grab_offset_graph: g_ptr - card_pos,
            });
            if *ctx.selected != Selection::OutputSink(*channel) {
                *ctx.selected = Selection::OutputSink(*channel);
                events.selection_changed = true;
            }
        }
        Some(HitTarget::InputPort { node_id, .. }) => {
            if *ctx.selected != Selection::Node(node_id.clone()) {
                *ctx.selected = Selection::Node(node_id.clone());
                events.selection_changed = true;
            }
        }
        Some(HitTarget::SinkInputPort { channel })
            if *ctx.selected != Selection::OutputSink(*channel) =>
        {
            *ctx.selected = Selection::OutputSink(*channel);
            events.selection_changed = true;
        }
        Some(HitTarget::SinkInputPort { .. }) | None => {}
    }
}

fn finish_wire_drop(
    wire: &ActiveWire,
    hovered: Option<&HitTarget>,
    ctx: &mut CanvasContext<'_>,
    events: &mut CanvasEvents,
) {
    match hovered {
        Some(HitTarget::InputPort { node_id, slot_key }) => {
            match connect_node_wire(
                ctx.graph,
                &wire.src_node,
                Some(wire.src_port.as_str()),
                node_id,
                slot_key,
            ) {
                Ok(()) => events.graph_dirty = true,
                Err(msg) => events.warning = Some(msg),
            }
        }
        Some(HitTarget::SinkInputPort { channel }) => {
            connect_sink_wire(
                ctx.graph,
                &wire.src_node,
                Some(wire.src_port.as_str()),
                *channel,
            );
            events.graph_dirty = true;
        }
        _ => {}
    }
}

fn hit_test(pointer: Pos2, origin: Pos2, ctx: &CanvasContext<'_>) -> Option<HitTarget> {
    let port_r = (7.5 * ctx.canvas.zoom).clamp(6.0, 12.0);
    // 1. Check sink ports first (topmost layer).
    for ch in PbrChannel::ALL {
        if let Some(&pos) = ctx.positions.get(ch.sink_id()) {
            let p_g = input_port_pos(pos, sink_card_size().y, 0, 1);
            if ctx.canvas.graph_to_screen(origin, p_g).distance(pointer) <= port_r {
                return Some(HitTarget::SinkInputPort { channel: ch });
            }
        }
    }
    // 2. Check node ports (reverse draw order).
    for node in ctx.graph.nodes.iter().rev() {
        let Some(&pos) = ctx.positions.get(&node.id) else {
            continue;
        };
        let card_h = node_card_height(node);
        let outs = output_ports(&node.op);
        for (i, port) in outs.iter().enumerate() {
            let p_g = output_port_pos(pos, card_h, i, outs.len());
            if ctx.canvas.graph_to_screen(origin, p_g).distance(pointer) <= port_r {
                return Some(HitTarget::OutputPort {
                    node_id: node.id.clone(),
                    port_key: port.key.to_string(),
                    is_color: port.color_hint,
                });
            }
        }
        let ins = input_slots(&node.op);
        for (i, slot) in ins.iter().enumerate() {
            let p_g = input_port_pos(pos, card_h, i, ins.len());
            if ctx.canvas.graph_to_screen(origin, p_g).distance(pointer) <= port_r {
                return Some(HitTarget::InputPort {
                    node_id: node.id.clone(),
                    slot_key: slot.key.to_string(),
                });
            }
        }
    }
    // 3. Check sink card bodies.
    for ch in PbrChannel::ALL.iter().rev() {
        if let Some(&pos) = ctx.positions.get(ch.sink_id()) {
            let r = screen_rect(origin, ctx.canvas, sink_rect(pos));
            if r.contains(pointer) {
                return Some(HitTarget::SinkCard { channel: *ch });
            }
        }
    }
    // 4. Check node card bodies.
    for node in ctx.graph.nodes.iter().rev() {
        if let Some(&pos) = ctx.positions.get(&node.id) {
            let r = screen_rect(origin, ctx.canvas, node_rect(pos, node));
            if r.contains(pointer) {
                return Some(HitTarget::NodeCard {
                    node_id: node.id.clone(),
                });
            }
        }
    }
    None
}

fn draw_grid(painter: &egui::Painter, rect: Rect, canvas: &GraphCanvasState) {
    painter.rect_filled(rect, CornerRadius::ZERO, BG_COLOR);
    let minor = 24.0 * canvas.zoom;
    let major = 120.0 * canvas.zoom;
    if minor >= 7.0 {
        draw_grid_lines(painter, rect, canvas.pan, minor, Stroke::new(1.0, MINOR_GRID));
    }
    if major >= 16.0 {
        draw_grid_lines(painter, rect, canvas.pan, major, Stroke::new(1.0, MAJOR_GRID));
    }
}

fn draw_grid_lines(painter: &egui::Painter, rect: Rect, pan: Vec2, step: f32, stroke: Stroke) {
    let ox = pan.x.rem_euclid(step);
    let mut x = rect.min.x + ox;
    while x <= rect.max.x {
        painter.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], stroke);
        x += step;
    }
    let oy = pan.y.rem_euclid(step);
    let mut y = rect.min.y + oy;
    while y <= rect.max.y {
        painter.line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], stroke);
        y += step;
    }
}

fn draw_all_wires(painter: &egui::Painter, origin: Pos2, ctx: &CanvasContext<'_>) {
    let node_lookup: HashMap<&str, &NodeDef> =
        ctx.graph.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut active_wires: Vec<(Pos2, Pos2, Color32)> = Vec::new();

    // Regular node-to-node wires
    for dst in &ctx.graph.nodes {
        let Some(&dst_pos) = ctx.positions.get(&dst.id) else {
            continue;
        };
        let dst_h = node_card_height(dst);
        let slots = input_slots(&dst.op);
        for (slot_idx, slot) in slots.iter().enumerate() {
            let Some(in_ref) = dst.inputs.get(slot.key) else {
                continue;
            };
            let Some(p0) = resolve_output_screen_pos(
                &in_ref.node,
                in_ref.port.as_deref(),
                origin,
                &node_lookup,
                ctx,
            ) else {
                continue;
            };
            let p1 = ctx
                .canvas
                .graph_to_screen(origin, input_port_pos(dst_pos, dst_h, slot_idx, slots.len()));

            let sel_src = matches!(&*ctx.selected, Selection::Node(id) if id == &in_ref.node);
            let sel_dst = matches!(&*ctx.selected, Selection::Node(id) if id == &dst.id);
            if sel_src || sel_dst {
                let col = if sel_dst { WIRE_ACTIVE_WHITE } else { WIRE_ACTIVE_AMBER };
                active_wires.push((p0, p1, col));
            } else {
                draw_bezier_wire(painter, p0, p1, Stroke::new(1.5, WIRE_NORMAL), false);
            }
        }
    }

    // Wires feeding the 6 PBR Output Sinks
    let sink_h = sink_card_size().y;
    for ch in PbrChannel::ALL {
        let Some(in_ref) = ch.get_ref(&ctx.graph.outputs) else {
            continue;
        };
        let Some(&sink_pos) = ctx.positions.get(ch.sink_id()) else {
            continue;
        };
        let Some(p0) = resolve_output_screen_pos(
            &in_ref.node,
            in_ref.port.as_deref(),
            origin,
            &node_lookup,
            ctx,
        ) else {
            continue;
        };
        let p1 = ctx
            .canvas
            .graph_to_screen(origin, input_port_pos(sink_pos, sink_h, 0, 1));
        let sel_src = matches!(&*ctx.selected, Selection::Node(id) if id == &in_ref.node);
        let sel_sink = matches!(*ctx.selected, Selection::OutputSink(c) if c == ch);
        if sel_src || sel_sink {
            active_wires.push((p0, p1, WIRE_ACTIVE_AMBER));
        } else {
            draw_bezier_wire(painter, p0, p1, Stroke::new(1.6, WIRE_NORMAL), false);
        }
    }

    // Draw selected wires on top with crisp Substance glow
    for (p0, p1, col) in active_wires {
        draw_bezier_wire(painter, p0, p1, Stroke::new(2.6, col), true);
    }
}

fn resolve_output_screen_pos(
    src_id: &str,
    port_opt: Option<&str>,
    origin: Pos2,
    node_lookup: &HashMap<&str, &NodeDef>,
    ctx: &CanvasContext<'_>,
) -> Option<Pos2> {
    let src_node = node_lookup.get(src_id)?;
    let &src_pos = ctx.positions.get(src_id)?;
    let src_h = node_card_height(src_node);
    let ports = output_ports(&src_node.op);
    let target_key = port_opt.unwrap_or_else(|| default_output_port(&src_node.op));
    let port_idx = ports.iter().position(|p| p.key == target_key).unwrap_or(0);
    let p_g = output_port_pos(src_pos, src_h, port_idx, ports.len());
    Some(ctx.canvas.graph_to_screen(origin, p_g))
}

fn draw_bezier_wire(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    stroke: Stroke,
    with_glow: bool,
) {
    let dx = ((p1.x - p0.x).abs() * 0.48).clamp(32.0, 180.0);
    let c0 = pos2(p0.x + dx, p0.y);
    let c1 = pos2(p1.x - dx, p1.y);
    let steps = 22usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0.x + 3.0 * u * u * t * c0.x + 3.0 * u * t * t * c1.x + t * t * t * p1.x;
        let y = u * u * u * p0.y + 3.0 * u * u * t * c0.y + 3.0 * u * t * t * c1.y + t * t * t * p1.y;
        pts.push(pos2(x, y));
    }
    if with_glow {
        painter.add(Shape::line(pts.clone(), Stroke::new(stroke.width + 3.0, WIRE_GLOW)));
    }
    painter.add(Shape::line(pts, stroke));
}

fn draw_rubber_band_wire(
    painter: &egui::Painter,
    origin: Pos2,
    pointer: Option<Pos2>,
    ctx: &CanvasContext<'_>,
) {
    let Some(wire) = &ctx.canvas.wiring else {
        return;
    };
    let Some(end) = pointer else {
        return;
    };
    let node_lookup: HashMap<&str, &NodeDef> =
        ctx.graph.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    if let Some(start) = resolve_output_screen_pos(
        &wire.src_node,
        Some(wire.src_port.as_str()),
        origin,
        &node_lookup,
        ctx,
    ) {
        draw_bezier_wire(painter, start, end, Stroke::new(2.4, WIRE_ACTIVE_AMBER), true);
    }
}

fn draw_all_nodes(
    egui_ctx: &egui::Context,
    painter: &egui::Painter,
    body_rect: Rect,
    hovered: Option<&HitTarget>,
    ctx: &mut CanvasContext<'_>,
) {
    let origin = body_rect.min;
    let zoom = ctx.canvas.zoom;
    let res = ctx.graph.resolution;
    let view_cull = body_rect.expand(48.0);

    for node in &ctx.graph.nodes {
        let Some(&pos) = ctx.positions.get(&node.id) else {
            continue;
        };
        let card_h = node_card_height(node);
        let r = screen_rect(origin, ctx.canvas, Rect::from_min_size(pos, vec2(NODE_WIDTH, card_h)));
        if !r.intersects(view_cull) {
            continue;
        }
        let selected = matches!(&*ctx.selected, Selection::Node(id) if id == &node.id);
        let tex_id = ensure_node_thumb(
            egui_ctx,
            &node.id,
            ctx.node_outputs,
            ctx.eval_generation,
            &mut ctx.canvas.thumb_cache,
        );
        let is_color = ctx
            .node_outputs
            .get(&node.id)
            .and_then(|o| o.resolve(&node.id, None).ok())
            .is_some_and(|v| v.is_color());
        let header_col = category_of(&node.op).header_color();
        let is_live_ps = matches!(node.op, NodeOp::LiveImage { .. });
        let has_live_link = ctx.bridge.node_links.contains_key(&node.id)
            || matches!(
                &node.op,
                NodeOp::LiveImage { asset_id, .. } if ctx.bridge.asset_links.contains_key(asset_id)
            );
        let footer = format!("{}×{} · {}", res, res, if is_color { "色彩" } else { "灰度" });
        draw_card_frame(
            painter,
            &CardDrawParams {
                rect: r,
                zoom,
                header_col,
                title: node_display_title(&node.op),
                footer: &footer,
                tex_id,
                selected,
                is_live_ps,
                has_live_link,
            },
        );
        draw_node_sockets(painter, origin, pos, card_h, node, hovered, ctx.canvas);
    }
}

fn draw_all_sinks(
    egui_ctx: &egui::Context,
    painter: &egui::Painter,
    body_rect: Rect,
    hovered: Option<&HitTarget>,
    ctx: &mut CanvasContext<'_>,
) {
    let origin = body_rect.min;
    let zoom = ctx.canvas.zoom;
    let res = ctx.graph.resolution;
    let view_cull = body_rect.expand(48.0);
    let sz = sink_card_size();

    for ch in PbrChannel::ALL {
        let sink_id = ch.sink_id();
        let Some(&pos) = ctx.positions.get(sink_id) else {
            continue;
        };
        let r = screen_rect(origin, ctx.canvas, Rect::from_min_size(pos, sz));
        if !r.intersects(view_cull) {
            continue;
        }
        let selected = matches!(*ctx.selected, Selection::OutputSink(c) if c == ch);
        let tex_id = ensure_sink_thumb(
            egui_ctx,
            ch,
            ctx.material,
            ctx.eval_generation,
            &mut ctx.canvas.thumb_cache,
        );
        let has_live_link = ctx.bridge.sink_links.contains_key(&ch);
        let footer = format!("{}×{} · {}", res, res, if ch.is_color() { "色彩" } else { "灰度" });
        draw_card_frame(
            painter,
            &CardDrawParams {
                rect: r,
                zoom,
                header_col: PBR_SINK_HEADER_COLOR,
                title: ch.card_header(),
                footer: &footer,
                tex_id,
                selected,
                is_live_ps: false,
                has_live_link,
            },
        );
        let p_in = ctx
            .canvas
            .graph_to_screen(origin, input_port_pos(pos, sz.y, 0, 1));
        let is_hov = matches!(hovered, Some(HitTarget::SinkInputPort { channel }) if *channel == ch);
        let connected = ch.get_ref(&ctx.graph.outputs).is_some();
        draw_socket(painter, p_in, zoom, ch.is_color(), connected, is_hov, ctx.canvas.wiring.is_some());
    }
}

struct CardDrawParams<'a> {
    rect: Rect,
    zoom: f32,
    header_col: Color32,
    title: &'a str,
    footer: &'a str,
    tex_id: Option<egui::TextureId>,
    selected: bool,
    is_live_ps: bool,
    has_live_link: bool,
}

fn draw_card_frame(painter: &egui::Painter, params: &CardDrawParams<'_>) {
    let r = params.rect;
    let zoom = params.zoom;
    let header_col = params.header_col;
    let title = params.title;
    let footer = params.footer;
    let tex_id = params.tex_id;
    let selected = params.selected;
    let rounding = CornerRadius::same(3);
    // Soft drop shadow
    painter.rect_filled(
        r.translate(vec2(2.0, 3.0)),
        rounding,
        Color32::from_rgba_unmultiplied(0, 0, 0, 95),
    );
    // Card body
    painter.rect_filled(r, rounding, CARD_BODY);
    // Category header bar
    let hh = (NODE_HEADER_H * zoom).min(r.height() * 0.4);
    let header_r = Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + hh));
    painter.rect_filled(
        header_r,
        CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 },
        header_col,
    );
    if zoom >= 0.36 {
        let font_sz = (11.0 * zoom).clamp(7.5, 13.5);
        if params.is_live_ps {
            let pill_w = (20.0 * zoom).clamp(13.0, 26.0);
            let left_pad = 4.0 * zoom + pill_w + 4.0 * zoom;
            let right_pad = if params.has_live_link { 14.0 * zoom } else { 4.0 * zoom };
            let clip_r = Rect::from_min_max(
                pos2(header_r.min.x + left_pad, header_r.min.y),
                pos2((header_r.max.x - right_pad).max(header_r.min.x + left_pad), header_r.max.y),
            );
            painter.with_clip_rect(clip_r).text(
                pos2(clip_r.min.x, header_r.center().y),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(font_sz),
                Color32::from_rgb(245, 247, 250),
            );
        } else {
            let clip_r = header_r.shrink2(vec2(4.0 * zoom, 0.0));
            painter.with_clip_rect(clip_r).text(
                header_r.center(),
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(font_sz),
                Color32::from_rgb(245, 247, 250),
            );
        }
    }
    if params.is_live_ps && zoom >= 0.36 {
        let pill_w = (20.0 * zoom).clamp(13.0, 26.0);
        let pill_h = (13.0 * zoom).clamp(8.5, 16.0);
        let pill_r = Rect::from_min_size(
            pos2(header_r.min.x + 4.0 * zoom, header_r.center().y - pill_h * 0.5),
            vec2(pill_w, pill_h),
        );
        painter.rect_filled(pill_r, CornerRadius::same(3), Color32::from_rgb(0x88, 0x5B, 0xE6));
        painter.rect_stroke(
            pill_r,
            CornerRadius::same(3),
            Stroke::new(1.0, Color32::from_rgb(0xC9, 0xB0, 0xFF)),
            StrokeKind::Inside,
        );
        painter.text(
            pill_r.center(),
            Align2::CENTER_CENTER,
            "PS",
            FontId::proportional((8.5 * zoom).clamp(6.5, 11.0)),
            Color32::WHITE,
        );
    }
    if params.has_live_link && zoom >= 0.30 {
        let dot_r = (3.8 * zoom).clamp(2.4, 5.2);
        let dot_c = pos2(header_r.max.x - 7.5 * zoom, header_r.center().y);
        painter.circle_filled(
            dot_c,
            dot_r + 1.6,
            Color32::from_rgba_unmultiplied(166, 124, 255, 135),
        );
        painter.circle_filled(dot_c, dot_r, Color32::from_rgb(0x4C, 0xE6, 0x9B));
    }

    // Center thumbnail preview
    let fh = (NODE_FOOTER_H * zoom).min(r.height() * 0.25);
    let body_r = Rect::from_min_max(pos2(r.min.x, header_r.max.y), pos2(r.max.x, r.max.y - fh));
    let thumb_side = (NODE_THUMB_SIZE * zoom)
        .min(body_r.width() - 8.0 * zoom)
        .min(body_r.height() - 4.0 * zoom)
        .max(4.0);
    let thumb_r = Rect::from_center_size(body_r.center(), vec2(thumb_side, thumb_side));
    if let Some(tid) = tex_id {
        painter.image(
            tid,
            thumb_r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.rect_filled(thumb_r, CornerRadius::ZERO, Color32::from_rgb(0x14, 0x15, 0x18));
        if zoom >= 0.45 {
            painter.text(
                thumb_r.center(),
                Align2::CENTER_CENTER,
                "待连接",
                FontId::proportional((10.0 * zoom).clamp(7.0, 11.5)),
                Color32::from_rgb(130, 135, 145),
            );
        }
    }
    painter.rect_stroke(
        thumb_r,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_rgb(0x0E, 0x0F, 0x12)),
        StrokeKind::Outside,
    );

    // Bottom metadata line
    if zoom >= 0.42 {
        let foot_r = Rect::from_min_max(pos2(r.min.x, r.max.y - fh), r.max);
        painter.text(
            foot_r.center(),
            Align2::CENTER_CENTER,
            footer,
            FontId::proportional((9.5 * zoom).clamp(7.0, 11.5)),
            Color32::from_rgb(165, 170, 180),
        );
    }

    // Crisp outer border or Substance double white selection border!
    if selected {
        painter.rect_stroke(
            r.expand(2.5),
            CornerRadius::same(4),
            Stroke::new(2.2, Color32::WHITE),
            StrokeKind::Outside,
        );
        painter.rect_stroke(
            r,
            rounding,
            Stroke::new(1.2, Color32::from_rgb(0xF0, 0xA8, 0x40)),
            StrokeKind::Inside,
        );
    } else if params.is_live_ps {
        painter.rect_stroke(
            r,
            rounding,
            Stroke::new(1.5, Color32::from_rgb(0x9A, 0x6F, 0xF2)),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_stroke(
            r,
            rounding,
            Stroke::new(1.0, Color32::from_rgb(0x10, 0x11, 0x14)),
            StrokeKind::Inside,
        );
    }
}

fn draw_node_sockets(
    painter: &egui::Painter,
    origin: Pos2,
    pos: Pos2,
    card_h: f32,
    node: &NodeDef,
    hovered: Option<&HitTarget>,
    canvas: &GraphCanvasState,
) {
    let zoom = canvas.zoom;
    let ins = input_slots(&node.op);
    for (i, slot) in ins.iter().enumerate() {
        let p = canvas.graph_to_screen(origin, input_port_pos(pos, card_h, i, ins.len()));
        let is_hov = matches!(
            hovered,
            Some(HitTarget::InputPort { node_id, slot_key }) if node_id == &node.id && slot_key == slot.key
        );
        let connected = node.inputs.contains_key(slot.key);
        draw_socket(painter, p, zoom, slot.color_hint, connected, is_hov, canvas.wiring.is_some());
    }
    let outs = output_ports(&node.op);
    for (i, port) in outs.iter().enumerate() {
        let p = canvas.graph_to_screen(origin, output_port_pos(pos, card_h, i, outs.len()));
        let is_hov = matches!(
            hovered,
            Some(HitTarget::OutputPort { node_id, port_key, .. }) if node_id == &node.id && port_key == port.key
        );
        draw_socket(painter, p, zoom, port.color_hint, true, is_hov, false);
    }
}

fn draw_socket(
    painter: &egui::Painter,
    center: Pos2,
    zoom: f32,
    is_color: bool,
    connected: bool,
    hovered: bool,
    is_wire_drop_target: bool,
) {
    let base_r = (5.0 * zoom).clamp(3.2, 7.2);
    let r = if hovered { base_r + 1.8 } else { base_r };
    let fill = if hovered && is_wire_drop_target {
        Color32::from_rgb(0x4C, 0xD9, 0x7B)
    } else if is_color {
        Color32::from_rgb(0xE8, 0xA3, 0x38)
    } else if connected {
        Color32::from_rgb(0xD4, 0xD8, 0xE0)
    } else {
        Color32::from_rgb(0x52, 0x56, 0x60)
    };
    painter.circle_filled(center, r, fill);
    painter.circle_stroke(
        center,
        r,
        Stroke::new(1.2, Color32::from_rgb(0x14, 0x15, 0x18)),
    );
}

fn ensure_node_thumb(
    egui_ctx: &egui::Context,
    node_id: &str,
    node_outputs: &HashMap<String, NodeOutput>,
    eval_generation: u64,
    cache: &mut HashMap<String, ((u64, usize), TextureHandle)>,
) -> Option<egui::TextureId> {
    let val = node_outputs.get(node_id)?.resolve(node_id, None).ok()?;
    let ident = (eval_generation, value_identity(val));
    if let Some((cached_id, handle)) = cache.get(node_id)
        && *cached_id == ident
    {
        return Some(handle.id());
    }
    let img = value_to_thumb_image(val, 64);
    let tex_id = match cache.get_mut(node_id) {
        Some((cached_id, handle)) => {
            handle.set(img, TextureOptions::LINEAR);
            *cached_id = ident;
            handle.id()
        }
        None => {
            let handle = egui_ctx.load_texture(
                format!("mat_node_thumb_{node_id}"),
                img,
                TextureOptions::LINEAR,
            );
            let tid = handle.id();
            cache.insert(node_id.to_string(), (ident, handle));
            tid
        }
    };
    Some(tex_id)
}

fn ensure_sink_thumb(
    egui_ctx: &egui::Context,
    ch: PbrChannel,
    material: Option<&PbrMaterialSet>,
    eval_generation: u64,
    cache: &mut HashMap<String, ((u64, usize), TextureHandle)>,
) -> Option<egui::TextureId> {
    let mat = material?;
    let val = pbr_channel_value(mat, ch);
    let key = ch.sink_id();
    let ident = (eval_generation, value_identity(&val));
    if let Some((cached_id, handle)) = cache.get(key)
        && *cached_id == ident
    {
        return Some(handle.id());
    }
    let img = value_to_thumb_image(&val, 64);
    let tex_id = match cache.get_mut(key) {
        Some((cached_id, handle)) => {
            handle.set(img, TextureOptions::LINEAR);
            *cached_id = ident;
            handle.id()
        }
        None => {
            let handle = egui_ctx.load_texture(
                format!("mat_sink_thumb_{key}"),
                img,
                TextureOptions::LINEAR,
            );
            let tid = handle.id();
            cache.insert(key.to_string(), (ident, handle));
            tid
        }
    };
    Some(tex_id)
}

fn draw_port_tooltip(ui: &Ui, hovered: Option<&HitTarget>, graph: &MaterialGraph) {
    let tip = match hovered {
        Some(HitTarget::InputPort { node_id, slot_key }) => {
            let label = graph
                .nodes
                .iter()
                .find(|n| n.id == *node_id)
                .and_then(|n| input_slots(&n.op).iter().find(|s| s.key == *slot_key))
                .map_or(slot_key.as_str(), |s| s.label);
            Some(format!("输入端口: {label} ({slot_key}) · 右键断开连接"))
        }
        Some(HitTarget::OutputPort {
            node_id, port_key, ..
        }) => {
            let label = graph
                .nodes
                .iter()
                .find(|n| n.id == *node_id)
                .and_then(|n| output_ports(&n.op).iter().find(|p| p.key == *port_key))
                .map_or(port_key.as_str(), |p| p.label);
            Some(format!("输出端口: {label} ({port_key}) · 拖拽到目标端口连线"))
        }
        Some(HitTarget::SinkInputPort { channel }) => Some(format!(
            "PBR 输出槽: {} · 拖入连线 / 右键断开",
            channel.card_header()
        )),
        _ => None,
    };
    if let Some(text) = tip {
        egui::Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            egui::Id::unique("mat_port_tip"),
            egui::PopupAnchor::Pointer,
        )
        .show(|ui| {
            ui.label(text);
        });
    }
}

fn draw_canvas_hud(painter: &egui::Painter, rect: Rect, node_count: usize, zoom: f32) {
    let text = format!(
        "缩放 {:.0}% · {node_count} 个节点 · 拖拽空白平移 / 滚轮缩放 / 拖拽端口连线 / 右键节点或输出槽 PS 精修",
        zoom * 100.0
    );
    painter.text(
        pos2(rect.min.x + 10.0, rect.max.y - 10.0),
        Align2::LEFT_BOTTOM,
        text,
        FontId::proportional(11.0),
        Color32::from_rgba_unmultiplied(185, 190, 200, 190),
    );
}

fn show_canvas_context_menu(ui: &mut Ui, ctx: &mut CanvasContext<'_>, events: &mut CanvasEvents) {
    let Some(menu_snapshot) = ctx.canvas.context_menu.clone() else {
        return;
    };
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.canvas.context_menu = None;
        return;
    }

    let mut close_menu = false;
    let area_resp = egui::Area::new(egui::Id::unique("mat_canvas_ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu_snapshot.screen_pos)
        .constrain(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style())
                .fill(Color32::from_rgb(0x28, 0x2A, 0x2F))
                .stroke(Stroke::new(1.0, Color32::from_rgb(0x45, 0x49, 0x54)))
                .corner_radius(CornerRadius::same(4))
                .show(ui, |ui| {
                    ui.set_min_width(210.0);
                    match &menu_snapshot.target {
                        CanvasContextMenuTarget::Sink(ch) => {
                            close_menu = draw_sink_context_menu(ui, *ch, ctx, events);
                        }
                        CanvasContextMenuTarget::Node(node_id) => {
                            close_menu = draw_node_context_menu(ui, node_id, ctx, events);
                        }
                    }
                });
        });

    let clicked_outside = ui.input(|i| {
        i.pointer.primary_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !area_resp.response.rect.contains(p))
    });
    if close_menu || clicked_outside {
        ctx.canvas.context_menu = None;
    } else if let Some(menu) = ctx.canvas.context_menu.as_mut() {
        menu.last_rect = Some(area_resp.response.rect);
    }
}

fn draw_sink_context_menu(
    ui: &mut Ui,
    ch: PbrChannel,
    ctx: &mut CanvasContext<'_>,
    events: &mut CanvasEvents,
) -> bool {
    ui.label(
        RichText::new(ch.card_header())
            .strong()
            .size(11.5)
            .color(Color32::from_rgb(185, 225, 210)),
    );
    ui.separator();

    let link = ctx.bridge.sink_links.get(&ch).cloned();
    let refine_label = if link.is_some() {
        "跳转到已联动的 PS 文档"
    } else {
        "在图像编辑(PS)中精修此贴图"
    };
    if ui.button(refine_label).clicked() {
        events.bridge_action = Some(BridgeAction::SendSinkToPhoto(ch));
        return true;
    }
    if let Some(status) = link {
        if ui.button("立即从 PS 同步最新画面").clicked() {
            events.bridge_action = Some(BridgeAction::SyncDocNow(status.doc_id));
            return true;
        }
        if ui.button("解除 PS 联动").clicked() {
            events.bridge_action = Some(BridgeAction::UnlinkSink(ch));
            return true;
        }
    }
    if ch.get_ref(&ctx.graph.outputs).is_some() {
        ui.separator();
        if ui.button("断开输出连线").clicked() {
            *ch.get_mut(&mut ctx.graph.outputs) = None;
            events.graph_dirty = true;
            return true;
        }
    }
    false
}

fn draw_node_context_menu(
    ui: &mut Ui,
    node_id: &str,
    ctx: &mut CanvasContext<'_>,
    events: &mut CanvasEvents,
) -> bool {
    let Some(node_snapshot) = ctx.graph.nodes.iter().find(|n| n.id == node_id).cloned() else {
        return true;
    };
    ui.label(
        RichText::new(format!("{} ({})", node_display_title(&node_snapshot.op), node_id))
            .strong()
            .size(11.5)
            .color(Color32::from_rgb(220, 225, 236)),
    );
    ui.separator();

    let is_live = matches!(node_snapshot.op, NodeOp::LiveImage { .. });
    let link = match &node_snapshot.op {
        NodeOp::LiveImage { asset_id, .. } => ctx
            .bridge
            .asset_links
            .get(asset_id)
            .or_else(|| ctx.bridge.node_links.get(node_id))
            .cloned(),
        _ => ctx.bridge.node_links.get(node_id).cloned(),
    };

    let edit_label = if is_live {
        "在图像编辑(PS)中继续编辑"
    } else if link.is_some() {
        "跳转到已联动的 PS 文档"
    } else {
        "在图像编辑(PS)中精修此节点"
    };
    if ui.button(edit_label).clicked() {
        events.bridge_action = Some(BridgeAction::SendNodeToPhoto(node_id.to_string()));
        return true;
    }
    if let Some(status) = link {
        if ui.button("立即从 PS 同步最新画面").clicked() {
            events.bridge_action = Some(BridgeAction::SyncDocNow(status.doc_id));
            return true;
        }
        if ui.button("解除 PS 联动").clicked() {
            events.bridge_action = Some(BridgeAction::UnlinkNode(node_id.to_string()));
            return true;
        }
    }

    ui.separator();
    let mut close = false;
    ui.menu_button("设为 PBR 输出", |ui| {
        for ch in PbrChannel::ALL {
            if ui.button(ch.title_zh()).clicked() {
                connect_sink_wire(ctx.graph, node_id, None, ch);
                events.graph_dirty = true;
                close = true;
                ui.close();
            }
        }
    });
    if close {
        return true;
    }

    ui.separator();
    if ui.button("复制节点").clicked() {
        if let Some(new_id) = duplicate_node(ctx.graph, ctx.positions, node_id) {
            *ctx.selected = Selection::Node(new_id);
            events.graph_dirty = true;
            events.selection_changed = true;
        }
        return true;
    }
    if ui
        .button(RichText::new("删除节点").color(Color32::from_rgb(245, 130, 130)))
        .clicked()
    {
        if delete_node(ctx.graph, ctx.positions, node_id) {
            *ctx.selected = Selection::None;
            events.graph_dirty = true;
            events.selection_changed = true;
        }
        return true;
    }
    false
}

fn screen_rect(origin: Pos2, canvas: &GraphCanvasState, g: Rect) -> Rect {
    Rect::from_min_max(
        canvas.graph_to_screen(origin, g.min),
        canvas.graph_to_screen(origin, g.max),
    )
}
