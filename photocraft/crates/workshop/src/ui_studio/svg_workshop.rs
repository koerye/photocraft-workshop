//! Non-blocking **Image-to-CraftSVG Vector Workshop (`矢量工坊 · 图像→CraftSVG`)** modal
//! integrated into PhotoCraft's Game UI Studio (`StudioMode::UiStudio`).
//!
//! Unifies our entire 4-stage vectorization & color-intelligence pipeline inside PhotoCraft:
//! 1. **Stage A (Source & Atomic Crop)** — load local PNG/JPG/WebP or pull the active PhotoCraft PS
//!    canvas straight from RAM, draw an interactive crop box to isolate one atomic icon/ornament/button,
//!    and surface automatic `< 160px` clarity warnings when clean regeneration is advised.
//! 2. **Stage B/C (Local Unlimited-SVG + Rust Purification)** — non-blocking loopback sidecar health
//!    probe (`GET /health`), one-click local server launcher, background `POST /v1/trace` +
//!    [`craft_ui_composer::purify_traced_svg`] (strip `<g id="background">`, strip garbled labels for
//!    `WidgetSkin`, exact `resvg` alpha-bbox tight `viewBox` crop, CraftSVG Safe Subset validation),
//!    plus zero-GPU local `.svg` import/purification.
//! 3. **Stage D (4-Panel Quantitative & Visual Fidelity Gate)** — live GPU textures for
//!    `[原图裁切 | 深底 CraftSVG | 当前主题底 CraftSVG | OKLab ΔE 热力图]`, Silhouette IoU, foreground
//!    recall, background-leak ratio, mean/P90 OKLab ΔE, semantic `<g>` chips, and deterministic
//!    `PASS` / `建议重生图重试` / `建议回退 PNG` verdict.
//! 4. **Perceptual OKLCH Auto-Theme Recoloring & One-Click Injection** — real-time OKLCH hue/chroma/
//!    lightness sliders + one-click alignment to `StyleDNA.palette.accent_primary` / `accent_secondary`
//!    while preserving dark ink outlines and white specular highlights, plus Undo-safe injection into
//!    the selected widget, `HeroCrown`, `Panel.skin.svg_template`, `AssetKit`, or W3C white-matte
//!    transparent PNG fallback.

use std::path::{Path, PathBuf};

use craft_ui_composer::{
    AssetAnchor, Color, NodeSkin, SpriteStampSpec, StyleDNA, SvgFidelityReport, SvgFidelityVerdict,
    SvgPurifyOptions, SvgPurifyReport, SvgTraceMode, UINode, UnlimitedSvgHealth,
    WorkshopEvaluationOutcome, WorkshopPreviewTiles, WorkshopRgbaFrame, compute_theme_hue_shift,
    crop_rgba_frame, decode_image_bytes_to_rgba, decode_image_path_to_rgba,
    evaluate_workshop_svg_preview_styled, extract_w3c_transparent_rgba, probe_unlimited_svg_health,
    purify_traced_svg, recolor_svg_oklch, render_svg_workshop_preview_tiles, trace_rgba_via_http,
};
use egui::{
    Align, Color32, ColorImage, CornerRadius, Frame, Id, Key, Layout, Margin, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
    pos2, vec2,
};
use web_time::Instant;

use super::ops::{node_at_mut, node_display_label, node_type_badge, to_egui_color};

const MODAL_BG: Color32 = Color32::from_rgb(0x19, 0x1C, 0x22);
const HEADER_BG: Color32 = Color32::from_rgb(0x21, 0x25, 0x2E);
const CARD_BG: Color32 = Color32::from_rgb(0x22, 0x26, 0x30);
const CARD_BORDER: Color32 = Color32::from_rgb(0x34, 0x3B, 0x4A);
const WELL_BG: Color32 = Color32::from_rgb(0x13, 0x16, 0x1C);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF1, 0xF4, 0xF9);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x96, 0xA0, 0xB2);
const ACCENT_VIOLET: Color32 = Color32::from_rgb(0x6D, 0x4A, 0xD8);
const ACCENT_TEAL: Color32 = Color32::from_rgb(0x1F, 0x7A, 0x6E);
const ACCENT_BLUE: Color32 = Color32::from_rgb(0x2B, 0x6F, 0xC8);
const WARN_AMBER: Color32 = Color32::from_rgb(0xF5, 0xB9, 0x52);
const OK_GREEN: Color32 = Color32::from_rgb(0x4E, 0xD4, 0x8F);
const ERR_ROSE: Color32 = Color32::from_rgb(0xF0, 0x6A, 0x7A);

const DEFAULT_SERVER_URL: &str = "http://127.0.0.1:10086";
const PREVIEW_TILE_PX: u32 = 240;

/// Live loopback health state for the local `Unlimited-SVG` sidecar server.
#[derive(Clone, Debug, Default)]
pub enum ServerHealthState {
    #[default]
    Unknown,
    Checking,
    Ready(UnlimitedSvgHealth),
    Offline(String),
}

/// Destination slot when injecting a purified CraftSVG or W3C-fallback PNG into the active UI design.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkshopInjectTarget {
    #[default]
    SelectedWidget,
    HeroCrown,
    PanelSvgSkin,
    AssetKitOnly,
}

impl WorkshopInjectTarget {
    pub const ALL: [Self; 4] = [
        Self::SelectedWidget,
        Self::HeroCrown,
        Self::PanelSvgSkin,
        Self::AssetKitOnly,
    ];

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SelectedWidget => "选中控件",
            Self::HeroCrown => "顶部冠饰",
            Self::PanelSvgSkin => "面板皮肤",
            Self::AssetKitOnly => "仅存图标库",
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "selected" | "selected_widget" | "widget" | "slot" => Some(Self::SelectedWidget),
            "hero_crown" | "crown" | "top" => Some(Self::HeroCrown),
            "panel" | "panel_skin" | "panel_svg_skin" | "skin" => Some(Self::PanelSvgSkin),
            "asset_kit" | "asset_kit_only" | "kit" | "library" => Some(Self::AssetKitOnly),
            _ => None,
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::SelectedWidget => "selected_widget",
            Self::HeroCrown => "hero_crown",
            Self::PanelSvgSkin => "panel_svg_skin",
            Self::AssetKitOnly => "asset_kit_only",
        }
    }
}

/// Deferred command emitted by the Vector Workshop UI so all app/doc/dialog mutations stay outside
/// egui button `.clicked()` handlers (satisfies `xtask panel-commands` strictly).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SvgWorkshopCommand {
    #[default]
    None,
    Close,
    PickSourceImage,
    ImportPsCanvas,
    PickLocalSvg,
    ProbeServer,
    StartLocalServer,
    RunTrace,
    RepurifyLocal,
    RefreshPreview,
    ApplyCraftSvg,
    ApplyW3cFallbackPng,
    SaveSvgToDisk,
}

#[cfg(not(target_arch = "wasm32"))]
enum WorkerJob {
    CheckHealth {
        seq: u64,
        server_url: String,
        ctx: egui::Context,
    },
    TraceAndPurify {
        seq: u64,
        server_url: String,
        crop_frame: WorkshopRgbaFrame,
        opts: SvgPurifyOptions,
        pad_white: bool,
        temperature: f32,
        max_new_tokens: u32,
        hue_shift: f32,
        chroma_scale: f32,
        lightness_shift: f32,
        theme_surface: Color,
        ctx: egui::Context,
    },
    PurifyAndEvaluate {
        seq: u64,
        source_crop: Option<WorkshopRgbaFrame>,
        raw_svg: String,
        opts: SvgPurifyOptions,
        hue_shift: f32,
        chroma_scale: f32,
        lightness_shift: f32,
        theme_surface: Color,
        ctx: egui::Context,
    },
    EvaluateDisplaySvg {
        seq: u64,
        source_crop: Option<WorkshopRgbaFrame>,
        purified_svg: String,
        display_svg: String,
        mode: SvgTraceMode,
        theme_surface: Color,
        ctx: egui::Context,
    },
}

#[cfg(not(target_arch = "wasm32"))]
enum WorkerResult {
    Health {
        seq: u64,
        res: Result<UnlimitedSvgHealth, String>,
    },
    TracedAndEvaluated {
        seq: u64,
        raw_svg: String,
        purified_svg: String,
        display_svg: String,
        purify_report: SvgPurifyReport,
        eval: Option<WorkshopEvaluationOutcome>,
        standalone_tiles: Option<(WorkshopRgbaFrame, WorkshopRgbaFrame)>,
        tokens: u32,
        elapsed_s: f32,
        tok_per_s: f32,
    },
    PurifiedAndEvaluated {
        seq: u64,
        purified_svg: String,
        display_svg: String,
        purify_report: SvgPurifyReport,
        eval: Option<WorkshopEvaluationOutcome>,
        standalone_tiles: Option<(WorkshopRgbaFrame, WorkshopRgbaFrame)>,
    },
    Evaluated {
        seq: u64,
        eval: Option<WorkshopEvaluationOutcome>,
        standalone_tiles: Option<(WorkshopRgbaFrame, WorkshopRgbaFrame)>,
    },
    Error {
        seq: u64,
        message: String,
    },
}

