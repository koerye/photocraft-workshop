//! Right-hand Substance-Designer-style Properties Inspector (`节点属性 PROPERTIES`):
//! - Base Parameters: node metadata, live input slot list with disconnect, 1-click PBR output
//!   channel assignment, global material seed, and preview resolution
//! - Specific Parameters: full interactive editors for ALL 42 catalog / 43 total `craft_matgraph::NodeOp` variants
//! - Exposed Parameters: sliders/controls for all `graph.exposed_params` with Chinese labels

use craft_matgraph::{
    BevelCornerMode, BlendMode, GradientKind, MaterialGraph, MultiWarpMode, NodeOp, NormalFormat,
    ParamValue, ScatterBlendMode, ShapeKind, SlopeBlurMode, SmoothCombineMode, TileShape,
};
use egui::{
    Align, Color32, CornerRadius, DragValue, Layout, Rect, RichText, ScrollArea, Slider, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use crate::studio_bridge::{BridgeAction, BridgeViewSnapshot, LinkStatus};

use super::canvas::Selection;
use super::layout::{connect_sink_wire, disconnect_node_slot};
use super::node_meta::{
    PbrChannel, category_of, default_output_port, exposed_param_label, input_slots,
    node_display_title,
};

/// Result flags emitted by the inspector on each frame.
#[derive(Default)]
pub struct InspectorEvents {
    pub graph_dirty: bool,
    pub clear_cache: bool,
    pub select_node: Option<String>,
    pub bridge_action: Option<BridgeAction>,
}

/// Render Pane 4: Right Full-Height Substance-style Properties Inspector.
pub fn show_inspector_pane(
    ui: &mut Ui,
    rect: Rect,
    graph: &mut MaterialGraph,
    selected: &Selection,
    selected_port: Option<&str>,
    bridge: &BridgeViewSnapshot,
) -> InspectorEvents {
    let mut events = InspectorEvents::default();
    let header_h = 26.0;
    let header_rect =
        Rect::from_min_max(rect.min, pos2(rect.max.x, (rect.min.y + header_h).min(rect.max.y)));
    let body_rect = Rect::from_min_max(pos2(rect.min.x, header_rect.max.y), rect.max);

    paint_inspector_chrome(ui, rect, header_rect, graph, selected);

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect.shrink2(vec2(8.0, 6.0)))
            .layout(Layout::top_down(Align::LEFT)),
    );

    ScrollArea::vertical()
        .id_salt("mat_inspector_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.set_min_width(ui.available_width());
            show_base_section(ui, graph, selected, selected_port, bridge, &mut events);
            ui.add_space(6.0);
            show_specific_section(ui, graph, selected, &mut events);
            ui.add_space(6.0);
            show_exposed_section(ui, graph, &mut events);
            ui.add_space(16.0);
        });

    events
}

fn paint_inspector_chrome(
    ui: &Ui,
    rect: Rect,
    header_rect: Rect,
    graph: &MaterialGraph,
    selected: &Selection,
) {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x2B, 0x2D, 0x30));
    p.rect_filled(header_rect, CornerRadius::ZERO, Color32::from_rgb(0x24, 0x26, 0x2A));
    p.line_segment(
        [header_rect.left_bottom(), header_rect.right_bottom()],
        Stroke::new(1.0, Color32::from_rgb(0x17, 0x18, 0x1B)),
    );
    let title = match selected {
        Selection::Node(id) => graph
            .nodes
            .iter()
            .find(|n| n.id == *id)
            .map(|n| format!("{} - 属性面板 (PROPERTIES)", node_display_title(&n.op)))
            .unwrap_or_else(|| "节点属性 (PROPERTIES)".to_string()),
        Selection::OutputSink(ch) => format!("{} - 输出槽属性", ch.card_header()),
        Selection::None => "材质属性 (PROPERTIES)".to_string(),
    };
    p.text(
        pos2(header_rect.min.x + 10.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.0),
        Color32::from_rgb(235, 238, 244),
    );
    p.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, Color32::from_rgb(0x16, 0x17, 0x1A)),
        StrokeKind::Inside,
    );
}

fn section_header(ui: &mut Ui, id: &str, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::CollapsingHeader::new(
        RichText::new(title)
            .strong()
            .size(11.5)
            .color(Color32::from_rgb(225, 230, 238)),
    )
    .id_salt(id)
    .default_open(true)
    .show(ui, body);
}

fn show_base_section(
    ui: &mut Ui,
    graph: &mut MaterialGraph,
    selected: &Selection,
    selected_port: Option<&str>,
    bridge: &BridgeViewSnapshot,
    events: &mut InspectorEvents,
) {
    section_header(ui, "sec_base_params", "基础信息 (BASE PARAMETERS)", |ui| {
        match selected {
            Selection::Node(node_id) => {
                show_selected_node_base(ui, graph, node_id, selected_port, bridge, events);
            }
            Selection::OutputSink(ch) => {
                show_selected_sink_base(ui, graph, *ch, bridge, events);
            }
            Selection::None => {
                ui.label(
                    RichText::new("在左侧节点图中点击任意节点或 PBR 输出槽以检查与编辑。")
                        .size(11.5)
                        .color(Color32::from_rgb(160, 165, 175)),
                );
            }
        }
        ui.separator();
        show_global_material_controls(ui, graph, events);
    });
}

fn show_selected_node_base(
    ui: &mut Ui,
    graph: &mut MaterialGraph,
    node_id: &str,
    selected_port: Option<&str>,
    bridge: &BridgeViewSnapshot,
    events: &mut InspectorEvents,
) {
    let Some(node_snapshot) = graph.nodes.iter().find(|n| n.id == node_id).cloned() else {
        return;
    };
    let cat = category_of(&node_snapshot.op);
    ui.horizontal(|ui| {
        let (dot_r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(dot_r, CornerRadius::same(2), cat.header_color());
        ui.label(RichText::new(node_display_title(&node_snapshot.op)).strong().size(12.5));
        ui.label(
            RichText::new(format!("[{}]", cat.label()))
                .size(11.0)
                .color(Color32::from_rgb(165, 170, 180)),
        );
    });
    ui.label(
        RichText::new(format!("节点 ID: {}", node_snapshot.id))
            .size(11.0)
            .monospace()
            .color(Color32::from_rgb(175, 182, 194)),
    );

    // PhotoCraft PS live bridge controls for this node.
    ui.add_space(4.0);
    let node_link = match &node_snapshot.op {
        NodeOp::LiveImage { asset_id, .. } => bridge
            .asset_links
            .get(asset_id)
            .or_else(|| bridge.node_links.get(node_id)),
        _ => bridge.node_links.get(node_id),
    };
    let is_live = matches!(node_snapshot.op, NodeOp::LiveImage { .. });
    show_bridge_node_card(ui, node_id, is_live, node_link, events);

    // Input slot connections list
    let slots = input_slots(&node_snapshot.op);
    if !slots.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("输入端口连接")
                .size(11.0)
                .color(Color32::from_rgb(185, 190, 200)),
        );
        for slot in slots {
            let current = node_snapshot.inputs.get(slot.key);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}:", slot.label)).size(11.0));
                if let Some(in_ref) = current {
                    ui.label(
                        RichText::new(in_ref.to_string())
                            .monospace()
                            .size(11.0)
                            .color(Color32::from_rgb(145, 210, 245)),
                    );
                    if ui.small_button("断开").clicked()
                        && disconnect_node_slot(graph, node_id, slot.key)
                    {
                        events.graph_dirty = true;
                    }
                } else {
                    let hint = if slot.required { "未连接 (必需)" } else { "未连接 (可选)" };
                    ui.label(
                        RichText::new(hint)
                            .size(11.0)
                            .color(Color32::from_rgb(135, 140, 150)),
                    );
                }
            });
        }
    }

    // One-click assign to PBR outputs
    ui.add_space(4.0);
    ui.label(
        RichText::new("一键指派为 PBR 输出槽:")
            .size(11.0)
            .color(Color32::from_rgb(185, 190, 200)),
    );
    let port_to_bind = selected_port.unwrap_or_else(|| default_output_port(&node_snapshot.op));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for ch in PbrChannel::ALL {
            let is_bound = ch
                .get_ref(&graph.outputs)
                .is_some_and(|r| r.node == node_id);
            let fill = if is_bound {
                Color32::from_rgb(0x23, 0x6E, 0x58)
            } else {
                Color32::from_rgb(0x39, 0x3C, 0x43)
            };
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(ch.title_zh())
                            .size(11.0)
                            .color(Color32::WHITE),
                    )
                    .fill(fill)
                    .corner_radius(CornerRadius::same(3)),
                )
                .clicked()
            {
                connect_sink_wire(graph, node_id, Some(port_to_bind), ch);
                events.graph_dirty = true;
            }
        }
    });
}

