//! Independent Commercial Game UI Studio workspace (`StudioMode::UiStudio`), embedded inside the
//! same PhotoCraft executable as a completely separate full-window studio panel with:
//! - Top Studio Toolbar (presets, Main/StressSheet/7-Layer preview modes, live WCAG/9-Slice/Layout
//!   quality badges, layered export & PhotoCraft handoff),
//! - Pane 1 (Left ~22%): Recursive Widget Hierarchy Tree (`控件层级树`) with structural editing,
//! - Pane 2 (Center ~48%): Interactive Live Canvas (`实时交互画布`) with click-to-select picking,
//! - Pane 3 (Right ~30%): Dual-tab Property Inspector (`当前控件` + `风格 DNA`).
//!
//! Architecture for 60–144 FPS interaction:
//! - Instant UI-thread `solve_layout` + `evaluate_contrast` + `compute_nine_slice_metadata`
//!   backed by a cached `FontEngine` (< 0.2 ms per edit).
//! - Non-blocking latest-wins background bake worker ([`worker::UiBakeWorker`]) with two-stage
//!   adaptive quality (`0.5× FastHalf` during active drag → automatic `1.0× FullComposite` /
//!   `FullAllLayers` upgrade on release or 90 ms idle).
//! - In-place GPU `TextureHandle::set` updates (zero texture ID churn) and lazy per-slot layer
//!   uploads.

mod canvas;
mod hierarchy;
mod inspector;
mod ops;
pub mod playtest;
mod style_inspector;
pub mod svg_workshop;
mod worker;

use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::time::Duration;

use craft::theme::variant::Tone;
use craft_ui_composer::text::FontEngine;
use craft_ui_composer::{
    AestheticLintReport, ContrastReport, LayoutTree, NineSliceMetadata, RenderAudit, RenderOutcome,
    ScreenArchetype, StressSheetOutcome, StyleDNA, UIBrief, UINode, UISpec, compile_ui,
    compile_ui_fast, compose_candidates, compose_screen, compute_nine_slice_metadata,
    apply_render_audit, evaluate_aesthetics, evaluate_contrast, export_layered_output,
    render_component_stress_sheet, solve_layout,
};
use egui::{
    Color32, ColorImage, CornerRadius, Frame, Margin, RichText, Stroke, TextureHandle,
    TextureOptions,
};
use serde_json::{Value, json};
use web_time::Instant;

use photocraft_ui_egui::PhotocraftApp;
use crate::WorkshopPlugin;
use crate::studio_project::{CaseCategory, CaseEntry, discover_cases_dir, scan_case_library};

use self::canvas::{CanvasCamera, CanvasInput, create_checkerboard_texture, show_canvas};
use self::hierarchy::{
    HierarchyAction, HierarchyInput, collect_non_root_containers, show_hierarchy,
};
use self::inspector::show_inspector;
use self::ops::{
    InspectorTab, LayerSlot, PresetKey, PreviewMode, PsStampTarget, add_widget, delete_widget,
    dropdown_select, duplicate_widget, export_with_notice, import_ps_stamp_into_asset_kit,
    move_widget_down, move_widget_up, send_to_photo_editor,
};
use self::playtest::{
    PlaytestCommand, PlaytestState, bump_all_progress_bars, show_playtest_canvas,
    show_playtest_console,
};
use self::svg_workshop::{
    SvgWorkshopCommand, SvgWorkshopState, WorkshopAssetPayload, derive_stamp_key,
    inject_workshop_asset_into_ui, show_svg_workshop_window,
};
use self::worker::{BakePayload, BakeQuality, BakeRequest, BakeResult, UiBakeWorker};

const TOOLBAR_BG: Color32 = Color32::from_rgb(0x1C, 0x1E, 0x23);
const PANEL_BG: Color32 = Color32::from_rgb(0x23, 0x26, 0x2C);
const PANEL_BORDER: Color32 = Color32::from_rgb(0x33, 0x38, 0x42);

/// Delay before upgrading an idle half-res preview to full 1.0× resolution while pointer stays down.
const FULL_UPGRADE_DELAY: Duration = Duration::from_millis(90);
/// Repaint wakeup margin for the delayed full-res upgrade check.
const FULL_UPGRADE_WAKEUP: Duration = Duration::from_millis(95);
/// Maximum number of Undo/Redo snapshots retained in UI Studio history.
const MAX_UNDO_HISTORY: usize = 50;

struct UiUndoSnapshot {
    style: StyleDNA,
    spec: UISpec,
}

struct CachedFonts {
    style_name: String,
    font_path: Option<String>,
    title_font_path: Option<String>,
    engine: FontEngine,
}

/// Persistent state of the Game UI Studio workspace (survives switching freely between
/// `Photo`, `MaterialGraph`, and `UiStudio`).
pub struct UiStudioState {
    pub initialized: bool,
    preset: PresetKey,
    archetype: ScreenArchetype,
    layout_variant: usize,
    custom_source_label: Option<String>,
    active_brief: Option<UIBrief>,
    case_library: Vec<CaseEntry>,
    cases_scanned: bool,
    active_case_id: Option<String>,
    active_screen_id: Option<String>,
    pub playtest: PlaytestState,
    pub svg_workshop: SvgWorkshopState,
    style: StyleDNA,
    spec: UISpec,
    selected_path: Vec<usize>,
    hovered_path: Option<Vec<usize>>,
    collapsed_paths: HashSet<Vec<usize>>,
    preview_mode: PreviewMode,
    inspector_tab: InspectorTab,
    show_selection_overlay: bool,
    show_nine_slice_guides: bool,
    uniform_padding: bool,
    camera: CanvasCamera,
    widget_serial: usize,

    // Monotonic document/style revisions & worker sequencing
    doc_rev: u64,
    style_rev: u64,
    worker_seq: u64,

    // Bounded Undo/Redo history (cap 50 steps)
    undo_stack: VecDeque<UiUndoSnapshot>,
    redo_stack: VecDeque<UiUndoSnapshot>,
    drag_undo_captured: bool,

    // Instant UI-thread layout / WCAG / 9-slice / Aesthetic Linter metadata backed by cached FontEngine
    cached_fonts: Option<CachedFonts>,
    layout: Option<LayoutTree>,
    contrast: Option<ContrastReport>,
    nine_slice: Option<NineSliceMetadata>,
    lint: Option<AestheticLintReport>,
    /// Pixel-level audit of the newest full-quality bake and the `doc_rev` it was measured at;
    /// folded into `lint` only while it still matches the current document.
    render_audit: Option<(u64, RenderAudit)>,

    // Non-blocking background bake worker & adaptive upgrade state
    worker: Option<UiBakeWorker>,
    submitted_main: Option<(u64, BakeQuality)>,
    submitted_stress: Option<u64>,
    pending_full_upgrade_at: Option<Instant>,
    last_bake_ms: f32,
    last_bake_is_fast: bool,

    // In-place reused GPU textures & lazy 7-layer / stress caches
    composite_rev: u64,
    composite_is_full: bool,
    composite_scale: f32,
    composite_tex: Option<TextureHandle>,
    checker_tex: Option<TextureHandle>,

    full_outcome: Option<RenderOutcome>,
    layers_rev: u64,
    layer_textures: [Option<TextureHandle>; 7],
    layer_tex_revs: [u64; 7],

    stress_outcome: Option<StressSheetOutcome>,
    stress_rev: u64,
    stress_tex: Option<TextureHandle>,

    last_error: Option<String>,
}

impl Default for UiStudioState {
    fn default() -> Self {
        let preset = PresetKey::XianxiaChibi;
        let archetype = ScreenArchetype::Guild;
        let layout_variant = 0usize;
        let (style, spec) = preset.build_style_and_screen(archetype, layout_variant);
        Self {
            initialized: false,
            preset,
            archetype,
            layout_variant,
            custom_source_label: None,
            active_brief: None,
            case_library: Vec::new(),
            cases_scanned: false,
            active_case_id: None,
            active_screen_id: None,
            playtest: PlaytestState::default(),
            svg_workshop: SvgWorkshopState::default(),
            style,
            spec,
            selected_path: vec![0],
            hovered_path: None,
            collapsed_paths: HashSet::new(),
            preview_mode: PreviewMode::MainCanvas,
            inspector_tab: InspectorTab::Widget,
            show_selection_overlay: true,
            show_nine_slice_guides: false,
            uniform_padding: false,
            camera: CanvasCamera::default(),
            widget_serial: 1,
            doc_rev: 1,
            style_rev: 1,
            worker_seq: 0,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            drag_undo_captured: false,
            cached_fonts: None,
            layout: None,
            contrast: None,
            nine_slice: None,
            lint: None,
            render_audit: None,
            worker: None,
            submitted_main: None,
            submitted_stress: None,
            pending_full_upgrade_at: None,
            last_bake_ms: 0.0,
            last_bake_is_fast: false,
            composite_rev: 0,
            composite_is_full: false,
            composite_scale: 0.0,
            composite_tex: None,
            checker_tex: None,
            full_outcome: None,
            layers_rev: 0,
            layer_textures: [None, None, None, None, None, None, None],
            layer_tex_revs: [0; 7],
            stress_outcome: None,
            stress_rev: 0,
            stress_tex: None,
            last_error: None,
        }
    }
}

impl UiStudioState {
    fn capture_snapshot(&self) -> UiUndoSnapshot {
        UiUndoSnapshot {
            style: self.style.clone(),
            spec: self.spec.clone(),
        }
    }

