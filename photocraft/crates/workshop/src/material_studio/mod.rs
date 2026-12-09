//! Independent Substance-Designer-class procedural PBR Material Node Graph workspace
//! (`StudioMode::MaterialGraph`), embedded inside PhotoCraft as a dedicated full-window studio.

pub mod canvas;
pub mod inspector;
pub mod layout;
pub mod node_meta;
pub mod preview;
pub mod worker;

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use craft::theme::variant::Tone;
use craft_matgraph::{
    EnginePack, EvalCache, ExternalAssetMap, MaterialEvalReport, MaterialGraph, NodeOutput,
    ParamValue, PbrMaterialSet, evaluate_graph_with_assets, get_preset, stylized_painted_tiles,
};
use craft_pbr_preview::{PreviewOptions, save_pbr_sheet};
use egui::{
    Align, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui,
    pos2, vec2,
};
use serde_json::{Value, json};

use photocraft_ui_egui::PhotocraftApp;
use crate::WorkshopPlugin;
use crate::studio_bridge::{BridgeAction, BridgeViewSnapshot};
use crate::studio_project::{CaseCategory, CaseEntry, discover_cases_dir, scan_case_library};

use self::canvas::{CanvasContext, GraphCanvasState, Selection, show_graph_canvas};
use self::inspector::show_inspector_pane;
use self::layout::{add_node, auto_layout_graph, delete_node};
use self::node_meta::{DEFAULT_PRESET, NodeCategory, OpKind, PRESETS, PbrChannel, preset_label};
use self::preview::{
    Preview2DContext, Preview2DSource, Preview2DState, Preview3DJobParams, Preview3DState,
    apply_3d_preview_image, preview_3d_key, render_3d_preview_image, show_2d_pane, show_3d_pane,
};
use self::worker::{EvalRequest, MaterialWorker, Preview3DRequest, WorkerPayload, WorkerResult};

const MAX_UNDO_HISTORY: usize = 50;

#[derive(Clone)]
struct MaterialUndoSnapshot {
    graph: MaterialGraph,
    node_positions: HashMap<String, Pos2>,
}

/// Persistent state of the Material Node Graph workspace (survives switching freely between
/// `Photo`, `MaterialGraph`, and `UiStudio`).
pub struct MaterialStudioState {
    pub initialized: bool,
    pub active_preset: String,
    /// Optional human-readable label when a custom external JSON graph or Case Library item is loaded.
    pub custom_title: Option<String>,
    /// Dynamically scanned Case Library entries on disk (zero hardcoded registration).
    pub case_library: Vec<CaseEntry>,
    pub cases_scanned: bool,
    pub graph: MaterialGraph,
    pub eval_cache: EvalCache,
    pub eval_generation: u64,
    pub dirty: bool,
    pub last_error: Option<String>,
    pub material: Option<PbrMaterialSet>,
    pub report: Option<MaterialEvalReport>,
    pub node_outputs: HashMap<String, NodeOutput>,
    pub node_positions: HashMap<String, Pos2>,
    pub selected: Selection,
    pub selected_node_port: Option<String>,
    pub canvas: GraphCanvasState,
    pub preview_3d: Preview3DState,
    pub preview_2d: Preview2DState,
    /// Resizable 4-pane split ratios matching the Substance Designer layout.
    pub right_ratio: f32,
    pub top_ratio: f32,
    pub bottom_split: f32,
    // Non-blocking background evaluation + 3D GGX render worker
    worker: Option<MaterialWorker>,
    worker_seq: u64,
    min_valid_eval_seq: u64,
    min_valid_3d_seq: u64,
    pending_clear_worker_cache: bool,
    // Bounded Undo/Redo history (cap 50 steps)
    undo_stack: VecDeque<MaterialUndoSnapshot>,
    redo_stack: VecDeque<MaterialUndoSnapshot>,
    drag_undo_captured: bool,
}

impl Default for MaterialStudioState {
    fn default() -> Self {
        Self {
            initialized: false,
            active_preset: DEFAULT_PRESET.to_string(),
            custom_title: None,
            case_library: Vec::new(),
            cases_scanned: false,
            graph: stylized_painted_tiles(256),
            eval_cache: EvalCache::new(),
            eval_generation: 0,
            dirty: true,
            last_error: None,
            material: None,
            report: None,
            node_outputs: HashMap::new(),
            node_positions: HashMap::new(),
            selected: Selection::None,
            selected_node_port: None,
            canvas: GraphCanvasState::default(),
            preview_3d: Preview3DState::default(),
            preview_2d: Preview2DState::default(),
            right_ratio: 0.315,
            top_ratio: 0.58,
            bottom_split: 0.47,
            worker: None,
            worker_seq: 0,
            min_valid_eval_seq: 0,
            min_valid_3d_seq: 0,
            pending_clear_worker_cache: false,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            drag_undo_captured: false,
        }
    }
}

impl MaterialStudioState {
    /// Ensure default preset (`stylized_painted_tiles`) is loaded on first open.
    pub fn ensure_initialized(&mut self) {
        if !self.initialized {
            self.load_preset(DEFAULT_PRESET);
        }
        if !self.cases_scanned {
            self.refresh_case_library();
        }
    }

    /// Rescan the runtime Case Library directory (`cases/`) for PBR material projects.
    pub fn refresh_case_library(&mut self) {
        let (_, all) = scan_case_library(None);
        self.case_library = all
            .into_iter()
            .filter(|c| c.category == CaseCategory::PbrMaterial)
            .collect();
        self.cases_scanned = true;
    }

    fn capture_snapshot(&self) -> MaterialUndoSnapshot {
        MaterialUndoSnapshot {
            graph: self.graph.clone(),
            node_positions: self.node_positions.clone(),
        }
    }

    fn push_snapshot(&mut self, snap: MaterialUndoSnapshot) {
        self.undo_stack.push_back(snap);
        while self.undo_stack.len() > MAX_UNDO_HISTORY {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
    }

    /// Record the current `(MaterialGraph, node_positions)` as an Undo checkpoint (capped at 50 steps).
    pub fn push_undo_snapshot(&mut self) {
        let snap = self.capture_snapshot();
        self.push_snapshot(snap);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    /// Restore the previous graph & layout snapshot (`Ctrl+Z`).
    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop_back() else {
            return false;
        };
        let current = self.capture_snapshot();
        self.redo_stack.push_back(current);
        while self.redo_stack.len() > MAX_UNDO_HISTORY {
            self.redo_stack.pop_front();
        }
        self.apply_history_snapshot(prev);
        true
    }

    /// Re-apply the most recently undone graph & layout snapshot (`Ctrl+Shift+Z` / `Ctrl+Y`).
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop_back() else {
            return false;
        };
        let current = self.capture_snapshot();
        self.undo_stack.push_back(current);
        while self.undo_stack.len() > MAX_UNDO_HISTORY {
            self.undo_stack.pop_front();
        }
        self.apply_history_snapshot(next);
        true
    }

    fn apply_history_snapshot(&mut self, snap: MaterialUndoSnapshot) {
        let res_changed = self.graph.resolution != snap.graph.resolution;
        self.graph = snap.graph;
        self.node_positions = snap.node_positions;
        if res_changed {
            self.eval_cache.clear();
            self.pending_clear_worker_cache = true;
        }
        if let Selection::Node(id) = &self.selected
            && !self.graph.nodes.iter().any(|n| n.id == *id)
        {
            self.selected = Selection::None;
            self.selected_node_port = None;
        }
        self.canvas.context_menu = None;
        self.canvas.prune_thumb_cache(&self.graph);
        self.invalidate_inflight_worker_jobs();
        self.dirty = true;
        self.last_error = None;
    }

    fn invalidate_inflight_worker_jobs(&mut self) {
        self.worker_seq = self.worker_seq.saturating_add(1);
        self.min_valid_eval_seq = self.worker_seq;
        self.min_valid_3d_seq = self.worker_seq;
        self.preview_3d.submitted_key = 0;
    }