#[cfg(not(target_arch = "wasm32"))]
struct SvgWorkshopWorker {
    tx: Option<std::sync::mpsc::Sender<WorkerJob>>,
    rx: std::sync::mpsc::Receiver<WorkerResult>,
    handle: Option<std::thread::JoinHandle<()>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl SvgWorkshopWorker {
    fn spawn() -> Option<Self> {
        let (tx, job_rx) = std::sync::mpsc::channel::<WorkerJob>();
        let (res_tx, rx) = std::sync::mpsc::channel::<WorkerResult>();
        let handle = std::thread::Builder::new()
            .name("svg-workshop-worker".to_owned())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    let (res, ctx) = match job {
                        WorkerJob::CheckHealth {
                            seq,
                            server_url,
                            ctx,
                        } => {
                            let r = probe_unlimited_svg_health(&server_url, 500)
                                .map_err(|e| e.to_string());
                            (WorkerResult::Health { seq, res: r }, ctx)
                        }
                        WorkerJob::TraceAndPurify {
                            seq,
                            server_url,
                            crop_frame,
                            opts,
                            pad_white,
                            temperature,
                            max_new_tokens,
                            hue_shift,
                            chroma_scale,
                            lightness_shift,
                            theme_surface,
                            ctx,
                        } => {
                            let res = run_trace_and_purify_job(
                                seq,
                                &server_url,
                                &crop_frame,
                                &opts,
                                pad_white,
                                temperature,
                                max_new_tokens,
                                hue_shift,
                                chroma_scale,
                                lightness_shift,
                                theme_surface,
                            );
                            (res, ctx)
                        }
                        WorkerJob::PurifyAndEvaluate {
                            seq,
                            source_crop,
                            raw_svg,
                            opts,
                            hue_shift,
                            chroma_scale,
                            lightness_shift,
                            theme_surface,
                            ctx,
                        } => {
                            let res = run_purify_and_eval_job(
                                seq,
                                source_crop.as_ref(),
                                &raw_svg,
                                &opts,
                                hue_shift,
                                chroma_scale,
                                lightness_shift,
                                theme_surface,
                            );
                            (res, ctx)
                        }
                        WorkerJob::EvaluateDisplaySvg {
                            seq,
                            source_crop,
                            purified_svg,
                            display_svg,
                            mode,
                            theme_surface,
                            ctx,
                        } => {
                            let res = run_eval_only_job(
                                seq,
                                source_crop.as_ref(),
                                &purified_svg,
                                &display_svg,
                                mode,
                                theme_surface,
                            );
                            (res, ctx)
                        }
                    };
                    if res_tx.send(res).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .ok()?;
        Some(Self {
            tx: Some(tx),
            rx,
            handle: Some(handle),
        })
    }

    fn send(&self, job: WorkerJob) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(job);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for SvgWorkshopWorker {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn run_trace_and_purify_job(
    seq: u64,
    server_url: &str,
    crop_frame: &WorkshopRgbaFrame,
    opts: &SvgPurifyOptions,
    pad_white: bool,
    temperature: f32,
    max_new_tokens: u32,
    hue_shift: f32,
    chroma_scale: f32,
    lightness_shift: f32,
    theme_surface: Color,
) -> WorkerResult {
    let traced = match trace_rgba_via_http(
        server_url,
        crop_frame,
        pad_white,
        temperature,
        max_new_tokens,
    ) {
        Ok(r) => r,
        Err(e) => {
            return WorkerResult::Error {
                seq,
                message: format!("本地 Unlimited-SVG 矢量化失败：{e}"),
            };
        }
    };
    let mut eff_opts = opts.clone();
    eff_opts.orig_size = Some((crop_frame.width, crop_frame.height));
    let (purified_svg, purify_report) = match purify_traced_svg(&traced.svg, &eff_opts) {
        Ok(pair) => pair,
        Err(e) => {
            return WorkerResult::Error {
                seq,
                message: format!("SVG 净化失败：{e}"),
            };
        }
    };
    let display_svg = apply_oklch_transform(&purified_svg, hue_shift, chroma_scale, lightness_shift);
    let eval = evaluate_workshop_svg_preview_styled(
        crop_frame,
        &purified_svg,
        &display_svg,
        eff_opts.mode,
        theme_surface,
        PREVIEW_TILE_PX,
    )
    .ok();
    let standalone_tiles = if eval.is_none() {
        render_svg_workshop_preview_tiles(&display_svg, theme_surface, PREVIEW_TILE_PX).ok()
    } else {
        None
    };
    WorkerResult::TracedAndEvaluated {
        seq,
        raw_svg: traced.svg,
        purified_svg,
        display_svg,
        purify_report,
        eval,
        standalone_tiles,
        tokens: traced.tokens,
        elapsed_s: traced.elapsed_s,
        tok_per_s: traced.tok_per_s,
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn run_purify_and_eval_job(
    seq: u64,
    source_crop: Option<&WorkshopRgbaFrame>,
    raw_svg: &str,
    opts: &SvgPurifyOptions,
    hue_shift: f32,
    chroma_scale: f32,
    lightness_shift: f32,
    theme_surface: Color,
) -> WorkerResult {
    let mut eff_opts = opts.clone();
    if let Some(src) = source_crop {
        eff_opts.orig_size = Some((src.width, src.height));
    }
    let (purified_svg, purify_report) = match purify_traced_svg(raw_svg, &eff_opts) {
        Ok(pair) => pair,
        Err(e) => {
            return WorkerResult::Error {
                seq,
                message: format!("SVG 净化失败：{e}"),
            };
        }
    };
    let display_svg = apply_oklch_transform(&purified_svg, hue_shift, chroma_scale, lightness_shift);
    let eval = source_crop.and_then(|src| {
        evaluate_workshop_svg_preview_styled(
            src,
            &purified_svg,
            &display_svg,
            eff_opts.mode,
            theme_surface,
            PREVIEW_TILE_PX,
        )
        .ok()
    });
    let standalone_tiles = if eval.is_none() {
        render_svg_workshop_preview_tiles(&display_svg, theme_surface, PREVIEW_TILE_PX).ok()
    } else {
        None
    };
    WorkerResult::PurifiedAndEvaluated {
        seq,
        purified_svg,
        display_svg,
        purify_report,
        eval,
        standalone_tiles,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_eval_only_job(
    seq: u64,
    source_crop: Option<&WorkshopRgbaFrame>,
    purified_svg: &str,
    display_svg: &str,
    mode: SvgTraceMode,
    theme_surface: Color,
) -> WorkerResult {
    let eval = source_crop.and_then(|src| {
        evaluate_workshop_svg_preview_styled(
            src,
            purified_svg,
            display_svg,
            mode,
            theme_surface,
            PREVIEW_TILE_PX,
        )
        .ok()
    });
    let standalone_tiles = if eval.is_none() {
        render_svg_workshop_preview_tiles(display_svg, theme_surface, PREVIEW_TILE_PX).ok()
    } else {
        None
    };
    if eval.is_none() && standalone_tiles.is_none() {
        return WorkerResult::Error {
            seq,
            message: "resvg 预览渲染失败：请检查 SVG 语法是否合法".to_owned(),
        };
    }
    WorkerResult::Evaluated {
        seq,
        eval,
        standalone_tiles,
    }
}

fn apply_oklch_transform(svg: &str, hue_shift: f32, chroma_scale: f32, lightness_shift: f32) -> String {
    if hue_shift.abs() < 0.25 && (chroma_scale - 1.0).abs() < 0.01 && lightness_shift.abs() < 0.005 {
        svg.to_owned()
    } else {
        recolor_svg_oklch(svg, hue_shift, chroma_scale, lightness_shift)
    }
}

/// Persistent state of PhotoCraft's Vector Workshop (`矢量工坊`).
pub struct SvgWorkshopState {
    pub open: bool,
    pub server_url: String,
    pub server_health: ServerHealthState,

    // Source bitmap + interactive atomic crop
    source_full: Option<WorkshopRgbaFrame>,
    pub source_label: String,
    pub source_path: Option<PathBuf>,
    pub crop_norm: [f32; 4],
    /// Completion steps applied to the current trace (strip / mirror), for its provenance.
    pub completion_ops: Vec<String>,
    /// Fidelity of the raw trace against its crop, kept once completion starts (a completed
    /// artwork no longer matches the crop it was cut from).
    pub trace_fidelity: Option<SvgFidelityReport>,
    crop_drag_start: Option<Pos2>,

    // Purification & tracing options
    pub mode: SvgTraceMode,
    pub strip_bg: bool,
    pub strip_text: bool,
    pub tight_crop: bool,
    pub temperature: f32,
    pub max_new_tokens: u32,
    pub stamp_name: String,
    pub inject_target: WorkshopInjectTarget,
    pub inject_scale: f32,

    // Perceptual OKLCH live recolor controls
    pub hue_shift_deg: f32,
    pub chroma_scale: f32,
    pub lightness_shift: f32,

    // SVG artifacts & quantitative telemetry
    raw_svg: Option<String>,
    purified_svg: Option<String>,
    display_svg: Option<String>,
    pub purify_report: Option<SvgPurifyReport>,
    pub fidelity_report: Option<SvgFidelityReport>,
    pub trace_tokens: u32,
    pub trace_elapsed_s: f32,
    pub trace_tok_per_s: f32,

    // Status & busy state
    pub busy_label: Option<String>,
    busy_started: Option<Instant>,
    pub last_status: Option<String>,
    pub last_error: Option<String>,
    job_seq: u64,
    active_job_seq: u64,
    health_seq: u64,

    // GPU preview textures
    tex_source_full: Option<TextureHandle>,
    tex_tile_source: Option<TextureHandle>,
    tex_tile_svg_dark: Option<TextureHandle>,
    tex_tile_svg_theme: Option<TextureHandle>,
    tex_tile_heatmap: Option<TextureHandle>,

    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<SvgWorkshopWorker>,
}

impl Default for SvgWorkshopState {
    fn default() -> Self {
        let server_url = std::env::var("UNLIMITED_SVG_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_SERVER_URL.to_owned());
        Self {
            open: false,
            server_url,
            server_health: ServerHealthState::Unknown,
            source_full: None,
            source_label: String::new(),
            source_path: None,
            crop_norm: [0.0, 0.0, 1.0, 1.0],
            completion_ops: Vec::new(),
            trace_fidelity: None,
            crop_drag_start: None,
            mode: SvgTraceMode::Icon,
            strip_bg: true,
            strip_text: false,
            tight_crop: true,
            temperature: 0.25,
            max_new_tokens: 4096,
            stamp_name: "vector_asset".to_owned(),
            inject_target: WorkshopInjectTarget::SelectedWidget,
            inject_scale: 1.16,
            hue_shift_deg: 0.0,
            chroma_scale: 1.0,
            lightness_shift: 0.0,
            raw_svg: None,
            purified_svg: None,
            display_svg: None,
            purify_report: None,
            fidelity_report: None,
            trace_tokens: 0,
            trace_elapsed_s: 0.0,
            trace_tok_per_s: 0.0,
            busy_label: None,
            busy_started: None,
            last_status: None,
            last_error: None,
            job_seq: 0,
            active_job_seq: 0,
            health_seq: 0,
            tex_source_full: None,
            tex_tile_source: None,
            tex_tile_svg_dark: None,
            tex_tile_svg_theme: None,
            tex_tile_heatmap: None,
            #[cfg(not(target_arch = "wasm32"))]
            worker: None,
        }
    }
}

impl SvgWorkshopState {
    pub fn open_workshop(&mut self, ctx: &egui::Context) {
        self.open = true;
        if matches!(self.server_health, ServerHealthState::Unknown | ServerHealthState::Offline(_)) {
            self.trigger_health_probe(ctx);
        }
    }

    pub fn close_workshop(&mut self) {
        self.open = false;
        self.crop_drag_start = None;
    }

    /// The full loaded reference as an RGBA image (for element proposals).
    pub fn source_rgba_image(&self) -> Option<craft_ui_composer::RgbaImageBuf> {
        let f = self.source_full.as_ref()?;
        craft_ui_composer::RgbaImageBuf::from_raw(f.width, f.height, f.rgba.clone())
    }

    pub fn has_source(&self) -> bool {
        self.source_full.is_some()
    }

    pub fn has_svg(&self) -> bool {
        self.display_svg.as_deref().is_some_and(|s| !s.trim().is_empty())
    }

    pub fn display_svg(&self) -> Option<&str> {
        self.display_svg.as_deref()
    }

    pub fn purified_svg(&self) -> Option<&str> {
        self.purified_svg.as_deref()
    }

    pub fn is_busy(&self) -> bool {
        self.busy_label.is_some()
    }

    pub fn current_crop_frame(&self) -> Option<WorkshopRgbaFrame> {
        self.source_full
            .as_ref()
            .map(|f| crop_rgba_frame(f, self.crop_norm))
    }

    pub fn current_crop_dims(&self) -> Option<(u32, u32)> {
        let src = self.source_full.as_ref()?;
        let x0 = self.crop_norm[0].clamp(0.0, 0.98);
        let y0 = self.crop_norm[1].clamp(0.0, 0.98);
        let x1 = self.crop_norm[2].clamp((x0 + 0.02).min(1.0), 1.0);
        let y1 = self.crop_norm[3].clamp((y0 + 0.02).min(1.0), 1.0);
        let pw = (((x1 - x0) * src.width as f32).round() as u32).clamp(1, src.width.max(1));
        let ph = (((y1 - y0) * src.height as f32).round() as u32).clamp(1, src.height.max(1));
        Some((pw, ph))
    }

    pub fn current_purify_options(&self) -> SvgPurifyOptions {
        SvgPurifyOptions {
            mode: self.mode,
            orig_size: self.current_crop_dims(),
            strip_bg: self.strip_bg,
            strip_text: self.strip_text,
            tight_crop: self.tight_crop,
            tight_pad_ratio: 0.015,
        }
    }

    pub fn set_mode(&mut self, mode: SvgTraceMode) {
        if self.mode != mode {
            self.mode = mode;
            self.strip_text = mode.default_strip_text();
            if matches!(mode, SvgTraceMode::WidgetSkin) {
                self.inject_target = WorkshopInjectTarget::PanelSvgSkin;
            } else if matches!(mode, SvgTraceMode::Ornament) {
                self.inject_target = WorkshopInjectTarget::HeroCrown;
            } else {
                self.inject_target = WorkshopInjectTarget::SelectedWidget;
            }
        }
    }

    pub fn reset_oklch(&mut self) {
        self.hue_shift_deg = 0.0;
        self.chroma_scale = 1.0;
        self.lightness_shift = 0.0;
    }

    fn next_seq(&mut self) -> u64 {
        self.job_seq = self.job_seq.saturating_add(1);
        self.job_seq
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn ensure_worker(&mut self) -> Option<&SvgWorkshopWorker> {
        if self.worker.is_none() {
            self.worker = SvgWorkshopWorker::spawn();
        }
        self.worker.as_ref()
    }

    /// Launch a fast non-blocking `GET /health` check against `self.server_url`.
    pub fn trigger_health_probe(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let seq = self.next_seq();
            self.health_seq = seq;
            self.server_health = ServerHealthState::Checking;
            let url = self.server_url.clone();
            if let Some(worker) = self.ensure_worker() {
                worker.send(WorkerJob::CheckHealth {
                    seq,
                    server_url: url,
                    ctx: ctx.clone(),
                });
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = ctx;
            self.server_health = ServerHealthState::Offline("Web 端不支持本地引擎".to_owned());
        }
    }

    /// Load an in-memory RGBA source bitmap (from local disk file or PhotoCraft PS canvas).
    pub fn set_source_frame(
        &mut self,
        ctx: &egui::Context,
        frame: WorkshopRgbaFrame,
        label: String,
        source_path: Option<PathBuf>,
    ) {
        upload_frame_texture(ctx, &mut self.tex_source_full, "svg_ws_src_full", &frame);
        self.source_full = Some(frame);
        self.source_label = label.clone();
        self.source_path = source_path;
        self.crop_norm = [0.0, 0.0, 1.0, 1.0];
        self.crop_drag_start = None;
        self.stamp_name = derive_stamp_key(&label);
        self.last_error = None;
        self.last_status = Some(format!("已载入参考源图「{label}」"));
    }

    /// Load source image bytes (PNG/JPG/WebP) from native file picker.
    pub fn load_source_bytes(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(), String> {
        let frame = decode_image_bytes_to_rgba(bytes).map_err(|e| e.to_string())?;
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "source_image".to_owned());
        self.set_source_frame(ctx, frame, label, Some(path.to_path_buf()));
        Ok(())
    }

    /// Load source image path from disk synchronously (used by control RPC & tests).
    pub fn load_source_path_sync(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Result<(), String> {
        let frame = decode_image_path_to_rgba(path).map_err(|e| e.to_string())?;
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "source_image".to_owned());
        self.set_source_frame(ctx, frame, label, Some(path.to_path_buf()));
        Ok(())
    }

    /// Synchronously purify an external/local SVG, apply current OKLCH controls, evaluate the 4-panel
    /// Fidelity Gate, and upload live GPU preview textures (used by both local import and MCP RPC).
    pub fn load_and_purify_svg_sync(
        &mut self,
        ctx: &egui::Context,
        raw_svg: String,
        source_label: Option<&str>,
        theme_surface: Color,
    ) -> Result<(), String> {
        let opts = self.current_purify_options();
        let (purified, report) = purify_traced_svg(&raw_svg, &opts).map_err(|e| e.to_string())?;
        let display = apply_oklch_transform(
            &purified,
            self.hue_shift_deg,
            self.chroma_scale,
            self.lightness_shift,
        );
        self.raw_svg = Some(raw_svg);
        self.purified_svg = Some(purified);
        self.display_svg = Some(display);
        self.purify_report = Some(report);
        if self.source_label.is_empty()
            && let Some(lbl) = source_label
        {
            self.stamp_name = derive_stamp_key(lbl);
        }
        self.recompute_preview_sync(ctx, theme_surface)?;
        self.last_error = None;
        self.last_status = Some("已完成 CraftSVG 净化与 4 格保真比对".to_owned());
        Ok(())
    }

    /// Complete the current trace: strip named top-level groups and/or mirror across a cut side,
    /// then re-run the fidelity comparison (which re-detects cut sides).
    pub fn complete_sync(
        &mut self,
        ctx: &egui::Context,
        strip: &[String],
        mirror: Option<&str>,
        theme_surface: Color,
    ) -> Result<(), String> {
        let mut svg = self.purified_svg.clone().ok_or("no traced SVG to complete")?;
        if self.completion_ops.is_empty() {
            self.trace_fidelity = self.fidelity_report.clone();
        }
        if !strip.is_empty() {
            let ids: Vec<&str> = strip.iter().map(String::as_str).collect();
            svg = craft_ui_composer::strip_svg_groups(&svg, &ids);
            self.completion_ops.push(format!("strip:{}", ids.join(",")));
        }
        if let Some(side) = mirror {
            svg = craft_ui_composer::mirror_complete_svg(&svg, side).map_err(|e| e.to_string())?;
            self.completion_ops.push(format!("mirror:{side}"));
        }
        self.display_svg = Some(apply_oklch_transform(&svg, self.hue_shift_deg, self.chroma_scale, self.lightness_shift));
        if let Some(rep) = self.purify_report.as_mut() {
            let val = craft_ui_composer::validate_svg_safe_subset(&svg);
            rep.top_level_groups = val.top_level_groups;
            rep.purified_bytes = svg.len();
        }
        self.purified_svg = Some(svg);
        self.recompute_preview_sync(ctx, theme_surface)
    }

    /// Provenance of the current trace, for `SpriteStampSpec.provenance` / `NodeSkin.provenance`.
    /// A mirror counts as completing the sides it was applied to.
    pub fn provenance(&self, source: &str) -> craft_ui_composer::TraceProvenance {
        let f = self.trace_fidelity.as_ref().or(self.fidelity_report.as_ref());
        let cut = self.trace_fidelity.as_ref().or(self.fidelity_report.as_ref()).map(|f| f.cut_edges.clone()).unwrap_or_default();
        let still_cut = self.fidelity_report.as_ref().is_some_and(|f| !f.cut_edges.is_empty());
        craft_ui_composer::TraceProvenance {
            kind: craft_ui_composer::ProvenanceKind::VectorTrace,
            source: source.to_owned(),
            crop: self.crop_norm,
            silhouette_iou: f.map_or(0.0, |f| f.silhouette_iou),
            mean_delta_e: f.map_or(0.0, |f| f.mean_oklab_delta_e),
            completed: !self.completion_ops.is_empty() && !still_cut,
            cut_edges: cut,
            operations: self.completion_ops.clone(),
            derived_from: None,
            model: None,
            sha256: None,
        }
    }

    /// Synchronously apply current OKLCH parameters to `purified_svg` and rebuild the 4 preview tiles.
    pub fn recompute_preview_sync(
        &mut self,
        ctx: &egui::Context,
        theme_surface: Color,
    ) -> Result<(), String> {
        let Some(purified) = self.purified_svg.as_deref() else {
            return Ok(());
        };
        let display = apply_oklch_transform(
            purified,
            self.hue_shift_deg,
            self.chroma_scale,
            self.lightness_shift,
        );
        self.display_svg = Some(display.clone());
        if let Some(crop) = self.current_crop_frame() {
            let outcome = evaluate_workshop_svg_preview_styled(
                &crop,
                purified,
                &display,
                self.mode,
                theme_surface,
                PREVIEW_TILE_PX,
            )
            .map_err(|e| e.to_string())?;
            self.apply_eval_outcome(ctx, outcome);
        } else {
            let (dark_tile, theme_tile) =
                render_svg_workshop_preview_tiles(&display, theme_surface, PREVIEW_TILE_PX)
                    .map_err(|e| e.to_string())?;
            self.fidelity_report = None;
            self.tex_tile_source = None;
            self.tex_tile_heatmap = None;
            upload_frame_texture(ctx, &mut self.tex_tile_svg_dark, "svg_ws_dark", &dark_tile);
            upload_frame_texture(ctx, &mut self.tex_tile_svg_theme, "svg_ws_theme", &theme_tile);
        }
        Ok(())
    }

    /// Queue a non-blocking local `Unlimited-SVG` trace + purify + 4-panel compare job.
    pub fn submit_trace_job(&mut self, ctx: &egui::Context, theme_surface: Color) {
        self.completion_ops.clear();
        self.trace_fidelity = None;
        let Some(crop) = self.current_crop_frame() else {
            self.last_error = Some("请先导入参考图片或从当前 PS 画布抓取图像".to_owned());
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let seq = self.next_seq();
            self.active_job_seq = seq;
            self.busy_label = Some("本地 Unlimited-SVG 矢量化中...".to_owned());
            self.busy_started = Some(Instant::now());
            self.last_error = None;
            let opts = self.current_purify_options();
            let job = WorkerJob::TraceAndPurify {
                seq,
                server_url: self.server_url.clone(),
                crop_frame: crop,
                opts,
                pad_white: self.mode.default_pad_white(),
                temperature: self.temperature,
                max_new_tokens: self.max_new_tokens,
                hue_shift: self.hue_shift_deg,
                chroma_scale: self.chroma_scale,
                lightness_shift: self.lightness_shift,
                theme_surface,
                ctx: ctx.clone(),
            };
            if let Some(worker) = self.ensure_worker() {
                worker.send(job);
            } else {
                self.busy_label = None;
                self.last_error = Some("后台工作线程启动失败".to_owned());
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (ctx, theme_surface, crop);
            self.last_error = Some("Web 端暂不支持本地 GPU 矢量化".to_owned());
        }
    }

    /// Queue a non-blocking re-purify + compare job on the existing `raw_svg`.
    pub fn submit_repurify_job(&mut self, ctx: &egui::Context, theme_surface: Color) {
        let Some(raw_svg) = self.raw_svg.clone() else {
            return;
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let seq = self.next_seq();
            self.active_job_seq = seq;
            self.busy_label = Some("正在重新净化 CraftSVG...".to_owned());
            self.busy_started = Some(Instant::now());
            self.last_error = None;
            let opts = self.current_purify_options();
            let job = WorkerJob::PurifyAndEvaluate {
                seq,
                source_crop: self.current_crop_frame(),
                raw_svg,
                opts,
                hue_shift: self.hue_shift_deg,
                chroma_scale: self.chroma_scale,
                lightness_shift: self.lightness_shift,
                theme_surface,
                ctx: ctx.clone(),
            };
            if let Some(worker) = self.ensure_worker() {
                worker.send(job);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = self.load_and_purify_svg_sync(ctx, raw_svg, None, theme_surface);
        }
    }

    /// Queue a fast non-blocking OKLCH recolor + 4-panel preview refresh (~8 ms).
    pub fn submit_preview_refresh(&mut self, ctx: &egui::Context, theme_surface: Color) {
        let Some(purified) = self.purified_svg.clone() else {
            return;
        };
        let display = apply_oklch_transform(
            &purified,
            self.hue_shift_deg,
            self.chroma_scale,
            self.lightness_shift,
        );
        self.display_svg = Some(display.clone());
        #[cfg(not(target_arch = "wasm32"))]
        {
            let seq = self.next_seq();
            self.active_job_seq = seq;
            let job = WorkerJob::EvaluateDisplaySvg {
                seq,
                source_crop: self.current_crop_frame(),
                purified_svg: purified,
                display_svg: display,
                mode: self.mode,
                theme_surface,
                ctx: ctx.clone(),
            };
            if let Some(worker) = self.ensure_worker() {
                worker.send(job);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = self.recompute_preview_sync(ctx, theme_surface);
        }
    }

    /// Drain finished background jobs and upload any new preview textures to GPU in-place.
    pub fn poll_results(&mut self, ctx: &egui::Context) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut results = Vec::new();
            if let Some(worker) = self.worker.as_ref() {
                while let Ok(res) = worker.rx.try_recv() {
                    results.push(res);
                }
            }
            for res in results {
                match res {
                    WorkerResult::Health { seq, res } => {
                        if seq >= self.health_seq {
                            self.server_health = match res {
                                Ok(h) => ServerHealthState::Ready(h),
                                Err(e) => ServerHealthState::Offline(e),
                            };
                        }
                    }
                    WorkerResult::TracedAndEvaluated {
                        seq,
                        raw_svg,
                        purified_svg,
                        display_svg,
                        purify_report,
                        eval,
                        standalone_tiles,
                        tokens,
                        elapsed_s,
                        tok_per_s,
                    } => {
                        if seq < self.active_job_seq {
                            continue;
                        }
                        self.busy_label = None;
                        self.busy_started = None;
                        self.raw_svg = Some(raw_svg);
                        self.purified_svg = Some(purified_svg);
                        self.display_svg = Some(display_svg);
                        self.purify_report = Some(purify_report);
                        self.trace_tokens = tokens;
                        self.trace_elapsed_s = elapsed_s;
                        self.trace_tok_per_s = tok_per_s;
                        self.last_error = None;
                        self.last_status = Some(format!(
                            "本地矢量化完成：{tokens} tok · {elapsed_s:.1}s ({tok_per_s:.1} tok/s)"
                        ));
                        self.apply_optional_eval(ctx, eval, standalone_tiles);
                    }
                    WorkerResult::PurifiedAndEvaluated {
                        seq,
                        purified_svg,
                        display_svg,
                        purify_report,
                        eval,
                        standalone_tiles,
                    } => {
                        if seq < self.active_job_seq {
                            continue;
                        }
                        self.busy_label = None;
                        self.busy_started = None;
                        self.purified_svg = Some(purified_svg);
                        self.display_svg = Some(display_svg);
                        self.purify_report = Some(purify_report);
                        self.last_error = None;
                        self.last_status = Some("已按新净化选项刷新 CraftSVG".to_owned());
                        self.apply_optional_eval(ctx, eval, standalone_tiles);
                    }
                    WorkerResult::Evaluated {
                        seq,
                        eval,
                        standalone_tiles,
                    } => {
                        if seq < self.active_job_seq {
                            continue;
                        }
                        self.apply_optional_eval(ctx, eval, standalone_tiles);
                    }
                    WorkerResult::Error { seq, message } => {
                        if seq >= self.active_job_seq {
                            self.busy_label = None;
                            self.busy_started = None;
                            self.last_error = Some(message);
                        }
                    }
                }
            }
            if self.busy_label.is_some() {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = ctx;
        }
    }

    fn apply_optional_eval(
        &mut self,
        ctx: &egui::Context,
        eval: Option<WorkshopEvaluationOutcome>,
        standalone_tiles: Option<(WorkshopRgbaFrame, WorkshopRgbaFrame)>,
    ) {
        if let Some(out) = eval {
            self.apply_eval_outcome(ctx, out);
        } else if let Some((dark_tile, theme_tile)) = standalone_tiles {
            self.fidelity_report = None;
            self.tex_tile_source = None;
            self.tex_tile_heatmap = None;
            upload_frame_texture(ctx, &mut self.tex_tile_svg_dark, "svg_ws_dark", &dark_tile);
            upload_frame_texture(ctx, &mut self.tex_tile_svg_theme, "svg_ws_theme", &theme_tile);
        }
    }

    fn apply_eval_outcome(&mut self, ctx: &egui::Context, out: WorkshopEvaluationOutcome) {
        let WorkshopEvaluationOutcome { fidelity, tiles } = out;
        let WorkshopPreviewTiles {
            source_tile,
            svg_dark_tile,
            svg_theme_tile,
            heatmap_tile,
        } = tiles;
        upload_frame_texture(ctx, &mut self.tex_tile_source, "svg_ws_src_tile", &source_tile);
        upload_frame_texture(ctx, &mut self.tex_tile_svg_dark, "svg_ws_dark", &svg_dark_tile);
        upload_frame_texture(ctx, &mut self.tex_tile_svg_theme, "svg_ws_theme", &svg_theme_tile);
        upload_frame_texture(ctx, &mut self.tex_tile_heatmap, "svg_ws_heat", &heatmap_tile);
        self.fidelity_report = Some(fidelity);
    }

    /// Build a JSON status summary for `studio.status` & `studio.ui.svg_workshop`.
    pub fn to_status_json(&self) -> serde_json::Value {
        let health_str = match &self.server_health {
            ServerHealthState::Unknown => "unknown",
            ServerHealthState::Checking => "checking",
            ServerHealthState::Ready(_) => "ready",
            ServerHealthState::Offline(_) => "offline",
        };
        let fidelity_json = self.fidelity_report.as_ref().map(|f| {
            serde_json::json!({
                "verdict": f.verdict,
                "silhouetteIou": f.silhouette_iou,
                "foregroundRecall": f.foreground_recall,
                "bgLeakRatio": f.bg_leak_ratio,
                "meanOklabDeltaE": f.mean_oklab_delta_e,
                "p90OklabDeltaE": f.p90_oklab_delta_e,
                "svgBytes": f.svg_bytes,
                "svgValid": f.svg_valid,
                "sourceTooSmall": f.source_too_small_or_blurry,
                "recommendedAction": f.recommended_action,
                "cutEdges": f.cut_edges,
            })
        });
        let purify_json = self.purify_report.as_ref().map(|p| {
            serde_json::json!({
                "rawBytes": p.raw_bytes,
                "purifiedBytes": p.purified_bytes,
                "removedBgNodes": p.removed_bg_nodes,
                "removedTextNodes": p.removed_text_nodes,
                "pathCount": p.path_count,
                "gradientCount": p.gradient_count,
                "topLevelGroups": p.top_level_groups,
                "safeSubsetValid": p.safe_subset_valid,
            })
        });
        serde_json::json!({
            "open": self.open,
            "serverUrl": self.server_url,
            "serverHealth": health_str,
            "busy": self.busy_label,
            "sourceLabel": self.source_label,
            "cropNorm": self.crop_norm,
            "cropDims": self.current_crop_dims(),
            "mode": self.mode,
            "stripBg": self.strip_bg,
            "stripText": self.strip_text,
            "tightCrop": self.tight_crop,
            "stampName": self.stamp_name,
            "injectTarget": self.inject_target.slug(),
            "oklch": {
                "hueShiftDeg": self.hue_shift_deg,
                "chromaScale": self.chroma_scale,
                "lightnessShift": self.lightness_shift,
            },
            "hasSvg": self.has_svg(),
            "purify": purify_json,
            "fidelity": fidelity_json,
            "lastStatus": self.last_status,
            "lastError": self.last_error,
        })
    }
}

/// Inject either the purified CraftSVG OR a W3C white-matte transparent PNG into `(StyleDNA, UISpec)`
/// according to `inject_target`. Returns a human-readable Chinese summary on success.
pub fn inject_workshop_asset_into_ui(
    style: &mut StyleDNA,
    root: &mut UINode,
    selected_path: &[usize],
    target: WorkshopInjectTarget,
    stamp_name: &str,
    inject_scale: f32,
    svg_or_png: WorkshopAssetPayload<'_>,
) -> Result<String, String> {
    let key = derive_stamp_key(stamp_name);
    let scale = inject_scale.clamp(0.4, 2.5);

    match target {
        WorkshopInjectTarget::PanelSvgSkin => {
            let WorkshopAssetPayload::Svg(svg_str) = svg_or_png else {
                return Err("面板 SVG 皮肤目标仅支持 CraftSVG 矢量资产，请切换到「选中控件」或「顶部冠饰」再注入透明 PNG".to_owned());
            };
            let target_panel = find_selected_or_first_panel_mut(root, selected_path)
                .ok_or_else(|| "当前 UI 控件树中未找到 Panel 面板节点".to_owned())?;
            if let UINode::Panel { id, skin, .. } = target_panel {
                let s = skin.get_or_insert_with(NodeSkin::default);
                s.svg_template = Some(svg_str.to_owned());
                s.svg_template_path = None;
                let lbl = if id.is_empty() { "panel" } else { id.as_str() };
                return Ok(format!("已将 CraftSVG 皮肤应用到面板 `{lbl}`（可 Ctrl+Z 撤销）"));
            }
            Err("目标节点不是 Panel 面板".to_owned())
        }
        WorkshopInjectTarget::HeroCrown => {
            let mut stamp = build_stamp_spec(svg_or_png, AssetAnchor::TopStraddle)?;
            stamp.scale = scale;
            style.asset_kit.hero_crown = Some(stamp);
            Ok(format!("已将「{key}」设为界面顶部破框冠饰 HeroCrown（可 Ctrl+Z 撤销）"))
        }
        WorkshopInjectTarget::AssetKitOnly => {
            let mut stamp = build_stamp_spec(svg_or_png, AssetAnchor::CenterFill)?;
            stamp.scale = scale;
            style.asset_kit.icon_stamps.insert(key.clone(), stamp);
            Ok(format!("已将「{key}」存入 StyleDNA.asset_kit 图标库（可 Ctrl+Z 撤销）"))
        }
        WorkshopInjectTarget::SelectedWidget => {
            let mut stamp = build_stamp_spec(svg_or_png, AssetAnchor::CenterFill)?;
            stamp.scale = scale;
            style.asset_kit.icon_stamps.insert(key.clone(), stamp.clone());

            // 1. Mode 1 primitive slot (`IconSlot` / `HeroStage` / `ListItem`) on selected node,
            // 2. Mode 2 CraftSVG ornament-backed `Panel` (e.g. `bag_ic0`) on selected node,
            // 3. First Mode 1 slot in tree,
            // 4. First Mode 2 `CenterFill` icon ornament `Panel` in tree!
            if let Some(bound_id) =
                bind_stamp_on_selected_or_first_widget(root, selected_path, &key, &stamp)
            {
                Ok(format!(
                    "已将「{key}」注入并绑定至控件 `{bound_id}`（可 Ctrl+Z 撤销）"
                ))
            } else {
                Ok(format!(
                    "当前未找到图标槽位，已将「{key}」存入 AssetKit 图标库（可在属性栏绑定 `stamp_key`）"
                ))
            }
        }
    }
}

/// Payload injected into UI Studio from the Vector Workshop.
pub enum WorkshopAssetPayload<'a> {
    Svg(&'a str),
    Rgba(&'a WorkshopRgbaFrame),
}

fn build_stamp_spec(payload: WorkshopAssetPayload<'_>, anchor: AssetAnchor) -> Result<SpriteStampSpec, String> {
    match payload {
        WorkshopAssetPayload::Svg(svg) => Ok(SpriteStampSpec::from_svg_inline(svg, anchor)),
        WorkshopAssetPayload::Rgba(frame) => {
            let clean = extract_w3c_transparent_rgba(frame);
            SpriteStampSpec::from_rgba_raw(clean.width, clean.height, clean.rgba, anchor)
                .ok_or_else(|| "构造 W3C 去边透明 PNG 贴片失败".to_owned())
        }
    }
}

fn bind_stamp_on_selected_or_first_widget(
    root: &mut UINode,
    selected_path: &[usize],
    key: &str,
    stamp: &SpriteStampSpec,
) -> Option<String> {
    if let Some(node) = node_at_mut(root, selected_path) {
        if let Some(bound) = try_bind_stamp_node(node, key) {
            return Some(bound);
        }
        if let Some(bound) = try_bind_mode2_icon_panel(node, stamp, true) {
            return Some(bound);
        }
    }
    if let Some(bound) = bind_first_slot_rec(root, key) {
        return Some(bound);
    }
    bind_first_mode2_icon_panel_rec(root, stamp)
}

fn is_mode2_icon_panel_candidate(id: &str, skin: Option<&NodeSkin>, explicit_selected: bool) -> bool {
    let low = id.to_ascii_lowercase();
    let is_structural_bg = low.contains("backdrop")
        || low.contains("background")
        || low.ends_with("_bg")
        || low.contains("board")
        || low.contains("page")
        || low.contains("eave")
        || low.contains("wood")
        || low.contains("frame")
        || low.contains("plaque")
        || low.contains("barrel")
        || low.contains("lantern")
        || low.contains("surfboard");
    if is_structural_bg {
        return false;
    }
    let has_center_ornament = skin.is_some_and(|s| {
        s.ornaments
            .iter()
            .any(|o| o.anchor == AssetAnchor::CenterFill && o.is_configured())
    });
    let is_named_icon = low.contains("icon")
        || low.contains("_ic")
        || low.contains("slot")
        || low.contains("item");
    if explicit_selected {
        has_center_ornament || is_named_icon || low.contains("badge") || low.contains("crest")
    } else {
        has_center_ornament && is_named_icon
    }
}

fn try_bind_mode2_icon_panel(
    node: &mut UINode,
    stamp: &SpriteStampSpec,
    explicit_selected: bool,
) -> Option<String> {
    if let UINode::Panel { id, skin, .. } = node
        && is_mode2_icon_panel_candidate(id, skin.as_ref(), explicit_selected)
    {
        let s = skin.get_or_insert_with(NodeSkin::default);
        if let Some(first) = s
            .ornaments
            .iter_mut()
            .find(|o| o.anchor == AssetAnchor::CenterFill)
        {
            *first = stamp.clone();
        } else {
            s.ornaments.push(stamp.clone());
        }
        return Some(if id.trim().is_empty() {
            "icon_panel".to_owned()
        } else {
            id.clone()
        });
    }
    None
}

fn bind_first_mode2_icon_panel_rec(node: &mut UINode, stamp: &SpriteStampSpec) -> Option<String> {
    if let Some(bound) = try_bind_mode2_icon_panel(node, stamp, false) {
        return Some(bound);
    }
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. }
        | UINode::Panel { children, .. } => {
            for ch in children {
                if let Some(b) = bind_first_mode2_icon_panel_rec(ch, stamp) {
                    return Some(b);
                }
            }
        }
        UINode::AnchorOverlay { items, .. } => {
            for it in items {
                if let Some(b) = bind_first_mode2_icon_panel_rec(&mut it.node, stamp) {
                    return Some(b);
                }
            }
        }
        UINode::DockSplit { panes, .. } => {
            for p in panes {
                if let Some(b) = bind_first_mode2_icon_panel_rec(&mut p.node, stamp) {
                    return Some(b);
                }
            }
        }
        _ => {}
    }
    None
}

fn try_bind_stamp_node(node: &mut UINode, key: &str) -> Option<String> {
    match node {
        UINode::IconSlot { id, stamp_key, .. }
        | UINode::HeroStage { id, stamp_key, .. }
        | UINode::ListItem { id, stamp_key, .. } => {
            *stamp_key = Some(key.to_owned());
            Some(if id.trim().is_empty() {
                key.to_owned()
            } else {
                id.clone()
            })
        }
        _ => None,
    }
}

fn bind_first_slot_rec(node: &mut UINode, key: &str) -> Option<String> {
    if let Some(bound) = try_bind_stamp_node(node, key) {
        return Some(bound);
    }
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. }
        | UINode::Panel { children, .. } => {
            for ch in children {
                if let Some(b) = bind_first_slot_rec(ch, key) {
                    return Some(b);
                }
            }
        }
        UINode::AnchorOverlay { items, .. } => {
            for it in items {
                if let Some(b) = bind_first_slot_rec(&mut it.node, key) {
                    return Some(b);
                }
            }
        }
        UINode::DockSplit { panes, .. } => {
            for p in panes {
                if let Some(b) = bind_first_slot_rec(&mut p.node, key) {
                    return Some(b);
                }
            }
        }
        _ => {}
    }
    None
}

fn find_selected_or_first_panel_mut<'a>(
    root: &'a mut UINode,
    selected_path: &[usize],
) -> Option<&'a mut UINode> {
    if matches!(super::ops::node_at(root, selected_path), Some(UINode::Panel { .. })) {
        return node_at_mut(root, selected_path);
    }
    find_first_panel_mut(root)
}

fn find_first_panel_mut(node: &mut UINode) -> Option<&mut UINode> {
    if matches!(node, UINode::Panel { .. }) {
        return Some(node);
    }
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. } => {
            for ch in children {
                if let Some(p) = find_first_panel_mut(ch) {
                    return Some(p);
                }
            }
        }
        UINode::AnchorOverlay { items, .. } => {
            for it in items {
                if let Some(p) = find_first_panel_mut(&mut it.node) {
                    return Some(p);
                }
            }
        }
        UINode::DockSplit { panes, .. } => {
            for pane in panes {
                if let Some(p) = find_first_panel_mut(&mut pane.node) {
                    return Some(p);
                }
            }
        }
        _ => {}
    }
    None
}

/// Discover `start_unlimited_svg_server.ps1` across env var, known workspace sibling, or default repo path.
#[cfg(not(target_arch = "wasm32"))]
pub fn locate_unlimited_svg_launcher() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("UNLIMITED_SVG_DIR")
        && !dir.trim().is_empty()
    {
        candidates.push(PathBuf::from(dir).join("start_unlimited_svg_server.ps1"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("..").join("Unlimited-SVG").join("start_unlimited_svg_server.ps1"));
        candidates.push(cwd.join("Unlimited-SVG").join("start_unlimited_svg_server.ps1"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("..").join("Unlimited-SVG").join("start_unlimited_svg_server.ps1"));
    }
    candidates.push(PathBuf::from(r"E:\YYeGame\Github\Unlimited-SVG\start_unlimited_svg_server.ps1"));
    candidates.into_iter().find(|p| p.is_file())
}

/// Spawn the local `Unlimited-SVG` loopback HTTP server in a detached terminal window.
#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_local_unlimited_svg_server() -> Result<PathBuf, String> {
    let script = locate_unlimited_svg_launcher().ok_or_else(|| {
        "未找到 `Unlimited-SVG/start_unlimited_svg_server.ps1`（可设置环境变量 `UNLIMITED_SVG_DIR` 指向模型目录）".to_owned()
    })?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-NoExit",
                "-File",
            ])
            .arg(&script)
            .spawn()
            .map_err(|e| format!("启动本地 Unlimited-SVG 服务失败：{e}"))?;
        Ok(script)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(format!("请手动启动本地脚本：{}", script.display()))
    }
}

/// Render the centered floating Vector Workshop modal when `st.open` is true.
#[allow(clippy::too_many_arguments)]
pub fn show_svg_workshop_window(
    ctx: &egui::Context,
    st: &mut SvgWorkshopState,
    style: &StyleDNA,
    selected_node: Option<&UINode>,
    has_active_photo: bool,
) -> SvgWorkshopCommand {
    if !st.open {
        return SvgWorkshopCommand::None;
    }

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
        return SvgWorkshopCommand::Close;
    }