fn show_selected_sink_base(
    ui: &mut Ui,
    graph: &mut MaterialGraph,
    ch: PbrChannel,
    bridge: &BridgeViewSnapshot,
    events: &mut InspectorEvents,
) {
    ui.label(
        RichText::new(format!("PBR 输出槽: {}", ch.card_header()))
            .strong()
            .size(12.5),
    );
    let current = ch.get_ref(&graph.outputs).cloned();
    if let Some(in_ref) = current {
        ui.horizontal(|ui| {
            ui.label("当前来源:");
            ui.label(
                RichText::new(in_ref.to_string())
                    .monospace()
                    .color(Color32::from_rgb(135, 220, 185)),
            );
        });
        ui.horizontal(|ui| {
            if ui.button("定位并选中源节点").clicked() {
                events.select_node = Some(in_ref.node);
            }
            if ui.button("断开输出连线").clicked() {
                *ch.get_mut(&mut graph.outputs) = None;
                events.graph_dirty = true;
            }
        });
    } else {
        ui.label(
            RichText::new("当前输出槽未连接（将使用物理默认值）。可从任意节点输出端口拖拽连线至此。")
                .size(11.5)
                .color(Color32::from_rgb(155, 160, 170)),
        );
    }

    ui.add_space(5.0);
    show_bridge_sink_card(ui, ch, bridge.sink_links.get(&ch), events);
}

fn show_bridge_sink_card(
    ui: &mut Ui,
    ch: PbrChannel,
    status: Option<&LinkStatus>,
    events: &mut InspectorEvents,
) {
    let btn_label = if status.is_some() {
        "跳转到已联动的 PS 文档"
    } else {
        "在图像编辑(PS)中精修此贴图"
    };
    if ps_accent_button(ui, btn_label).clicked() {
        events.bridge_action = Some(BridgeAction::SendSinkToPhoto(ch));
    }
    if let Some(st) = status {
        show_link_status_controls(ui, st, BridgeAction::UnlinkSink(ch), events);
    }
}

fn show_bridge_node_card(
    ui: &mut Ui,
    node_id: &str,
    is_live: bool,
    status: Option<&LinkStatus>,
    events: &mut InspectorEvents,
) {
    let btn_label = if is_live {
        "跳转 PS 编辑"
    } else if status.is_some() {
        "跳转到已联动的 PS 文档"
    } else {
        "在图像编辑(PS)中精修此节点"
    };
    if ps_accent_button(ui, btn_label).clicked() {
        events.bridge_action = Some(BridgeAction::SendNodeToPhoto(node_id.to_string()));
    }
    if let Some(st) = status {
        show_link_status_controls(
            ui,
            st,
            BridgeAction::UnlinkNode(node_id.to_string()),
            events,
        );
    } else if is_live {
        ui.label(
            RichText::new("关联 PS 标签页当前未打开，点击上方“跳转 PS 编辑”可从内存缓存重新打开。")
                .size(10.5)
                .color(Color32::from_rgb(175, 165, 205)),
        );
    }
}

fn show_link_status_controls(
    ui: &mut Ui,
    st: &LinkStatus,
    unlink_action: BridgeAction,
    events: &mut InspectorEvents,
) {
    egui::Frame::new()
        .fill(Color32::from_rgb(0x23, 0x20, 0x2E))
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x6D, 0x4E, 0xAA)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(7, 5))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("PS 联动文档: {}", st.doc_name))
                    .size(11.0)
                    .color(Color32::from_rgb(218, 206, 248)),
            );
            let rev_text = if st.is_dirty {
                format!("已同步版本 #{}（PS 有新改动待同步）", st.last_synced_rev)
            } else {
                format!("已同步版本 #{} · 实时一致", st.last_synced_rev)
            };
            ui.label(
                RichText::new(rev_text)
                    .size(10.5)
                    .color(Color32::from_rgb(145, 224, 185)),
            );
            ui.horizontal(|ui| {
                if ui.small_button("立即从 PS 同步").clicked() {
                    events.bridge_action = Some(BridgeAction::SyncDocNow(st.doc_id));
                }
                let mut auto = st.auto_sync;
                if ui.checkbox(&mut auto, "自动同步").changed() {
                    events.bridge_action = Some(BridgeAction::ToggleAutoSync {
                        doc_id: st.doc_id,
                        enabled: auto,
                    });
                }
                if ui.small_button("解除联动").clicked() {
                    events.bridge_action = Some(unlink_action);
                }
            });
        });
}

fn ps_accent_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).strong().size(11.5).color(Color32::WHITE))
            .fill(Color32::from_rgb(0x5E, 0x3E, 0x94))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x8D, 0x67, 0xCC)))
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(ui.available_width().min(240.0), 24.0)),
    )
}

fn show_global_material_controls(
    ui: &mut Ui,
    graph: &mut MaterialGraph,
    events: &mut InspectorEvents,
) {
    ui.horizontal(|ui| {
        ui.label("全局随机种子:");
        if ui
            .add(DragValue::new(&mut graph.seed).range(0..=999_999).speed(1))
            .changed()
        {
            events.graph_dirty = true;
        }
        if ui.small_button("随机").clicked() {
            graph.seed = graph.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) % 100_000;
            events.graph_dirty = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("预览分辨率:");
        let mut res = graph.resolution;
        for &opt in &[256u32, 512, 1024] {
            if ui.selectable_label(res == opt, format!("{opt}×{opt}")).clicked() && res != opt {
                res = opt;
                graph.resolution = opt;
                events.graph_dirty = true;
                events.clear_cache = true;
            }
        }
    });
}