    fn push_snapshot(&mut self, snap: UiUndoSnapshot) {
        self.undo_stack.push_back(snap);
        while self.undo_stack.len() > MAX_UNDO_HISTORY {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
    }

    /// Record the current `(StyleDNA, UISpec)` as an Undo checkpoint (capped at 50 steps).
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

    /// Restore the previous `(StyleDNA, UISpec)` snapshot (`Ctrl+Z`).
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

    /// Re-apply the most recently undone `(StyleDNA, UISpec)` snapshot (`Ctrl+Shift+Z` / `Ctrl+Y`).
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

    fn apply_history_snapshot(&mut self, snap: UiUndoSnapshot) {
        self.style = snap.style;
        self.spec = snap.spec;
        if ops::node_at(&self.spec.root, &self.selected_path).is_none() {
            self.selected_path = if ops::node_at(&self.spec.root, &[0]).is_some() {
                vec![0]
            } else {
                Vec::new()
            };
        }
        self.hovered_path = None;
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.style_rev = self.style_rev.saturating_add(1);
        self.pending_full_upgrade_at = None;
        self.last_error = None;
        self.refresh_live_metadata();
    }

    /// Mutable access to the active `StyleDNA` (used by live PS -> AssetKit stamp bridge).
    pub fn style_mut(&mut self) -> &mut StyleDNA {
        &mut self.style
    }

    /// Read-only accessors for zero-recompile project loaders and live MCP control.
    pub fn style(&self) -> &StyleDNA {
        &self.style
    }

    pub fn spec(&self) -> &UISpec {
        &self.spec
    }

    pub fn layout_variant(&self) -> usize {
        self.layout_variant
    }

    pub fn archetype(&self) -> ScreenArchetype {
        self.archetype
    }

    pub fn lint(&self) -> Option<&AestheticLintReport> {
        self.lint.as_ref()
    }

    pub fn contrast(&self) -> Option<&ContrastReport> {
        self.contrast.as_ref()
    }

    pub fn nine_slice(&self) -> Option<&NineSliceMetadata> {
        self.nine_slice.as_ref()
    }

    pub fn custom_source_label(&self) -> Option<&str> {
        self.custom_source_label.as_deref()
    }

    pub fn refresh_case_library(&mut self) {
        let (_, all) = scan_case_library(None);
        self.case_library = all
            .into_iter()
            .filter(|c| c.category == CaseCategory::GameUi)
            .collect();
        self.cases_scanned = true;
    }

    /// Track which Case Library case & screen are currently loaded (enables multi-screen jump in Playtest).
    pub fn set_active_case_screen(&mut self, case_id: Option<String>, screen_id: Option<String>) {
        self.active_case_id = case_id;
        self.active_screen_id = screen_id;
    }

    pub fn is_playtest_active(&self) -> bool {
        matches!(self.preview_mode, PreviewMode::Playtest)
    }

    /// Enter non-destructive Live Playtest & Usability Lab mode (`实机体验`).
    pub fn enter_playtest(&mut self) {
        if !self.initialized {
            self.apply_preset(self.preset);
        }
        if self.layout.is_none() {
            self.refresh_live_metadata();
        }
        if !matches!(self.preview_mode, PreviewMode::Playtest) {
            self.playtest
                .enter(&self.spec, self.layout.as_ref(), self.contrast.as_ref());
            self.preview_mode = PreviewMode::Playtest;
            self.camera.fit_requested = true;
        }
    }

    /// Exit Playtest mode back to MainCanvas, restoring the author's untouched design `UISpec`.
    pub fn exit_playtest(&mut self) {
        self.exit_playtest_to(PreviewMode::MainCanvas);
    }

    /// Exit Playtest mode and restore the author's untouched design `UISpec` into `next_mode`.
    pub fn exit_playtest_to(&mut self, next_mode: PreviewMode) {
        if matches!(self.preview_mode, PreviewMode::Playtest) {
            if let Some(original) = self.playtest.exit_and_restore() {
                self.spec = original;
                self.doc_rev = self.doc_rev.saturating_add(1);
                self.pending_full_upgrade_at = None;
                self.refresh_live_metadata();
            }
            self.preview_mode = next_mode;
            self.camera.fit_requested = true;
        } else {
            self.preview_mode = next_mode;
        }
    }

    /// Commit the current Playtest sandbox mutations back into the author's design (with Undo!).
    pub fn apply_playtest_to_design(&mut self) {
        if !matches!(self.preview_mode, PreviewMode::Playtest) {
            return;
        }
        if let Some(original) = self.playtest.commit_sandbox_as_design(&mut self.spec) {
            // Push pre-playtest design to Undo history so Ctrl+Z cleanly reverts!
            self.push_snapshot(UiUndoSnapshot {
                style: self.style.clone(),
                spec: original,
            });
        }
        self.preview_mode = PreviewMode::MainCanvas;
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.pending_full_upgrade_at = None;
        self.camera.fit_requested = true;
        self.refresh_live_metadata();
    }

    /// Reset sandbox back to the initial pre-playtest snapshot while staying in Playtest mode.
    pub fn reset_playtest_sandbox(&mut self) {
        if let Some(orig) = self.playtest.reset_sandbox() {
            self.spec = orig;
            self.doc_rev = self.doc_rev.saturating_add(1);
            self.pending_full_upgrade_at = None;
            self.refresh_live_metadata();
            if let Some(lt) = self.layout.as_ref() {
                self.playtest
                    .recompute_audit(&self.spec, lt, self.contrast.as_ref());
            }
        }
    }

    /// Programmatically toggle `×1.45` text stress while in Playtest mode (used by MCP & tests).
    pub fn set_playtest_text_stress(&mut self, enabled: bool) -> bool {
        if self.playtest.text_stress_enabled == enabled {
            return false;
        }
        if self.playtest.toggle_text_stress(&mut self.spec) {
            self.mark_spec_changed(false);
            if let Some(lt) = self.layout.as_ref() {
                self.playtest
                    .recompute_audit(&self.spec, lt, self.contrast.as_ref());
            }
            return true;
        }
        false
    }

    /// Programmatically activate an interactive control in Playtest mode (used by MCP & tests).
    pub fn trigger_playtest_click(&mut self, path: &[usize], sub_index: usize) -> bool {
        if self.layout.is_none() {
            self.refresh_live_metadata();
        }
        let Some(lt) = self.layout.clone() else {
            return false;
        };
        let mutated = self
            .playtest
            .trigger_target_by_path(&mut self.spec, &lt, path, sub_index);
        if mutated {
            self.mark_spec_changed(false);
            if let Some(next_lt) = self.layout.as_ref() {
                self.playtest
                    .recompute_audit(&self.spec, next_lt, self.contrast.as_ref());
            }
        }
        mutated
    }

    /// Refresh Playtest ergonomic audit after changing simulated device profile.
    pub fn refresh_playtest_audit(&mut self) {
        if self.layout.is_none() {
            self.refresh_live_metadata();
        }
        if let Some(lt) = self.layout.as_ref() {
            self.playtest
                .recompute_audit(&self.spec, lt, self.contrast.as_ref());
        }
    }

    fn sync_playtest_if_active(&mut self) {
        if matches!(self.preview_mode, PreviewMode::Playtest) {
            self.playtest
                .rebind_new_screen(&self.spec, self.layout.as_ref(), self.contrast.as_ref());
        }
    }

    /// Inject an arbitrary external `StyleDNA` (e.g. from disk JSON, Case Library, or live MCP)
    /// without touching Rust presets or recompiling.
    pub fn load_custom_style(&mut self, style: StyleDNA, label: Option<String>) {
        if self.initialized {
            self.push_undo_snapshot();
        }
        self.style = style;
        if let Some(lbl) = label {
            self.custom_source_label = Some(lbl);
        } else {
            self.custom_source_label = Some(self.style.name.clone());
        }
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.style_rev = self.style_rev.saturating_add(1);
        self.pending_full_upgrade_at = None;
        self.last_error = None;
        self.initialized = true;
        self.refresh_live_metadata();
    }

    /// Inject an arbitrary external `UISpec` into the live canvas and hierarchy inspector.
    pub fn load_custom_spec(&mut self, spec: UISpec, label: Option<String>) {
        if self.initialized {
            self.push_undo_snapshot();
        }
        self.spec = spec;
        self.active_brief = None;
        if let Some(lbl) = label {
            self.custom_source_label = Some(lbl);
        }
        self.selected_path = if ops::node_at(&self.spec.root, &[0]).is_some() {
            vec![0]
        } else {
            Vec::new()
        };
        self.hovered_path = None;
        self.collapsed_paths.clear();
        self.camera.fit_requested = true;
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.pending_full_upgrade_at = None;
        self.last_error = None;
        self.initialized = true;
        self.refresh_live_metadata();
        self.sync_playtest_if_active();
    }

    /// Compile an arbitrary semantic `UIBrief` via Route C Design Director (`compose_candidates`)
    /// and keep it attached so the user can live-switch between Layout Candidates A / B / C!
    pub fn load_custom_brief(&mut self, brief: UIBrief, variant: usize, label: Option<String>) {
        if self.initialized {
            self.push_undo_snapshot();
        }
        let candidates = compose_candidates(&brief, &self.style);
        let idx = variant % candidates.len().max(1);
        if let Some(chosen) = candidates.get(idx) {
            self.spec = chosen.spec.clone();
        }
        self.archetype = brief.archetype;
        self.layout_variant = idx;
        self.active_brief = Some(brief);
        if let Some(lbl) = label {
            self.custom_source_label = Some(lbl);
        }
        self.selected_path = if ops::node_at(&self.spec.root, &[0]).is_some() {
            vec![0]
        } else {
            Vec::new()
        };
        self.hovered_path = None;
        self.collapsed_paths.clear();
        self.camera.fit_requested = true;
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.pending_full_upgrade_at = None;
        self.last_error = None;
        self.initialized = true;
        self.refresh_live_metadata();
        self.sync_playtest_if_active();
    }

    /// Synchronously upload a crisp 1.0× composite texture right now (used by MCP & file open so
    /// the very next frame and `ui.screenshot` show the exact newly loaded UI with zero lag).
    pub fn sync_bake_now(&mut self, ctx: &egui::Context) {
        self.bake_cold_init_sync(ctx);
    }

    /// Bind and return the `stamp_key` on the currently selected `IconSlot`, `HeroStage`, or `ListItem`
    /// (falling back to `"item_slot_0"` if another node type is selected).
    pub fn bind_selected_stamp_key(&mut self) -> String {
        if let Some(
            UINode::IconSlot { id, stamp_key, .. }
            | UINode::HeroStage { id, stamp_key, .. }
            | UINode::ListItem { id, stamp_key, .. },
        ) = ops::node_at_mut(&mut self.spec.root, &self.selected_path)
        {
            let key = stamp_key
                .clone()
                .filter(|k| !k.trim().is_empty())
                .unwrap_or_else(|| {
                    if id.trim().is_empty() {
                        "ps_custom_icon".to_owned()
                    } else {
                        id.clone()
                    }
                });
            *stamp_key = Some(key.clone());
            return key;
        }
        "item_slot_0".to_owned()
    }

    /// Load a named built-in Game UI style preset + current screen archetype.
    pub fn load_preset(&mut self, preset: &str) {
        let key = PresetKey::from_slug(preset);
        self.apply_preset(key);
    }

    /// Switch the canonical screen archetype (`Guild` / `Inventory` / `Character` / `QuestLog` / `Settings`)
    /// while preserving the active `StyleDNA` (including any live custom colors or AssetKit stamps!).
    pub fn apply_archetype(&mut self, archetype: ScreenArchetype, variant: usize) {
        if self.initialized {
            self.push_undo_snapshot();
        }
        self.archetype = archetype;
        self.layout_variant = variant % 3;
        self.active_brief = None;
        self.spec = compose_screen(self.archetype, &self.style, self.layout_variant);
        self.selected_path = if ops::node_at(&self.spec.root, &[0]).is_some() {
            vec![0]
        } else {
            Vec::new()
        };
        self.hovered_path = None;
        self.collapsed_paths.clear();
        self.camera.fit_requested = true;
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.pending_full_upgrade_at = None;
        self.last_error = None;
        self.initialized = true;
        self.refresh_live_metadata();
        self.sync_playtest_if_active();
    }

    /// Switch layout candidate (`0/1/2`) using the active custom `UIBrief` if one is loaded,
    /// otherwise using the active canonical `ScreenArchetype`.
    pub fn switch_layout_variant(&mut self, variant: usize) {
        if let Some(brief) = self.active_brief.clone() {
            let lbl = self.custom_source_label.clone();
            self.load_custom_brief(brief, variant, lbl);
        } else {
            let arch = self.archetype;
            self.apply_archetype(arch, variant);
        }
    }

    fn apply_preset(&mut self, key: PresetKey) {
        if self.initialized {
            self.push_undo_snapshot();
        }
        let (style, spec) = key.build_style_and_screen(self.archetype, self.layout_variant);
        self.preset = key;
        self.custom_source_label = None;
        self.active_brief = None;
        self.style = style;
        self.spec = spec;
        // Default-select the primary dialog panel (`[0]`) if present, else root `[]`.
        self.selected_path = if ops::node_at(&self.spec.root, &[0]).is_some() {
            vec![0]
        } else {
            Vec::new()
        };
        self.hovered_path = None;
        self.collapsed_paths.clear();
        self.camera.fit_requested = true;
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.style_rev = self.style_rev.saturating_add(1);
        self.pending_full_upgrade_at = None;
        self.last_error = None;
        self.initialized = true;
        self.refresh_live_metadata();
        self.sync_playtest_if_active();
    }

    /// Re-solve `LayoutTree`, WCAG `ContrastReport`, `NineSliceMetadata`, and `AestheticLintReport`
    /// synchronously on the UI thread (< 0.2 ms) using the cached `FontEngine`.
    fn refresh_live_metadata(&mut self) {
        let style_matches = self.cached_fonts.as_ref().is_some_and(|c| {
            c.style_name == self.style.name
                && c.font_path == self.style.typography.font_path
                && c.title_font_path == self.style.typography.title_font_path
        });
        if !style_matches {
            let engine = FontEngine::from_typography(&self.style.typography, &self.style.name);
            self.cached_fonts = Some(CachedFonts {
                style_name: self.style.name.clone(),
                font_path: self.style.typography.font_path.clone(),
                title_font_path: self.style.typography.title_font_path.clone(),
                engine,
            });
        }
        if let Some(cached) = self.cached_fonts.as_ref() {
            self.layout = Some(solve_layout(&self.spec, &self.style, &cached.engine));
        }
        self.contrast = Some(evaluate_contrast(&self.spec, &self.style));
        self.nine_slice = Some(compute_nine_slice_metadata(
            &self.style,
            self.spec.canvas_width,
            self.spec.canvas_height,
        ));
        self.refresh_lint();
    }

    /// Structural lint of the current spec, plus the pixel audit when it was measured on this very
    /// document revision.
    fn refresh_lint(&mut self) {
        if let (Some(layout), Some(contrast)) = (&self.layout, &self.contrast) {
            let mut lint = evaluate_aesthetics(&self.spec, &self.style, layout, contrast);
            if let Some((rev, audit)) = &self.render_audit
                && *rev == self.doc_rev
            {
                apply_render_audit(&mut lint, audit);
            }
            self.lint = Some(lint);
        }
    }

    fn store_render_audit(&mut self, rev: u64, audit: Option<&RenderAudit>) {
        if let Some(audit) = audit
            && rev == self.doc_rev
        {
            self.render_audit = Some((rev, audit.clone()));
            self.refresh_lint();
        }
    }

    /// Pixel-level audit folded into the current lint, if it matches the current document.
    pub fn render_audit(&self) -> Option<&RenderAudit> {
        self.render_audit
            .as_ref()
            .filter(|(rev, _)| *rev == self.doc_rev)
            .map(|(_, a)| a)
    }

    fn mark_spec_changed(&mut self, dragging: bool) {
        self.doc_rev = self.doc_rev.saturating_add(1);
        self.refresh_live_metadata();
        self.pending_full_upgrade_at = if dragging {
            Some(Instant::now() + FULL_UPGRADE_DELAY)
        } else {
            None
        };
    }

    fn mark_style_changed(&mut self, dragging: bool) {
        self.style_rev = self.style_rev.saturating_add(1);
        self.mark_spec_changed(dragging);
    }

    /// Cold-start initialization, cached checkerboard allocation, and non-blocking worker polling.
    fn begin_frame(&mut self, ctx: &egui::Context) {
        if self.checker_tex.is_none() {
            self.checker_tex = Some(create_checkerboard_texture(ctx));
        }
        if !self.initialized {
            self.apply_preset(self.preset);
        }
        if !self.cases_scanned {
            self.refresh_case_library();
        }
        if self.layout.is_none() {
            self.refresh_live_metadata();
        }
        if self.composite_tex.is_none() && self.last_error.is_none() {
            self.bake_cold_init_sync(ctx);
        }
        self.poll_worker_results(ctx);
    }

    /// Choose `FullRetina2x` (`2.0×`) on HiDPI/2K/4K viewports or zoomed-in canvases so `1280×720`
    /// specs render razor-sharp (`2560×1440`) alongside native egui chrome with zero bilinear blur.
    fn desired_full_quality(&self, ctx: &egui::Context) -> BakeQuality {
        if self.spec.canvas_width > 1920 || self.spec.canvas_height > 1200 {
            return BakeQuality::FullComposite;
        }
        let ppp = ctx.pixels_per_point().max(1.0);
        let phys_scale = self.camera.zoom * ppp;
        let phys_win_w = ctx.input(|i| i.viewport_rect().width()) * ppp;
        if phys_scale > 1.05 || ppp > 1.05 || phys_win_w > 1600.0 {
            BakeQuality::FullRetina2x
        } else {
            BakeQuality::FullComposite
        }
    }

    /// Run a single composite-only crisp bake (`2.0×` on HiDPI/2K screens, `1.0×` otherwise) on the
    /// very first visible frame so first-open and screenshots are immediately razor-sharp.
    fn bake_cold_init_sync(&mut self, ctx: &egui::Context) {
        let start = Instant::now();
        let target_q = self.desired_full_quality(ctx);
        let bake_scale = if target_q == BakeQuality::FullRetina2x {
            2.0
        } else {
            1.0
        };
        match compile_ui_fast(&self.spec, &self.style, bake_scale) {
            Ok(preview) => {
                let elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
                upload_or_update_texture(
                    ctx,
                    &mut self.composite_tex,
                    "ui_studio_composite",
                    preview.composite.width(),
                    preview.composite.height(),
                    preview.composite.as_raw(),
                );
                self.layout = Some(preview.layout);
                self.contrast = Some(preview.contrast);
                self.nine_slice = Some(preview.nine_slice);
                if let Some(audit) = preview.render_audit {
                    self.render_audit = Some((self.doc_rev, audit));
                }
                self.refresh_lint();
                self.composite_rev = self.doc_rev;
                self.composite_is_full = true;
                self.composite_scale = preview.scale;
                self.last_bake_ms = elapsed_ms;
                self.last_bake_is_fast = false;
                self.last_error = None;
            }
            Err(err) => {
                self.last_error = Some(format!("UI 初始化编译失败：{err}"));
            }
        }
    }

    /// Drain all finished background bakes and apply at most one newest GPU upload per category.
    fn poll_worker_results(&mut self, ctx: &egui::Context) {
        let Some(worker) = self.worker.as_ref() else {
            return;
        };
        let mut latest_main: Option<BakeResult> = None;
        let mut latest_stress: Option<BakeResult> = None;
        let mut latest_error: Option<String> = None;

        while let Some(res) = worker.try_recv() {
            match res.payload {
                BakePayload::Fast(_) | BakePayload::FullLayers(_) => {
                    if should_replace_main(latest_main.as_ref(), &res) {
                        latest_main = Some(res);
                    }
                }
                BakePayload::Stress(_) => {
                    if latest_stress.as_ref().is_none_or(|prev| res.rev >= prev.rev) {
                        latest_stress = Some(res);
                    }
                }
                BakePayload::Error(msg) => {
                    latest_error = Some(msg);
                }
            }
        }

        if let Some(res) = latest_main {
            self.apply_main_bake_result(ctx, res);
        }
        if let Some(res) = latest_stress {
            self.apply_stress_bake_result(ctx, res);
        }
        if let Some(err) = latest_error {
            self.last_error = Some(err);
        }
    }

    fn apply_main_bake_result(&mut self, ctx: &egui::Context, res: BakeResult) {
        let is_full_quality = !matches!(res.quality, BakeQuality::FastHalf);
        match res.payload {
            BakePayload::Fast(preview) => {
                let is_full = is_full_quality && preview.scale >= 0.99;
                let improves = res.rev > self.composite_rev
                    || (res.rev == self.composite_rev
                        && (preview.scale > self.composite_scale + 0.05
                            || (is_full && !self.composite_is_full)));
                if improves {
                    upload_or_update_texture(
                        ctx,
                        &mut self.composite_tex,
                        "ui_studio_composite",
                        preview.composite.width(),
                        preview.composite.height(),
                        preview.composite.as_raw(),
                    );
                    self.composite_rev = res.rev;
                    self.composite_is_full = is_full;
                    self.composite_scale = preview.scale;
                    self.last_bake_ms = res.elapsed_ms;
                    self.last_bake_is_fast = !is_full;
                    self.last_error = None;
                }
                self.store_render_audit(res.rev, preview.render_audit.as_ref());
            }
            BakePayload::FullLayers(outcome) => {
                if res.rev >= self.layers_rev {
                    if res.rev > self.composite_rev
                        || (res.rev == self.composite_rev && self.composite_scale <= 1.05)
                    {
                        upload_or_update_texture(
                            ctx,
                            &mut self.composite_tex,
                            "ui_studio_composite",
                            outcome.composite.width(),
                            outcome.composite.height(),
                            outcome.composite.as_raw(),
                        );
                        self.composite_rev = res.rev;
                        self.composite_is_full = true;
                        self.composite_scale = 1.0;
                    }
                    self.store_render_audit(res.rev, outcome.render_audit.as_ref());
                    self.full_outcome = Some(*outcome);
                    self.layers_rev = res.rev;
                    self.last_bake_ms = res.elapsed_ms;
                    self.last_bake_is_fast = false;
                    self.last_error = None;
                    if let PreviewMode::SingleLayer(slot) = self.preview_mode {
                        self.ensure_single_layer_uploaded(ctx, slot);
                    }
                }
            }
            BakePayload::Stress(_) | BakePayload::Error(_) => {}
        }
    }

    fn apply_stress_bake_result(&mut self, ctx: &egui::Context, res: BakeResult) {
        if let BakePayload::Stress(stress) = res.payload
            && res.rev >= self.stress_rev
        {
            upload_or_update_texture(
                ctx,
                &mut self.stress_tex,
                "ui_studio_stress",
                stress.sheet.width(),
                stress.sheet.height(),
                stress.sheet.as_raw(),
            );
            self.stress_outcome = Some(*stress);
            self.stress_rev = res.rev;
            self.last_bake_ms = res.elapsed_ms;
            self.last_bake_is_fast = false;
            self.last_error = None;
        }
    }

    /// Lazily upload ONLY the requested `LayerSlot` into its reused GPU `TextureHandle`.
    fn ensure_single_layer_uploaded(&mut self, ctx: &egui::Context, slot: LayerSlot) {
        let idx = slot.index();
        if self.layer_tex_revs[idx] == self.layers_rev && self.layer_textures[idx].is_some() {
            return;
        }
        let Some(outcome) = self.full_outcome.as_ref() else {
            return;
        };
        let (w, h, raw) = slot.rgba_slice(&outcome.layers);
        let name = format!("ui_studio_layer_{idx}");
        upload_or_update_texture(ctx, &mut self.layer_textures[idx], &name, w, h, raw);
        self.layer_tex_revs[idx] = self.layers_rev;
    }

    /// Dispatch background bakes according to the active `PreviewMode` and pointer drag state.
    fn schedule_bakes(&mut self, ctx: &egui::Context, dragging: bool) {
        match self.preview_mode {
            PreviewMode::MainCanvas | PreviewMode::Playtest => {
                self.schedule_main_canvas_bake(ctx, dragging)
            }
            PreviewMode::SingleLayer(slot) => self.schedule_single_layer_bake(ctx, slot, dragging),
            PreviewMode::StressSheet => self.schedule_stress_sheet_bake(ctx),
        }
    }

    fn schedule_main_canvas_bake(&mut self, ctx: &egui::Context, dragging: bool) {
        let target_quality = self.desired_full_quality(ctx);
        let target_scale = if target_quality == BakeQuality::FullRetina2x {
            2.0
        } else {
            1.0
        };
        let needs_pixels = self.composite_rev < self.doc_rev
            || !self.composite_is_full
            || self.composite_scale + 0.05 < target_scale;
        if !needs_pixels {
            self.pending_full_upgrade_at = None;
            return;
        }

        let now = Instant::now();
        let upgrade_due = self
            .pending_full_upgrade_at
            .is_some_and(|deadline| now >= deadline);
        let need_full = !dragging || upgrade_due;

        if need_full {
            self.pending_full_upgrade_at = None;
            let already_full = self.submitted_main == Some((self.doc_rev, target_quality))
                || (target_quality == BakeQuality::FullComposite
                    && self.submitted_main == Some((self.doc_rev, BakeQuality::FullAllLayers)));
            if !already_full {
                self.submit_worker_job(ctx, self.doc_rev, target_quality);
            }
        } else {
            if self.pending_full_upgrade_at.is_none() {
                self.pending_full_upgrade_at = Some(now + FULL_UPGRADE_DELAY);
            }
            if self.composite_rev < self.doc_rev
                && self.submitted_main != Some((self.doc_rev, BakeQuality::FastHalf))
            {
                self.submit_worker_job(ctx, self.doc_rev, BakeQuality::FastHalf);
            }
            let wait = self.pending_full_upgrade_at.map_or(FULL_UPGRADE_WAKEUP, |d| {
                d.saturating_duration_since(now) + Duration::from_millis(5)
            });
            ctx.request_repaint_after(wait);
        }
    }

    fn schedule_single_layer_bake(
        &mut self,
        ctx: &egui::Context,
        slot: LayerSlot,
        dragging: bool,
    ) {
        if self.layers_rev == self.doc_rev && self.full_outcome.is_some() {
            self.ensure_single_layer_uploaded(ctx, slot);
            self.pending_full_upgrade_at = None;
            return;
        }

        let now = Instant::now();
        let upgrade_due = self
            .pending_full_upgrade_at
            .is_some_and(|deadline| now >= deadline);
        let need_full = !dragging || upgrade_due;

        if need_full {
            self.pending_full_upgrade_at = None;
            if self.submitted_main != Some((self.doc_rev, BakeQuality::FullAllLayers)) {
                self.submit_worker_job(ctx, self.doc_rev, BakeQuality::FullAllLayers);
            }
        } else {
            if self.pending_full_upgrade_at.is_none() {
                self.pending_full_upgrade_at = Some(now + FULL_UPGRADE_DELAY);
            }
            if self.composite_rev < self.doc_rev
                && self.submitted_main != Some((self.doc_rev, BakeQuality::FastHalf))
            {
                self.submit_worker_job(ctx, self.doc_rev, BakeQuality::FastHalf);
            }
            let wait = self.pending_full_upgrade_at.map_or(FULL_UPGRADE_WAKEUP, |d| {
                d.saturating_duration_since(now) + Duration::from_millis(5)
            });
            ctx.request_repaint_after(wait);
        }
    }

    fn schedule_stress_sheet_bake(&mut self, ctx: &egui::Context) {
        self.pending_full_upgrade_at = None;
        if self.stress_rev < self.style_rev && self.submitted_stress != Some(self.style_rev) {
            self.submit_worker_job(ctx, self.style_rev, BakeQuality::StressSheet);
        }
    }

    fn submit_worker_job(&mut self, ctx: &egui::Context, rev: u64, quality: BakeQuality) {
        if self.worker.is_none() {
            self.worker = UiBakeWorker::spawn();
        }
        self.worker_seq = self.worker_seq.saturating_add(1);
        let seq = self.worker_seq;

        match quality {
            BakeQuality::StressSheet => {
                self.submitted_stress = Some(rev);
                self.submitted_main = None;
            }
            BakeQuality::FastHalf
            | BakeQuality::FullComposite
            | BakeQuality::FullRetina2x
            | BakeQuality::FullAllLayers => {
                self.submitted_main = Some((rev, quality));
                self.submitted_stress = None;
            }
        }

        if let Some(worker) = self.worker.as_ref() {
            worker.submit(BakeRequest {
                seq,
                rev,
                quality,
                spec: self.spec.clone(),
                style: self.style.clone(),
                ctx: Some(ctx.clone()),
            });
        } else {
            // Graceful fallback if OS refuses spawning a thread.
            self.run_fallback_sync_job(ctx, rev, quality);
        }
    }

    fn run_fallback_sync_job(&mut self, ctx: &egui::Context, rev: u64, quality: BakeQuality) {
        let start = Instant::now();
        let payload = match quality {
            BakeQuality::FastHalf => match compile_ui_fast(&self.spec, &self.style, 0.5) {
                Ok(p) => BakePayload::Fast(Box::new(p)),
                Err(e) => BakePayload::Error(format!("UI 快速预览编译失败：{e}")),
            },
            BakeQuality::FullComposite => match compile_ui_fast(&self.spec, &self.style, 1.0) {
                Ok(p) => BakePayload::Fast(Box::new(p)),
                Err(e) => BakePayload::Error(format!("UI 高清编译失败：{e}")),
            },
            BakeQuality::FullRetina2x => match compile_ui_fast(&self.spec, &self.style, 2.0) {
                Ok(p) => BakePayload::Fast(Box::new(p)),
                Err(e) => BakePayload::Error(format!("UI 2× 超清编译失败：{e}")),
            },
            BakeQuality::FullAllLayers => match compile_ui(&self.spec, &self.style) {
                Ok(o) => BakePayload::FullLayers(Box::new(o)),
                Err(e) => BakePayload::Error(format!("UI 7层编译失败：{e}")),
            },
            BakeQuality::StressSheet => match render_component_stress_sheet(&self.style) {
                Ok(s) => BakePayload::Stress(Box::new(s)),
                Err(e) => BakePayload::Error(format!("压力表渲染失败：{e}")),
            },
        };
        let res = BakeResult {
            seq: self.worker_seq,
            rev,
            quality,
            elapsed_ms: start.elapsed().as_secs_f32() * 1000.0,
            payload,
        };
        match res.payload {
            BakePayload::Fast(_) | BakePayload::FullLayers(_) => {
                self.apply_main_bake_result(ctx, res);
            }
            BakePayload::Stress(_) => self.apply_stress_bake_result(ctx, res),
            BakePayload::Error(msg) => self.last_error = Some(msg),
        }
    }

    /// Guarantee a full-resolution 7-layer `RenderOutcome` on demand for export / PhotoCraft handoff.
    fn ensure_full_outcome_for_export(&mut self, ctx: &egui::Context) -> Option<RenderOutcome> {
        if self.layers_rev == self.doc_rev
            && let Some(outcome) = self.full_outcome.as_ref()
        {
            return Some(outcome.clone());
        }
        let start = Instant::now();
        match compile_ui(&self.spec, &self.style) {
            Ok(outcome) => {
                let elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
                upload_or_update_texture(
                    ctx,
                    &mut self.composite_tex,
                    "ui_studio_composite",
                    outcome.composite.width(),
                    outcome.composite.height(),
                    outcome.composite.as_raw(),
                );
                self.layout = Some(outcome.layout.clone());
                self.contrast = Some(outcome.contrast.clone());
                self.nine_slice = Some(outcome.nine_slice.clone());
                self.composite_rev = self.doc_rev;
                self.composite_is_full = true;
                self.layers_rev = self.doc_rev;
                self.last_bake_ms = elapsed_ms;
                self.last_bake_is_fast = false;
                self.last_error = None;
                let cloned = outcome.clone();
                self.full_outcome = Some(outcome);
                Some(cloned)
            }
            Err(err) => {
                self.last_error = Some(format!("UI 导出编译失败：{err}"));
                None
            }
        }
    }

    fn is_baking(&self) -> bool {
        self.worker.as_ref().is_some_and(UiBakeWorker::is_busy)
    }

    fn apply_hierarchy_action(&mut self, action: HierarchyAction, dragging: bool) {
        match action {
            HierarchyAction::None => {}
            HierarchyAction::Select(path) => {
                self.selected_path = path;
                self.inspector_tab = InspectorTab::Widget;
            }
            HierarchyAction::AddWidget(kind) => {
                let snap = self.capture_snapshot();
                let serial = self.widget_serial;
                self.widget_serial = self.widget_serial.saturating_add(1);
                if let Some(new_path) =
                    add_widget(&mut self.spec.root, &self.selected_path, kind, &self.style, serial)
                {
                    self.push_snapshot(snap);
                    if let Some((_, parent)) = new_path.split_last() {
                        self.collapsed_paths.remove(parent);
                    }
                    self.selected_path = new_path;
                    self.inspector_tab = InspectorTab::Widget;
                    self.mark_spec_changed(dragging);
                }
            }
            HierarchyAction::Duplicate => {
                let snap = self.capture_snapshot();
                let serial = self.widget_serial;
                self.widget_serial = self.widget_serial.saturating_add(1);
                if let Some(new_path) =
                    duplicate_widget(&mut self.spec.root, &self.selected_path, serial)
                {
                    self.push_snapshot(snap);
                    self.selected_path = new_path;
                    self.inspector_tab = InspectorTab::Widget;
                    self.mark_spec_changed(dragging);
                }
            }
            HierarchyAction::MoveUp => {
                let snap = self.capture_snapshot();
                if let Some(next) = move_widget_up(&mut self.spec.root, &self.selected_path) {
                    self.push_snapshot(snap);
                    self.selected_path = next;
                    self.mark_spec_changed(dragging);
                }
            }
            HierarchyAction::MoveDown => {
                let snap = self.capture_snapshot();
                if let Some(next) = move_widget_down(&mut self.spec.root, &self.selected_path) {
                    self.push_snapshot(snap);
                    self.selected_path = next;
                    self.mark_spec_changed(dragging);
                }
            }
            HierarchyAction::Delete => {
                let snap = self.capture_snapshot();
                if let Some(parent) = delete_widget(&mut self.spec.root, &self.selected_path) {
                    self.push_snapshot(snap);
                    self.selected_path = parent;
                    self.mark_spec_changed(dragging);
                }
            }
            HierarchyAction::ExpandAll => {
                self.collapsed_paths.clear();
            }
            HierarchyAction::CollapseContainers => {
                collect_non_root_containers(&self.spec.root, &mut self.collapsed_paths);
            }
        }
    }
}

fn should_replace_main(prev: Option<&BakeResult>, next: &BakeResult) -> bool {
    let Some(old) = prev else {
        return true;
    };
    if next.rev > old.rev {
        return true;
    }
    if next.rev < old.rev {
        return false;
    }
    match (&old.payload, &next.payload) {
        (BakePayload::FullLayers(_), BakePayload::Fast(_)) => false,
        (_, BakePayload::FullLayers(_)) => true,
        (BakePayload::Fast(old_p), BakePayload::Fast(new_p)) => {
            new_p.scale > old_p.scale
                || ((new_p.scale - old_p.scale).abs() < 0.01 && next.seq >= old.seq)
        }
        _ => next.seq >= old.seq,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum ToolbarAction {
    #[default]
    None,
    Undo,
    Redo,
    SwitchPreset(PresetKey),
    SwitchArchetype(ScreenArchetype),
    SwitchVariant(usize),
    OpenCase { case_id: String, screen_id: Option<String> },
    OpenCaseManager,
    RefreshCases,
    OpenProjectJson,
    SaveProjectJson,
    OpenSvgWorkshop,
    ImportPsStamp(PsStampTarget),
    SwitchPreviewMode(PreviewMode),
    TogglePlaytestConsole,
    FitView,
    ExportBundle,
    SendToPhoto,
    ResetPreset,
}

fn handle_undo_redo_shortcuts(ctx: &egui::Context, in_playtest: bool) -> ToolbarAction {
    if ctx.egui_wants_keyboard_input() {
        return ToolbarAction::None;
    }
    ctx.input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, egui::Key::F5) {
            return ToolbarAction::SwitchPreviewMode(if in_playtest {
                PreviewMode::MainCanvas
            } else {
                PreviewMode::Playtest
            });
        }
        if in_playtest {
            return ToolbarAction::None;
        }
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

/// Renders the full-window Commercial Game UI Studio workspace.
pub fn show(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let (dragging, may_mutate) = input_may_mutate_state(&ctx);

    ws.ui_studio.begin_frame(&ctx);
    ws.ui_studio.svg_workshop.poll_results(&ctx);

    let key_action = handle_undo_redo_shortcuts(&ctx, ws.ui_studio.is_playtest_active());
    if key_action != ToolbarAction::None {
        dispatch_toolbar_action(ws, app, &ctx, key_action, dragging);
    }

    let total_w = ui.available_width().max(640.0);
    let left_default = (total_w * 0.22).clamp(210.0, 340.0);
    let right_default = (total_w * 0.30).clamp(280.0, 440.0);

    // Top Studio Toolbar
    let toolbar_action = egui::Panel::top("ui_studio_top_toolbar")
        .resizable(false)
        .frame(
            Frame::NONE
                .fill(TOOLBAR_BG)
                .stroke(Stroke::new(1.0, PANEL_BORDER))
                .inner_margin(Margin::symmetric(10, 6)),
        )
        .show(ui, |ui| show_toolbar(ui, &mut ws.ui_studio))
        .inner;

    if ws.ui_studio.is_playtest_active() {
        let mut pt_cmd = PlaytestCommand::None;
        if !ws.ui_studio.playtest.console_collapsed {
            let active_case = ws.ui_studio.active_case_id.as_deref().and_then(|cid| {
                ws.ui_studio
                    .case_library
                    .iter()
                    .find(|c| c.id == cid)
                    .cloned()
            });
            let active_scr = ws.ui_studio.active_screen_id.clone();
            let console_cmd = egui::Panel::right("ui_studio_playtest_console")
                .resizable(true)
                .default_size(308.0)
                .min_size(264.0)
                .max_size((total_w * 0.38).max(320.0))
                .frame(
                    Frame::NONE
                        .fill(playtest::PLAYTEST_PANEL_BG)
                        .stroke(Stroke::new(1.0, PANEL_BORDER))
                        .inner_margin(Margin::symmetric(10, 10)),
                )
                .show(ui, |ui| {
                    show_playtest_console(
                        ui,
                        &mut ws.ui_studio.playtest,
                        active_case.as_ref(),
                        active_scr.as_deref(),
                    )
                })
                .inner;
            if console_cmd != PlaytestCommand::None {
                pt_cmd = console_cmd;
            }
        }

        let pt_canvas_out = egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(0x11, 0x13, 0x18)))
            .show(ui, |ui| {
                let st = &mut ws.ui_studio;
                let is_baking = st.is_baking();
                show_playtest_canvas(
                    ui,
                    &mut st.camera,
                    &mut st.playtest,
                    &mut st.spec,
                    &st.style,
                    st.layout.as_ref(),
                    st.contrast.as_ref(),
                    st.composite_tex.as_ref(),
                    st.checker_tex.as_ref(),
                    st.last_bake_ms,
                    is_baking,
                )
            })
            .inner;

        if pt_canvas_out.spec_mutated {
            ws.ui_studio.mark_spec_changed(pt_canvas_out.dragging_continuous);
        }
        if pt_canvas_out.command != PlaytestCommand::None {
            pt_cmd = pt_canvas_out.command;
        }
        dispatch_playtest_command(ws, app, &ctx, pt_cmd);
        ws.ui_studio
            .schedule_bakes(&ctx, pt_canvas_out.dragging_continuous);
        dispatch_toolbar_action(ws, app, &ctx, toolbar_action, dragging);
        return;
    }

    // Pane 1 (Left ~22% W): Widget Hierarchy Tree
    let tree_out = egui::Panel::left("ui_studio_left_hierarchy")
        .resizable(true)
        .default_size(left_default)
        .min_size(190.0)
        .max_size((total_w * 0.36).max(240.0))
        .frame(
            Frame::NONE
                .fill(PANEL_BG)
                .stroke(Stroke::new(1.0, PANEL_BORDER))
                .inner_margin(Margin::symmetric(8, 8)),
        )
        .show(ui, |ui| {
            let st = &mut ws.ui_studio;
            show_hierarchy(
                ui,
                HierarchyInput {
                    root: &st.spec.root,
                    selected_path: &st.selected_path,
                    hovered_path: st.hovered_path.as_deref(),
                    collapsed: &mut st.collapsed_paths,
                },
            )
        })
        .inner;

    // Capture pre-inspector undo checkpoint lazily (coalescing continuous slider drags into 1 step)
    let pre_insp_snap = if may_mutate && !ws.ui_studio.drag_undo_captured {
        Some(ws.ui_studio.capture_snapshot())
    } else {
        None
    };

    // Pane 3 (Right ~30% W): Dual-tab Property Inspector (`当前控件` + `风格 DNA`)
    let insp_out = egui::Panel::right("ui_studio_right_inspector")
        .resizable(true)
        .default_size(right_default)
        .min_size(260.0)
        .max_size((total_w * 0.44).max(320.0))
        .frame(
            Frame::NONE
                .fill(PANEL_BG)
                .stroke(Stroke::new(1.0, PANEL_BORDER))
                .inner_margin(Margin::symmetric(10, 8)),
        )
        .show(ui, |ui| {
            let st = &mut ws.ui_studio;
            show_inspector(
                ui,
                &mut st.inspector_tab,
                &mut st.uniform_padding,
                &mut st.spec,
                &mut st.style,
                &st.selected_path,
                st.layout.as_ref(),
            )
        })
        .inner;

    // Reconcile Inspector + Hierarchy mutations BEFORE painting the canvas so instant UI-thread
    // layout, selection boxes, dimensions, and 9-slice guides react with 0-frame latency while
    // kicking off the background pixel bake immediately!
    if insp_out.select_parent {
        ws.ui_studio.selected_path.pop();
    }
    if insp_out.style_changed || insp_out.spec_changed {
        if let Some(snap) = pre_insp_snap {
            ws.ui_studio.push_snapshot(snap);
        }
        if dragging {
            ws.ui_studio.drag_undo_captured = true;
        }
    }
    if !dragging {
        ws.ui_studio.drag_undo_captured = false;
    }
    if insp_out.style_changed {
        ws.ui_studio.mark_style_changed(dragging);
    } else if insp_out.spec_changed {
        ws.ui_studio.mark_spec_changed(dragging);
    }
    ws.ui_studio.apply_hierarchy_action(tree_out.action, dragging);
    ws.ui_studio.schedule_bakes(&ctx, dragging);

    // Pane 2 (Center ~48% W): Interactive Live Canvas
    let canvas_out = egui::CentralPanel::default()
        .frame(Frame::NONE.fill(Color32::from_rgb(0x1E, 0x20, 0x24)))
        .show(ui, |ui| {
            let st = &mut ws.ui_studio;
            let is_baking = st.is_baking();
            let active_tex = match st.preview_mode {
                PreviewMode::MainCanvas | PreviewMode::Playtest => st.composite_tex.as_ref(),
                PreviewMode::StressSheet => st.stress_tex.as_ref(),
                PreviewMode::SingleLayer(slot) => st.layer_textures[slot.index()].as_ref(),
            };
            show_canvas(
                ui,
                &mut st.camera,
                CanvasInput {
                    root: &st.spec.root,
                    style: &st.style,
                    layout: st.layout.as_ref(),
                    active_texture: active_tex,
                    checker_texture: st.checker_tex.as_ref(),
                    preview_mode: st.preview_mode,
                    selected_path: &st.selected_path,
                    tree_hovered_path: tree_out.tree_hovered.as_deref(),
                    show_selection_overlay: st.show_selection_overlay,
                    show_nine_slice_guides: st.show_nine_slice_guides,
                    last_bake_ms: st.last_bake_ms,
                    is_fast_preview: st.last_bake_is_fast
                        && matches!(st.preview_mode, PreviewMode::MainCanvas),
                    is_baking,
                    last_error: st.last_error.as_deref(),
                },
            )
        })
        .inner;

    // Reconcile canvas hover/click selection & top toolbar actions
    ws.ui_studio.hovered_path = canvas_out.hovered_path;

    if canvas_out.step_to_parent {
        ws.ui_studio.selected_path.pop();
        ws.ui_studio.inspector_tab = InspectorTab::Widget;
    } else if let Some(clicked) = canvas_out.clicked_path {
        ws.ui_studio.selected_path = clicked;
        ws.ui_studio.inspector_tab = InspectorTab::Widget;
    }

    dispatch_toolbar_action(ws, app, &ctx, toolbar_action, dragging);

    if ws.ui_studio.svg_workshop.open {
        let has_photo = app.session.active().is_some();
        let style_snapshot = ws.ui_studio.style.clone();
        let sel_node =
            ops::node_at(&ws.ui_studio.spec.root, &ws.ui_studio.selected_path).cloned();
        let ws_cmd = show_svg_workshop_window(
            &ctx,
            &mut ws.ui_studio.svg_workshop,
            &style_snapshot,
            sel_node.as_ref(),
            has_photo,
        );
        dispatch_svg_workshop_command(ws, app, &ctx, ws_cmd);
    }
}

fn dispatch_toolbar_action(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    ctx: &egui::Context,
    action: ToolbarAction,
    dragging: bool,
) {
    match action {
        ToolbarAction::None => {}
        ToolbarAction::Undo => {
            if ws.ui_studio.undo() {
                ws.ui_studio.schedule_bakes(ctx, false);
                ctx.request_repaint();
            }
        }
        ToolbarAction::Redo => {
            if ws.ui_studio.redo() {
                ws.ui_studio.schedule_bakes(ctx, false);
                ctx.request_repaint();
            }
        }
        ToolbarAction::SwitchPreset(key) => {
            ws.ui_studio.apply_preset(key);
            ws.ui_studio.schedule_bakes(ctx, dragging);
            ctx.request_repaint();
        }
        ToolbarAction::SwitchArchetype(arch) => {
            ws.ui_studio.apply_archetype(arch, 0);
            ws.ui_studio.schedule_bakes(ctx, dragging);
            ctx.request_repaint();
        }
        ToolbarAction::SwitchVariant(var) => {
            ws.ui_studio.switch_layout_variant(var);
            ws.ui_studio.schedule_bakes(ctx, dragging);
            ctx.request_repaint();
        }
        ToolbarAction::OpenCase { case_id, screen_id } => {
            if let Err(err) = crate::studio_project::open_case_by_id_or_path(
                ws,
                app,
                Some(ctx),
                Some(&case_id),
                None,
                screen_id.as_deref(),
                None,
            ) {
                app.ui.status = format!("载入 UI 案例失败 — {err}");
                app.ui.status_error = true;
                photocraft_ui_egui::notices::post(app, "载入 UI 案例失败", vec![err], Tone::Bad, None);
            }
        }
        ToolbarAction::OpenCaseManager => {
            ws.case_manager
                .open_for(crate::case_manager::CaseFilterTab::GameUi);
            ctx.request_repaint();
        }
        ToolbarAction::RefreshCases => {
            ws.ui_studio.refresh_case_library();
            let count = ws.ui_studio.case_library.len();
            let msg = format!("已刷新 UI 案例库 — 发现 {count} 个案例");
            app.ui.status = msg.clone();
            app.ui.status_error = false;
            photocraft_ui_egui::notices::post(app, msg, Vec::new(), Tone::Neutral, None);
        }
        ToolbarAction::OpenProjectJson => {
            let start_dir = discover_cases_dir();
            if let Err(err) = app.pick_file_bytes_in_dir(&["json", "pcui"], start_dir, |app, path, bytes| {
                let ctx = app.ctx().clone();
                crate::with_plugin(app, |ws, app| {
                    crate::studio_project::open_studio_json_bytes(ws, app, Some(&ctx), &path, &bytes)
                        .map(|o| o.to_json())
                })
                .ok_or_else(|| "AI Workshop plugin not installed".to_owned())?
            }) {
                app.ui.status = format!("无法打开文件选择器 — {err}");
                app.ui.status_error = true;
                photocraft_ui_egui::notices::post(app, "无法打开文件选择器", vec![err], Tone::Bad, None);
            }
        }
        ToolbarAction::SaveProjectJson => {
            if let Err(err) = crate::studio_project::save_ui_project_bundle(ws, app) {
                app.ui.status = format!("保存 UI 工程失败 — {err}");
                app.ui.status_error = true;
                photocraft_ui_egui::notices::post(app, "保存 UI 工程失败", vec![err], Tone::Bad, None);
            }
        }
        ToolbarAction::OpenSvgWorkshop => {
            if ws.ui_studio.is_playtest_active() {
                ws.ui_studio.exit_playtest();
            }
            ws.ui_studio.svg_workshop.open_workshop(ctx);
            ctx.request_repaint();
        }
        ToolbarAction::ImportPsStamp(target) => {
            let snap = ws.ui_studio.capture_snapshot();
            if import_ps_stamp_into_asset_kit(ws, app, target) {
                ws.ui_studio.push_snapshot(snap);
                ws.ui_studio.mark_style_changed(false);
                ws.ui_studio.schedule_bakes(ctx, false);
                ctx.request_repaint();
            }
        }
        ToolbarAction::SwitchPreviewMode(mode) => {
            match mode {
                PreviewMode::Playtest => {
                    ws.ui_studio.enter_playtest();
                }
                other => {
                    ws.ui_studio.exit_playtest_to(other);
                    ws.ui_studio.camera.fit_requested = true;
                }
            }
            ws.ui_studio.schedule_bakes(ctx, false);
            ctx.request_repaint();
        }
        ToolbarAction::TogglePlaytestConsole => {
            ws.ui_studio.playtest.console_collapsed = !ws.ui_studio.playtest.console_collapsed;
            ws.ui_studio.camera.fit_requested = true;
            ctx.request_repaint();
        }
        ToolbarAction::FitView => {
            ws.ui_studio.camera.fit_requested = true;
            ctx.request_repaint();
        }
        ToolbarAction::ResetPreset => {
            let key = ws.ui_studio.preset;
            ws.ui_studio.apply_preset(key);
            ws.ui_studio.schedule_bakes(ctx, dragging);
            ctx.request_repaint();
        }
        ToolbarAction::ExportBundle => {
            if let Some(outcome) = ws.ui_studio.ensure_full_outcome_for_export(ctx) {
                let style = ws.ui_studio.style.clone();
                let spec = ws.ui_studio.spec.clone();
                let stem = export_stem(&ws.ui_studio);
                export_with_notice(app, &outcome, &style, &spec, &stem);
            }
        }
        ToolbarAction::SendToPhoto => {
            if let Some(outcome) = ws.ui_studio.ensure_full_outcome_for_export(ctx) {
                let style = ws.ui_studio.style.clone();
                let spec = ws.ui_studio.spec.clone();
                let stem = export_stem(&ws.ui_studio);
                send_to_photo_editor(app, ctx, &outcome, &style, &spec, &stem);
            }
        }
    }
}

fn dispatch_playtest_command(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    ctx: &egui::Context,
    cmd: PlaytestCommand,
) {
    match cmd {
        PlaytestCommand::None => {}
        PlaytestCommand::ExitToEdit => {
            ws.ui_studio.exit_playtest_to(PreviewMode::MainCanvas);
            ws.ui_studio.schedule_bakes(ctx, false);
            ctx.request_repaint();
        }
        PlaytestCommand::JumpToEditWidget(path) => {
            ws.ui_studio.exit_playtest_to(PreviewMode::MainCanvas);
            if ops::node_at(&ws.ui_studio.spec.root, &path).is_some() {
                ws.ui_studio.selected_path = path;
                ws.ui_studio.inspector_tab = InspectorTab::Widget;
            }
            ws.ui_studio.schedule_bakes(ctx, false);
            ctx.request_repaint();
        }
        PlaytestCommand::ApplySandboxToDesign => {
            ws.ui_studio.apply_playtest_to_design();
            ws.ui_studio.schedule_bakes(ctx, false);
            photocraft_ui_egui::notices::post(
                app,
                "已将实机体验状态同步回设计（可 Ctrl+Z 撤销）",
                Vec::new(),
                Tone::Neutral,
                None,
            );
            ctx.request_repaint();
        }
        PlaytestCommand::ResetSandbox => {
            ws.ui_studio.reset_playtest_sandbox();
            ws.ui_studio.schedule_bakes(ctx, false);
            ctx.request_repaint();
        }
        PlaytestCommand::SwitchCaseScreen { case_id, screen_id } => {
            if let Err(err) = crate::studio_project::open_case_by_id_or_path(
                ws,
                app,
                Some(ctx),
                Some(&case_id),
                None,
                Some(&screen_id),
                None,
            ) {
                photocraft_ui_egui::notices::post(app, "切换体验子界面失败", vec![err], Tone::Bad, None);
            }
        }
        PlaytestCommand::ToggleTextStress => {
            let st = &mut ws.ui_studio;
            if st.playtest.toggle_text_stress(&mut st.spec) {
                st.mark_spec_changed(false);
                st.schedule_bakes(ctx, false);
                ctx.request_repaint();
            }
        }
        PlaytestCommand::SimulateProgressDelta(delta) => {
            if bump_all_progress_bars(&mut ws.ui_studio.spec.root, delta) {
                ws.ui_studio.mark_spec_changed(false);
                ws.ui_studio.schedule_bakes(ctx, false);
                ctx.request_repaint();
            }
        }
        PlaytestCommand::ToggleProgressWave => {
            ws.ui_studio.playtest.progress_wave_active =
                !ws.ui_studio.playtest.progress_wave_active;
            ctx.request_repaint();
        }
    }
}

/// Flatten the active PhotoCraft PS document in RAM and load it into the Vector Workshop source box.
pub fn import_active_ps_canvas_to_workshop(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    ctx: &egui::Context,
) -> Result<String, String> {
    let st = app
        .session
        .active()
        .ok_or_else(|| "图像编辑区当前没有打开的文档，请先在「图像与无缝」中绘制或打开图片".to_owned())?;
    let flat = photocraft_compose::flatten(&st.doc);
    let w = flat.rect.width();
    let h = flat.rect.height();
    if w == 0 || h == 0 || flat.px.len() != (w as usize).saturating_mul(h as usize) {
        return Err("当前 PS 文档像素为空或尺寸无效".to_owned());
    }
    let mut rgba = Vec::with_capacity(flat.px.len().saturating_mul(4));
    for p in &flat.px {
        rgba.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        rgba.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    let name = st.doc.name.clone();
    let frame = craft_ui_composer::WorkshopRgbaFrame {
        width: w,
        height: h,
        rgba,
    };
    ws.ui_studio
        .svg_workshop
        .set_source_frame(ctx, frame, name.clone(), None);
    Ok(format!("已从 PS 画布抓取「{name}」({w}×{h})"))
}

/// Undo-safely inject either the current purified/OKLCH-recolored CraftSVG OR W3C-decontaminated
/// transparent PNG fallback into the live UI Studio design and re-bake immediately.
pub fn apply_svg_workshop_inject_now(
    ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp,
    ctx: &egui::Context,
    use_fallback_png: bool,
) -> Result<String, String> {
    let snap = ws.ui_studio.capture_snapshot();
    let target = ws.ui_studio.svg_workshop.inject_target;
    let stamp_name = ws.ui_studio.svg_workshop.stamp_name.clone();
    let scale = ws.ui_studio.svg_workshop.inject_scale;
    let selected_path = ws.ui_studio.selected_path.clone();

    let msg = if use_fallback_png {
        let crop = ws
            .ui_studio
            .svg_workshop
            .current_crop_frame()
            .ok_or_else(|| "尚未载入参考图，无法执行 W3C 去边 PNG 回退".to_owned())?;
        inject_workshop_asset_into_ui(
            &mut ws.ui_studio.style,
            &mut ws.ui_studio.spec.root,
            &selected_path,
            target,
            &stamp_name,
            scale,
            WorkshopAssetPayload::Rgba(&crop),
        )?
    } else {
        let svg = ws
            .ui_studio
            .svg_workshop
            .display_svg()
            .ok_or_else(|| "尚未生成或导入 CraftSVG 资产".to_owned())?
            .to_owned();
        inject_workshop_asset_into_ui(
            &mut ws.ui_studio.style,
            &mut ws.ui_studio.spec.root,
            &selected_path,
            target,
            &stamp_name,
            scale,
            WorkshopAssetPayload::Svg(&svg),
        )?
    };

    ws.ui_studio.push_snapshot(snap);
    ws.ui_studio.mark_style_changed(false);
    ws.ui_studio.sync_bake_now(ctx);
    ctx.request_repaint();
    Ok(msg)
}

#[cfg(not(target_arch = "wasm32"))]
fn save_workshop_svg_to_default_dir(stamp_name: &str, svg: &str) -> Result<std::path::PathBuf, String> {
    let dir = discover_cases_dir()
        .map(|d| d.join("saved_vectors"))
        .unwrap_or_else(|| std::path::PathBuf::from("outputs").join("svg_workshop"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建矢量保存目录失败：{e}"))?;
    let stem = derive_stamp_key(stamp_name);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("{stem}_{ts}.svg"));
    std::fs::write(&path, svg.as_bytes()).map_err(|e| format!("写入 SVG 文件失败：{e}"))?;
    Ok(path)
}

fn dispatch_svg_workshop_command(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    ctx: &egui::Context,
    cmd: SvgWorkshopCommand,
) {
    match cmd {
        SvgWorkshopCommand::None => {}
        SvgWorkshopCommand::Close => {
            ws.ui_studio.svg_workshop.close_workshop();
            ctx.request_repaint();
        }
        SvgWorkshopCommand::PickSourceImage => {
            let start_dir = discover_cases_dir();
            if let Err(err) = app.pick_file_bytes_in_dir(
                &["png", "jpg", "jpeg", "webp", "bmp"],
                start_dir,
                |app, path, bytes| {
                    let ctx = app.ctx().clone();
                    crate::with_plugin(app, |ws, _app| {
                        ws.ui_studio
                            .svg_workshop
                            .load_source_bytes(&ctx, Path::new(&path), &bytes)?;
                        ctx.request_repaint();
                        Ok(json!({ "source": path }))
                    })
                    .ok_or_else(|| "AI Workshop plugin not installed".to_owned())?
                },
            ) {
                ws.ui_studio.svg_workshop.last_error = Some(format!("无法打开图片选择器：{err}"));
            }
        }
        SvgWorkshopCommand::ImportPsCanvas => match import_active_ps_canvas_to_workshop(ws, app, ctx) {
            Ok(msg) => {
                ws.ui_studio.svg_workshop.last_status = Some(msg.clone());
                ws.ui_studio.svg_workshop.last_error = None;
                app.ui.status = msg.clone();
                app.ui.status_error = false;
                photocraft_ui_egui::notices::post(app, msg, Vec::new(), Tone::Neutral, None);
                ctx.request_repaint();
            }
            Err(err) => {
                ws.ui_studio.svg_workshop.last_error = Some(err.clone());
                photocraft_ui_egui::notices::post(app, "从 PS 画布抓取失败", vec![err], Tone::Bad, None);
            }
        },
        SvgWorkshopCommand::PickLocalSvg => {
            let start_dir = discover_cases_dir();
            if let Err(err) = app.pick_file_bytes_in_dir(&["svg"], start_dir, |app, path, bytes| {
                let raw = String::from_utf8(bytes)
                    .map_err(|e| format!("SVG 文件不是合法 UTF-8：{e}"))?;
                let ctx = app.ctx().clone();
                let name = Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "imported.svg".to_owned());
                crate::with_plugin(app, |ws, _app| {
                    let surface = ws.ui_studio.style.palette.surface_elevated;
                    ws.ui_studio
                        .svg_workshop
                        .load_and_purify_svg_sync(&ctx, raw, Some(&name), surface)?;
                    ctx.request_repaint();
                    Ok(json!({ "svg": path }))
                })
                .ok_or_else(|| "AI Workshop plugin not installed".to_owned())?
            }) {
                ws.ui_studio.svg_workshop.last_error = Some(format!("无法打开 SVG 选择器：{err}"));
            }
        }
        SvgWorkshopCommand::ProbeServer => {
            ws.ui_studio.svg_workshop.trigger_health_probe(ctx);
        }
        SvgWorkshopCommand::StartLocalServer => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                match svg_workshop::spawn_local_unlimited_svg_server() {
                    Ok(script) => {
                        let msg = "已拉起本地 Unlimited-SVG 引擎（首次载入约需 8–15 秒，稍后点击「探测状态」）".to_owned();
                        ws.ui_studio.svg_workshop.last_status = Some(msg.clone());
                        ws.ui_studio.svg_workshop.last_error = None;
                        photocraft_ui_egui::notices::post(
                            app,
                            msg,
                            vec![format!("启动脚本：{}", script.display())],
                            Tone::Neutral,
                            None,
                        );
                    }
                    Err(err) => {
                        ws.ui_studio.svg_workshop.last_error = Some(err.clone());
                        photocraft_ui_egui::notices::post(app, "启动本地引擎失败", vec![err], Tone::Bad, None);
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                ws.ui_studio.svg_workshop.last_error =
                    Some("Web 端不支持拉起本地 GPU 推理进程".to_owned());
            }
        }
        SvgWorkshopCommand::RunTrace => {
            let surface = ws.ui_studio.style.palette.surface_elevated;
            ws.ui_studio.svg_workshop.submit_trace_job(ctx, surface);
        }
        SvgWorkshopCommand::RepurifyLocal => {
            let surface = ws.ui_studio.style.palette.surface_elevated;
            ws.ui_studio.svg_workshop.submit_repurify_job(ctx, surface);
        }
        SvgWorkshopCommand::RefreshPreview => {
            let surface = ws.ui_studio.style.palette.surface_elevated;
            ws.ui_studio.svg_workshop.submit_preview_refresh(ctx, surface);
        }
        SvgWorkshopCommand::ApplyCraftSvg => match apply_svg_workshop_inject_now(ws, app, ctx, false) {
            Ok(msg) => {
                ws.ui_studio.svg_workshop.last_status = Some(msg.clone());
                ws.ui_studio.svg_workshop.last_error = None;
                app.ui.status = msg.clone();
                app.ui.status_error = false;
                photocraft_ui_egui::notices::post(app, msg, Vec::new(), Tone::Neutral, None);
            }
            Err(err) => {
                ws.ui_studio.svg_workshop.last_error = Some(err.clone());
                photocraft_ui_egui::notices::post(app, "注入 CraftSVG 失败", vec![err], Tone::Bad, None);
            }
        },
        SvgWorkshopCommand::ApplyW3cFallbackPng => {
            match apply_svg_workshop_inject_now(ws, app, ctx, true) {
                Ok(msg) => {
                    ws.ui_studio.svg_workshop.last_status = Some(msg.clone());
                    ws.ui_studio.svg_workshop.last_error = None;
                    app.ui.status = msg.clone();
                    app.ui.status_error = false;
                    photocraft_ui_egui::notices::post(app, msg, Vec::new(), Tone::Neutral, None);
                }
                Err(err) => {
                    ws.ui_studio.svg_workshop.last_error = Some(err.clone());
                    photocraft_ui_egui::notices::post(app, "W3C 回退注入失败", vec![err], Tone::Bad, None);
                }
            }
        }
        SvgWorkshopCommand::SaveSvgToDisk => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let Some(svg) = ws.ui_studio.svg_workshop.display_svg().map(str::to_owned) else {
                    return;
                };
                let name = ws.ui_studio.svg_workshop.stamp_name.clone();
                match save_workshop_svg_to_default_dir(&name, &svg) {
                    Ok(path) => {
                        let msg = format!("已保存净化 CraftSVG：{}", path.display());
                        ws.ui_studio.svg_workshop.last_status = Some(msg.clone());
                        ws.ui_studio.svg_workshop.last_error = None;
                        app.ui.status = msg.clone();
                        app.ui.status_error = false;
                        photocraft_ui_egui::notices::post(app, "已导出 CraftSVG 文件", vec![msg], Tone::Neutral, None);
                    }
                    Err(err) => {
                        ws.ui_studio.svg_workshop.last_error = Some(err.clone());
                        photocraft_ui_egui::notices::post(app, "保存 SVG 失败", vec![err], Tone::Bad, None);
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                ws.ui_studio.svg_workshop.last_error = Some("Web 端暂不支持直接写盘".to_owned());
            }
        }
    }
}

fn export_stem(st: &UiStudioState) -> String {
    if st.style.name.trim().is_empty() {
        st.preset.slug().to_owned()
    } else {
        st.style.name.clone()
    }
}

/// Programmatic / MCP export of 7 separated RGBA layers + 9-slice + `ui_bounds.json` + `style_dna.json` + `ui_spec.json`.
#[cfg(not(target_arch = "wasm32"))]
pub fn export_to_dir(
    ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp,
    ctx: &egui::Context,
    out_dir: &Path,
    stem_override: Option<&str>,
) -> Result<Value, String> {
    let Some(outcome) = ws.ui_studio.ensure_full_outcome_for_export(ctx) else {
        return Err(
            ws.ui_studio
                .last_error
                .clone()
                .unwrap_or_else(|| "UI 编译失败，无法导出".to_owned()),
        );
    };
    let stem = stem_override
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| export_stem(&ws.ui_studio));
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;
    let manifest = export_layered_output(&outcome, out_dir, &stem).map_err(|e| e.to_string())?;
    let dna_json = ws.ui_studio.style.to_json_pretty().map_err(|e| e.to_string())?;
    std::fs::write(out_dir.join("style_dna.json"), dna_json)
        .map_err(|e| format!("写入 style_dna.json 失败: {e}"))?;
    let spec_json = ws.ui_studio.spec.to_json_pretty().map_err(|e| e.to_string())?;
    std::fs::write(out_dir.join("ui_spec.json"), spec_json)
        .map_err(|e| format!("写入 ui_spec.json 失败: {e}"))?;
    Ok(json!({
        "outDir": crate::studio_project::path_display_slash(out_dir),
        "compositePng": crate::studio_project::path_display_slash(&manifest.composite_png),
        "layerPngs": manifest.layer_pngs.iter().map(|p| crate::studio_project::path_display_slash(p)).collect::<Vec<_>>(),
        "nineSliceJson": crate::studio_project::path_display_slash(&manifest.nine_slice_json),
        "uiBoundsJson": crate::studio_project::path_display_slash(&manifest.ui_bounds_json),
        "recipeJson": crate::studio_project::path_display_slash(&manifest.photocraft_recipe_json),
        "lintScore": ws.ui_studio.lint.as_ref().map(|l| l.overall_score),
    }))
}

/// Programmatic / MCP handoff of the current UI's 7 separated RGBA layers into PhotoCraft's PS layer stack.
pub fn send_to_photo_now(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context) -> Result<Value, String> {
    let Some(outcome) = ws.ui_studio.ensure_full_outcome_for_export(ctx) else {
        return Err(
            ws.ui_studio
                .last_error
                .clone()
                .unwrap_or_else(|| "UI 编译失败，无法发送到图像编辑".to_owned()),
        );
    };
    let style = ws.ui_studio.style.clone();
    let spec = ws.ui_studio.spec.clone();
    let stem = export_stem(&ws.ui_studio);
    let layered = send_to_photo_editor(app, ctx, &outcome, &style, &spec, &stem);
    Ok(json!({
        "studioMode": "photo",
        "stem": stem,
        "documents": app.session.documents().len(),
        "document": app.session.active().map(|d| d.doc.name.clone()),
        // 7 separated layers, or 1 when only the flat composite could be opened.
        "layers": app.session.active().map(|d| d.doc.layers.len()),
        "layered": layered,
    }))
}

/// Programmatic / MCP import of the active PS document into `StyleDNA.asset_kit`.
pub fn import_ps_stamp_now(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    ctx: &egui::Context,
    target_str: &str,
) -> Result<Value, String> {
    let target = match target_str.trim().to_ascii_lowercase().as_str() {
        "hero_crown" | "crown" | "top" => PsStampTarget::HeroCrown,
        "selected_slot" | "slot" | "icon" => PsStampTarget::SelectedSlotIcon,
        "clear" | "clear_all" => PsStampTarget::ClearAll,
        other => {
            return Err(format!(
                "未知 target `{other}`（支持 `hero_crown` | `selected_slot` | `clear`）"
            ));
        }
    };
    if !import_ps_stamp_into_asset_kit(ws, app, target) {
        return Err(app.ui.status.clone());
    }
    ws.ui_studio.mark_style_changed(false);
    ws.ui_studio.sync_bake_now(ctx);
    ctx.request_repaint();
    Ok(json!({
        "target": target_str,
        "assetKitStamps": ws.ui_studio.style.asset_kit.configured_stamp_count(),
    }))
}

fn variant_label_zh(idx: usize) -> &'static str {
    match idx {
        0 => "构图 A · 主视觉",
        1 => "构图 B · 交互分栏",
        _ => "构图 C · 仪表横幅",
    }
}