    /// Load an arbitrary runtime `MaterialGraph` (from disk JSON, Case Library, or live MCP injection)
    /// without requiring any preset registration or recompilation.
    pub fn load_graph(&mut self, graph: MaterialGraph, display_label: String) {
        if self.initialized {
            self.push_undo_snapshot();
        }
        self.custom_title = Some(display_label);
        self.graph = graph;
        self.eval_cache.clear();
        self.pending_clear_worker_cache = true;
        self.node_outputs.clear();
        self.canvas.thumb_cache.clear();
        self.canvas.context_menu = None;
        self.node_positions = auto_layout_graph(&self.graph);
        self.selected = default_initial_selection(&self.graph);
        self.selected_node_port = None;
        self.preview_2d.source = Preview2DSource::SelectedNode;
        self.canvas.needs_initial_frame = true;
        self.invalidate_inflight_worker_jobs();
        self.dirty = true;
        self.last_error = None;
        self.initialized = true;
    }

    /// Update one exposed parameter on the active material graph from JSON (`float`, `int`, `bool`, or `[r,g,b,a]`).
    pub fn set_exposed_param_json(&mut self, name: &str, val: &Value) -> Result<(), String> {
        let Some(existing) = self.graph.exposed_params.get(name).cloned() else {
            let keys: Vec<&str> = self.graph.exposed_params.keys().map(String::as_str).collect();
            return Err(format!("未知暴露参数 `{name}`（当前材质图可用参数：{keys:?}）"));
        };
        let next = match existing.value {
            ParamValue::Float { .. } => {
                let f = val
                    .as_f64()
                    .filter(|n| n.is_finite())
                    .ok_or_else(|| format!("参数 `{name}` 需要数值"))?;
                ParamValue::Float { value: f as f32 }
            }
            ParamValue::Int { .. } => {
                let i = val
                    .as_i64()
                    .or_else(|| val.as_f64().map(|f| f.round() as i64))
                    .ok_or_else(|| format!("参数 `{name}` 需要整数"))?;
                ParamValue::Int { value: i }
            }
            ParamValue::Bool { .. } => {
                let b = val
                    .as_bool()
                    .ok_or_else(|| format!("参数 `{name}` 需要布尔值"))?;
                ParamValue::Bool { value: b }
            }
            ParamValue::Color { .. } => {
                let arr = val
                    .as_array()
                    .filter(|a| a.len() == 4)
                    .ok_or_else(|| format!("参数 `{name}` 需要 4 元 RGBA 数组"))?;
                let mut rgba = [0.0_f32; 4];
                for (dst, src) in rgba.iter_mut().zip(arr.iter()) {
                    *dst = src
                        .as_f64()
                        .filter(|n| n.is_finite())
                        .ok_or_else(|| format!("参数 `{name}` RGBA 分量必须为有限数字"))?
                        as f32;
                }
                ParamValue::Color { value: rgba }
            }
        };
        self.graph
            .set_param(name, next)
            .map_err(|e| format!("更新参数 `{name}` 失败: {e}"))?;
        self.dirty = true;
        Ok(())
    }

    /// Load a named built-in material preset into the interactive node graph.
    pub fn load_preset(&mut self, preset: &str) {
        if self.initialized {
            self.push_undo_snapshot();
        }
        let res = if self.initialized {
            self.graph.resolution
        } else {
            256
        };
        let slug = if get_preset(preset, res).is_some() {
            preset
        } else {
            DEFAULT_PRESET
        };
        let graph = get_preset(slug, res).unwrap_or_else(|| stylized_painted_tiles(res));
        self.active_preset = slug.to_string();
        self.custom_title = None;
        self.graph = graph;
        self.eval_cache.clear();
        self.pending_clear_worker_cache = true;
        self.node_outputs.clear();
        self.canvas.thumb_cache.clear();
        self.canvas.context_menu = None;
        self.node_positions = auto_layout_graph(&self.graph);
        self.selected = default_initial_selection(&self.graph);
        self.selected_node_port = None;
        self.preview_2d.source = Preview2DSource::SelectedNode;
        self.canvas.needs_initial_frame = true;
        self.invalidate_inflight_worker_jobs();
        self.dirty = true;
        self.last_error = None;
        self.initialized = true;
    }

    /// Synchronously evaluate the material DAG right now (for MCP/control calls, export, and unit tests).
    pub fn evaluate_sync_now(&mut self) {
        self.evaluate_sync_now_with_assets(None);
    }

    /// Synchronously evaluate the material DAG through `EvalCache`, supplying live PS assets to
    /// any [`craft_matgraph::NodeOp::LiveImage`] nodes. Used ONLY by MCP/control calls, export,
    /// bridge sync, and unit tests — interactive UI frames use [`MaterialWorker`].
    pub fn evaluate_sync_now_with_assets(&mut self, external_assets: Option<&ExternalAssetMap>) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        self.invalidate_inflight_worker_jobs();
        match evaluate_graph_with_assets(&self.graph, Some(&mut self.eval_cache), true, external_assets)
        {
            Ok((mat, rep, outputs)) => {
                self.material = Some(mat);
                self.report = Some(rep);
                self.node_outputs = outputs;
                self.eval_generation = self.eval_generation.wrapping_add(1);
                self.canvas.prune_thumb_cache(&self.graph);
                self.last_error = None;
            }
            Err(err) => {
                self.last_error = Some(err.to_string());
            }
        }
    }

    /// Backward-compatible alias for [`Self::evaluate_sync_now`] (used by MCP/tests).
    pub fn evaluate_if_dirty(&mut self) {
        self.evaluate_sync_now();
    }

    /// Backward-compatible alias for [`Self::evaluate_sync_now_with_assets`] (used by MCP/bridge/tests).
    pub fn evaluate_if_dirty_with_assets(&mut self, external_assets: Option<&ExternalAssetMap>) {
        self.evaluate_sync_now_with_assets(external_assets);
    }

    /// Drain all finished background worker jobs and apply at most one newest evaluation & 3D render.
    fn poll_worker_results(&mut self, ctx: &egui::Context) {
        let Some(worker) = self.worker.as_ref() else {
            return;
        };
        let mut latest_eval: Option<WorkerResult> = None;
        let mut latest_3d: Option<WorkerResult> = None;
        let mut latest_error: Option<String> = None;

        while let Some(res) = worker.try_recv() {
            match &res.payload {
                WorkerPayload::Evaluated { .. } => {
                    if res.seq >= self.min_valid_eval_seq
                        && latest_eval.as_ref().is_none_or(|prev| res.seq >= prev.seq)
                    {
                        latest_eval = Some(res);
                    }
                }
                WorkerPayload::Preview3D { .. } => {
                    if res.seq >= self.min_valid_3d_seq
                        && latest_3d.as_ref().is_none_or(|prev| res.seq >= prev.seq)
                    {
                        latest_3d = Some(res);
                    }
                }
                WorkerPayload::Error(msg) => {
                    if res.seq >= self.min_valid_eval_seq.min(self.min_valid_3d_seq) {
                        latest_error = Some(msg.clone());
                    }
                }
            }
        }

        if let Some(res) = latest_eval
            && let WorkerPayload::Evaluated {
                material,
                report,
                node_outputs,
                preview_3d,
            } = res.payload
        {
            self.material = Some(*material);
            self.report = Some(*report);
            self.node_outputs = node_outputs;
            self.eval_generation = self.eval_generation.wrapping_add(1);
            self.canvas.prune_thumb_cache(&self.graph);
            self.last_error = None;
            if let Some((params_key, img)) = preview_3d {
                let full_key = preview_3d_key(self.eval_generation, params_key);
                apply_3d_preview_image(ctx, &mut self.preview_3d, full_key, img);
                self.preview_3d.submitted_key = full_key;
            } else {
                self.preview_3d.submitted_key = 0;
            }
        }

        if let Some(res) = latest_3d
            && let WorkerPayload::Preview3D {
                eval_generation,
                key,
                image,
            } = res.payload
            && eval_generation == self.eval_generation
        {
            apply_3d_preview_image(ctx, &mut self.preview_3d, key, image);
        }

        if let Some(err) = latest_error {
            self.last_error = Some(err);
        }
    }

    fn submit_eval_if_dirty(&mut self, ctx: &egui::Context, external_assets: &ExternalAssetMap) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let clear_cache = std::mem::take(&mut self.pending_clear_worker_cache);
        if self.worker.is_none() {
            self.worker = MaterialWorker::spawn();
        }
        self.worker_seq = self.worker_seq.saturating_add(1);
        let seq = self.worker_seq;
        self.min_valid_eval_seq = seq;
        self.min_valid_3d_seq = seq;

        let p3d_params = self.preview_3d.job_params();
        if let Some(worker) = self.worker.as_ref() {
            worker.submit_eval(EvalRequest {
                seq,
                graph: self.graph.clone(),
                external_assets: external_assets.clone(),
                clear_cache,
                preview_3d: Some(p3d_params),
                ctx: Some(ctx.clone()),
            });
        } else {
            // Graceful synchronous fallback (e.g. wasm32 where OS threads are unavailable).
            if clear_cache {
                self.eval_cache.clear();
            }
            self.dirty = true;
            self.evaluate_sync_now_with_assets(Some(external_assets));
        }
    }

    fn submit_3d_preview(&mut self, ctx: &egui::Context, key: u64, params: Preview3DJobParams) {
        let Some(mat) = self.material.as_ref() else {
            return;
        };
        if self.worker.is_none() {
            self.worker = MaterialWorker::spawn();
        }
        self.worker_seq = self.worker_seq.saturating_add(1);
        let seq = self.worker_seq;
        self.preview_3d.submitted_key = key;

        if let Some(worker) = self.worker.as_ref() {
            worker.submit_preview_3d(Preview3DRequest {
                seq,
                eval_generation: self.eval_generation,
                key,
                material: mat.clone(),
                params,
                ctx: Some(ctx.clone()),
            });
        } else if let Ok(img) = render_3d_preview_image(mat, &params) {
            apply_3d_preview_image(ctx, &mut self.preview_3d, key, img);
        }
    }

    fn is_worker_busy(&self) -> bool {
        self.worker.as_ref().is_some_and(MaterialWorker::is_busy)
    }

    /// Mark the material graph dirty after a live PhotoCraft bridge sync, optionally selecting
    /// the materialized or updated `LiveImage` node for immediate 2D/3D inspection.
    pub fn mark_dirty_from_bridge(&mut self, select_node_id: Option<String>) {
        self.dirty = true;
        self.last_error = None;
        if let Some(id) = select_node_id {
            self.selected = Selection::Node(id);
            self.selected_node_port = None;
            self.preview_2d.source = Preview2DSource::SelectedNode;
        }
    }
}