fn show_specific_section(
    ui: &mut Ui,
    graph: &mut MaterialGraph,
    selected: &Selection,
    events: &mut InspectorEvents,
) {
    let Selection::Node(node_id) = selected else {
        return;
    };
    let bound_params: Vec<String> = graph
        .exposed_params
        .iter()
        .filter(|(_, p)| p.bindings.iter().any(|b| b.node_id == *node_id))
        .map(|(k, _)| k.clone())
        .collect();

    section_header(ui, "sec_specific_params", "节点专属参数 (SPECIFIC PARAMETERS)", |ui| {
        if !bound_params.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "⚡ 已绑定对外参数: {}（如需在此直接覆盖，可解除绑定）",
                        bound_params.join(", ")
                    ))
                    .size(11.0)
                    .color(Color32::from_rgb(240, 185, 95)),
                );
                if ui.small_button("解除本节点暴露绑定").clicked() {
                    for p in graph.exposed_params.values_mut() {
                        p.bindings.retain(|b| b.node_id != *node_id);
                    }
                    events.graph_dirty = true;
                }
            });
            ui.separator();
        }

        if let Some(node) = graph.nodes.iter_mut().find(|n| n.id == *node_id)
            && edit_node_op(ui, &mut node.op)
        {
            events.graph_dirty = true;
        }
    });
}

fn show_exposed_section(ui: &mut Ui, graph: &mut MaterialGraph, events: &mut InspectorEvents) {
    if graph.exposed_params.is_empty() {
        return;
    }
    section_header(ui, "sec_exposed_params", "对外暴露参数 (EXPOSED PARAMETERS)", |ui| {
        for (key, param) in &mut graph.exposed_params {
            let zh = exposed_param_label(key);
            let title = if zh.is_empty() {
                key.clone()
            } else {
                format!("{zh} ({key})")
            };
            let lbl = ui.label(RichText::new(title).size(11.5).color(Color32::from_rgb(220, 224, 232)));
            if !param.description.is_empty() {
                lbl.on_hover_text(&param.description);
            }
            let min = param.min.unwrap_or(0.0);
            let max = param.max.unwrap_or(1.0).max(min + 0.001);
            let changed = match &mut param.value {
                ParamValue::Float { value } => {
                    ui.add(Slider::new(value, min..=max).max_decimals(4)).changed()
                }
                ParamValue::Int { value } => {
                    ui.add(DragValue::new(value).range(min as i64..=max as i64)).changed()
                }
                ParamValue::Bool { value } => ui.checkbox(value, "启用").changed(),
                ParamValue::Color { value } => {
                    ui.color_edit_button_rgba_unmultiplied(value).changed()
                }
            };
            if changed {
                events.graph_dirty = true;
            }
            ui.add_space(3.0);
        }
    });
}

/// Dispatch interactive parameter editing across all 43 `NodeOp` variants.
fn edit_node_op(ui: &mut Ui, op: &mut NodeOp) -> bool {
    match op {
        NodeOp::PerlinNoise { .. }
        | NodeOp::VoronoiCells { .. }
        | NodeOp::PlanarVoronoiStrata { .. }
        | NodeOp::WhiteNoise { .. }
        | NodeOp::Shape { .. }
        | NodeOp::Gradient { .. }
        | NodeOp::ConstantGray { .. }
        | NodeOp::ConstantColor { .. }
        | NodeOp::BitmapInput { .. }
        | NodeOp::LiveImage { .. } => edit_generator_op(ui, op),

        NodeOp::TileGenerator { .. }
        | NodeOp::TileContactLayout { .. }
        | NodeOp::TileSampler { .. }
        | NodeOp::SplatterCircular { .. } => edit_pattern_op(ui, op),

        NodeOp::PlanarChiselBevel { .. }
        | NodeOp::EdgeSeededFracture { .. }
        | NodeOp::WindDriftBlend { .. }
        | NodeOp::RidgeChiselBevel { .. }
        | NodeOp::StressFractureTrace { .. }
        | NodeOp::DirectionalWarp { .. }
        | NodeOp::MultiDirectionalWarp { .. }
        | NodeOp::SlopeBlur { .. }
        | NodeOp::Blur { .. }
        | NodeOp::Bevel { .. }
        | NodeOp::EdgeDetect { .. }
        | NodeOp::FloodFill { .. }
        | NodeOp::Transform2D { .. } => edit_sculpt_op(ui, op),

        NodeOp::Levels { .. }
        | NodeOp::Curve { .. }
        | NodeOp::HistogramScan { .. }
        | NodeOp::HistogramRange { .. }
        | NodeOp::Invert
        | NodeOp::Blend { .. }
        | NodeOp::SmoothMinMax { .. }
        | NodeOp::HeightBlend { .. }
        | NodeOp::GradientMap { .. }
        | NodeOp::HslAdjust { .. }
        | NodeOp::Sharpen { .. } => edit_tone_op(ui, op),

        NodeOp::HeightToNormal { .. }
        | NodeOp::HeightToAo { .. }
        | NodeOp::HeightToCurvature { .. }
        | NodeOp::NormalToSlope { .. }
        | NodeOp::RoughnessFromHeight { .. } => edit_pbr_op(ui, op),
    }
}

fn slider_f32(ui: &mut Ui, label: &str, val: &mut f32, lo: f32, hi: f32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5));
        changed = ui.add(Slider::new(val, lo..=hi).max_decimals(4)).changed();
    });
    changed
}

fn slider_u32(ui: &mut Ui, label: &str, val: &mut u32, lo: u32, hi: u32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5));
        changed = ui.add(Slider::new(val, lo..=hi)).changed();
    });
    changed
}

fn seed_row(ui: &mut Ui, seed: &mut u64) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("节点种子:").size(11.5));
        changed = ui.add(DragValue::new(seed).range(0..=999_999)).changed();
    });
    changed
}