fn show_toolbar(ui: &mut egui::Ui, st: &mut UiStudioState) -> ToolbarAction {
    let mut action = ToolbarAction::None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;

        // Row 1: StyleDNA v2 preset + Screen Archetype + Layout Candidate + Preview Mode + View toggles
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            let mut chosen = st.preset;
            if dropdown_select(ui, 174.0, &mut chosen, &PresetKey::ALL, PresetKey::label_zh) {
                action = ToolbarAction::SwitchPreset(chosen);
            }

            // Runtime Case Library dropdown (zero-recompile dynamic discovery from `cases/`)
            let cases_btn = ui.add_sized(
                egui::Vec2::new(88.0, 22.0),
                egui::Button::new(
                    RichText::new(format!("案例库 ({})", st.case_library.len()))
                        .size(11.5)
                        .color(Color32::from_rgb(0xFB, 0xCF, 0x7A)),
                ),
            );
            egui::Popup::menu(&cases_btn).show(|ui| {
                ui.set_min_width(236.0);
                if ui
                    .button(
                        RichText::new("打开缩略图案例库管理...")
                            .strong()
                            .color(Color32::from_rgb(0x8E, 0xCA, 0xFF)),
                    )
                    .clicked()
                {
                    action = ToolbarAction::OpenCaseManager;
                    ui.close();
                }
                ui.separator();
                if st.case_library.is_empty() {
                    ui.label(
                        RichText::new("暂未在 cases/ 发现 UI 案例")
                            .size(11.0)
                            .color(Color32::from_rgb(160, 166, 178)),
                    );
                } else {
                    for case in &st.case_library {
                        if case.screens.len() > 1 {
                            ui.menu_button(format!("{} · {}", case.id, case.title), |ui| {
                                ui.set_min_width(180.0);
                                for scr in &case.screens {
                                    if ui.button(format!("{} ({})", scr.title, scr.id)).clicked() {
                                        action = ToolbarAction::OpenCase {
                                            case_id: case.id.clone(),
                                            screen_id: Some(scr.id.clone()),
                                        };
                                        ui.close();
                                    }
                                }
                            });
                        } else if ui.button(format!("{} · {}", case.id, case.title)).clicked() {
                            action = ToolbarAction::OpenCase {
                                case_id: case.id.clone(),
                                screen_id: case.screens.first().map(|s| s.id.clone()),
                            };
                            ui.close();
                        }
                    }
                }
                ui.separator();
                if ui.button("刷新案例库 (扫描 cases/)").clicked() {
                    action = ToolbarAction::RefreshCases;
                    ui.close();
                }
            });

            if ui
                .add(
                    egui::Button::new(
                        RichText::new("案例库管理")
                            .strong()
                            .size(11.5)
                            .color(Color32::from_rgb(0xD8, 0xF3, 0xFF)),
                    )
                    .fill(Color32::from_rgb(0x22, 0x54, 0x73))
                    .corner_radius(CornerRadius::same(3))
                    .min_size(egui::Vec2::new(78.0, 22.0)),
                )
                .on_hover_text("打开可视化 UI 案例库缩略图界面，支持大图预览、切换子界面与删除管理")
                .clicked()
            {
                action = ToolbarAction::OpenCaseManager;
            }

            if ui
                .button(RichText::new("打开 JSON").size(11.5))
                .on_hover_text("直接打开任意 StyleDNA / UISpec / UIBrief / .pcui.json / case_meta.json（也支持直接拖入窗口）")
                .clicked()
            {
                action = ToolbarAction::OpenProjectJson;
            }
            if ui
                .button(RichText::new("保存工程").size(11.5))
                .on_hover_text("导出单文件便携 UI 工程 (.pcui.json)，含 StyleDNA 与完整控件树")
                .clicked()
            {
                action = ToolbarAction::SaveProjectJson;
            }

            let mut chosen_arch = st.archetype;
            if dropdown_select(
                ui,
                88.0,
                &mut chosen_arch,
                &ScreenArchetype::ALL,
                ScreenArchetype::display_name_zh,
            ) {
                action = ToolbarAction::SwitchArchetype(chosen_arch);
            }

            let mut chosen_var = st.layout_variant;
            if dropdown_select(ui, 118.0, &mut chosen_var, &[0usize, 1, 2], variant_label_zh) {
                action = ToolbarAction::SwitchVariant(chosen_var);
            }

            ui.separator();

            let in_playtest = matches!(st.preview_mode, PreviewMode::Playtest);
            let play_btn_fill = if in_playtest {
                Color32::from_rgb(0x1E, 0x7A, 0x5A)
            } else {
                Color32::from_rgb(0x1E, 0x5B, 0x4A)
            };
            let play_btn_label = if in_playtest { "■ 退出体验" } else { "▶ 实机体验" };
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(play_btn_label)
                            .strong()
                            .size(11.5)
                            .color(Color32::from_rgb(0xE8, 0xFF, 0xF4)),
                    )
                    .fill(play_btn_fill)
                    .stroke(Stroke::new(
                        if in_playtest { 1.5 } else { 1.0 },
                        Color32::from_rgb(0x36, 0xC9, 0x8A),
                    ))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(egui::Vec2::new(82.0, 22.0)),
                )
                .on_hover_text("进入非破坏实机交互体验与实用性体检模式（快捷键 F5；可真实点击/拖拽/测安全区与热区）")
                .clicked()
            {
                action = ToolbarAction::SwitchPreviewMode(if in_playtest {
                    PreviewMode::MainCanvas
                } else {
                    PreviewMode::Playtest
                });
            }

            if ui
                .selectable_label(matches!(st.preview_mode, PreviewMode::MainCanvas), "主界面编辑")
                .clicked()
            {
                action = ToolbarAction::SwitchPreviewMode(PreviewMode::MainCanvas);
            }
            if ui
                .selectable_label(
                    matches!(st.preview_mode, PreviewMode::StressSheet),
                    "4态与9-Slice压力表",
                )
                .clicked()
            {
                action = ToolbarAction::SwitchPreviewMode(PreviewMode::StressSheet);
            }

            let layer_label = match st.preview_mode {
                PreviewMode::SingleLayer(slot) => format!("7层: {}", slot.label_zh()),
                PreviewMode::MainCanvas | PreviewMode::Playtest | PreviewMode::StressSheet => {
                    "7层独立查看".to_owned()
                }
            };
            let layer_btn = ui.add_sized(
                egui::Vec2::new(142.0, 22.0),
                egui::Button::new(RichText::new(layer_label).size(11.5)),
            );
            egui::Popup::menu(&layer_btn).show(|ui| {
                ui.set_min_width(164.0);
                if ui
                    .selectable_label(matches!(st.preview_mode, PreviewMode::MainCanvas), "合成总览")
                    .clicked()
                {
                    action = ToolbarAction::SwitchPreviewMode(PreviewMode::MainCanvas);
                    ui.close();
                }
                ui.separator();
                for slot in LayerSlot::ALL {
                    if ui
                        .selectable_label(
                            matches!(st.preview_mode, PreviewMode::SingleLayer(s) if s == slot),
                            slot.label_zh(),
                        )
                        .clicked()
                    {
                        action = ToolbarAction::SwitchPreviewMode(PreviewMode::SingleLayer(slot));
                        ui.close();
                    }
                }
            });

            ui.separator();

            show_toolbar_history_buttons(ui, st, &mut action);

            ui.separator();

            if in_playtest {
                let col_lbl = if st.playtest.console_collapsed {
                    "展开体检栏"
                } else {
                    "纯享全屏"
                };
                if ui.button(RichText::new(col_lbl).size(11.5)).clicked() {
                    action = ToolbarAction::TogglePlaytestConsole;
                }
            } else {
                ui.checkbox(&mut st.show_selection_overlay, "选中框");
                ui.checkbox(&mut st.show_nine_slice_guides, "9-Slice线");
            }
            if ui.button("适应视图").clicked() {
                action = ToolbarAction::FitView;
            }
        });

        // Row 2: Live Aesthetic/WCAG/9-Slice/Layout Badges + PS AssetKit Bridge + Export Actions
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            if let (Some(layout), Some(contrast), Some(nine_slice)) =
                (&st.layout, &st.contrast, &st.nine_slice)
            {
                draw_quality_badges(ui, layout, contrast, nine_slice, st.lint.as_ref());
                ui.separator();
            }

            if ui
                .add(
                    egui::Button::new(
                        RichText::new("✦ 矢量工坊")
                            .strong()
                            .size(11.5)
                            .color(Color32::from_rgb(0xF3, 0xEC, 0xFF)),
                    )
                    .fill(Color32::from_rgb(0x52, 0x3A, 0xA8))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(0x9A, 0x80, 0xF8)))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(egui::Vec2::new(84.0, 22.0)),
                )
                .on_hover_text(
                    "打开图像→CraftSVG 矢量工坊（支持本地 Unlimited-SVG 矢量化、Rust 净化、OKLCH 主题对齐、4 格像素保真门禁与 W3C 去边 PNG 回退）",
                )
                .clicked()
            {
                action = ToolbarAction::OpenSvgWorkshop;
            }

            let stamp_btn = ui.add_sized(
                egui::Vec2::new(108.0, 22.0),
                egui::Button::new(
                    RichText::new("从 PS 导入饰件")
                        .size(11.5)
                        .color(Color32::from_rgb(0xFB, 0xCF, 0x7A)),
                ),
            );
            egui::Popup::menu(&stamp_btn).show(|ui| {
                ui.set_min_width(196.0);
                if ui
                    .button("设为顶部破框冠饰 (HeroCrown)")
                    .clicked()
                {
                    action = ToolbarAction::ImportPsStamp(PsStampTarget::HeroCrown);
                    ui.close();
                }
                if ui
                    .button("设为选中槽位图标 (IconSlot)")
                    .clicked()
                {
                    action = ToolbarAction::ImportPsStamp(PsStampTarget::SelectedSlotIcon);
                    ui.close();
                }
                ui.separator();
                if ui.button("清除自定义 PS 饰件").clicked() {
                    action = ToolbarAction::ImportPsStamp(PsStampTarget::ClearAll);
                    ui.close();
                }
            });

            if ui
                .button(RichText::new("导出 7 层 + 9-Slice").strong())
                .on_hover_text("导出 7 张独立 RGBA 图层、合成图、9-Slice 元数据、ui_bounds.json 与 style_dna.json")
                .clicked()
            {
                action = ToolbarAction::ExportBundle;
            }
            if ui
                .button(
                    RichText::new("发送到图像编辑")
                        .strong()
                        .color(Color32::from_rgb(0x88, 0xD8, 0xFF)),
                )
                .on_hover_text("将 7 层独立 RGBA 图层直接载入 PhotoCraft 图层堆栈并切换至图像编辑")
                .clicked()
            {
                action = ToolbarAction::SendToPhoto;
            }
            if ui
                .button("重置当前预设")
                .on_hover_text("恢复当前风格预设与默认控件树")
                .clicked()
            {
                action = ToolbarAction::ResetPreset;
            }
        });
    });

    action
}