fn default_initial_selection(graph: &MaterialGraph) -> Selection {
    if let Some(bc) = &graph.outputs.base_color {
        return Selection::Node(bc.node.clone());
    }
    if let Some(first) = graph.nodes.last() {
        return Selection::Node(first.id.clone());
    }
    Selection::None
}

/// Deferred toolbar actions executed outside `.clicked()` blocks (keeps `xtask panel-commands` clean).
enum ToolbarAction {
    None,
    Undo,
    Redo,
    SwitchPreset(String),
    OpenCase(String),
    OpenCaseManager,
    RefreshCases,
    OpenJson,
    AddNode(OpKind),
    ImportActivePhoto,
    ImportActivePhotoAsPbr,
    AutoLayout,
    FitView,
    FocusOutputs,
    DeleteSelected,
    SetResolution(u32),
    ExportFullPbr,
    SendToPhoto,
    SaveJson,
    ResetPreset,
}

fn handle_undo_redo_shortcuts(ctx: &egui::Context) -> ToolbarAction {
    if ctx.egui_wants_keyboard_input() {
        return ToolbarAction::None;
    }
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
            || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
        {
            ToolbarAction::Redo
        } else if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z) {
            ToolbarAction::Undo
        } else {
            ToolbarAction::None
        }
    })
}

fn input_may_mutate_state(ctx: &egui::Context) -> (bool, bool) {
    ctx.input(|i| {
        let pointer_down = i.pointer.any_down();
        let active = pointer_down
            || i.pointer.any_pressed()
            || i.pointer.any_released()
            || i.events
                .iter()
                .any(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)));
        (pointer_down, active)
    })
}

/// Renders the full-window Substance-style Material Node Graph workspace.
pub fn show(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ui: &mut Ui) {
    ws.material_studio.ensure_initialized();
    let ctx = ui.ctx().clone();
    ws.material_studio.poll_worker_results(&ctx);
    crate::studio_bridge::auto_sync_dirty_links(ws, app);

    let key_action = handle_undo_redo_shortcuts(&ctx);
    if !matches!(key_action, ToolbarAction::None) {
        execute_toolbar_action(ws, app, key_action);
    }

    let full_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full_rect, CornerRadius::ZERO, Color32::from_rgb(0x18, 0x19, 0x1C));

    let toolbar_h = 34.0;
    let toolbar_rect = Rect::from_min_max(
        full_rect.min,
        pos2(full_rect.max.x, (full_rect.min.y + toolbar_h).min(full_rect.max.y)),
    );
    let work_rect = Rect::from_min_max(pos2(full_rect.min.x, toolbar_rect.max.y), full_rect.max);

    let has_active_photo = app.session.active().is_some();
    let action = show_top_toolbar(ui, toolbar_rect, &ws.material_studio, has_active_photo);
    execute_toolbar_action(ws, app, action);

    if let Some(err) = ws.material_studio.last_error.clone() {
        draw_error_strip(ui, work_rect, &err);
    }

    let (pointer_down, may_mutate) = input_may_mutate_state(&ctx);
    let pre_pane_snap = if may_mutate && !ws.material_studio.drag_undo_captured {
        Some(ws.material_studio.capture_snapshot())
    } else {
        None
    };

    let bridge_snap = crate::studio_bridge::snapshot(ws, app);
    let pane_out = show_four_pane_layout(ui, work_rect, &mut ws.material_studio, &bridge_snap);

    if pane_out.mutated {
        if let Some(snap) = pre_pane_snap {
            ws.material_studio.push_snapshot(snap);
        }
        if pointer_down {
            ws.material_studio.drag_undo_captured = true;
        }
    }
    if !pointer_down {
        ws.material_studio.drag_undo_captured = false;
    }

    if let Some(b_action) = pane_out.bridge_action {
        crate::studio_bridge::execute_bridge_action(ws, app, b_action);
    }

    if ws.material_studio.dirty {
        ws.material_studio
            .submit_eval_if_dirty(&ctx, &ws.studio_bridge.assets);
    } else if let Some((key, params)) = pane_out.pending_3d {
        ws.material_studio.submit_3d_preview(&ctx, key, params);
    }
}

fn show_top_toolbar(
    ui: &mut Ui,
    rect: Rect,
    st: &MaterialStudioState,
    has_active_photo: bool,
) -> ToolbarAction {
    let mut action = ToolbarAction::None;
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x27, 0x29, 0x2D));
    p.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, Color32::from_rgb(0x14, 0x15, 0x18)),
    );

    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 3.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = 6.0;

    show_toolbar_source_group(&mut bar, st, &mut action);
    show_toolbar_add_node_menu(&mut bar, has_active_photo, &mut action);
    bar.separator();
    show_toolbar_edit_group(&mut bar, st, &mut action);
    bar.separator();
    show_toolbar_export_group(&mut bar, &mut action);

    bar.with_layout(Layout::right_to_left(Align::Center), |ui| {
        draw_status_badges(ui, st);
    });

    action
}