    let mut cmd = SvgWorkshopCommand::None;
    let screen_rect = ctx.content_rect();

    // 1. Dimmed viewport scrim blocking background interaction
    egui::Area::new(Id::unique("svg_workshop_scrim"))
        .order(Order::Foreground)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(170));
            if resp.clicked() && !st.is_busy() {
                cmd = SvgWorkshopCommand::Close;
            }
        });

    // 2. Centered sleek Vector Workshop modal
    let modal_w = (screen_rect.width() * 0.88)
        .clamp(860.0, 1340.0)
        .min((screen_rect.width() - 24.0).max(560.0));
    let modal_h = (screen_rect.height() * 0.88)
        .clamp(560.0, 860.0)
        .min((screen_rect.height() - 24.0).max(420.0));
    let modal_pos = pos2(
        screen_rect.center().x - modal_w * 0.5,
        screen_rect.center().y - modal_h * 0.5,
    );

    let selected_summary = selected_node
        .map(|n| {
            let (badge, _) = node_type_badge(n);
            format!("[{badge}] {}", node_display_label(n))
        })
        .unwrap_or_else(|| "未选中特定槽位（自动匹配首个槽位）".to_owned());

    egui::Area::new(Id::unique("svg_workshop_window"))
        .order(Order::Foreground)
        .fixed_pos(modal_pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(MODAL_BG)
                .stroke(Stroke::new(1.0, Color32::from_rgb(0x3E, 0x45, 0x56)))
                .corner_radius(CornerRadius::same(10))
                .shadow(egui::Shadow {
                    offset: [0, 12],
                    blur: 30,
                    spread: 2,
                    color: Color32::from_black_alpha(165),
                })
                .show(ui, |ui| {
                    ui.set_min_size(vec2(modal_w, modal_h));
                    ui.set_max_size(vec2(modal_w, modal_h));
                    ui.allocate_ui_with_layout(
                        vec2(modal_w, modal_h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;

                            // Header Bar
                            let hdr_cmd = draw_header(ui, st, modal_w);
                            if hdr_cmd != SvgWorkshopCommand::None {
                                cmd = hdr_cmd;
                            }

                            // Two-Column Main Workspace Body
                            let body_h = (modal_h - 114.0).max(280.0);
                            Frame::NONE
                                .inner_margin(Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.allocate_ui_with_layout(
                                        vec2(modal_w - 24.0, body_h),
                                        Layout::left_to_right(Align::Min),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 12.0;
                                            let left_w = ((modal_w - 36.0) * 0.35).clamp(310.0, 420.0);
                                            let right_w = (modal_w - 36.0 - left_w).max(400.0);

                                            let left_cmd = ui
                                                .allocate_ui_with_layout(
                                                    vec2(left_w, body_h),
                                                    Layout::top_down(Align::Min),
                                                    |ui| {
                                                        draw_left_source_column(
                                                            ui,
                                                            st,
                                                            left_w,
                                                            body_h,
                                                            has_active_photo,
                                                        )
                                                    },
                                                )
                                                .inner;
                                            if left_cmd != SvgWorkshopCommand::None {
                                                cmd = left_cmd;
                                            }

                                            let right_cmd = ui
                                                .allocate_ui_with_layout(
                                                    vec2(right_w, body_h),
                                                    Layout::top_down(Align::Min),
                                                    |ui| {
                                                        draw_right_gate_column(
                                                            ui,
                                                            st,
                                                            style,
                                                            right_w,
                                                            body_h,
                                                        )
                                                    },
                                                )
                                                .inner;
                                            if right_cmd != SvgWorkshopCommand::None {
                                                cmd = right_cmd;
                                            }
                                        },
                                    );
                                });

                            // Bottom Action Bar
                            let foot_cmd = draw_footer(ui, st, modal_w, &selected_summary);
                            if foot_cmd != SvgWorkshopCommand::None {
                                cmd = foot_cmd;
                            }
                        },
                    );
                });
        });

    cmd
}