fn show_toolbar_history_buttons(
    ui: &mut egui::Ui,
    st: &UiStudioState,
    action: &mut ToolbarAction,
) {
    if ui
        .add_enabled(st.can_undo(), egui::Button::new(RichText::new("撤销").size(11.5)))
        .on_hover_text(format!("撤销 UI 修改 (Ctrl+Z) · 可撤销 {} 步", st.undo_len()))
        .clicked()
    {
        *action = ToolbarAction::Undo;
    }
    if ui
        .add_enabled(st.can_redo(), egui::Button::new(RichText::new("重做").size(11.5)))
        .on_hover_text(format!(
            "重做 UI 修改 (Ctrl+Shift+Z / Ctrl+Y) · 可重做 {} 步",
            st.redo_len()
        ))
        .clicked()
    {
        *action = ToolbarAction::Redo;
    }
}

fn draw_quality_badges(
    ui: &mut egui::Ui,
    layout: &LayoutTree,
    contrast: &ContrastReport,
    nine_slice: &NineSliceMetadata,
    lint: Option<&AestheticLintReport>,
) {
    // Aesthetic Linter Score Badge (Route C live aesthetic & hierarchy check)
    if let Some(report) = lint {
        let score = report.overall_score;
        let (bg, fg) = if score >= 90 {
            (Color32::from_rgb(0x1E, 0x46, 0x31), Color32::from_rgb(0x86, 0xEF, 0xAC))
        } else if score >= 75 {
            (Color32::from_rgb(0x4C, 0x39, 0x1A), Color32::from_rgb(0xFD, 0xD4, 0x7A))
        } else {
            (Color32::from_rgb(0x52, 0x22, 0x24), Color32::from_rgb(0xFC, 0xA5, 0xA5))
        };
        let tip = report
            .issues
            .iter()
            .map(|it| format!("[{}] {}", it.code, it.message))
            .collect::<Vec<_>>()
            .join("\n");
        draw_badge_pill(ui, &format!("审美 {score}/100"), bg, fg, &tip);
    }

    // WCAG Contrast Badge
    let wcag_ok = contrast.all_passed;
    let wcag_txt = format!(
        "WCAG {:.2}:1 {}",
        contrast.min_ratio,
        if wcag_ok { "通过" } else { "警告" }
    );
    let (wcag_bg, wcag_fg) = if wcag_ok {
        (Color32::from_rgb(0x1E, 0x46, 0x31), Color32::from_rgb(0x86, 0xEF, 0xAC))
    } else {
        (Color32::from_rgb(0x52, 0x22, 0x24), Color32::from_rgb(0xFC, 0xA5, 0xA5))
    };
    let wcag_tip = if contrast.warnings.is_empty() {
        format!("全部 {} 项文字节点满足 WCAG 2.1 可读性标准", contrast.checks.len())
    } else {
        contrast.warnings.join("\n")
    };
    draw_badge_pill(ui, &wcag_txt, wcag_bg, wcag_fg, &wcag_tip);

    // 9-Slice Margin Badge
    let b = nine_slice.border;
    let slice_txt = format!("9-Slice: {}/{}/{}/{}", b.left, b.right, b.top, b.bottom);
    let slice_tip = format!(
        "Unity: {:?}\nGodot: L{} T{} R{} B{}\nUnreal: {:?}",
        nine_slice.unity_border,
        nine_slice.godot_patch_margin.left,
        nine_slice.godot_patch_margin.top,
        nine_slice.godot_patch_margin.right,
        nine_slice.godot_patch_margin.bottom,
        nine_slice.unreal_slate_margin,
    );
    draw_badge_pill(
        ui,
        &slice_txt,
        Color32::from_rgb(0x1D, 0x35, 0x44),
        Color32::from_rgb(0x7D, 0xD3, 0xFC),
        &slice_tip,
    );

    // Layout Warnings Badge
    let warn_count = layout.warnings.len();
    let (lay_txt, lay_bg, lay_fg, lay_tip) = if warn_count == 0 {
        (
            "布局正常".to_owned(),
            Color32::from_rgb(0x23, 0x3A, 0x2F),
            Color32::from_rgb(0xA7, 0xF3, 0xD0),
            "Auto-Layout 自动布局检测通过，无同级控件重叠".to_owned(),
        )
    } else {
        (
            format!("{warn_count}条警告"),
            Color32::from_rgb(0x52, 0x38, 0x1A),
            Color32::from_rgb(0xFD, 0xBA, 0x74),
            layout.warnings.join("\n"),
        )
    };
    draw_badge_pill(ui, &lay_txt, lay_bg, lay_fg, &lay_tip);
}