fn edit_generator_op(ui: &mut Ui, op: &mut NodeOp) -> bool {
    let mut ch = false;
    match op {
        NodeOp::PerlinNoise {
            scale_x,
            scale_y,
            octaves,
            persistence,
            lacunarity,
            seed,
            ridged,
        } => {
            ch |= slider_f32(ui, "X 频率:", scale_x, 1.0, 64.0);
            ch |= slider_f32(ui, "Y 频率:", scale_y, 1.0, 64.0);
            ch |= slider_u32(ui, "倍频层数:", octaves, 1, 8);
            ch |= slider_f32(ui, "持续度:", persistence, 0.1, 0.95);
            ch |= slider_f32(ui, "间隙度:", lacunarity, 1.0, 4.0);
            ch |= ui.checkbox(ridged, "脊状分形 (Ridged)").changed();
            ch |= seed_row(ui, seed);
        }
        NodeOp::VoronoiCells {
            scale_x,
            scale_y,
            jitter,
            seed,
        } => {
            ch |= slider_f32(ui, "X 密度:", scale_x, 1.0, 32.0);
            ch |= slider_f32(ui, "Y 密度:", scale_y, 1.0, 32.0);
            ch |= slider_f32(ui, "随机抖动:", jitter, 0.0, 1.0);
            ch |= seed_row(ui, seed);
        }
        NodeOp::PlanarVoronoiStrata {
            count_x,
            count_y,
            stagger,
            jitter,
            angle_deg,
            elong_y,
            weight_random,
            warp_intensity,
            tier_snap,
            tier_steps,
            height_random,
            tilt_strength,
            wall_scale,
            min_wall,
            max_wall,
            wall_gamma,
            lip_threshold,
            lip_rounding,
            seed,
        } => {
            ch |= slider_u32(ui, "X 岩板数:", count_x, 1, 16);
            ch |= slider_u32(ui, "Y 岩板数:", count_y, 1, 16);
            ch |= slider_f32(ui, "错行偏移:", stagger, 0.0, 1.0);
            ch |= slider_f32(ui, "随机抖动:", jitter, 0.0, 0.95);
            ch |= slider_f32(ui, "走向角度 (°):", angle_deg, -90.0, 90.0);
            ch |= slider_f32(ui, "纵向拉长比:", elong_y, 0.25, 1.0);
            ch |= slider_f32(ui, "面积权重差:", weight_random, 0.0, 0.12);
            ch |= slider_f32(ui, "界线扭曲:", warp_intensity, 0.0, 0.18);
            ch |= slider_f32(ui, "阶梯吸附:", tier_snap, 0.0, 1.0);
            ch |= slider_f32(ui, "阶梯级数:", tier_steps, 1.0, 10.0);
            ch |= slider_f32(ui, "板高随机:", height_random, 0.0, 0.40);
            ch |= slider_f32(ui, "平面倾角:", tilt_strength, 0.0, 0.70);
            ch |= slider_f32(ui, "陡壁宽比例:", wall_scale, 0.02, 0.60);
            ch |= slider_f32(ui, "最小陡壁宽:", min_wall, 0.002, 0.10);
            ch |= slider_f32(ui, "最大陡壁宽:", max_wall, 0.01, 0.22);
            ch |= slider_f32(ui, "陡壁坡度 γ:", wall_gamma, 0.6, 5.0);
            ch |= slider_f32(ui, "崖唇落差阈:", lip_threshold, 0.01, 0.35);
            ch |= slider_f32(ui, "崖唇微柔边:", lip_rounding, 0.0, 0.025);
            ch |= seed_row(ui, seed);
        }
        NodeOp::WhiteNoise { seed } => {
            ch |= seed_row(ui, seed);
        }
        NodeOp::Shape {
            kind,
            scale,
            sides,
            rounding,
            bevel,
        } => {
            ch |= combo_shape_kind(ui, kind);
            ch |= slider_f32(ui, "尺寸缩放:", scale, 0.05, 1.2);
            ch |= slider_u32(ui, "边数:", sides, 3, 16);
            ch |= slider_f32(ui, "圆角:", rounding, 0.0, 0.5);
            ch |= slider_f32(ui, "倒角:", bevel, 0.0, 0.5);
        }
        NodeOp::Gradient {
            kind,
            angle_deg,
            tiling,
        } => {
            ch |= combo_gradient_kind(ui, kind);
            ch |= slider_f32(ui, "角度 (°):", angle_deg, 0.0, 360.0);
            ch |= slider_f32(ui, "平铺倍数:", tiling, 1.0, 16.0);
        }
        NodeOp::ConstantGray { value } => {
            ch |= slider_f32(ui, "灰度值:", value, 0.0, 1.0);
        }
        NodeOp::ConstantColor { rgba } => {
            ui.horizontal(|ui| {
                ui.label("颜色 RGBA:");
                ch |= ui.color_edit_button_rgba_unmultiplied(rgba).changed();
            });
            ch |= slider_f32(ui, "R:", &mut rgba[0], 0.0, 1.0);
            ch |= slider_f32(ui, "G:", &mut rgba[1], 0.0, 1.0);
            ch |= slider_f32(ui, "B:", &mut rgba[2], 0.0, 1.0);
            ch |= slider_f32(ui, "A:", &mut rgba[3], 0.0, 1.0);
        }
        NodeOp::BitmapInput { path } => {
            ui.label("位图文件路径:");
            ch |= ui.text_edit_singleline(path).changed();
        }
        NodeOp::LiveImage {
            asset_id,
            label,
            fallback_path,
        } => {
            ui.label("节点显示名称:");
            ch |= ui.text_edit_singleline(label).changed();
            ui.label(
                RichText::new(format!("联动资产 ID: {asset_id}"))
                    .size(11.0)
                    .monospace()
                    .color(Color32::from_rgb(190, 176, 228)),
            );
            let fb = fallback_path
                .as_deref()
                .filter(|p| !p.is_empty())
                .unwrap_or("纯内存实时联动（导出 JSON / PBR 贴图时自动写入便携 PNG）");
            ui.label(
                RichText::new(format!("离线回退路径: {fb}"))
                    .size(10.5)
                    .color(Color32::from_rgb(160, 166, 178)),
            );
        }
        _ => {}
    }
    ch
}