fn draw_header(ui: &mut Ui, st: &mut SvgWorkshopState, modal_w: f32) -> SvgWorkshopCommand {
    let mut cmd = SvgWorkshopCommand::None;
    Frame::NONE
        .fill(HEADER_BG)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        })
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width(modal_w - 28.0);
            ui.set_max_width(modal_w - 28.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                Frame::NONE
                    .fill(ACCENT_VIOLET)
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new("CraftSVG").strong().size(11.0).color(Color32::WHITE));
                    });

                ui.label(
                    RichText::new("矢量工坊 · 图像→CraftSVG (含 OKLCH 主题对齐 & 4 格保真门禁)")
                        .strong()
                        .size(13.5)
                        .color(TEXT_PRIMARY),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("× 关闭").size(11.5).color(TEXT_PRIMARY))
                                .fill(Color32::from_rgb(0x32, 0x37, 0x44))
                                .corner_radius(CornerRadius::same(4))
                                .min_size(vec2(58.0, 24.0)),
                        )
                        .clicked()
                    {
                        cmd = SvgWorkshopCommand::Close;
                    }

                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("启动本地引擎")
                                    .size(11.0)
                                    .color(Color32::from_rgb(0xE8, 0xFF, 0xF4)),
                            )
                            .fill(ACCENT_TEAL)
                            .corner_radius(CornerRadius::same(4))
                            .min_size(vec2(88.0, 24.0)),
                        )
                        .on_hover_text("拉起本地 Unlimited-SVG 常驻回环服务 (127.0.0.1:10086，仅需启动一次)")
                        .clicked()
                    {
                        cmd = SvgWorkshopCommand::StartLocalServer;
                    }

                    if ui
                        .add(
                            egui::Button::new(RichText::new("探测状态").size(11.0))
                                .min_size(vec2(64.0, 24.0)),
                        )
                        .clicked()
                    {
                        cmd = SvgWorkshopCommand::ProbeServer;
                    }

                    // Server health pill
                    let (dot_color, pill_bg, status_txt, tip) = match &st.server_health {
                        ServerHealthState::Ready(h) => (
                            OK_GREEN,
                            Color32::from_rgb(0x19, 0x3D, 0x2E),
                            format!("● 本地引擎就绪 ({} · {:.1}GB)", h.device.to_uppercase(), h.vram_allocated_gb),
                            format!("本地回环引擎在线：{}\n模型：{}", st.server_url, h.model_dir),
                        ),
                        ServerHealthState::Checking => (
                            WARN_AMBER,
                            Color32::from_rgb(0x40, 0x33, 0x1A),
                            "◌ 探测引擎中...".to_owned(),
                            format!("正在请求 {}/health", st.server_url),
                        ),
                        ServerHealthState::Offline(err) => (
                            TEXT_MUTED,
                            Color32::from_rgb(0x2B, 0x2F, 0x3A),
                            "○ 引擎未启动 (仍可导入本地 SVG)".to_owned(),
                            format!("服务未响应：{err}\n可点右侧「启动本地引擎」或直接导入现有 .svg 进行净化与配色对齐"),
                        ),
                        ServerHealthState::Unknown => (
                            TEXT_MUTED,
                            Color32::from_rgb(0x2B, 0x2F, 0x3A),
                            "○ 引擎状态未知".to_owned(),
                            "点击「探测状态」检查本地 127.0.0.1:10086".to_owned(),
                        ),
                    };
                    Frame::NONE
                        .fill(pill_bg)
                        .stroke(Stroke::new(1.0, dot_color.gamma_multiply(0.45)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(RichText::new(status_txt).size(11.0).strong().color(dot_color));
                        })
                        .response
                        .on_hover_text(tip);
                });
            });
        });
    cmd
}