fn draw_badge_pill(
    ui: &mut egui::Ui,
    text: &str,
    bg: Color32,
    fg: Color32,
    tooltip: &str,
) {
    let resp = Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        })
        .response;
    resp.on_hover_text(tooltip);
}

fn upload_or_update_texture(
    ctx: &egui::Context,
    slot: &mut Option<TextureHandle>,
    name: &str,
    width: u32,
    height: u32,
    raw_rgba: &[u8],
) {
    let size = [width as usize, height as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, raw_rgba);
    if let Some(tex) = slot.as_mut() {
        tex.set(color_img, TextureOptions::LINEAR);
    } else {
        *slot = Some(ctx.load_texture(name, color_img, TextureOptions::LINEAR));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use craft_ui_composer::{ButtonVariant, InteractionState, UINode, compile_ui, compile_ui_fast};
    use web_time::Instant;

    use super::UiStudioState;
    use super::ops::{
        PresetKey, WidgetKind, add_widget, count_nodes, delete_widget, duplicate_widget,
        find_nine_slice_target, hit_test_layout, layout_at, move_widget_down, move_widget_up,
        node_at, node_at_mut,
    };
    use super::worker::{BakePayload, BakeQuality, BakeRequest, UiBakeWorker};

    #[test]
    fn all_four_presets_load_and_compile_cleanly() {
        let mut state = UiStudioState::default();
        for key in PresetKey::ALL {
            state.load_preset(key.slug());
            assert!(state.initialized);
            assert_eq!(state.preset, key);

            let outcome = compile_ui(&state.spec, &state.style);
            assert!(outcome.is_ok(), "preset {} should compile", key.slug());
            if let Ok(out) = outcome {
                assert!(
                    out.contrast.all_passed,
                    "preset {} WCAG warnings: {:?}",
                    key.slug(),
                    out.contrast.warnings
                );
                assert!(
                    out.layout.warnings.is_empty(),
                    "preset {} layout warnings: {:?}",
                    key.slug(),
                    out.layout.warnings
                );
                for (name, img) in out.layers.named_layers() {
                    let visible = img.pixels().filter(|p| p.0[3] > 0).count();
                    assert!(
                        visible > 50,
                        "preset {} layer {name} should have visible pixels",
                        key.slug()
                    );
                }
            }
        }
    }

    #[test]
    fn fast_half_preview_matches_full_scale_layout_and_outperforms_full_compile()
    -> Result<(), String> {
        let mut state = UiStudioState::default();
        for key in PresetKey::ALL {
            state.load_preset(key.slug());

            let t_full = Instant::now();
            let full = compile_ui(&state.spec, &state.style)
                .map_err(|e| format!("full compile failed for {}: {e}", key.slug()))?;
            let full_ms = t_full.elapsed().as_secs_f64() * 1000.0;

            let t_comp = Instant::now();
            let full_comp = compile_ui_fast(&state.spec, &state.style, 1.0)
                .map_err(|e| format!("fast 1.0x failed for {}: {e}", key.slug()))?;
            let comp_ms = t_comp.elapsed().as_secs_f64() * 1000.0;

            let t_half = Instant::now();
            let half = compile_ui_fast(&state.spec, &state.style, 0.5)
                .map_err(|e| format!("fast 0.5x failed for {}: {e}", key.slug()))?;
            let half_ms = t_half.elapsed().as_secs_f64() * 1000.0;

            eprintln!(
                "[ui_studio bench] {:<18} | 0.5x fast: {:6.2} ms | 1.0x comp: {:6.2} ms | 7-layer full: {:6.2} ms",
                key.slug(),
                half_ms,
                comp_ms,
                full_ms
            );

            // Exact 0.5x pixel buffer dimensions
            let expected_w = ((state.spec.canvas_width as f32 * 0.5).round() as u32).max(16);
            let expected_h = ((state.spec.canvas_height as f32 * 0.5).round() as u32).max(16);
            assert_eq!(half.composite.dimensions(), (expected_w, expected_h));
            assert_eq!(
                full_comp.composite.dimensions(),
                (state.spec.canvas_width, state.spec.canvas_height)
            );

            // Exact full-scale 1.0x layout, WCAG, and 9-slice preserved in 0.5x preview!
            assert_eq!(half.layout.canvas_width, full.layout.canvas_width);
            assert_eq!(half.layout.canvas_height, full.layout.canvas_height);
            assert_eq!(half.layout.root.rect, full.layout.root.rect);
            assert_eq!(half.layout.root.children.len(), full.layout.root.children.len());
            if let (Some(a), Some(b)) = (
                layout_at(&half.layout.root, &[0]),
                layout_at(&full.layout.root, &[0]),
            ) {
                assert_eq!(a.rect, b.rect);
            }
            assert_eq!(half.nine_slice.border, full.nine_slice.border);
            assert_eq!(half.contrast.all_passed, full.contrast.all_passed);
            assert!(half.contrast.all_passed);
            assert!(half.layout.warnings.is_empty());

            // 0.5x preview must be significantly faster than full 7-layer compilation
            assert!(
                half_ms < full_ms,
                "expected 0.5x preview ({half_ms:.2} ms) to be faster than full 7-layer ({full_ms:.2} ms) for {}",
                key.slug()
            );
        }
        Ok(())
    }

    #[test]
    fn bake_worker_coalesces_intermediate_requests_and_shuts_down_cleanly() -> Result<(), String> {
        let mut state = UiStudioState::default();
        state.load_preset("xianxia_chibi");

        let worker = UiBakeWorker::spawn()
            .ok_or_else(|| "UiBakeWorker::spawn should succeed".to_owned())?;

        // Pause the worker thread to simulate a 120 Hz burst of 5 slider drag events arriving
        // before the worker pops the next job: latest-wins slot must drop seq 1..=4.
        worker.set_paused(true);
        for seq in 1..=5_u64 {
            let mut spec = state.spec.clone();
            if let Some(UINode::ProgressBar { value, .. }) =
                node_at_mut(&mut spec.root, &[0, 1, 1, 2])
            {
                *value = (seq as f32) * 0.15;
            }
            worker.submit(BakeRequest {
                seq,
                rev: seq,
                quality: BakeQuality::FastHalf,
                spec,
                style: state.style.clone(),
                ctx: None,
            });
        }
        worker.set_paused(false);

        let res = worker
            .recv_timeout(Duration::from_secs(10))
            .ok_or_else(|| "expected coalesced FastHalf result".to_owned())?;
        assert_eq!(res.seq, 5, "latest-wins slot must drop intermediate seq 1..=4");
        assert_eq!(res.rev, 5);
        assert_eq!(res.quality, BakeQuality::FastHalf);
        match res.payload {
            BakePayload::Fast(preview) => {
                assert!((preview.scale - 0.5).abs() < 0.01);
                assert_eq!(preview.layout.canvas_width, state.spec.canvas_width);
                assert_eq!(preview.layout.canvas_height, state.spec.canvas_height);
            }
            _ => return Err("expected BakePayload::Fast".to_owned()),
        }
        // No stale intermediate results may linger in the channel
        assert!(
            worker.try_recv().is_none(),
            "stale intermediate requests should never produce results"
        );

        // Now submit a 1.0x FullComposite upgrade and verify it arrives cleanly
        worker.submit(BakeRequest {
            seq: 6,
            rev: 5,
            quality: BakeQuality::FullComposite,
            spec: state.spec.clone(),
            style: state.style.clone(),
            ctx: None,
        });
        let full_res = worker
            .recv_timeout(Duration::from_secs(10))
            .ok_or_else(|| "expected FullComposite upgrade result".to_owned())?;
        assert_eq!(full_res.seq, 6);
        assert_eq!(full_res.quality, BakeQuality::FullComposite);
        match full_res.payload {
            BakePayload::Fast(preview) => {
                assert!((preview.scale - 1.0).abs() < 0.01);
                assert_eq!(
                    preview.composite.dimensions(),
                    (state.spec.canvas_width, state.spec.canvas_height)
                );
            }
            _ => return Err("expected BakePayload::Fast at 1.0x".to_owned()),
        }

        // Graceful shutdown on Drop (joins background thread without hanging or leaking)
        drop(worker);
        Ok(())
    }

    #[test]
    fn instant_ui_thread_layout_updates_without_pixel_bake() -> Result<(), String> {
        let mut state = UiStudioState::default();
        state.load_preset("xianxia_chibi");

        // Warm cached FontEngine
        state.refresh_live_metadata();
        let before_w = state
            .layout
            .as_ref()
            .ok_or_else(|| "layout should be populated".to_owned())?
            .canvas_width;
        assert_eq!(before_w, state.spec.canvas_width);
        assert!(state.composite_tex.is_none());

        // Mutate canvas width + edit style and time instant UI-thread metadata refresh
        state.spec.canvas_width = 1040;
        let t0 = Instant::now();
        state.mark_spec_changed(true);
        let dt_ms = t0.elapsed().as_secs_f64() * 1000.0;
        eprintln!("[ui_studio bench] instant UI-thread layout+WCAG+9slice: {dt_ms:.3} ms");

        let layout = state
            .layout
            .as_ref()
            .ok_or_else(|| "layout missing after edit".to_owned())?;
        assert_eq!(layout.canvas_width, 1040);
        assert!(state.contrast.is_some());
        assert!(state.nine_slice.is_some());
        assert!(state.pending_full_upgrade_at.is_some());
        Ok(())
    }

    #[test]
    fn single_widget_editing_and_tree_structural_crud_work() -> Result<(), String> {
        let mut state = UiStudioState::default();
        state.load_preset("xianxia_chibi");

        // Locate specific widgets inside Guild Variant 0 (`主视觉聚焦构图`):
        // root (`[]`) -> main_dialog (`[0]`) ->
        //   [0, 0] = main_tabs (TabBar)
        //   [0, 1, 1, 2] = guild_bar_0 (ProgressBar)
        //   [0, 3, 2] = footer_btn_2 (Primary Button)
        let tab_path = [0, 0];
        let hp_path = [0, 1, 1, 2];
        let btn_path = [0, 3, 2];

        // 1. Toggle vermilion notification dot on TabBar index 2
        if let Some(UINode::TabBar {
            tabs,
            active_index,
            notification_dots,
            ..
        }) = node_at_mut(&mut state.spec.root, &tab_path)
        {
            assert_eq!(tabs.len(), 4);
            *active_index = 2;
            notification_dots.push(2);
        } else {
            return Err("expected TabBar at [0, 0]".to_owned());
        }

        // 2. Edit ProgressBar value & label
        if let Some(UINode::ProgressBar {
            value,
            label,
            segments,
            ..
        }) = node_at_mut(&mut state.spec.root, &hp_path)
        {
            *value = 0.42;
            *label = Some("结界 1,260 / 3,000".to_owned());
            *segments = Some(6);
        } else {
            return Err("expected ProgressBar at [0, 1, 1, 2]".to_owned());
        }

        // 3. Edit individual Button text, variant, and 4-state preview
        if let Some(UINode::Button {
            label,
            variant,
            state: btn_state,
            ..
        }) = node_at_mut(&mut state.spec.root, &btn_path)
        {
            *label = "破境飞升".to_owned();
            *variant = ButtonVariant::Danger;
            *btn_state = InteractionState::Pressed;
        } else {
            return Err("expected Button at [0, 3, 2]".to_owned());
        }

        // 4. Add a new Badge into the detail card (`[0, 1, 1]`), duplicate it, reorder it, then delete copy
        let before_count = count_nodes(&state.spec.root);
        let added_path = add_widget(
            &mut state.spec.root,
            &[0, 1, 1],
            WidgetKind::Badge,
            &state.style,
            99,
        )
        .ok_or_else(|| "add_widget should succeed".to_owned())?;
        assert_eq!(count_nodes(&state.spec.root), before_count + 1);

        let dup_path = duplicate_widget(&mut state.spec.root, &added_path, 100)
            .ok_or_else(|| "duplicate_widget should succeed".to_owned())?;
        assert_eq!(count_nodes(&state.spec.root), before_count + 2);

        let moved_up = move_widget_up(&mut state.spec.root, &dup_path);
        assert_eq!(moved_up.as_deref(), Some(added_path.as_slice()));
        let moved_down = move_widget_down(&mut state.spec.root, &added_path);
        assert_eq!(moved_down.as_deref(), Some(dup_path.as_slice()));

        let after_del = delete_widget(&mut state.spec.root, &dup_path);
        assert_eq!(after_del.as_deref(), Some([0, 1, 1].as_slice()));
        assert_eq!(count_nodes(&state.spec.root), before_count + 1);

        // Verify edited spec still compiles cleanly without panics or errors
        compile_ui(&state.spec, &state.style).map_err(|e| format!("recompile failed: {e}"))?;
        assert!(node_at(&state.spec.root, &btn_path).is_some());
        Ok(())
    }

    #[test]
    fn all_five_archetypes_and_live_aesthetic_linter_work_in_ui_studio() -> Result<(), String> {
        let mut state = UiStudioState::default();
        state.load_preset("xianxia_chibi");
        for arch in craft_ui_composer::ScreenArchetype::ALL {
            for var in 0..3 {
                state.apply_archetype(arch, var);
                let lint = state
                    .lint
                    .as_ref()
                    .ok_or_else(|| format!("missing live lint for {arch:?} v{var}"))?;
                assert_eq!(lint.sibling_overlaps, 0);
                assert!(lint.wcag_all_passed);
                assert!(lint.overall_score >= 88);
            }
        }
        Ok(())
    }

    #[test]
    fn canvas_hit_testing_picks_innermost_widget_and_resolves_nine_slice_panel() -> Result<(), String> {
        let mut state = UiStudioState::default();
        state.load_preset("xianxia_chibi");
        let outcome = compile_ui(&state.spec, &state.style)
            .map_err(|e| format!("xianxia_chibi compile failed: {e}"))?;

        // Check multiple leaf widgets at their exact layout centers
        let probes: &[(&[usize], &str)] = &[
            (&[0, 0], "main_tabs"),
            (&[0, 1, 0], "hero_focal_stage"),
            (&[0, 1, 1, 2], "guild_bar_0"),
            (&[0, 3, 2], "footer_btn_2"),
        ];
        for &(expected_path, expected_id) in probes {
            let ln = layout_at(&outcome.layout.root, expected_path)
                .ok_or_else(|| format!("missing layout node for {expected_id}"))?;
            assert_eq!(ln.id, expected_id);
            let cx = ln.rect.center_x();
            let cy = ln.rect.center_y();
            let hit = hit_test_layout(&outcome.layout.root, cx, cy);
            assert_eq!(
                hit.as_deref(),
                Some(expected_path),
                "clicking center ({cx}, {cy}) of `{expected_id}` must select exact path"
            );
        }

        // Clicking outside canvas returns None
        assert!(hit_test_layout(&outcome.layout.root, -10.0, -10.0).is_none());

        // 9-slice target resolver walks up from a leaf button to the enclosing main Panel
        let panel_rect = find_nine_slice_target(
            &state.spec.root,
            &outcome.layout.root,
            &[0, 3, 2],
        );
        let main_dialog_layout = layout_at(&outcome.layout.root, &[0])
            .ok_or_else(|| "main_dialog layout must exist".to_owned())?;
        assert_eq!(panel_rect, main_dialog_layout.rect);
        Ok(())
    }

    #[test]
    fn undo_redo_roundtrip_and_bounded_50_step_cap() -> Result<(), String> {
        let mut state = UiStudioState::default();
        state.load_preset("xianxia_chibi");
        assert!(!state.can_undo(), "initial preset load should not push a dummy undo step");
        assert!(!state.can_redo());

        let orig_width = state.spec.canvas_width;
        let orig_style_name = state.style.name.clone();

        state.push_undo_snapshot();
        state.spec.canvas_width = 1440;
        state.style.name = "CustomModifiedStyle".to_owned();
        state.mark_style_changed(false);
        assert_eq!(state.undo_len(), 1);

        // Undo restores both StyleDNA and UISpec and populates redo stack
        assert!(state.undo());
        assert_eq!(state.spec.canvas_width, orig_width);
        assert_eq!(state.style.name, orig_style_name);
        assert!(!state.can_undo());
        assert!(state.can_redo());
        assert_eq!(state.redo_len(), 1);

        // Redo re-applies both StyleDNA and UISpec
        assert!(state.redo());
        assert_eq!(state.spec.canvas_width, 1440);
        assert_eq!(state.style.name, "CustomModifiedStyle");
        assert!(!state.can_redo());

        // New edit after undo clears redo stack
        assert!(state.undo());
        assert!(state.can_redo());
        state.push_undo_snapshot();
        assert!(!state.can_redo());

        // History is bounded at MAX_UNDO_HISTORY (50) steps
        for step in 0..65_u32 {
            state.push_undo_snapshot();
            state.spec.canvas_width = 800 + step;
        }
        assert_eq!(state.undo_len(), super::MAX_UNDO_HISTORY);
        Ok(())
    }
}