fn show_toolbar_source_group(bar: &mut Ui, st: &MaterialStudioState, action: &mut ToolbarAction) {
    let active_lbl = st
        .custom_title
        .clone()
        .unwrap_or_else(|| preset_label(&st.active_preset).to_string());
    bar.menu_button(
        RichText::new(active_lbl)
            .size(11.5)
            .color(Color32::from_rgb(235, 238, 244)),
        |ui| {
            for entry in PRESETS {
                let sel = st.custom_title.is_none() && st.active_preset == entry.slug;
                if ui.selectable_label(sel, entry.label).clicked() {
                    if !sel {
                        *action = ToolbarAction::SwitchPreset(entry.slug.to_string());
                    }
                    ui.close();
                }
            }
        },
    );

    bar.menu_button(
        RichText::new(format!("案例库 ({})", st.case_library.len()))
            .size(11.5)
            .color(Color32::from_rgb(0xFB, 0xCF, 0x7A)),
        |ui| {
            ui.set_min_width(220.0);
            if ui
                .button(
                    RichText::new("打开缩略图贴图库管理...")
                        .strong()
                        .color(Color32::from_rgb(0xFB, 0xCF, 0x7A)),
                )
                .clicked()
            {
                *action = ToolbarAction::OpenCaseManager;
                ui.close();
            }
            ui.separator();
            if st.case_library.is_empty() {
                ui.label(
                    RichText::new("暂未在 cases/ 发现材质案例")
                        .size(11.0)
                        .color(Color32::from_rgb(160, 166, 178)),
                );
            } else {
                for case in &st.case_library {
                    let lbl = format!("{} · {}", case.id, case.title);
                    if ui.button(lbl).clicked() {
                        *action = ToolbarAction::OpenCase(case.id.clone());
                        ui.close();
                    }
                }
            }
            ui.separator();
            if ui.button("刷新案例库 (扫描 cases/)").clicked() {
                *action = ToolbarAction::RefreshCases;
                ui.close();
            }
        },
    );

    if bar
        .add(
            egui::Button::new(
                RichText::new("贴图库管理")
                    .strong()
                    .size(11.5)
                    .color(Color32::from_rgb(0xFF, 0xEE, 0xCE)),
            )
            .fill(Color32::from_rgb(0x6D, 0x4A, 0x1D))
            .corner_radius(CornerRadius::same(3))
            .min_size(vec2(76.0, 22.0)),
        )
        .on_hover_text("打开可视化 PBR 贴图库缩略图界面，支持 3D/BaseColor/Normal/Height 预览与删除管理")
        .clicked()
    {
        *action = ToolbarAction::OpenCaseManager;
    }

    if toolbar_btn(bar, "打开图 JSON", false).clicked() {
        *action = ToolbarAction::OpenJson;
    }
}

fn show_toolbar_add_node_menu(bar: &mut Ui, has_active_photo: bool, action: &mut ToolbarAction) {
    // "+ 添加节点 ▾" categorized menu covering live PS import + all 36 catalog NodeOp variants
    bar.menu_button(
        RichText::new("+ 添加节点")
            .strong()
            .size(12.0)
            .color(Color32::from_rgb(240, 244, 250)),
        |ui| {
            if ui
                .add_enabled(
                    has_active_photo,
                    egui::Button::new(
                        RichText::new("导入当前 PS 图像 (LiveImage)")
                            .color(Color32::from_rgb(218, 198, 255)),
                    ),
                )
                .clicked()
            {
                *action = ToolbarAction::ImportActivePhoto;
                ui.close();
            }
            if ui
                .add_enabled(
                    has_active_photo,
                    egui::Button::new(
                        RichText::new("从当前 PS 图像一键生成 PBR 材质图")
                            .color(Color32::from_rgb(175, 232, 210)),
                    ),
                )
                .clicked()
            {
                *action = ToolbarAction::ImportActivePhotoAsPbr;
                ui.close();
            }
            ui.separator();
            for cat in NodeCategory::ALL {
                ui.menu_button(cat.label(), |ui| {
                    for kind in OpKind::ALL {
                        if kind.category() == cat && ui.button(kind.label()).clicked() {
                            *action = ToolbarAction::AddNode(kind);
                            ui.close();
                        }
                    }
                });
            }
        },
    );
}

fn show_toolbar_edit_group(bar: &mut Ui, st: &MaterialStudioState, action: &mut ToolbarAction) {
    if bar
        .add_enabled(
            st.can_undo(),
            egui::Button::new(RichText::new("撤销").size(11.5))
                .fill(Color32::from_rgb(0x37, 0x3A, 0x41))
                .corner_radius(CornerRadius::same(3))
                .min_size(vec2(0.0, 22.0)),
        )
        .on_hover_text(format!("撤销材质图修改 (Ctrl+Z) · 可撤销 {} 步", st.undo_len()))
        .clicked()
    {
        *action = ToolbarAction::Undo;
    }
    if bar
        .add_enabled(
            st.can_redo(),
            egui::Button::new(RichText::new("重做").size(11.5))
                .fill(Color32::from_rgb(0x37, 0x3A, 0x41))
                .corner_radius(CornerRadius::same(3))
                .min_size(vec2(0.0, 22.0)),
        )
        .on_hover_text(format!(
            "重做材质图修改 (Ctrl+Shift+Z / Ctrl+Y) · 可重做 {} 步",
            st.redo_len()
        ))
        .clicked()
    {
        *action = ToolbarAction::Redo;
    }
    if toolbar_btn(bar, "自动排列", false).clicked() {
        *action = ToolbarAction::AutoLayout;
    }
    if toolbar_btn(bar, "适应视图", false).clicked() {
        *action = ToolbarAction::FitView;
    }
    if toolbar_btn(bar, "定位输出", false).clicked() {
        *action = ToolbarAction::FocusOutputs;
    }
    let can_del = matches!(st.selected, Selection::Node(_));
    if bar
        .add_enabled(
            can_del,
            egui::Button::new(RichText::new("删除节点").size(11.5))
                .fill(Color32::from_rgb(0x46, 0x33, 0x35))
                .corner_radius(CornerRadius::same(3)),
        )
        .clicked()
    {
        *action = ToolbarAction::DeleteSelected;
    }

    bar.menu_button(
        RichText::new(format!("{}px", st.graph.resolution))
            .size(11.5)
            .color(Color32::from_rgb(225, 230, 238)),
        |ui| {
            for &r in &[256u32, 512, 1024] {
                if ui.selectable_label(st.graph.resolution == r, format!("{r}×{r}")).clicked() {
                    if st.graph.resolution != r {
                        *action = ToolbarAction::SetResolution(r);
                    }
                    ui.close();
                }
            }
        },
    );
}

fn show_toolbar_export_group(bar: &mut Ui, action: &mut ToolbarAction) {
    if toolbar_btn(bar, "导出全套 PBR 贴图", true).clicked() {
        *action = ToolbarAction::ExportFullPbr;
    }
    if toolbar_btn(bar, "发送到图像编辑", false).clicked() {
        *action = ToolbarAction::SendToPhoto;
    }
    if toolbar_btn(bar, "保存图 JSON", false).clicked() {
        *action = ToolbarAction::SaveJson;
    }
    if toolbar_btn(bar, "重置预设", false).clicked() {
        *action = ToolbarAction::ResetPreset;
    }
}

fn toolbar_btn(ui: &mut Ui, label: &str, primary: bool) -> egui::Response {
    let fill = if primary {
        Color32::from_rgb(0x23, 0x6E, 0x58)
    } else {
        Color32::from_rgb(0x37, 0x3A, 0x41)
    };
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(11.5)
                .color(Color32::from_rgb(235, 238, 244)),
        )
        .fill(fill)
        .corner_radius(CornerRadius::same(3))
        .min_size(vec2(0.0, 22.0)),
    )
}