fn edit_pattern_op(ui: &mut Ui, op: &mut NodeOp) -> bool {
    let mut ch = false;
    match op {
        NodeOp::TileGenerator {
            count_x,
            count_y,
            offset_stagger,
            gap_x,
            gap_y,
            bevel,
            size_random,
            pos_random,
            rot_random_deg,
            luma_random,
            shape,
            seed,
        } => {
            ch |= combo_tile_shape(ui, shape);
            ch |= slider_u32(ui, "X 数量:", count_x, 1, 24);
            ch |= slider_u32(ui, "Y 数量:", count_y, 1, 24);
            ch |= slider_f32(ui, "错缝偏移:", offset_stagger, 0.0, 1.0);
            ch |= slider_f32(ui, "水平缝宽:", gap_x, 0.0, 0.35);
            ch |= slider_f32(ui, "垂直缝宽:", gap_y, 0.0, 0.35);
            ch |= slider_f32(ui, "边缘倒角:", bevel, 0.0, 0.45);
            ch |= slider_f32(ui, "大小随机:", size_random, 0.0, 0.5);
            ch |= slider_f32(ui, "位置随机:", pos_random, 0.0, 0.4);
            ch |= slider_f32(ui, "旋转随机 (°):", rot_random_deg, 0.0, 45.0);
            ch |= slider_f32(ui, "亮度随机:", luma_random, 0.0, 0.8);
            ch |= seed_row(ui, seed);
        }
        NodeOp::TileContactLayout {
            count_x,
            count_y,
            offset_stagger,
            shared_edge_wobble,
            shared_edge_freq,
            contact_gap,
            retreat_depth,
            retreat_density,
            bevel_width,
            corner_round,
            tilt_strength,
            height_random,
            grout_height,
            offset_x,
            offset_y,
            seed,
        } => {
            ch |= slider_u32(ui, "X 数量:", count_x, 1, 24);
            ch |= slider_u32(ui, "Y 数量:", count_y, 1, 24);
            ch |= slider_f32(ui, "错缝偏移:", offset_stagger, 0.0, 1.0);
            ch |= slider_f32(ui, "共享边摆动:", shared_edge_wobble, 0.0, 0.12);
            ch |= slider_f32(ui, "摆动频率:", shared_edge_freq, 0.5, 3.0);
            ch |= slider_f32(ui, "紧缝半宽:", contact_gap, 0.0, 0.05);
            ch |= slider_f32(ui, "局部退让深度:", retreat_depth, 0.0, 0.08);
            ch |= slider_f32(ui, "局部退让密度:", retreat_density, 0.0, 1.0);
            ch |= slider_f32(ui, "边缘倒角宽:", bevel_width, 0.004, 0.12);
            ch |= slider_f32(ui, "角部圆角:", corner_round, 0.0, 0.06);
            ch |= slider_f32(ui, "逐砖倾斜:", tilt_strength, 0.0, 0.16);
            ch |= slider_f32(ui, "逐砖高低差:", height_random, 0.0, 0.25);
            ch |= slider_f32(ui, "砖缝底高:", grout_height, 0.0, 0.45);
            ch |= slider_f32(ui, "X 偏移:", offset_x, -1.0, 1.0);
            ch |= slider_f32(ui, "Y 偏移:", offset_y, -1.0, 1.0);
            ch |= seed_row(ui, seed);
        }
        NodeOp::TileSampler {
            count_x,
            count_y,
            offset_stagger,
            scale,
            size_random,
            pos_random,
            rot_random_deg,
            luma_random,
            scale_map_strength,
            rot_map_strength,
            mask_threshold,
            blend_mode,
            seed,
        } => {
            ch |= combo_scatter_blend(ui, blend_mode);
            ch |= slider_u32(ui, "X 数量:", count_x, 1, 24);
            ch |= slider_u32(ui, "Y 数量:", count_y, 1, 24);
            ch |= slider_f32(ui, "错缝偏移:", offset_stagger, 0.0, 1.0);
            ch |= slider_f32(ui, "基础缩放:", scale, 0.1, 3.0);
            ch |= slider_f32(ui, "大小随机:", size_random, 0.0, 0.8);
            ch |= slider_f32(ui, "位置随机:", pos_random, 0.0, 0.8);
            ch |= slider_f32(ui, "旋转随机 (°):", rot_random_deg, 0.0, 180.0);
            ch |= slider_f32(ui, "亮度随机:", luma_random, 0.0, 0.8);
            ch |= slider_f32(ui, "缩放图影响:", scale_map_strength, 0.0, 1.0);
            ch |= slider_f32(ui, "旋转图影响:", rot_map_strength, 0.0, 1.0);
            ch |= slider_f32(ui, "遮罩阈值:", mask_threshold, 0.0, 1.0);
            ch |= seed_row(ui, seed);
        }
        NodeOp::SplatterCircular {
            count,
            radius,
            scale,
            rot_align,
            rot_random_deg,
            size_random,
            luma_random,
            rings,
            seed,
        } => {
            ch |= slider_u32(ui, "散布数量:", count, 1, 64);
            ch |= slider_u32(ui, "环数:", rings, 1, 8);
            ch |= slider_f32(ui, "环半径:", radius, 0.02, 0.5);
            ch |= slider_f32(ui, "图案缩放:", scale, 0.05, 1.5);
            ch |= ui.checkbox(rot_align, "沿切线对齐朝向").changed();
            ch |= slider_f32(ui, "旋转随机 (°):", rot_random_deg, 0.0, 180.0);
            ch |= slider_f32(ui, "大小随机:", size_random, 0.0, 0.8);
            ch |= slider_f32(ui, "亮度随机:", luma_random, 0.0, 0.8);
            ch |= seed_row(ui, seed);
        }
        _ => {}
    }
    ch
}