fn draw_left_source_column(
    ui: &mut Ui,
    st: &mut SvgWorkshopState,
    col_w: f32,
    col_h: f32,
    has_active_photo: bool,
) -> SvgWorkshopCommand {
    let mut cmd = SvgWorkshopCommand::None;
    Frame::NONE
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_size(vec2(col_w - 20.0, col_h - 20.0));
            ui.set_max_size(vec2(col_w - 20.0, col_h - 20.0));
            ScrollArea::vertical()
                .id_salt("svg_ws_left_scroll")
                .max_height(col_h - 20.0)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;

                    // Stage A: Source Import
                    ui.label(
                        RichText::new("① 参考源图与原子拆分裁剪")
                            .strong()
                            .size(12.5)
                            .color(TEXT_PRIMARY),
                    );

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("打开参考图 (PNG/JPG)")
                                        .size(11.5)
                                        .color(Color32::WHITE),
                                )
                                .fill(ACCENT_BLUE)
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked()
                        {
                            cmd = SvgWorkshopCommand::PickSourceImage;
                        }

                        if ui
                            .add_enabled(
                                has_active_photo,
                                egui::Button::new(RichText::new("从 PS 画布抓取").size(11.5)),
                            )
                            .on_hover_text("直接从「图像与无缝」当前打开的文档抓取合成 RGBA")
                            .clicked()
                        {
                            cmd = SvgWorkshopCommand::ImportPsCanvas;
                        }

                        if ui
                            .button(RichText::new("导入现有 SVG").size(11.5))
                            .on_hover_text("零 GPU 离线模式：载入任意 .svg 进行净化、OKLCH 主题对齐与 4 格比对")
                            .clicked()
                        {
                            cmd = SvgWorkshopCommand::PickLocalSvg;
                        }
                    });

                    // Interactive Drag-Crop Preview Box
                    let preview_w = (col_w - 28.0).max(220.0);
                    let preview_h = 186.0;
                    let crop_changed = draw_interactive_crop_box(ui, st, vec2(preview_w, preview_h));
                    if crop_changed && st.has_svg() {
                        cmd = SvgWorkshopCommand::RefreshPreview;
                    }

                    // Crop dimensions & Stage-B clarity gate warning
                    if let Some((cw, ch)) = st.current_crop_dims() {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("裁切选区：{cw} × {ch} px"))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            if ui.small_button("重置裁切").clicked() {
                                st.crop_norm = [0.0, 0.0, 1.0, 1.0];
                                if st.has_svg() {
                                    cmd = SvgWorkshopCommand::RefreshPreview;
                                }
                            }
                        });
                        if cw.min(ch) < 160 {
                            Frame::NONE
                                .fill(Color32::from_rgb(0x46, 0x31, 0x16))
                                .stroke(Stroke::new(1.0, WARN_AMBER.gamma_multiply(0.65)))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(
                                            "⚠ 裁切边长 < 160px：直接矢量化易发生小细节糊化；建议先用生图工具生成 ≥256px 纯白底无字高清单主体再导入。",
                                        )
                                        .size(10.8)
                                        .color(WARN_AMBER),
                                    );
                                });
                        }
                    } else {
                        ui.label(
                            RichText::new("提示：在参考图上按住鼠标左键拖拽即可框选单个图标/按钮/饰件。")
                                .size(10.8)
                                .color(TEXT_MUTED),
                        );
                    }

                    ui.separator();

                    // Stage B/C: Role & Purification Settings
                    ui.label(
                        RichText::new("② 语义角色与 Rust 净化策略")
                            .strong()
                            .size(12.5)
                            .color(TEXT_PRIMARY),
                    );

                    let mut mode_changed = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for (m, lbl, tip) in [
                            (SvgTraceMode::Icon, "图标 Icon", "保留主体与高光，自动剥离白/灰背景"),
                            (SvgTraceMode::Ornament, "饰件 Ornament", "角饰/冠饰/花纹，适配 HeroCrown 破框叠加"),
                            (SvgTraceMode::WidgetSkin, "控件底板 Skin", "自动剥离背景与乱码文字，只留干净几何底板"),
                        ] {
                            let active = st.mode == m;
                            let resp = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(lbl)
                                            .size(11.0)
                                            .strong()
                                            .color(if active { Color32::WHITE } else { TEXT_MUTED }),
                                    )
                                    .fill(if active { ACCENT_VIOLET } else { WELL_BG })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if active { ACCENT_VIOLET } else { CARD_BORDER },
                                    ))
                                    .corner_radius(CornerRadius::same(4)),
                                )
                                .on_hover_text(tip);
                            if resp.clicked() && !active {
                                st.set_mode(m);
                                mode_changed = true;
                            }
                        }
                    });

                    let mut opt_changed = mode_changed;
                    opt_changed |= ui.checkbox(&mut st.strip_bg, "自动剥离白/灰画布背景 (<g id=\"background\">)").changed();
                    opt_changed |= ui.checkbox(&mut st.strip_text, "剥离乱码文字路径 (<g id=\"label\"> / letter-*)").changed();
                    opt_changed |= ui.checkbox(&mut st.tight_crop, "按 resvg 精确像素包围盒紧致裁剪 viewBox").changed();

                    if opt_changed && st.raw_svg.is_some() {
                        cmd = SvgWorkshopCommand::RepurifyLocal;
                    }

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("采样温度").size(11.0).color(TEXT_MUTED));
                        ui.add(
                            egui::Slider::new(&mut st.temperature, 0.0..=0.8)
                                .step_by(0.05)
                                .fixed_decimals(2),
                        );
                    });

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("服务地址").size(11.0).color(TEXT_MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut st.server_url)
                                .desired_width((col_w - 104.0).max(120.0)),
                        );
                    });

                    // Primary Trigger Button
                    ui.add_space(2.0);
                    let can_trace = st.has_source() && !st.is_busy();
                    let trace_label = if let Some(busy) = &st.busy_label {
                        let secs = st
                            .busy_started
                            .map(|t| t.elapsed().as_secs_f32())
                            .unwrap_or(0.0);
                        format!("◌ {busy} ({secs:.1}s)")
                    } else {
                        "▶ 启动本地 AI 矢量化并净化比对".to_owned()
                    };
                    if ui
                        .add_enabled(
                            can_trace,
                            egui::Button::new(
                                RichText::new(trace_label)
                                    .strong()
                                    .size(12.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_VIOLET)
                            .corner_radius(CornerRadius::same(6))
                            .min_size(vec2((col_w - 28.0).max(180.0), 34.0)),
                        )
                        .clicked()
                    {
                        cmd = SvgWorkshopCommand::RunTrace;
                    }

                    if st.raw_svg.is_some()
                        && ui
                            .add_enabled(
                                !st.is_busy(),
                                egui::Button::new(RichText::new("按当前选项重新净化").size(11.0))
                                    .min_size(vec2((col_w - 28.0).max(180.0), 24.0)),
                            )
                            .clicked()
                    {
                        cmd = SvgWorkshopCommand::RepurifyLocal;
                    }

                    if let Some(err) = &st.last_error {
                        Frame::NONE
                            .fill(Color32::from_rgb(0x4D, 0x1F, 0x26))
                            .stroke(Stroke::new(1.0, ERR_ROSE.gamma_multiply(0.65)))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.label(RichText::new(err).size(11.0).color(ERR_ROSE));
                            });
                    } else if let Some(info) = &st.last_status {
                        ui.label(RichText::new(info).size(11.0).color(OK_GREEN));
                    }
                    });
                });
        });
    cmd
}