fn draw_status_badges(ui: &mut Ui, st: &MaterialStudioState) {
    if st.is_worker_busy() || st.dirty {
        egui::Frame::new()
            .fill(Color32::from_rgb(0x28, 0x4C, 0x7A))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(egui::Margin::symmetric(7, 2))
            .show(ui, |ui| {
                ui.label(RichText::new("后台求值中...").size(11.0).color(Color32::WHITE));
            });
    }
    let Some(rep) = &st.report else {
        return;
    };
    let seam = rep
        .base_color_seam
        .overall_seam_score
        .max(rep.height_seam.overall_seam_score);
    let (seam_bg, seam_lbl) = if seam < 0.05 {
        (Color32::from_rgb(0x21, 0x5E, 0x45), format!("四方无缝 {seam:.3}"))
    } else {
        (Color32::from_rgb(0x7A, 0x56, 0x20), format!("接缝分 {seam:.3}"))
    };
    egui::Frame::new()
        .fill(seam_bg)
        .corner_radius(CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(seam_lbl).size(11.0).color(Color32::WHITE));
        });

    let total = rep.stats.cache_hits + rep.stats.cache_misses;
    let stat_text = format!(
        "{:.1} ms | 缓存命中 {}/{}",
        rep.stats.eval_ms, rep.stats.cache_hits, total
    );
    egui::Frame::new()
        .fill(Color32::from_rgb(0x1F, 0x21, 0x25))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(stat_text)
                    .size(11.0)
                    .color(Color32::from_rgb(195, 202, 212)),
            );
        });
}

fn execute_toolbar_action(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, action: ToolbarAction) {
    match action {
        ToolbarAction::None => {}
        ToolbarAction::Undo => {
            ws.material_studio.undo();
        }
        ToolbarAction::Redo => {
            ws.material_studio.redo();
        }
        ToolbarAction::SwitchPreset(slug) => {
            ws.material_studio.load_preset(&slug);
        }
        ToolbarAction::OpenCase(id) => {
            let ctx = app.ctx().clone();
            if let Err(err) =
                crate::studio_project::open_case_by_id_or_path(ws, app, Some(&ctx), Some(&id), None, None, None)
            {
                post_toast(app, "打开案例失败", &err, Tone::Bad);
            }
        }
        ToolbarAction::OpenCaseManager => {
            ws.case_manager
                .open_for(crate::case_manager::CaseFilterTab::PbrMaterial);
            app.ctx().request_repaint();
        }
        ToolbarAction::RefreshCases => {
            ws.material_studio.refresh_case_library();
            let count = ws.material_studio.case_library.len();
            post_toast(app, "已刷新材质案例库", &format!("发现 {count} 个材质案例"), Tone::Neutral);
        }
        ToolbarAction::OpenJson => {
            let start_dir = discover_cases_dir();
            if let Err(err) = app.pick_file_bytes_in_dir(&["json", "pcmat"], start_dir, |app, path, bytes| {
                let ctx = app.ctx().clone();
                crate::with_plugin(app, |ws, app| {
                    crate::studio_project::open_studio_json_bytes(ws, app, Some(&ctx), &path, &bytes)
                        .map(|o| o.to_json())
                })
                .ok_or_else(|| "AI Workshop plugin not installed".to_owned())?
            }) {
                post_toast(app, "无法打开文件选择器", &err, Tone::Bad);
            }
        }
        ToolbarAction::AddNode(kind) => {
            let st = &mut ws.material_studio;
            st.push_undo_snapshot();
            let view_center = st.canvas.last_canvas_rect.center();
            let g_pos = st.canvas.screen_to_graph(st.canvas.last_canvas_rect.min, view_center);
            let id = add_node(&mut st.graph, &mut st.node_positions, kind, g_pos);
            st.selected = Selection::Node(id);
            st.selected_node_port = None;
            st.dirty = true;
        }
        ToolbarAction::ImportActivePhoto => {
            ws.material_studio.push_undo_snapshot();
            crate::studio_bridge::execute_bridge_action(
                ws,
                app,
                BridgeAction::ImportActivePhoto {
                    build_pbr_graph: false,
                },
            );
        }
        ToolbarAction::ImportActivePhotoAsPbr => {
            ws.material_studio.push_undo_snapshot();
            crate::studio_bridge::execute_bridge_action(
                ws,
                app,
                BridgeAction::ImportActivePhoto {
                    build_pbr_graph: true,
                },
            );
        }
        ToolbarAction::AutoLayout => {
            let st = &mut ws.material_studio;
            st.push_undo_snapshot();
            st.node_positions = auto_layout_graph(&st.graph);
            st.canvas.fit_all_requested = true;
        }
        ToolbarAction::FitView => {
            ws.material_studio.canvas.fit_all_requested = true;
        }
        ToolbarAction::FocusOutputs => {
            ws.material_studio.canvas.focus_outputs_requested = true;
        }
        ToolbarAction::DeleteSelected => {
            let st = &mut ws.material_studio;
            if let Selection::Node(id) = st.selected.clone() {
                let snap = st.capture_snapshot();
                if delete_node(&mut st.graph, &mut st.node_positions, &id) {
                    st.push_snapshot(snap);
                    st.canvas.prune_thumb_cache(&st.graph);
                    st.selected = Selection::None;
                    st.selected_node_port = None;
                    st.dirty = true;
                }
            }
        }
        ToolbarAction::SetResolution(res) => {
            let st = &mut ws.material_studio;
            st.push_undo_snapshot();
            st.graph.resolution = res;
            st.eval_cache.clear();
            st.pending_clear_worker_cache = true;
            st.dirty = true;
        }
        ToolbarAction::ExportFullPbr => {
            export_full_pbr_maps(ws, app);
        }
        ToolbarAction::SendToPhoto => {
            send_to_photo_workspace(ws, app);
        }
        ToolbarAction::SaveJson => {
            save_graph_json(ws, app);
        }
        ToolbarAction::ResetPreset => {
            let slug = ws.material_studio.active_preset.clone();
            ws.material_studio.load_preset(&slug);
        }
    }
}

struct FourPaneOutput {
    bridge_action: Option<BridgeAction>,
    pending_3d: Option<(u64, Preview3DJobParams)>,
    mutated: bool,
}

fn show_four_pane_layout(
    ui: &mut Ui,
    work_rect: Rect,
    st: &mut MaterialStudioState,
    bridge: &BridgeViewSnapshot,
) -> FourPaneOutput {
    let split_w = 5.0;
    let total_w = work_rect.width().max(320.0);
    let total_h = work_rect.height().max(240.0);

    let right_w = (total_w * st.right_ratio).clamp(260.0, (total_w * 0.48).max(260.0));
    let left_w = (total_w - right_w - split_w).max(200.0);
    let top_h = (total_h * st.top_ratio).clamp(160.0, (total_h - 140.0).max(160.0));
    let bot_h = (total_h - top_h - split_w).max(120.0);
    let bot_left_w = (left_w * st.bottom_split).clamp(160.0, (left_w - 160.0).max(160.0));

    let graph_rect = Rect::from_min_size(work_rect.min, vec2(left_w, top_h));
    let h_split = Rect::from_min_size(pos2(work_rect.min.x, graph_rect.max.y), vec2(left_w, split_w));
    let view3d_rect = Rect::from_min_size(pos2(work_rect.min.x, h_split.max.y), vec2(bot_left_w, bot_h));
    let bv_split = Rect::from_min_size(pos2(view3d_rect.max.x, h_split.max.y), vec2(split_w, bot_h));
    let view2d_rect = Rect::from_min_max(
        pos2(bv_split.max.x, h_split.max.y),
        pos2(work_rect.min.x + left_w, work_rect.max.y),
    );
    let v_split = Rect::from_min_size(pos2(work_rect.min.x + left_w, work_rect.min.y), vec2(split_w, total_h));
    let props_rect = Rect::from_min_max(pos2(v_split.max.x, work_rect.min.y), work_rect.max);

    handle_splitters(
        ui,
        &SplitterGeometry {
            v_split,
            h_split,
            bv_split,
            total_w,
            total_h,
            left_w,
        },
        st,
    );

    // Pane 1: Top-Left Node Graph
    let mut canvas_ctx = CanvasContext {
        graph: &mut st.graph,
        positions: &mut st.node_positions,
        node_outputs: &st.node_outputs,
        eval_generation: st.eval_generation,
        material: st.material.as_ref(),
        selected: &mut st.selected,
        canvas: &mut st.canvas,
        bridge,
    };
    let c_ev = show_graph_canvas(ui, graph_rect, &mut canvas_ctx);
    if c_ev.graph_dirty {
        st.dirty = true;
    }
    if c_ev.selection_changed {
        st.selected_node_port = None;
        st.preview_2d.source = Preview2DSource::SelectedNode;
    }
    if let Some(warn) = c_ev.warning {
        st.last_error = Some(warn);
    }

    // Pane 2: Bottom-Left 3D Preview (non-blocking; offloads GGX rendering to MaterialWorker)
    let worker_busy = st.is_worker_busy();
    let pending_3d = show_3d_pane(
        ui,
        view3d_rect,
        &mut st.preview_3d,
        st.material.as_ref(),
        st.eval_generation,
        worker_busy,
    );

    // Pane 3: Bottom-Middle 2D Preview
    let (sel_node_id, sel_sink) = match &st.selected {
        Selection::Node(id) => (Some(id.as_str()), None),
        Selection::OutputSink(ch) => (None, Some(*ch)),
        Selection::None => (None, None),
    };
    show_2d_pane(
        ui,
        view2d_rect,
        &mut st.preview_2d,
        Preview2DContext {
            graph: &st.graph,
            mat: st.material.as_ref(),
            report: st.report.as_ref(),
            node_outputs: &st.node_outputs,
            eval_generation: st.eval_generation,
            selected_node_id: sel_node_id,
            selected_sink: sel_sink,
            selected_port: &mut st.selected_node_port,
        },
    );

    // Pane 4: Right Properties Inspector
    let i_ev = show_inspector_pane(
        ui,
        props_rect,
        &mut st.graph,
        &st.selected,
        st.selected_node_port.as_deref(),
        bridge,
    );
    if i_ev.clear_cache {
        st.eval_cache.clear();
        st.pending_clear_worker_cache = true;
    }
    if i_ev.graph_dirty {
        st.dirty = true;
    }
    if let Some(nid) = i_ev.select_node {
        st.selected = Selection::Node(nid);
        st.selected_node_port = None;
        st.preview_2d.source = Preview2DSource::SelectedNode;
    }

    FourPaneOutput {
        bridge_action: c_ev.bridge_action.or(i_ev.bridge_action),
        pending_3d,
        mutated: c_ev.graph_dirty || c_ev.node_moved || i_ev.graph_dirty,
    }
}