fn edit_sculpt_op(ui: &mut Ui, op: &mut NodeOp) -> bool {
    let mut ch = false;
    match op {
        NodeOp::PlanarChiselBevel {
            chip_density,
            max_corner_chips,
            max_edge_chips,
            chip_width,
            chip_depth,
            asymmetry,
            ridge_softness,
            irregularity,
            compound_prob,
            seed,
        } => {
            ch |= slider_f32(ui, "活跃破损砖比例:", chip_density, 0.0, 1.0);
            ch |= slider_u32(ui, "单砖最大角削数:", max_corner_chips, 0, 4);
            ch |= slider_u32(ui, "单砖最大边削数:", max_edge_chips, 0, 4);
            ch |= slider_f32(ui, "削面宽度:", chip_width, 0.03, 0.40);
            ch |= slider_f32(ui, "削面深度:", chip_depth, 0.02, 0.55);
            ch |= slider_f32(ui, "不对称度:", asymmetry, 0.0, 1.0);
            ch |= slider_f32(ui, "折棱柔和度:", ridge_softness, 0.002, 0.04);
            ch |= slider_f32(ui, "手凿不规则度:", irregularity, 0.0, 0.04);
            ch |= slider_f32(ui, "复合二段倒角率:", compound_prob, 0.0, 1.0);
            ch |= seed_row(ui, seed);
        }
        NodeOp::EdgeSeededFracture {
            crack_density,
            crack_width,
            crack_depth,
            crack_length,
            mouth_flare,
            shard_density,
            shard_size,
            shard_sink,
            shard_tilt,
            seed,
        } => {
            ch |= slider_f32(ui, "起裂砖比例:", crack_density, 0.0, 1.0);
            ch |= slider_f32(ui, "裂纹半宽:", crack_width, 0.003, 0.035);
            ch |= slider_f32(ui, "裂纹深度:", crack_depth, 0.02, 0.45);
            ch |= slider_f32(ui, "裂纹长度:", crack_length, 0.15, 0.90);
            ch |= slider_f32(ui, "边界V口张度:", mouth_flare, 0.0, 3.5);
            ch |= slider_f32(ui, "碎角砖比例:", shard_density, 0.0, 1.0);
            ch |= slider_f32(ui, "碎角尺寸:", shard_size, 0.16, 0.58);
            ch |= slider_f32(ui, "碎角下沉:", shard_sink, 0.0, 0.18);
            ch |= slider_f32(ui, "碎角倾角:", shard_tilt, 0.0, 0.22);
            ch |= seed_row(ui, seed);
        }
        NodeOp::WindDriftBlend {
            wind_angle_deg,
            max_distance,
            sand_elevation,
            source_threshold,
            decay_per_uv,
            occlusion_block,
            lateral_spread,
            coverage_scale,
            edge_crispness,
            detail_strength,
        } => {
            ch |= slider_f32(ui, "风向角度 (°):", wind_angle_deg, 0.0, 360.0);
            ch |= slider_f32(ui, "最大传播距:", max_distance, 0.02, 0.45);
            ch |= slider_f32(ui, "沙面基准高:", sand_elevation, 0.35, 1.02);
            ch |= slider_f32(ui, "供沙阈值:", source_threshold, 0.05, 0.85);
            ch |= slider_f32(ui, "顺风衰减:", decay_per_uv, 0.1, 5.0);
            ch |= slider_f32(ui, "高砖阻断:", occlusion_block, 0.0, 1.0);
            ch |= slider_f32(ui, "侧向扩散:", lateral_spread, 0.0, 0.75);
            ch |= slider_f32(ui, "覆盖厚度尺:", coverage_scale, 0.01, 0.20);
            ch |= slider_f32(ui, "边缘锐利度:", edge_crispness, 0.0, 0.95);
            ch |= slider_f32(ui, "沙纹细节:", detail_strength, 0.0, 0.10);
        }
        NodeOp::RidgeChiselBevel {
            strength,
            lip_bevel_width,
            lip_bevel_slope,
            wedge_count,
            wedge_depth,
            wedge_width,
            wedge_length,
            angle_deg,
            angle_random_deg,
            smoothness,
            seed,
        } => {
            ch |= slider_f32(ui, "削切强度:", strength, 0.0, 2.0);
            ch |= slider_f32(ui, "崖唇斜切宽:", lip_bevel_width, 0.005, 0.16);
            ch |= slider_f32(ui, "崖唇斜切率:", lip_bevel_slope, 0.2, 4.0);
            ch |= slider_u32(ui, "楔面数量:", wedge_count, 0, 48);
            ch |= slider_f32(ui, "楔面深度:", wedge_depth, 0.005, 0.20);
            ch |= slider_f32(ui, "楔面宽度:", wedge_width, 0.008, 0.16);
            ch |= slider_f32(ui, "楔面长度:", wedge_length, 0.015, 0.30);
            ch |= slider_f32(ui, "刀向角度 (°):", angle_deg, -180.0, 180.0);
            ch |= slider_f32(ui, "角度随机 (°):", angle_random_deg, 0.0, 90.0);
            ch |= slider_f32(ui, "零漂移过渡:", smoothness, 0.0005, 0.03);
            ch |= seed_row(ui, seed);
        }
        NodeOp::StressFractureTrace {
            strength,
            crack_count,
            min_lip_drop,
            crack_length,
            crack_width,
            crack_depth,
            step_amplitude,
            branch_prob,
            sand_width_scale,
            seed,
        } => {
            ch |= slider_f32(ui, "裂纹强度:", strength, 0.0, 2.0);
            ch |= slider_u32(ui, "主裂纹数量:", crack_count, 0, 24);
            ch |= slider_f32(ui, "起裂落差阈:", min_lip_drop, 0.01, 0.35);
            ch |= slider_f32(ui, "裂纹长度:", crack_length, 0.03, 0.55);
            ch |= slider_f32(ui, "裂纹宽度:", crack_width, 0.001, 0.02);
            ch |= slider_f32(ui, "裂纹深度:", crack_depth, 0.002, 0.12);
            ch |= slider_f32(ui, "错位阶差:", step_amplitude, 0.0, 0.06);
            ch |= slider_f32(ui, "分叉概率:", branch_prob, 0.0, 1.0);
            ch |= slider_f32(ui, "积沙肩宽比:", sand_width_scale, 1.0, 5.0);
            ch |= seed_row(ui, seed);
        }
        NodeOp::DirectionalWarp {
            intensity,
            angle_deg,
        } => {
            ch |= slider_f32(ui, "扭曲强度:", intensity, 0.0, 0.25);
            ch |= slider_f32(ui, "方向角度 (°):", angle_deg, 0.0, 360.0);
        }
        NodeOp::MultiDirectionalWarp {
            intensity,
            directions,
            mode,
            angle_offset_deg,
        } => {
            ch |= slider_f32(ui, "扭曲强度:", intensity, 0.0, 0.25);
            ch |= combo_multi_warp_mode(ui, mode);
            ui.horizontal(|ui| {
                ui.label("方向数:");
                for &d in &[2u32, 4, 8] {
                    if ui.selectable_label(*directions == d, format!("{d}")).clicked() {
                        *directions = d;
                        ch = true;
                    }
                }
            });
            ch |= slider_f32(ui, "起始角度 (°):", angle_offset_deg, 0.0, 360.0);
        }
        NodeOp::SlopeBlur {
            intensity,
            samples,
            mode,
        } => {
            ch |= combo_slope_blur_mode(ui, mode);
            ch |= slider_f32(ui, "侵蚀/模糊强度:", intensity, 0.0, 0.15);
            ch |= slider_u32(ui, "采样步数:", samples, 1, 32);
        }
        NodeOp::Blur { radius } => {
            ch |= slider_f32(ui, "模糊半径 (UV):", radius, 0.0, 0.15);
        }
        NodeOp::Bevel {
            distance,
            smoothing,
            corner_mode,
            threshold,
        } => {
            ch |= combo_bevel_corner(ui, corner_mode);
            ch |= slider_f32(ui, "倒角距离:", distance, -0.1, 0.15);
            ch |= slider_f32(ui, "平滑度:", smoothing, 0.0, 0.08);
            ch |= slider_f32(ui, "二值阈值:", threshold, 0.0, 1.0);
        }
        NodeOp::EdgeDetect {
            width,
            roundness,
            tolerance,
        } => {
            ch |= slider_f32(ui, "边缘宽度:", width, 0.001, 0.1);
            ch |= slider_f32(ui, "圆润度:", roundness, 0.0, 1.0);
            ch |= slider_f32(ui, "检测容差:", tolerance, 0.01, 0.5);
        }
        NodeOp::FloodFill { threshold, seed } => {
            ch |= slider_f32(ui, "连通阈值:", threshold, 0.01, 0.99);
            ch |= seed_row(ui, seed);
        }
        NodeOp::Transform2D {
            scale_x,
            scale_y,
            rotate_deg,
            offset_x,
            offset_y,
        } => {
            ch |= slider_f32(ui, "X 缩放:", scale_x, 0.1, 8.0);
            ch |= slider_f32(ui, "Y 缩放:", scale_y, 0.1, 8.0);
            ch |= slider_f32(ui, "旋转 (°):", rotate_deg, -180.0, 180.0);
            ch |= slider_f32(ui, "X 偏移:", offset_x, -1.0, 1.0);
            ch |= slider_f32(ui, "Y 偏移:", offset_y, -1.0, 1.0);
        }
        _ => {}
    }
    ch
}