fn draw_interactive_crop_box(ui: &mut Ui, st: &mut SvgWorkshopState, size: Vec2) -> bool {
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(6), WELL_BG);
    painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, CARD_BORDER), StrokeKind::Inside);

    if let (Some(tex), Some(src)) = (&st.tex_source_full, &st.source_full) {
        let inner = rect.shrink(6.0);
        let sw = src.width.max(1) as f32;
        let sh = src.height.max(1) as f32;
        let scale = (inner.width() / sw).min(inner.height() / sh);
        let img_w = sw * scale;
        let img_h = sh * scale;
        let img_rect = Rect::from_center_size(inner.center(), vec2(img_w, img_h));

        // Checkerboard backing behind image
        draw_mini_checker(&painter, img_rect);
        painter.image(
            tex.id(),
            img_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        // Handle interactive drag-to-crop inside img_rect
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
            && img_rect.contains(pos)
        {
            st.crop_drag_start = Some(pos);
        }
        if resp.dragged()
            && let (Some(start), Some(cur)) = (st.crop_drag_start, resp.interact_pointer_pos())
        {
            let nx0 = ((start.x.min(cur.x) - img_rect.min.x) / img_rect.width()).clamp(0.0, 0.98);
            let ny0 = ((start.y.min(cur.y) - img_rect.min.y) / img_rect.height()).clamp(0.0, 0.98);
            let nx1 = ((start.x.max(cur.x) - img_rect.min.x) / img_rect.width()).clamp((nx0 + 0.04).min(1.0), 1.0);
            let ny1 = ((start.y.max(cur.y) - img_rect.min.y) / img_rect.height()).clamp((ny0 + 0.04).min(1.0), 1.0);
            st.crop_norm = [nx0, ny0, nx1, ny1];
        }
        if resp.drag_stopped() && st.crop_drag_start.is_some() {
            st.crop_drag_start = None;
            changed = true;
        }

        // Draw crop box overlay
        let [x0, y0, x1, y1] = st.crop_norm;
        let crop_rect = Rect::from_min_max(
            pos2(img_rect.min.x + x0 * img_rect.width(), img_rect.min.y + y0 * img_rect.height()),
            pos2(img_rect.min.x + x1 * img_rect.width(), img_rect.min.y + y1 * img_rect.height()),
        );
        let is_cropped = x0 > 0.005 || y0 > 0.005 || x1 < 0.995 || y1 < 0.995;
        if is_cropped {
            let shade = Color32::from_black_alpha(128);
            painter.rect_filled(Rect::from_min_max(img_rect.min, pos2(img_rect.max.x, crop_rect.min.y)), CornerRadius::ZERO, shade);
            painter.rect_filled(Rect::from_min_max(pos2(img_rect.min.x, crop_rect.max.y), img_rect.max), CornerRadius::ZERO, shade);
            painter.rect_filled(Rect::from_min_max(pos2(img_rect.min.x, crop_rect.min.y), pos2(crop_rect.min.x, crop_rect.max.y)), CornerRadius::ZERO, shade);
            painter.rect_filled(Rect::from_min_max(pos2(crop_rect.max.x, crop_rect.min.y), pos2(img_rect.max.x, crop_rect.max.y)), CornerRadius::ZERO, shade);
        }
        painter.rect_stroke(
            crop_rect,
            CornerRadius::same(2),
            Stroke::new(1.8, Color32::from_rgb(0x4C, 0xD7, 0xF6)),
            StrokeKind::Inside,
        );
    } else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "尚未载入参考图\n点击上方「打开参考图」或「从 PS 画布抓取」",
            egui::FontId::proportional(11.5),
            TEXT_MUTED,
        );
    }
    changed
}