struct SplitterGeometry {
    v_split: Rect,
    h_split: Rect,
    bv_split: Rect,
    total_w: f32,
    total_h: f32,
    left_w: f32,
}

fn handle_splitters(ui: &mut Ui, g: &SplitterGeometry, st: &mut MaterialStudioState) {
    let p = ui.painter();
    let col = Color32::from_rgb(0x16, 0x17, 0x1A);
    p.rect_filled(g.v_split, CornerRadius::ZERO, col);
    p.rect_filled(g.h_split, CornerRadius::ZERO, col);
    p.rect_filled(g.bv_split, CornerRadius::ZERO, col);

    let r_v = ui.interact(g.v_split, ui.scope_id().with("mat_split_v"), Sense::drag());
    if r_v.hovered() || r_v.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if r_v.dragged() {
        st.right_ratio = (st.right_ratio - r_v.drag_delta().x / g.total_w).clamp(0.20, 0.46);
    }

    let r_h = ui.interact(g.h_split, ui.scope_id().with("mat_split_h"), Sense::drag());
    if r_h.hovered() || r_h.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if r_h.dragged() {
        st.top_ratio = (st.top_ratio + r_h.drag_delta().y / g.total_h).clamp(0.30, 0.78);
    }

    let r_b = ui.interact(g.bv_split, ui.scope_id().with("mat_split_b"), Sense::drag());
    if r_b.hovered() || r_b.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if r_b.dragged() {
        st.bottom_split = (st.bottom_split + r_b.drag_delta().x / g.left_w).clamp(0.25, 0.75);
    }
}

fn draw_error_strip(ui: &Ui, work_rect: Rect, err: &str) {
    let strip = Rect::from_min_max(
        pos2(work_rect.min.x + 12.0, work_rect.min.y + 32.0),
        pos2((work_rect.min.x + 560.0).min(work_rect.max.x - 12.0), work_rect.min.y + 56.0),
    );
    ui.painter().rect_filled(
        strip,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(150, 38, 38, 225),
    );
    ui.painter().text(
        pos2(strip.min.x + 10.0, strip.center().y),
        egui::Align2::LEFT_CENTER,
        format!("节点图提示: {err}"),
        egui::FontId::proportional(11.5),
        Color32::WHITE,
    );
}

// ---------- Export, Save JSON & PhotoCraft Workspace Integration ----------

#[cfg(not(target_arch = "wasm32"))]
fn material_export_root() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .map(|home| home.join("Documents"))
        .filter(|docs| docs.is_dir())
        .map(|docs| docs.join("PhotoCraftExports").join("MaterialStudio"))
        .unwrap_or_else(|| std::env::temp_dir().join("PhotoCraftExports").join("MaterialStudio"))
}

#[cfg(not(target_arch = "wasm32"))]
fn timestamp_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(not(target_arch = "wasm32"))]
fn sanitize_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        "material".to_string()
    } else {
        clean
    }
}