fn edit_tone_op(ui: &mut Ui, op: &mut NodeOp) -> bool {
    let mut ch = false;
    match op {
        NodeOp::Levels {
            in_low,
            in_high,
            gamma,
            out_low,
            out_high,
        } => {
            ch |= slider_f32(ui, "输入黑场:", in_low, 0.0, 1.0);
            ch |= slider_f32(ui, "输入白场:", in_high, 0.0, 1.0);
            ch |= slider_f32(ui, "伽马 Gamma:", gamma, 0.1, 4.0);
            ch |= slider_f32(ui, "输出黑场:", out_low, 0.0, 1.0);
            ch |= slider_f32(ui, "输出白场:", out_high, 0.0, 1.0);
        }
        NodeOp::Curve { points, linear } => {
            ch |= ui.checkbox(linear, "分段线性 (Linear)").changed();
            let mut remove_idx: Option<usize> = None;
            let can_remove = points.len() > 2;
            for (idx, pt) in points.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("P{}", idx + 1)).size(11.0));
                    ch |= ui.add(DragValue::new(&mut pt[0]).range(0.0..=1.0).speed(0.01).prefix("x:")).changed();
                    ch |= ui.add(DragValue::new(&mut pt[1]).range(0.0..=1.0).speed(0.01).prefix("y:")).changed();
                    if can_remove && ui.small_button("×").clicked() {
                        remove_idx = Some(idx);
                    }
                });
            }
            if let Some(i) = remove_idx
                && i < points.len()
            {
                points.remove(i);
                ch = true;
            }
            if ui.small_button("+ 添加控制点").clicked() {
                points.push([0.5, 0.5]);
                points.sort_by(|a, b| a[0].total_cmp(&b[0]));
                ch = true;
            }
        }
        NodeOp::HistogramScan {
            position,
            contrast,
            invert_position,
        } => {
            ch |= slider_f32(ui, "位置 Position:", position, 0.0, 1.0);
            ch |= slider_f32(ui, "对比度 Contrast:", contrast, 0.0, 1.0);
            ch |= ui.checkbox(invert_position, "反转位置").changed();
        }
        NodeOp::HistogramRange { range, position } => {
            ch |= slider_f32(ui, "范围 Range:", range, 0.0, 1.0);
            ch |= slider_f32(ui, "中心位置:", position, 0.0, 1.0);
        }
        NodeOp::Invert => {
            ui.label(
                RichText::new("反相节点无额外参数（自动执行 1.0 - v 取反）。")
                    .size(11.5)
                    .color(Color32::from_rgb(160, 165, 175)),
            );
        }
        NodeOp::Blend { mode, opacity } => {
            ch |= combo_blend_mode(ui, mode);
            ch |= slider_f32(ui, "不透明度:", opacity, 0.0, 1.0);
        }
        NodeOp::SmoothMinMax {
            mode,
            smoothness,
            b_offset,
        } => {
            ch |= combo_smooth_combine_mode(ui, mode);
            ch |= slider_f32(ui, "平滑带 k:", smoothness, 0.0, 0.15);
            ch |= slider_f32(ui, "B 层偏移:", b_offset, -0.5, 0.5);
        }
        NodeOp::HeightBlend {
            height_offset,
            contrast,
        } => {
            ch |= slider_f32(ui, "高度偏移:", height_offset, -1.0, 1.0);
            ch |= slider_f32(ui, "过渡对比度:", contrast, 0.0, 0.995);
        }
        NodeOp::GradientMap { stops } => {
            ch |= edit_gradient_stops(ui, stops);
        }
        NodeOp::HslAdjust {
            hue_deg,
            saturation,
            lightness,
        } => {
            ch |= slider_f32(ui, "色相 (°):", hue_deg, -180.0, 180.0);
            ch |= slider_f32(ui, "饱和度:", saturation, -1.0, 1.0);
            ch |= slider_f32(ui, "明度:", lightness, -1.0, 1.0);
        }
        NodeOp::Sharpen { intensity } => {
            ch |= slider_f32(ui, "锐化强度:", intensity, 0.0, 4.0);
        }
        _ => {}
    }
    ch
}

fn edit_pbr_op(ui: &mut Ui, op: &mut NodeOp) -> bool {
    let mut ch = false;
    match op {
        NodeOp::HeightToNormal {
            strength,
            format,
            detail_weight,
        } => {
            ch |= slider_f32(ui, "法线强度:", strength, 0.1, 10.0);
            ch |= combo_normal_format(ui, format);
            ch |= slider_f32(ui, "细节权重:", detail_weight, 0.0, 1.0);
        }
        NodeOp::HeightToAo {
            radius,
            strength,
            directions,
            steps,
        } => {
            ch |= slider_f32(ui, "采样半径:", radius, 0.005, 0.15);
            ch |= slider_f32(ui, "遮蔽强度:", strength, 0.0, 3.0);
            ch |= slider_u32(ui, "方向数:", directions, 4, 24);
            ch |= slider_u32(ui, "步进数:", steps, 2, 16);
        }
        NodeOp::HeightToCurvature { strength, radius } => {
            ch |= slider_f32(ui, "曲率强度:", strength, 0.0, 5.0);
            ch |= slider_f32(ui, "采样半径:", radius, 0.002, 0.08);
        }
        NodeOp::NormalToSlope {
            azimuth_deg,
            elevation_deg,
            format,
            low,
            high,
            gamma,
        } => {
            ch |= slider_f32(ui, "方位角 (°):", azimuth_deg, -180.0, 360.0);
            ch |= slider_f32(ui, "仰角 (°):", elevation_deg, -90.0, 90.0);
            ch |= combo_normal_format(ui, format);
            ch |= slider_f32(ui, "输入下限:", low, -1.0, 1.0);
            ch |= slider_f32(ui, "输入上限:", high, -1.0, 1.0);
            ch |= slider_f32(ui, "伽马 Gamma:", gamma, 0.2, 4.0);
        }
        NodeOp::RoughnessFromHeight {
            base_roughness,
            variation,
            invert,
            min_roughness,
            max_roughness,
        } => {
            ch |= slider_f32(ui, "基础粗糙度:", base_roughness, 0.0, 1.0);
            ch |= slider_f32(ui, "变化幅度:", variation, 0.0, 1.0);
            ch |= ui.checkbox(invert, "反转高度映射").changed();
            ch |= slider_f32(ui, "最小粗糙度:", min_roughness, 0.0, 1.0);
            ch |= slider_f32(ui, "最大粗糙度:", max_roughness, 0.0, 1.0);
        }
        _ => {}
    }
    ch
}

fn edit_gradient_stops(ui: &mut Ui, stops: &mut Vec<(f32, [f32; 4])>) -> bool {
    let mut changed = false;
    draw_gradient_bar(ui, stops);
    ui.add_space(4.0);

    let mut remove_idx: Option<usize> = None;
    let can_remove = stops.len() > 2;
    for (idx, (pos, rgba)) in stops.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("#{}", idx + 1)).size(11.0));
            changed |= ui.color_edit_button_rgba_unmultiplied(rgba).changed();
            changed |= ui
                .add(DragValue::new(pos).range(0.0..=1.0).speed(0.01).fixed_decimals(3))
                .changed();
            if can_remove && ui.small_button("×").clicked() {
                remove_idx = Some(idx);
            }
        });
    }
    if let Some(i) = remove_idx
        && i < stops.len()
    {
        stops.remove(i);
        changed = true;
    }
    ui.horizontal(|ui| {
        if ui.small_button("+ 添加色标").clicked() {
            stops.push((0.5, [0.5, 0.55, 0.6, 1.0]));
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            changed = true;
        }
        if ui.small_button("按位置排序").clicked() {
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            changed = true;
        }
    });
    changed
}

fn draw_gradient_bar(ui: &mut Ui, stops: &[(f32, [f32; 4])]) {
    let w = (ui.available_width() - 4.0).max(80.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, 18.0), egui::Sense::hover());
    let mut sorted = stops.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let segs = 32usize;
    let painter = ui.painter();
    for i in 0..segs {
        let t = (i as f32 + 0.5) / segs as f32;
        let c = sample_gradient_preview(&sorted, t);
        let x0 = rect.min.x + (i as f32 / segs as f32) * rect.width();
        let x1 = rect.min.x + ((i + 1) as f32 / segs as f32) * rect.width();
        painter.rect_filled(
            Rect::from_min_max(pos2(x0, rect.min.y), pos2(x1, rect.max.y)),
            CornerRadius::ZERO,
            c,
        );
    }
    painter.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(1.0, Color32::from_rgb(0x14, 0x15, 0x18)),
        StrokeKind::Outside,
    );
}