fn draw_mini_checker(painter: &egui::Painter, rect: Rect) {
    let cell = 10.0;
    let cols = (rect.width() / cell).ceil() as usize;
    let rows = (rect.height() / cell).ceil() as usize;
    let c0 = Color32::from_rgb(0x24, 0x28, 0x33);
    let c1 = Color32::from_rgb(0x30, 0x35, 0x44);
    for r in 0..rows.min(32) {
        for c in 0..cols.min(48) {
            let x0 = rect.min.x + c as f32 * cell;
            let y0 = rect.min.y + r as f32 * cell;
            let tile = Rect::from_min_max(
                pos2(x0, y0),
                pos2((x0 + cell).min(rect.max.x), (y0 + cell).min(rect.max.y)),
            );
            painter.rect_filled(tile, CornerRadius::ZERO, if (r + c) % 2 == 0 { c0 } else { c1 });
        }
    }
}

fn draw_right_gate_column(
    ui: &mut Ui,
    st: &mut SvgWorkshopState,
    style: &StyleDNA,
    col_w: f32,
    col_h: f32,
) -> SvgWorkshopCommand {
    let mut cmd = SvgWorkshopCommand::None;
    Frame::NONE
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_size(vec2(col_w - 20.0, col_h - 20.0));
            ui.set_max_size(vec2(col_w - 20.0, col_h - 20.0));
            ScrollArea::vertical()
                .id_salt("svg_ws_right_scroll")
                .max_height(col_h - 20.0)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 9.0;

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("③ 4 格像素保真门禁 (原图 vs CraftSVG vs 当前主题底 vs OKLab ΔE)")
                                .strong()
                                .size(12.5)
                                .color(TEXT_PRIMARY),
                        );
                    });

                    // 4-Panel Side-by-Side Live Preview Strip
                    let inner_w = (col_w - 26.0).max(340.0);
                    let gap = 8.0;
                    let tile_w = ((inner_w - gap * 3.0) / 4.0).clamp(112.0, 210.0);
                    let tile_h = tile_w;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        draw_preview_tile(ui, "1. 原图 (裁切)", st.tex_tile_source.as_ref(), vec2(tile_w, tile_h));
                        draw_preview_tile(ui, "2. CraftSVG (深底)", st.tex_tile_svg_dark.as_ref(), vec2(tile_w, tile_h));
                        draw_preview_tile(ui, "3. CraftSVG (主题底)", st.tex_tile_svg_theme.as_ref(), vec2(tile_w, tile_h));
                        draw_preview_tile(ui, "4. OKLab ΔE 热力图", st.tex_tile_heatmap.as_ref(), vec2(tile_w, tile_h));
                    });

                    // Quantitative Verdict Card
                    draw_fidelity_verdict_card(ui, st, inner_w);

                    // Semantic <g> Layers & Purification Telemetry
                    if let Some(rep) = &st.purify_report {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                            draw_mini_kpi(ui, "净体积", &format!("{:.1} KB", rep.purified_bytes as f32 / 1024.0), Color32::from_rgb(0x88, 0xD4, 0xFF));
                            draw_mini_kpi(ui, "路径数", &format!("{}", rep.path_count), TEXT_PRIMARY);
                            draw_mini_kpi(ui, "渐变数", &format!("{}", rep.gradient_count), TEXT_PRIMARY);
                            if rep.removed_bg_nodes > 0 {
                                draw_mini_kpi(ui, "已剥背景", &format!("{} 处", rep.removed_bg_nodes), OK_GREEN);
                            }
                            if rep.removed_text_nodes > 0 {
                                draw_mini_kpi(ui, "已剥乱码字", &format!("{} 处", rep.removed_text_nodes), OK_GREEN);
                            }
                            if !rep.top_level_groups.is_empty() {
                                let preview_groups: Vec<String> = rep
                                    .top_level_groups
                                    .iter()
                                    .take(6)
                                    .map(|g| format!("#{g}"))
                                    .collect();
                                let suffix = if rep.top_level_groups.len() > 6 {
                                    format!(" +{}", rep.top_level_groups.len() - 6)
                                } else {
                                    String::new()
                                };
                                draw_mini_kpi(
                                    ui,
                                    "语义分组",
                                    &format!("{}{suffix}", preview_groups.join(" ")),
                                    Color32::from_rgb(0xC6, 0xB3, 0xFF),
                                );
                            }
                        });
                    }

                    ui.separator();

                    // Perceptual OKLCH Theme Recolor Engine
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("④ OKLCH 感知色域主题调色（自动锁死深墨描边与纯白高光）")
                                .strong()
                                .size(12.5)
                                .color(TEXT_PRIMARY),
                        );
                    });

                    let mut oklch_changed = false;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 5.0);
                        let primary_c32 = to_egui_color(style.palette.accent_primary);
                        let secondary_c32 = to_egui_color(style.palette.accent_secondary);

                        if draw_theme_align_button(ui, "一键对齐主题主色", primary_c32, st.purified_svg.is_some())
                            && let Some(svg) = st.purified_svg.as_deref()
                        {
                            st.hue_shift_deg = compute_theme_hue_shift(svg, style.palette.accent_primary);
                            st.chroma_scale = 1.05;
                            st.lightness_shift = 0.0;
                            oklch_changed = true;
                        }
                        if draw_theme_align_button(ui, "对齐主题辅助色", secondary_c32, st.purified_svg.is_some())
                            && let Some(svg) = st.purified_svg.as_deref()
                        {
                            st.hue_shift_deg = compute_theme_hue_shift(svg, style.palette.accent_secondary);
                            st.chroma_scale = 1.0;
                            st.lightness_shift = 0.0;
                            oklch_changed = true;
                        }
                        if ui
                            .add_enabled(
                                st.purified_svg.is_some(),
                                egui::Button::new(RichText::new("还原原色").size(11.0)),
                            )
                            .clicked()
                        {
                            st.reset_oklch();
                            oklch_changed = true;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width = ((inner_w - 260.0) / 3.0).clamp(80.0, 150.0);
                        ui.label(RichText::new("色相 ΔH").size(11.0).color(TEXT_MUTED));
                        oklch_changed |= ui
                            .add_enabled(
                                st.purified_svg.is_some(),
                                egui::Slider::new(&mut st.hue_shift_deg, -180.0..=180.0)
                                    .suffix("°")
                                    .fixed_decimals(0),
                            )
                            .changed();

                        ui.label(RichText::new("饱和度").size(11.0).color(TEXT_MUTED));
                        oklch_changed |= ui
                            .add_enabled(
                                st.purified_svg.is_some(),
                                egui::Slider::new(&mut st.chroma_scale, 0.20..=1.80)
                                    .suffix("×")
                                    .fixed_decimals(2),
                            )
                            .changed();

                        ui.label(RichText::new("明度 ΔL").size(11.0).color(TEXT_MUTED));
                        oklch_changed |= ui
                            .add_enabled(
                                st.purified_svg.is_some(),
                                egui::Slider::new(&mut st.lightness_shift, -0.20..=0.20)
                                    .fixed_decimals(2),
                            )
                            .changed();
                    });

                    if oklch_changed {
                        cmd = SvgWorkshopCommand::RefreshPreview;
                    }
                    });
                });
        });
    cmd
}

fn draw_preview_tile(ui: &mut Ui, title: &str, tex: Option<&TextureHandle>, size: Vec2) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(title).size(10.8).strong().color(TEXT_MUTED));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(6), WELL_BG);
        if let Some(t) = tex {
            painter.image(
                t.id(),
                rect.shrink(2.0),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "等待生成",
                egui::FontId::proportional(11.0),
                Color32::from_rgb(0x66, 0x6F, 0x80),
            );
        }
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, CARD_BORDER),
            StrokeKind::Inside,
        );
    });
}