/// Programmatic/MCP PBR export to an explicit directory, optionally overriding resolution & preview path.
#[cfg(not(target_arch = "wasm32"))]
pub fn export_pbr_to_dir(
    ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp,
    out_dir: &Path,
    resolution: Option<u32>,
    pack: EnginePack,
    preview_out: Option<&Path>,
) -> Result<Value, String> {
    ws.material_studio.ensure_initialized();
    let prev_res = ws.material_studio.graph.resolution;
    let override_res = resolution.filter(|res| (64..=4096).contains(res) && *res != prev_res);

    let (mat, export_graph, seam_bc, seam_h) = if let Some(res) = override_res {
        // Evaluate an isolated clone at the requested export resolution so live interactive
        // editing NEVER gets stuck at 2K/4K and the interactive EvalCache remains warm.
        let mut isolated = ws.material_studio.graph.clone();
        isolated.resolution = res;
        let (mat, rep, _outputs) = evaluate_graph_with_assets(
            &isolated,
            None,
            true,
            Some(&ws.studio_bridge.assets),
        )
        .map_err(|e| e.to_string())?;
        (
            mat,
            isolated,
            Some(rep.base_color_seam.overall_seam_score),
            Some(rep.height_seam.overall_seam_score),
        )
    } else {
        ws.material_studio
            .evaluate_sync_now_with_assets(Some(&ws.studio_bridge.assets));
        let Some(mat) = ws.material_studio.material.clone() else {
            return Err(
                ws.material_studio
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "当前材质图尚未生成有效 PBR 贴图".to_owned()),
            );
        };
        let seam_bc = ws
            .material_studio
            .report
            .as_ref()
            .map(|r| r.base_color_seam.overall_seam_score);
        let seam_h = ws
            .material_studio
            .report
            .as_ref()
            .map(|r| r.height_seam.overall_seam_score);
        (mat, ws.material_studio.graph.clone(), seam_bc, seam_h)
    };
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;
    mat.save_to_dir(out_dir, pack).map_err(|e| e.to_string())?;

    let portable = crate::studio_bridge::prepare_portable_graph(
        &export_graph,
        &ws.studio_bridge,
        out_dir,
    )?;
    let graph_path = out_dir.join("graph.json");
    if let Ok(json) = portable.to_json_pretty() {
        let _ = std::fs::write(&graph_path, json);
    }

    let preview_path = preview_out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| out_dir.join("pbr_sheet.png"));
    let opts = PreviewOptions {
        sphere_size: 440,
        parallax_depth: ws.material_studio.preview_3d.parallax_depth,
        sphere_yaw_deg: ws.material_studio.preview_3d.yaw_deg,
        sphere_pitch_deg: ws.material_studio.preview_3d.pitch_deg,
        material_name: Some(mat.name.clone()),
        ..Default::default()
    };
    save_pbr_sheet(&mat, &opts, &preview_path).map_err(|e| e.to_string())?;

    Ok(json!({
        "outDir": crate::studio_project::path_display_slash(out_dir),
        "graphPath": crate::studio_project::path_display_slash(&graph_path),
        "previewPath": crate::studio_project::path_display_slash(&preview_path),
        "resolution": mat.resolution,
        "baseColorSeamScore": seam_bc,
        "heightSeamScore": seam_h,
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn export_full_pbr_maps(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp) {
    ws.material_studio
        .evaluate_sync_now_with_assets(Some(&ws.studio_bridge.assets));
    let Some(mat) = ws.material_studio.material.clone() else {
        post_toast(app, "导出失败", "当前材质图尚未生成有效 PBR 贴图", Tone::Bad);
        return;
    };
    let name = sanitize_name(&ws.material_studio.graph.name);
    let dir = material_export_root().join(format!("{name}_{}", timestamp_secs()));
    if let Err(e) = mat.save_to_dir(&dir, EnginePack::All) {
        post_toast(app, "导出全套 PBR 贴图失败", &e.to_string(), Tone::Bad);
        return;
    }
    match crate::studio_bridge::prepare_portable_graph(
        &ws.material_studio.graph,
        &ws.studio_bridge,
        &dir,
    ) {
        Ok(portable) => {
            if let Ok(json) = portable.to_json_pretty() {
                let _ = std::fs::write(dir.join("graph.json"), json);
            }
        }
        Err(e) => {
            post_toast(app, "写入联动便携贴图失败", &e, Tone::Bad);
            return;
        }
    }
    let opts = PreviewOptions {
        sphere_size: 440,
        parallax_depth: ws.material_studio.preview_3d.parallax_depth,
        sphere_yaw_deg: ws.material_studio.preview_3d.yaw_deg,
        sphere_pitch_deg: ws.material_studio.preview_3d.pitch_deg,
        material_name: Some(mat.name.clone()),
        ..Default::default()
    };
    let _ = save_pbr_sheet(&mat, &opts, dir.join("pbr_sheet.png"));
    let dir_str = dir.display().to_string();
    post_toast(
        app,
        "已导出全套 PBR 贴图与 3D 联系表",
        &format!("含 base_color/normal/roughness/metallic/ao/height/mask_map/orm + graph.json · 目录: {dir_str}"),
        Tone::Neutral,
    );
}

#[cfg(target_arch = "wasm32")]
fn export_full_pbr_maps(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp) {
    post_toast(app, "Web 端暂不支持直接写入本地磁盘", "请在桌面版使用全套 PBR 导出。", Tone::Bad);
}

fn send_to_photo_workspace(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp) {
    let action = match &ws.material_studio.selected {
        Selection::OutputSink(ch) => BridgeAction::SendSinkToPhoto(*ch),
        Selection::Node(id) => BridgeAction::SendNodeToPhoto(id.clone()),
        Selection::None => BridgeAction::SendSinkToPhoto(PbrChannel::BaseColor),
    };
    crate::studio_bridge::execute_bridge_action(ws, app, action);
}

#[cfg(not(target_arch = "wasm32"))]
fn save_graph_json(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp) {
    let dir = material_export_root();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        post_toast(app, "保存图 JSON 失败", &e.to_string(), Tone::Bad);
        return;
    }
    let name = sanitize_name(&ws.material_studio.graph.name);
    let path = dir.join(format!("{name}_{}.json", timestamp_secs()));
    let portable = match crate::studio_bridge::prepare_portable_graph(
        &ws.material_studio.graph,
        &ws.studio_bridge,
        &dir,
    ) {
        Ok(g) => g,
        Err(e) => {
            post_toast(app, "导出联动贴图失败", &e, Tone::Bad);
            return;
        }
    };
    match portable.to_json_pretty() {
        Ok(json) => match std::fs::write(&path, json) {
            Ok(()) => post_toast(
                app,
                "已保存材质节点图 JSON",
                &format!("路径: {}", path.display()),
                Tone::Neutral,
            ),
            Err(e) => post_toast(app, "写入 JSON 失败", &e.to_string(), Tone::Bad),
        },
        Err(e) => post_toast(app, "序列化节点图失败", &e.to_string(), Tone::Bad),
    }
}

#[cfg(target_arch = "wasm32")]
fn save_graph_json(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp) {
    post_toast(app, "Web 端暂不支持直接保存 JSON 文件", "请在桌面版使用保存功能。", Tone::Bad);
}

fn post_toast(app: &mut PhotocraftApp, title: &str, detail: &str, tone: Tone) {
    app.ui.status = format!("{title} — {detail}");
    app.ui.status_error = matches!(tone, Tone::Bad);
    photocraft_ui_egui::notices::post(app, title.to_string(), vec![detail.to_string()], tone, None);
}

#[cfg(test)]
mod tests {
    use craft_matgraph::get_preset;
    use egui::{Rect, pos2};

    use super::MaterialStudioState;
    use super::layout::{
        add_node, auto_layout_graph, connect_node_wire, connect_sink_wire, delete_node,
        disconnect_node_slot, node_rect, sink_rect,
    };
    use super::node_meta::{OpKind, PRESETS, PbrChannel, output_ports};

    #[test]
    fn preset_loading_and_eval_cache_returns_node_outputs() {
        let mut st = MaterialStudioState::default();
        st.load_preset("stylized_painted_tiles");
        st.graph.resolution = 64;
        st.dirty = true;
        st.evaluate_if_dirty();

        assert!(st.last_error.is_none(), "eval error: {:?}", st.last_error);
        let Some(mat) = st.material.as_ref() else {
            assert!(st.material.is_some(), "material evaluated");
            return;
        };
        assert_eq!(mat.resolution, 64);
        assert!(
            st.node_outputs.len() >= 100,
            "expected per-node outputs for stylized_painted_tiles, got {}",
            st.node_outputs.len()
        );

        // Second evaluation with unchanged graph must achieve 100% cache hit rate!
        st.dirty = true;
        st.evaluate_if_dirty();
        let Some(rep) = st.report.as_ref() else {
            assert!(st.report.is_some(), "report available");
            return;
        };
        assert_eq!(rep.stats.cache_misses, 0);
        assert!(rep.stats.cache_hits > 0);
    }

    #[test]
    fn auto_layout_produces_finite_non_overlapping_positions_for_all_presets() {
        for preset in PRESETS {
            let Some(graph) = get_preset(preset.slug, 64) else {
                assert!(get_preset(preset.slug, 64).is_some(), "preset exists: {}", preset.slug);
                return;
            };
            let positions = auto_layout_graph(&graph);

            let mut rects: Vec<(String, Rect)> = Vec::new();
            for node in &graph.nodes {
                let pos_opt = positions.get(&node.id).copied();
                assert!(pos_opt.is_some(), "missing pos for {} in {}", node.id, preset.slug);
                if let Some(pos) = pos_opt {
                    assert!(pos.x.is_finite() && pos.y.is_finite());
                    rects.push((node.id.clone(), node_rect(pos, node)));
                }
            }
            for ch in PbrChannel::ALL {
                let pos_opt = positions.get(ch.sink_id()).copied();
                assert!(pos_opt.is_some(), "missing sink pos for {:?}", ch);
                if let Some(pos) = pos_opt {
                    assert!(pos.x.is_finite() && pos.y.is_finite());
                    rects.push((ch.sink_id().to_string(), sink_rect(pos)));
                }
            }

            // Verify zero overlapping cards across the entire DAG + PBR sink column.
            for i in 0..rects.len() {
                for j in (i + 1)..rects.len() {
                    if let (Some(a), Some(b)) = (rects.get(i), rects.get(j)) {
                        assert!(
                            !a.1.intersects(b.1),
                            "preset `{}` overlapping cards: `{}` ({:?}) vs `{}` ({:?})",
                            preset.slug,
                            a.0,
                            a.1,
                            b.0,
                            b.1
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn node_add_connect_cycle_reject_disconnect_and_delete() {
        let mut st = MaterialStudioState::default();
        st.load_preset("weathered_mossy_bricks");
        st.graph.resolution = 64;
        let orig_count = st.graph.nodes.len();

        let n1 = add_node(&mut st.graph, &mut st.node_positions, OpKind::PerlinNoise, pos2(10.0, 10.0));
        let n2 = add_node(&mut st.graph, &mut st.node_positions, OpKind::Invert, pos2(220.0, 10.0));
        assert_eq!(st.graph.nodes.len(), orig_count + 2);

        // Connect n1 -> n2.input
        assert!(connect_node_wire(&mut st.graph, &n1, None, &n2, "input").is_ok());

        // Self-cycle or reverse cycle must be rejected
        assert!(connect_node_wire(&mut st.graph, &n2, None, &n2, "input").is_err());
        assert!(connect_node_wire(&mut st.graph, &n2, None, &n1, "input").is_err());

        // Wire n2 into Height PBR output and evaluate
        connect_sink_wire(&mut st.graph, &n2, None, PbrChannel::Height);
        st.dirty = true;
        st.evaluate_if_dirty();
        assert!(st.last_error.is_none());
        assert!(st.node_outputs.contains_key(&n1));
        assert!(st.node_outputs.contains_key(&n2));

        // Disconnect n2.input and delete n1/n2
        assert!(disconnect_node_slot(&mut st.graph, &n2, "input"));
        assert!(!disconnect_node_slot(&mut st.graph, &n2, "input"));
        assert!(delete_node(&mut st.graph, &mut st.node_positions, &n2));
        assert!(st.graph.outputs.height.is_none());
        assert!(delete_node(&mut st.graph, &mut st.node_positions, &n1));
        assert_eq!(st.graph.nodes.len(), orig_count);
    }

    #[test]
    fn all_42_op_kinds_have_valid_metadata_and_ports() {
        assert_eq!(OpKind::ALL.len(), 42);
        for kind in OpKind::ALL {
            assert!(!kind.label().is_empty());
            let op = kind.default_op();
            assert!(!output_ports(&op).is_empty());
        }
    }

    #[test]
    fn undo_redo_roundtrip_and_bounded_50_step_cap() {
        let mut st = MaterialStudioState::default();
        st.load_preset("weathered_mossy_bricks");
        st.graph.resolution = 64;
        assert!(!st.can_undo());
        assert!(!st.can_redo());

        let orig_nodes = st.graph.nodes.len();
        st.push_undo_snapshot();
        let added = add_node(
            &mut st.graph,
            &mut st.node_positions,
            OpKind::PerlinNoise,
            pos2(50.0, 60.0),
        );
        assert_eq!(st.graph.nodes.len(), orig_nodes + 1);
        assert_eq!(st.undo_len(), 1);

        // Undo restores graph & layout and populates redo stack.
        assert!(st.undo());
        assert_eq!(st.graph.nodes.len(), orig_nodes);
        assert!(!st.graph.nodes.iter().any(|n| n.id == added));
        assert!(st.can_redo());
        assert_eq!(st.redo_len(), 1);

        // Redo re-applies the added node.
        assert!(st.redo());
        assert_eq!(st.graph.nodes.len(), orig_nodes + 1);
        assert!(st.graph.nodes.iter().any(|n| n.id == added));
        assert!(!st.can_redo());

        // New edit after undo clears redo stack.
        assert!(st.undo());
        assert!(st.can_redo());
        st.push_undo_snapshot();
        assert!(!st.can_redo());

        // Cap at MAX_UNDO_HISTORY (50) steps.
        for i in 0..65 {
            st.push_undo_snapshot();
            st.graph.seed = i as u64;
        }
        assert_eq!(st.undo_len(), super::MAX_UNDO_HISTORY);
    }

    #[test]
    fn preview_2d_cache_key_prevents_aba_and_thumb_cache_prunes_deleted_nodes() {
        let buf = std::sync::Arc::new(craft_matgraph::GrayBuf {
            width: 2,
            height: 2,
            data: vec![0.5; 4],
        });
        let val = craft_matgraph::Value::Gray(buf);
        let k1 = super::preview::preview_2d_cache_key(1, &val, false);
        let k2 = super::preview::preview_2d_cache_key(2, &val, false);
        assert_ne!(k1, k2, "reused Arc address across eval generations must not collide");

        let mut st = MaterialStudioState::default();
        st.load_preset("weathered_mossy_bricks");
        let n_id = add_node(
            &mut st.graph,
            &mut st.node_positions,
            OpKind::Invert,
            pos2(10.0, 20.0),
        );
        let ctx = egui::Context::default();
        let tex = ctx.load_texture(
            "test_thumb",
            egui::ColorImage::filled([2, 2], egui::Color32::WHITE),
            egui::TextureOptions::NEAREST,
        );
        st.canvas.thumb_cache.insert(n_id.clone(), ((1, 0x1000), tex));
        assert!(st.canvas.thumb_cache.contains_key(&n_id));

        assert!(delete_node(&mut st.graph, &mut st.node_positions, &n_id));
        st.canvas.prune_thumb_cache(&st.graph);
        assert!(
            !st.canvas.thumb_cache.contains_key(&n_id),
            "deleted node thumbnail must be pruned from thumb_cache"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn material_worker_coalesces_latest_eval_and_renders_3d_off_ui_thread() {
        use std::time::Duration;

        use super::worker::{EvalRequest, MaterialWorker, WorkerPayload};

        let Some(worker) = MaterialWorker::spawn() else {
            assert!(MaterialWorker::spawn().is_some(), "spawn MaterialWorker");
            return;
        };
        worker.set_paused(true);

        let Some(mut g1) = get_preset("weathered_mossy_bricks", 64) else {
            assert!(get_preset("weathered_mossy_bricks", 64).is_some());
            return;
        };
        g1.seed = 11;
        let mut g2 = g1.clone();
        g2.seed = 22;

        let p3d = super::preview::Preview3DState::default().job_params();
        worker.submit_eval(EvalRequest {
            seq: 1,
            graph: g1,
            external_assets: craft_matgraph::ExternalAssetMap::new(),
            clear_cache: true,
            preview_3d: Some(p3d.clone()),
            ctx: None,
        });
        worker.submit_eval(EvalRequest {
            seq: 2,
            graph: g2,
            external_assets: craft_matgraph::ExternalAssetMap::new(),
            clear_cache: false,
            preview_3d: Some(p3d),
            ctx: None,
        });
        worker.set_paused(false);

        let res = worker.recv_timeout(Duration::from_secs(10));
        assert!(res.is_some(), "worker returned coalesced evaluation");
        if let Some(res) = res {
            assert_eq!(res.seq, 2, "latest-wins coalescing must skip stale seq 1");
            match res.payload {
                WorkerPayload::Evaluated {
                    material,
                    preview_3d,
                    ..
                } => {
                    assert_eq!(material.resolution, 64);
                    assert!(
                        preview_3d.is_some(),
                        "background worker must render 3D preview image off UI thread"
                    );
                }
                other => assert!(
                    matches!(other, WorkerPayload::Evaluated { .. }),
                    "unexpected worker payload"
                ),
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn export_pbr_to_dir_override_resolution_does_not_stick_interactive_resolution() {
        let mut app = photocraft_ui_egui::PhotocraftApp::new(
            photocraft_engine::Session::new(),
            photocraft_ui_egui::Services::default(),
        );
        let mut ws = crate::WorkshopPlugin::default();
        ws.material_studio.load_preset("weathered_mossy_bricks");
        ws.material_studio.graph.resolution = 64;
        ws.material_studio.dirty = true;
        ws.material_studio.evaluate_sync_now();

        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let out_dir = std::env::temp_dir().join(format!("photocraft_mat_export_nostick_{stamp}"));

        let res = super::export_pbr_to_dir(
            &mut ws,
            &mut app,
            &out_dir,
            Some(128),
            craft_matgraph::EnginePack::All,
            None,
        );
        assert!(res.is_ok(), "export_pbr_to_dir failed: {res:?}");
        if let Ok(val) = res {
            assert_eq!(val["resolution"], 128);
        }
        assert_eq!(
            ws.material_studio.graph.resolution, 64,
            "interactive graph resolution must remain 64 after exporting at 128"
        );
        assert_eq!(
            ws.material_studio.material.as_ref().map(|m| m.resolution),
            Some(64),
            "interactive cached material must stay at 64"
        );
        let _ = std::fs::remove_dir_all(&out_dir);
    }
}