fn sample_gradient_preview(sorted: &[(f32, [f32; 4])], t: f32) -> Color32 {
    let Some(first) = sorted.first() else {
        return Color32::GRAY;
    };
    let Some(last) = sorted.last() else {
        return Color32::GRAY;
    };
    if t <= first.0 {
        return rgba_to_c32(first.1);
    }
    if t >= last.0 {
        return rgba_to_c32(last.1);
    }
    for win in sorted.windows(2) {
        if let (Some(&(t0, c0)), Some(&(t1, c1))) = (win.first(), win.get(1))
            && t >= t0
            && t <= t1
        {
            let f = ((t - t0) / (t1 - t0).max(1e-5)).clamp(0.0, 1.0);
            let r = c0[0] + (c1[0] - c0[0]) * f;
            let g = c0[1] + (c1[1] - c0[1]) * f;
            let b = c0[2] + (c1[2] - c0[2]) * f;
            return rgba_to_c32([r, g, b, 1.0]);
        }
    }
    rgba_to_c32(last.1)
}

fn rgba_to_c32(c: [f32; 4]) -> Color32 {
    Color32::from_rgb(
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

// ---------- Enum ComboBox Helpers ----------

fn combo_shape_kind(ui: &mut Ui, val: &mut ShapeKind) -> bool {
    let items = [
        (ShapeKind::Disc, "圆盘 (Disc)"),
        (ShapeKind::Square, "方形 (Square)"),
        (ShapeKind::Paraboloid, "抛物面 (Paraboloid)"),
        (ShapeKind::Bell, "钟形 (Bell)"),
        (ShapeKind::Capsule, "胶囊 (Capsule)"),
        (ShapeKind::Polygon, "多边形 (Polygon)"),
        (ShapeKind::Star, "星形 (Star)"),
        (ShapeKind::Brick, "砖块 (Brick)"),
        (ShapeKind::Wave, "波纹 (Wave)"),
    ];
    enum_combo(ui, "shape_kind", "形状类型:", val, &items)
}

fn combo_gradient_kind(ui: &mut Ui, val: &mut GradientKind) -> bool {
    let items = [
        (GradientKind::Linear, "线性 (Linear)"),
        (GradientKind::Radial, "径向 (Radial)"),
        (GradientKind::Axial, "轴对称 (Axial)"),
    ];
    enum_combo(ui, "grad_kind", "渐变类型:", val, &items)
}

fn combo_tile_shape(ui: &mut Ui, val: &mut TileShape) -> bool {
    let items = [
        (TileShape::Brick, "砖块 (Brick)"),
        (TileShape::Square, "方块 (Square)"),
        (TileShape::Disc, "圆盘 (Disc)"),
        (TileShape::Paraboloid, "抛物面 (Paraboloid)"),
    ];
    enum_combo(ui, "tile_shape", "图块形状:", val, &items)
}

fn combo_scatter_blend(ui: &mut Ui, val: &mut ScatterBlendMode) -> bool {
    let items = [
        (ScatterBlendMode::Max, "最大值 (Max)"),
        (ScatterBlendMode::Add, "相加 (Add)"),
        (ScatterBlendMode::Alpha, "透明度混合 (Alpha)"),
    ];
    enum_combo(ui, "scatter_blend", "叠加模式:", val, &items)
}

fn combo_multi_warp_mode(ui: &mut Ui, val: &mut MultiWarpMode) -> bool {
    let items = [
        (MultiWarpMode::Average, "平均 (Average)"),
        (MultiWarpMode::Min, "最小 (Min)"),
        (MultiWarpMode::Max, "最大 (Max)"),
    ];
    enum_combo(ui, "mwarp_mode", "采样模式:", val, &items)
}

fn combo_slope_blur_mode(ui: &mut Ui, val: &mut SlopeBlurMode) -> bool {
    let items = [
        (SlopeBlurMode::Blur, "模糊 (Blur)"),
        (SlopeBlurMode::Min, "侵蚀 Min"),
        (SlopeBlurMode::Max, "膨胀 Max"),
    ];
    enum_combo(ui, "slope_mode", "斜坡模式:", val, &items)
}

fn combo_bevel_corner(ui: &mut Ui, val: &mut BevelCornerMode) -> bool {
    let items = [
        (BevelCornerMode::Round, "圆角 (Round)"),
        (BevelCornerMode::Angular, "锐角 (Angular)"),
    ];
    enum_combo(ui, "bevel_corner", "拐角模式:", val, &items)
}

fn combo_blend_mode(ui: &mut Ui, val: &mut BlendMode) -> bool {
    let items = [
        (BlendMode::Copy, "覆盖 (Copy)"),
        (BlendMode::Add, "线性减淡/加 (Add)"),
        (BlendMode::Subtract, "相减 (Subtract)"),
        (BlendMode::Multiply, "正片叠底 (Multiply)"),
        (BlendMode::Screen, "滤色 (Screen)"),
        (BlendMode::Overlay, "叠加 (Overlay)"),
        (BlendMode::Max, "变亮 (Max)"),
        (BlendMode::Min, "变暗 (Min)"),
        (BlendMode::SmoothMax, "平滑变亮 (SmoothMax)"),
        (BlendMode::SmoothMin, "平滑变暗 (SmoothMin)"),
        (BlendMode::SoftLight, "柔光 (SoftLight)"),
        (BlendMode::Divide, "划分 (Divide)"),
    ];
    enum_combo(ui, "blend_mode", "混合模式:", val, &items)
}

fn combo_smooth_combine_mode(ui: &mut Ui, val: &mut SmoothCombineMode) -> bool {
    let items = [
        (SmoothCombineMode::Max, "平滑最大值 (Max)"),
        (SmoothCombineMode::Min, "平滑最小值 (Min)"),
    ];
    enum_combo(ui, "smooth_combine_mode", "合成模式:", val, &items)
}

fn combo_normal_format(ui: &mut Ui, val: &mut NormalFormat) -> bool {
    let items = [
        (NormalFormat::Opengl, "OpenGL (Y+)"),
        (NormalFormat::Directx, "DirectX (Y-)"),
    ];
    enum_combo(ui, "normal_fmt", "法线格式:", val, &items)
}

fn enum_combo<T: Copy + PartialEq>(
    ui: &mut Ui,
    _id: &str,
    label: &str,
    val: &mut T,
    items: &[(T, &str)],
) -> bool {
    let mut changed = false;
    let current = items
        .iter()
        .find(|(k, _)| *k == *val)
        .map_or("", |(_, s)| *s);
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5));
        ui.menu_button(
            RichText::new(current)
                .size(11.5)
                .color(Color32::from_rgb(232, 236, 244)),
            |ui| {
                for &(k, text) in items {
                    if ui.selectable_label(*val == k, text).clicked() {
                        if *val != k {
                            *val = k;
                            changed = true;
                        }
                        ui.close();
                    }
                }
            },
        );
    });
    changed
}