fn draw_fidelity_verdict_card(ui: &mut Ui, st: &SvgWorkshopState, width: f32) {
    if let Some(f) = &st.fidelity_report {
        let (pill_bg, fg, title) = match f.verdict {
            SvgFidelityVerdict::Pass => (
                Color32::from_rgb(0x18, 0x3D, 0x2D),
                OK_GREEN,
                "✓ PASS · 通过商用保真门禁",
            ),
            SvgFidelityVerdict::RetryCleanRegen => (
                Color32::from_rgb(0x47, 0x34, 0x16),
                WARN_AMBER,
                "⚠ 建议先重生高清纯白底单主体再矢量化",
            ),
            SvgFidelityVerdict::FallbackPng => (
                Color32::from_rgb(0x4F, 0x20, 0x28),
                ERR_ROSE,
                "✕ 偏差过大 · 建议一键回退 W3C 去边透明 PNG",
            ),
        };
        Frame::NONE
            .fill(pill_bg)
            .stroke(Stroke::new(1.0, fg.gamma_multiply(0.55)))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width(width - 20.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 4.0);
                    ui.label(RichText::new(title).strong().size(12.0).color(fg));
                    ui.label(
                        RichText::new(format!("轮廓 IoU {:.3}", f.silhouette_iou))
                            .strong()
                            .size(11.2)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(format!("前景召回 {:.1}%", f.foreground_recall * 100.0))
                            .size(11.2)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(format!("背景残留 {:.1}%", f.bg_leak_ratio * 100.0))
                            .size(11.2)
                            .color(if f.bg_leak_ratio <= 0.05 { OK_GREEN } else { WARN_AMBER }),
                    );
                    ui.label(
                        RichText::new(format!(
                            "OKLab ΔE {:.1} (P90 {:.1})",
                            f.mean_oklab_delta_e, f.p90_oklab_delta_e
                        ))
                        .size(11.2)
                        .color(TEXT_PRIMARY),
                    );
                });
                ui.label(
                    RichText::new(&f.recommended_action)
                        .size(10.8)
                        .color(TEXT_PRIMARY.gamma_multiply(0.88)),
                );
            });
    } else {
        Frame::NONE
            .fill(WELL_BG)
            .stroke(Stroke::new(1.0, CARD_BORDER))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width(width - 20.0);
                ui.label(
                    RichText::new(
                        "完成矢量化或同时载入原图 + SVG 后，这里将自动计算 Silhouette IoU、OKLab ΔE 色差与背景残留，给出 PASS / 重生图 / 回退 PNG 决策。",
                    )
                    .size(11.0)
                    .color(TEXT_MUTED),
                );
            });
    }
}

fn draw_mini_kpi(ui: &mut Ui, label: &str, value: &str, val_color: Color32) {
    Frame::NONE
        .fill(WELL_BG)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new(label).size(10.5).color(TEXT_MUTED));
                ui.label(RichText::new(value).size(10.8).strong().color(val_color));
            });
        });
}

fn draw_theme_align_button(ui: &mut Ui, label: &str, swatch: Color32, enabled: bool) -> bool {
    let mut clicked = false;
    ui.add_enabled_ui(enabled, |ui| {
        let resp = Frame::NONE
            .fill(WELL_BG)
            .stroke(Stroke::new(1.0, swatch.gamma_multiply(0.75)))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (sw_rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(sw_rect, CornerRadius::same(3), swatch);
                    ui.painter().rect_stroke(
                        sw_rect,
                        CornerRadius::same(3),
                        Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.5)),
                        StrokeKind::Inside,
                    );
                    ui.label(RichText::new(label).size(11.2).strong().color(TEXT_PRIMARY));
                });
            })
            .response
            .interact(Sense::click());
        if resp.clicked() {
            clicked = true;
        }
    });
    clicked
}

fn draw_footer(
    ui: &mut Ui,
    st: &mut SvgWorkshopState,
    modal_w: f32,
    selected_summary: &str,
) -> SvgWorkshopCommand {
    let mut cmd = SvgWorkshopCommand::None;
    Frame::NONE
        .fill(HEADER_BG)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(CornerRadius {
            nw: 0,
            ne: 0,
            sw: 10,
            se: 10,
        })
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width(modal_w - 28.0);
            ui.set_max_width(modal_w - 28.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                ui.label(RichText::new("键名").size(11.0).color(TEXT_MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut st.stamp_name)
                        .desired_width(96.0),
                );

                ui.label(RichText::new("目标").size(11.0).color(TEXT_MUTED));
                for t in WorkshopInjectTarget::ALL {
                    let active = st.inject_target == t;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(t.label_zh())
                                    .size(11.0)
                                    .color(if active { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if active { ACCENT_BLUE } else { WELL_BG })
                            .corner_radius(CornerRadius::same(4)),
                        )
                        .on_hover_text(format!("当前画布选中：{selected_summary}"))
                        .clicked()
                    {
                        st.inject_target = t;
                    }
                }

                ui.spacing_mut().slider_width = 72.0;
                ui.add(
                    egui::Slider::new(&mut st.inject_scale, 0.5..=1.8)
                        .prefix("缩放 ")
                        .suffix("×")
                        .fixed_decimals(2),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if ui
                        .add_enabled(
                            st.has_svg(),
                            egui::Button::new(
                                RichText::new("✓ 注入 CraftSVG")
                                    .strong()
                                    .size(11.8)
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_TEAL)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(124.0, 28.0)),
                        )
                        .clicked()
                    {
                        cmd = SvgWorkshopCommand::ApplyCraftSvg;
                    }

                    let prefer_fallback = matches!(
                        st.fidelity_report.as_ref().map(|f| f.verdict),
                        Some(SvgFidelityVerdict::FallbackPng)
                    );
                    if ui
                        .add_enabled(
                            st.has_source(),
                            egui::Button::new(
                                RichText::new("W3C 回退 PNG")
                                    .strong()
                                    .size(11.2)
                                    .color(if prefer_fallback { Color32::WHITE } else { WARN_AMBER }),
                            )
                            .fill(if prefer_fallback {
                                Color32::from_rgb(0xA6, 0x45, 0x26)
                            } else {
                                Color32::from_rgb(0x36, 0x2C, 0x22)
                            })
                            .stroke(Stroke::new(1.0, WARN_AMBER.gamma_multiply(0.55)))
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(106.0, 28.0)),
                        )
                        .on_hover_text("当复杂手绘不适合纯矢量时，执行纯 Rust 外缘白底漫水 + W3C 去白边透明化后直接注入 UI")
                        .clicked()
                    {
                        cmd = SvgWorkshopCommand::ApplyW3cFallbackPng;
                    }

                    if ui
                        .add_enabled(
                            st.has_svg(),
                            egui::Button::new(RichText::new("保存 .svg").size(11.2))
                                .min_size(vec2(68.0, 28.0)),
                        )
                        .clicked()
                    {
                        cmd = SvgWorkshopCommand::SaveSvgToDisk;
                    }
                });
            });
        });
    cmd
}

fn upload_frame_texture(
    ctx: &egui::Context,
    slot: &mut Option<TextureHandle>,
    name: &str,
    frame: &WorkshopRgbaFrame,
) {
    let size = [frame.width as usize, frame.height as usize];
    let img = ColorImage::from_rgba_unmultiplied(size, &frame.rgba);
    if let Some(tex) = slot.as_mut() {
        tex.set(img, TextureOptions::LINEAR);
    } else {
        *slot = Some(ctx.load_texture(name, img, TextureOptions::LINEAR));
    }
}

pub fn derive_stamp_key(raw: &str) -> String {
    let stem = Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(raw);
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "vector_asset".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use craft_ui_composer::{
        Color, SvgFidelityVerdict, SvgTraceMode, UINode, WorkshopRgbaFrame, chibi_cartoon_pop,
        compile_ui, compose_screen, render_svg_to_rgba, ScreenArchetype,
    };

    use super::{
        SvgWorkshopState, WorkshopAssetPayload, WorkshopInjectTarget, derive_stamp_key,
        inject_workshop_asset_into_ui,
    };

    #[test]
    fn workshop_purify_oklch_align_and_inject_compiles_end_to_end() -> Result<(), String> {
        let ctx = egui::Context::default();
        let mut style = chibi_cartoon_pop();
        let mut spec = compose_screen(ScreenArchetype::Inventory, &style, 0);

        let raw_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <g id="background"><rect x="0" y="0" width="1024" height="1024" fill="#ffffff"/></g>
  <g id="gem">
    <circle cx="512" cy="512" r="360" fill="#ff5e4d" stroke="#3c2218" stroke-width="28"/>
    <circle cx="420" cy="410" r="64" fill="#ffffff"/>
  </g>
</svg>"##;

        let src_img = render_svg_to_rgba(raw_svg, 256, 256).map_err(|e| e.to_string())?;
        let src_frame = WorkshopRgbaFrame {
            width: src_img.width(),
            height: src_img.height(),
            rgba: src_img.as_raw().clone(),
        };

        let mut ws = SvgWorkshopState::default();
        ws.set_source_frame(&ctx, src_frame, "05_ruby_orb.png".to_owned(), None);
        assert_eq!(ws.stamp_name, "05_ruby_orb");

        ws.load_and_purify_svg_sync(
            &ctx,
            raw_svg.to_owned(),
            Some("05_ruby_orb.png"),
            style.palette.surface_elevated,
        )?;
        let fid = ws
            .fidelity_report
            .as_ref()
            .ok_or_else(|| "missing fidelity report".to_owned())?;
        assert_eq!(fid.verdict, SvgFidelityVerdict::Pass);
        assert!(fid.silhouette_iou > 0.90, "expected IoU > 0.90, got {}", fid.silhouette_iou);

        // Apply OKLCH hue shift toward active StyleDNA primary accent
        ws.hue_shift_deg = craft_ui_composer::compute_theme_hue_shift(
            ws.purified_svg().ok_or("missing purified svg")?,
            style.palette.accent_primary,
        );
        ws.recompute_preview_sync(&ctx, style.palette.surface_elevated)?;
        let final_svg = ws
            .display_svg()
            .ok_or("missing display svg")?
            .to_owned();
        assert!(final_svg.contains("#3c2218"), "dark ink outline must remain locked");

        // Inject into first available IconSlot & recompile full UI cleanly
        let msg = inject_workshop_asset_into_ui(
            &mut style,
            &mut spec.root,
            &[0],
            WorkshopInjectTarget::SelectedWidget,
            &ws.stamp_name,
            1.16,
            WorkshopAssetPayload::Svg(&final_svg),
        )?;
        assert!(msg.contains("05_ruby_orb"));
        assert!(style.asset_kit.icon_stamps.contains_key("05_ruby_orb"));

        let outcome = compile_ui(&spec, &style).map_err(|e| e.to_string())?;
        assert!(outcome.composite.width() == spec.canvas_width);

        // Verify W3C fallback PNG injection into HeroCrown also compiles cleanly
        let crop = ws.current_crop_frame().ok_or("missing crop")?;
        let fb_msg = inject_workshop_asset_into_ui(
            &mut style,
            &mut spec.root,
            &[0],
            WorkshopInjectTarget::HeroCrown,
            "fallback_orb",
            1.0,
            WorkshopAssetPayload::Rgba(&crop),
        )?;
        assert!(fb_msg.contains("HeroCrown"));
        assert!(style.asset_kit.hero_crown.is_some());
        let _ = compile_ui(&spec, &style).map_err(|e| e.to_string())?;

        // Verify WidgetSkin Panel injection
        ws.set_mode(SvgTraceMode::WidgetSkin);
        assert_eq!(ws.inject_target, WorkshopInjectTarget::PanelSvgSkin);
        let panel_msg = inject_workshop_asset_into_ui(
            &mut style,
            &mut spec.root,
            &[0],
            WorkshopInjectTarget::PanelSvgSkin,
            "skin_panel",
            1.0,
            WorkshopAssetPayload::Svg(&final_svg),
        )?;
        assert!(panel_msg.contains("皮肤"));
        assert_eq!(derive_stamp_key("My Awesome Icon!.PNG"), "my_awesome_icon");
        let _ = (Color::rgb(0, 0, 0), std::mem::size_of::<UINode>());
        Ok(())
    }
}
