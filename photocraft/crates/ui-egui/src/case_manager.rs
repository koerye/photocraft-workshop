//! Visual Case Library & PBR Texture Library Manager modal shared by Game UI Studio
//! (`游戏UI`) and Material Node Studio (`材质节点`).
//!
//! Features:
//! - Background non-blocking image decoding & high-quality box-filtered thumbnail generation
//!   (via `photocraft_codecs`) so opening 10+ 2K/4K showcase PNGs never hitches the UI thread.
//! - Responsive multi-column thumbnail gallery with category tabs (`游戏 UI` / `材质贴图` / `全部`),
//!   live search, interactive sub-screen / PBR channel thumbnail switching, and high-res Lightbox preview.
//! - Safe single-item and batch deletion with mandatory confirmation dialog, strict canonical
//!   containment checks inside `cases/`, and automatic `index.json` + `README.md` cleanup.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use craft::theme::variant::Tone;
use egui::{
    Align, Color32, ColorImage, CornerRadius, Frame, Id, Key, Layout, Margin, Order, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
    pos2, vec2,
};

use crate::PhotocraftApp;
use crate::studio_project::{
    CaseCategory, CaseEntry, delete_case_entry, open_case, open_folder_in_file_manager,
    path_display_slash, scan_case_library,
};

const MODAL_BG: Color32 = Color32::from_rgb(0x1B, 0x1D, 0x22);
const HEADER_BG: Color32 = Color32::from_rgb(0x23, 0x26, 0x2E);
const CARD_BG: Color32 = Color32::from_rgb(0x25, 0x29, 0x32);
const CARD_BORDER: Color32 = Color32::from_rgb(0x36, 0x3C, 0x4A);
const CARD_HOVER_BORDER: Color32 = Color32::from_rgb(0x4F, 0x94, 0xFF);
const CARD_SELECT_BORDER: Color32 = Color32::from_rgb(0xE0, 0x5A, 0x5A);
const THUMB_BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x1B);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF0, 0xF3, 0xF8);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x93, 0x9D, 0xAE);
const ACCENT_UI: Color32 = Color32::from_rgb(0x27, 0x7A, 0x78);
const ACCENT_PBR: Color32 = Color32::from_rgb(0x96, 0x64, 0x1F);
const ACCENT_PRIMARY: Color32 = Color32::from_rgb(0x2C, 0x73, 0xD2);
const DANGER_BG: Color32 = Color32::from_rgb(0x7A, 0x28, 0x2E);
const DANGER_BRIGHT: Color32 = Color32::from_rgb(0xC9, 0x3B, 0x44);

const CARD_THUMB_MAX_DIM: u32 = 480;
const LIGHTBOX_MAX_DIM: u32 = 1440;
/// Upper bound on cached GPU thumbnails to prevent unbounded VRAM growth across large libraries.
const MAX_THUMB_CACHE_ENTRIES: usize = 96;

/// Active category tab inside the Visual Case Library Manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaseFilterTab {
    #[default]
    GameUi,
    PbrMaterial,
    All,
}

impl CaseFilterTab {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ui" | "game_ui" | "gameui" => Some(Self::GameUi),
            "pbr" | "material" | "pbr_material" | "texture" | "textures" => Some(Self::PbrMaterial),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::GameUi => "game_ui",
            Self::PbrMaterial => "pbr_material",
            Self::All => "all",
        }
    }

    fn matches(self, cat: CaseCategory) -> bool {
        match self {
            Self::GameUi => cat == CaseCategory::GameUi,
            Self::PbrMaterial => cat == CaseCategory::PbrMaterial,
            Self::All => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ThumbCacheKey {
    path: PathBuf,
    max_dim: u32,
}

enum ThumbState {
    Loading,
    Ready(TextureHandle),
    Failed,
}

struct ThumbEntry {
    state: ThumbState,
    last_used: u64,
}

#[derive(Clone, Debug)]
struct LightboxTarget {
    case_id: String,
    screen_id: Option<String>,
    title: String,
    subtitle: String,
    image_path: PathBuf,
    folder_path: PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
struct ThumbRequestMsg {
    generation: u64,
    key: ThumbCacheKey,
    ctx: egui::Context,
}

#[cfg(not(target_arch = "wasm32"))]
struct ThumbLoadedMsg {
    generation: u64,
    key: ThumbCacheKey,
    image: Option<ColorImage>,
}

#[cfg(not(target_arch = "wasm32"))]
struct ThumbWorker {
    tx: Option<std::sync::mpsc::Sender<ThumbRequestMsg>>,
    rx: std::sync::mpsc::Receiver<ThumbLoadedMsg>,
    handle: Option<std::thread::JoinHandle<()>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl ThumbWorker {
    fn spawn() -> Option<Self> {
        let (req_tx, req_rx) = std::sync::mpsc::channel::<ThumbRequestMsg>();
        let (res_tx, res_rx) = std::sync::mpsc::channel::<ThumbLoadedMsg>();
        let builder = std::thread::Builder::new().name("case-thumb-loader".to_owned());
        let handle = builder
            .spawn(move || {
                while let Ok(req) = req_rx.recv() {
                    let img = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        decode_thumbnail_box(&req.key.path, req.key.max_dim)
                    }))
                    .ok()
                    .flatten();
                    let ctx = req.ctx;
                    if res_tx
                        .send(ThumbLoadedMsg {
                            generation: req.generation,
                            key: req.key,
                            image: img,
                        })
                        .is_err()
                    {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .ok()?;
        Some(Self {
            tx: Some(req_tx),
            rx: res_rx,
            handle: Some(handle),
        })
    }

    fn send(&self, msg: ThumbRequestMsg) -> Result<(), std::sync::mpsc::SendError<ThumbRequestMsg>> {
        if let Some(tx) = self.tx.as_ref() {
            tx.send(msg)
        } else {
            Err(std::sync::mpsc::SendError(msg))
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for ThumbWorker {
    fn drop(&mut self) {
        // Close request channel first so the worker loop exits cleanly, then join.
        drop(self.tx.take());
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Persistent state for the shared Visual Case Library & Texture Library Manager modal.
pub struct CaseManagerState {
    pub open: bool,
    pub filter: CaseFilterTab,
    pub search_query: String,
    pub batch_mode: bool,
    selected_ids: HashSet<String>,
    cases_root: Option<PathBuf>,
    cases: Vec<CaseEntry>,
    /// Per-case selected/pinned preview override (e.g. a PBR channel or UI sub-screen).
    pinned_preview: HashMap<String, (String, PathBuf, Option<String>)>,
    /// Pending confirmation dialog entries to delete.
    pending_delete: Vec<CaseEntry>,
    /// Optional crisp full-size Lightbox preview.
    lightbox: Option<LightboxTarget>,
    /// Decoded GPU thumbnail textures keyed by `(path, max_dim)` with LRU eviction (max 96).
    thumbs: HashMap<ThumbCacheKey, ThumbEntry>,
    thumb_access_tick: u64,
    thumb_generation: u64,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<ThumbWorker>,
}

impl Default for CaseManagerState {
    fn default() -> Self {
        Self {
            open: false,
            filter: CaseFilterTab::GameUi,
            search_query: String::new(),
            batch_mode: false,
            selected_ids: HashSet::new(),
            cases_root: None,
            cases: Vec::new(),
            pinned_preview: HashMap::new(),
            pending_delete: Vec::new(),
            lightbox: None,
            thumbs: HashMap::new(),
            thumb_access_tick: 0,
            thumb_generation: 1,
            #[cfg(not(target_arch = "wasm32"))]
            worker: None,
        }
    }
}

impl CaseManagerState {
    /// Open the visual manager filtered to the given category and immediately refresh from disk.
    pub fn open_for(&mut self, filter: CaseFilterTab) {
        self.open = true;
        self.filter = filter;
        self.pending_delete.clear();
        self.close_lightbox();
        self.refresh_from_disk(false);
    }

    /// Close the modal (and any nested confirmation/lightbox overlays), releasing large Lightbox textures.
    pub fn close(&mut self) {
        self.open = false;
        self.pending_delete.clear();
        self.close_lightbox();
    }

    fn close_lightbox(&mut self) {
        self.lightbox = None;
        self.evict_lightbox_thumbs();
    }

    fn evict_lightbox_thumbs(&mut self) {
        self.thumbs.retain(|k, _| k.max_dim < LIGHTBOX_MAX_DIM);
    }

    fn next_access_tick(&mut self) -> u64 {
        self.thumb_access_tick = self.thumb_access_tick.saturating_add(1);
        self.thumb_access_tick
    }

    fn insert_thumb_entry(&mut self, key: ThumbCacheKey, state: ThumbState) {
        let tick = self.next_access_tick();
        self.thumbs.insert(
            key,
            ThumbEntry {
                state,
                last_used: tick,
            },
        );
        self.evict_lru_thumbs_if_needed();
    }

    fn evict_lru_thumbs_if_needed(&mut self) {
        while self.thumbs.len() > MAX_THUMB_CACHE_ENTRIES {
            let victim = self
                .thumbs
                .iter()
                .filter(|(_, e)| !matches!(e.state, ThumbState::Loading))
                .min_by_key(|(_, e)| e.last_used)
                .or_else(|| self.thumbs.iter().min_by_key(|(_, e)| e.last_used))
                .map(|(k, _)| k.clone());
            if let Some(k) = victim {
                self.thumbs.remove(&k);
            } else {
                break;
            }
        }
    }

    /// Re-scan `cases/` from disk, pruning selections for cases that no longer exist.
    pub fn refresh_from_disk(&mut self, clear_thumb_cache: bool) {
        let (root, cases) = scan_case_library(None);
        self.cases_root = root;
        self.cases = cases;
        let existing: HashSet<&str> = self.cases.iter().map(|c| c.id.as_str()).collect();
        self.selected_ids.retain(|id| existing.contains(id.as_str()));
        self.pinned_preview.retain(|id, _| existing.contains(id.as_str()));
        if clear_thumb_cache {
            self.thumb_generation = self.thumb_generation.wrapping_add(1);
            self.thumbs.clear();
        }
    }

    pub fn cases_count(&self) -> usize {
        self.cases.len()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn poll_thumbs(&mut self, ctx: &egui::Context) {
        let mut batch: Vec<ThumbLoadedMsg> = Vec::new();
        {
            let Some(worker) = self.worker.as_ref() else {
                return;
            };
            while let Ok(msg) = worker.rx.try_recv() {
                if msg.generation != self.thumb_generation {
                    // Stale in-flight decode from before a refresh; drop cleanly.
                    continue;
                }
                batch.push(msg);
                if batch.len() >= 6 {
                    ctx.request_repaint();
                    break;
                }
            }
        }
        for msg in batch {
            if let Some(color_img) = msg.image {
                let name = format!(
                    "case_thumb_{}_{}",
                    msg.key.max_dim,
                    msg.key
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                );
                let handle = ctx.load_texture(name, color_img, TextureOptions::LINEAR);
                self.insert_thumb_entry(msg.key, ThumbState::Ready(handle));
            } else {
                self.insert_thumb_entry(msg.key, ThumbState::Failed);
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_thumbs(&mut self, _ctx: &egui::Context) {}

    fn request_or_get_thumb(&mut self, ctx: &egui::Context, path: &Path, max_dim: u32) -> Option<TextureHandle> {
        let key = ThumbCacheKey {
            path: path.to_path_buf(),
            max_dim,
        };
        if self.thumbs.contains_key(&key) {
            let tick = self.next_access_tick();
            if let Some(entry) = self.thumbs.get_mut(&key) {
                entry.last_used = tick;
                return match &entry.state {
                    ThumbState::Ready(tex) => Some(tex.clone()),
                    ThumbState::Loading | ThumbState::Failed => None,
                };
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.worker.is_none() {
                self.worker = ThumbWorker::spawn();
            }
            let generation = self.thumb_generation;
            let sent = if let Some(worker) = self.worker.as_ref() {
                worker
                    .send(ThumbRequestMsg {
                        generation,
                        key: key.clone(),
                        ctx: ctx.clone(),
                    })
                    .is_ok()
            } else {
                false
            };
            if sent {
                self.insert_thumb_entry(key, ThumbState::Loading);
                return None;
            }
            // Drop any dead worker so a future call can respawn, and never leave a stuck Loading entry.
            self.worker = None;
            if let Some(img) = decode_thumbnail_box(path, max_dim) {
                let handle = ctx.load_texture(
                    format!("case_thumb_sync_{max_dim}"),
                    img,
                    TextureOptions::LINEAR,
                );
                self.insert_thumb_entry(key, ThumbState::Ready(handle.clone()));
                return Some(handle);
            }
            self.insert_thumb_entry(key, ThumbState::Failed);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (ctx, key);
        }
        None
    }

    fn evict_case_thumbs(&mut self, entry: &CaseEntry) {
        let dir = &entry.dir;
        self.thumbs.retain(|k, _| !k.path.starts_with(dir));
        if let Some(loose) = entry.loose_file.as_deref() {
            self.thumbs.retain(|k, _| k.path != loose);
        }
    }
}

enum ModalAction {
    None,
    Close,
    Refresh,
    OpenCasesRoot,
    OpenCase {
        case_id: String,
        screen_id: Option<String>,
    },
    OpenFolder(PathBuf),
    ConfirmDelete(Vec<CaseEntry>),
}

/// Render the shared Visual Case Library / Texture Library Manager modal when open.
pub fn show_if_open(app: &mut PhotocraftApp, ctx: &egui::Context) {
    if !app.case_manager.open {
        return;
    }

    app.case_manager.poll_thumbs(ctx);

    // Handle Escape cleanly from innermost overlay outward (confirm -> lightbox -> manager).
    let esc_pressed = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
    if esc_pressed {
        if !app.case_manager.pending_delete.is_empty() {
            app.case_manager.pending_delete.clear();
        } else if app.case_manager.lightbox.is_some() {
            app.case_manager.close_lightbox();
        } else {
            app.case_manager.close();
            return;
        }
    }

    let action = draw_modal_layers(&mut app.case_manager, ctx);
    apply_modal_action(app, ctx, action);
}

fn draw_modal_layers(st: &mut CaseManagerState, ctx: &egui::Context) -> ModalAction {
    let mut action = ModalAction::None;
    let screen_rect = ctx.content_rect();

    // 1. Centered main Visual Case Library Modal (single-layer `egui::Modal` so the dimmed
    //    backdrop and modal panel share one layer and the scrim can never jump above the panel).
    let modal_w = (screen_rect.width() * 0.88)
        .clamp(680.0, 1380.0)
        .min((screen_rect.width() - 24.0).max(320.0));
    let modal_h = (screen_rect.height() * 0.86)
        .clamp(480.0, 880.0)
        .min((screen_rect.height() - 24.0).max(300.0));

    let modal_frame = Frame::new()
        .fill(MODAL_BG)
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x3B, 0x42, 0x52)))
        .corner_radius(CornerRadius::same(10))
        .shadow(egui::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 2,
            color: Color32::from_black_alpha(150),
        });

    let modal_resp = egui::Modal::new(Id::unique("case_manager_window"))
        .backdrop_color(Color32::from_black_alpha(178))
        .frame(modal_frame)
        .show(ctx, |ui| {
            ui.allocate_ui_with_layout(
                vec2(modal_w, modal_h),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    show_manager_body(ui, ctx, st, modal_w, modal_h)
                },
            )
            .inner
        });

    if !matches!(modal_resp.inner, ModalAction::None) {
        action = modal_resp.inner;
    } else if modal_resp.backdrop_response.clicked()
        && st.pending_delete.is_empty()
        && st.lightbox.is_none()
    {
        action = ModalAction::Close;
    }

    // 2. Optional Lightbox high-resolution preview overlay.
    if let Some(lb) = st.lightbox.clone() {
        let lb_act = show_lightbox_overlay(ctx, st, &lb, screen_rect);
        if !matches!(lb_act, ModalAction::None) {
            action = lb_act;
        }
    }

    // 3. Optional Safe Delete Confirmation modal (highest priority).
    if !st.pending_delete.is_empty() {
        let del_act = show_delete_confirm_overlay(ctx, st, screen_rect);
        if !matches!(del_act, ModalAction::None) {
            action = del_act;
        }
    }

    action
}

fn show_manager_body(
    ui: &mut Ui,
    ctx: &egui::Context,
    st: &mut CaseManagerState,
    modal_w: f32,
    modal_h: f32,
) -> ModalAction {
    let mut action = ModalAction::None;

    let ui_count = st
        .cases
        .iter()
        .filter(|c| c.category == CaseCategory::GameUi)
        .count();
    let pbr_count = st
        .cases
        .iter()
        .filter(|c| c.category == CaseCategory::PbrMaterial)
        .count();
    let total_count = st.cases.len();

    let header_title = match st.filter {
        CaseFilterTab::GameUi => "游戏 UI 案例库管理",
        CaseFilterTab::PbrMaterial => "材质贴图库管理",
        CaseFilterTab::All => "全量案例与贴图库管理",
    };

    // Header Bar
    Frame::new()
        .fill(HEADER_BG)
        .corner_radius(CornerRadius {
            nw: 10,
            ne: 10,
            sw: 0,
            se: 0,
        })
        .inner_margin(Margin::symmetric(16, 11))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(modal_w - 32.0, 28.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                ui.label(
                    RichText::new(header_title)
                        .strong()
                        .size(15.5)
                        .color(TEXT_PRIMARY),
                );
                ui.separator();

                // Category Tabs
                let tabs = [
                    (CaseFilterTab::GameUi, format!("游戏 UI ({ui_count})")),
                    (CaseFilterTab::PbrMaterial, format!("材质贴图 ({pbr_count})")),
                    (CaseFilterTab::All, format!("全部 ({total_count})")),
                ];
                for (tab, label) in tabs {
                    let active = st.filter == tab;
                    let fill = if active {
                        match tab {
                            CaseFilterTab::GameUi => ACCENT_UI,
                            CaseFilterTab::PbrMaterial => ACCENT_PBR,
                            CaseFilterTab::All => ACCENT_PRIMARY,
                        }
                    } else {
                        Color32::from_rgb(0x2F, 0x33, 0x3E)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .size(12.0)
                                    .strong()
                                    .color(if active { Color32::WHITE } else { Color32::from_rgb(0xC6, 0xCE, 0xDC) }),
                            )
                            .fill(fill)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(0.0, 26.0)),
                        )
                        .clicked()
                    {
                        st.filter = tab;
                    }
                }

                // Right-aligned search & toolbar actions
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if ui
                        .add(
                            egui::Button::new(RichText::new("关闭").size(12.0).color(TEXT_PRIMARY))
                                .fill(Color32::from_rgb(0x3A, 0x3E, 0x4A))
                                .corner_radius(CornerRadius::same(5))
                                .min_size(vec2(52.0, 26.0)),
                        )
                        .clicked()
                    {
                        action = ModalAction::Close;
                    }

                    let batch_fill = if st.batch_mode {
                        DANGER_BG
                    } else {
                        Color32::from_rgb(0x33, 0x38, 0x44)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if st.batch_mode { "退出批量" } else { "批量管理" })
                                    .size(12.0)
                                    .color(if st.batch_mode { Color32::WHITE } else { TEXT_PRIMARY }),
                            )
                            .fill(batch_fill)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(0.0, 26.0)),
                        )
                        .clicked()
                    {
                        st.batch_mode = !st.batch_mode;
                        if !st.batch_mode {
                            st.selected_ids.clear();
                        }
                    }

                    if ui
                        .add(
                            egui::Button::new(RichText::new("打开目录").size(12.0).color(TEXT_PRIMARY))
                                .fill(Color32::from_rgb(0x33, 0x38, 0x44))
                                .corner_radius(CornerRadius::same(5))
                                .min_size(vec2(0.0, 26.0)),
                        )
                        .on_hover_text("在系统文件管理器中打开 cases/ 案例库目录")
                        .clicked()
                    {
                        action = ModalAction::OpenCasesRoot;
                    }

                    if ui
                        .add(
                            egui::Button::new(RichText::new("刷新").size(12.0).color(TEXT_PRIMARY))
                                .fill(Color32::from_rgb(0x33, 0x38, 0x44))
                                .corner_radius(CornerRadius::same(5))
                                .min_size(vec2(0.0, 26.0)),
                        )
                        .on_hover_text("重新扫描 cases/ 并刷新缩略图缓存")
                        .clicked()
                    {
                        action = ModalAction::Refresh;
                    }

                    if !st.search_query.is_empty()
                        && ui
                            .add(
                                egui::Button::new(RichText::new("×").size(12.0).color(TEXT_PRIMARY))
                                    .fill(Color32::from_rgb(0x3B, 0x40, 0x4E))
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(vec2(22.0, 24.0)),
                            )
                            .on_hover_text("清空搜索")
                            .clicked()
                    {
                        st.search_query.clear();
                    }

                    ui.add(
                        egui::TextEdit::singleline(&mut st.search_query)
                            .desired_width(190.0)
                            .hint_text("搜索案例名 / ID / 界面..."),
                    );
                });
                },
            );
        });

    // Compute filtered cases snapshot
    let query = st.search_query.trim().to_ascii_lowercase();
    let filtered_indices: Vec<usize> = st
        .cases
        .iter()
        .enumerate()
        .filter(|(_, c)| st.filter.matches(c.category))
        .filter(|(_, c)| {
            if query.is_empty() {
                return true;
            }
            c.id.to_ascii_lowercase().contains(&query)
                || c.title.to_ascii_lowercase().contains(&query)
                || c.screens.iter().any(|s| {
                    s.id.to_ascii_lowercase().contains(&query)
                        || s.title.to_ascii_lowercase().contains(&query)
                })
        })
        .map(|(i, _)| i)
        .collect();

    // Optional Batch Action Bar
    if st.batch_mode {
        Frame::new()
            .fill(Color32::from_rgb(0x2B, 0x22, 0x26))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x52, 0x2D, 0x34)))
            .inner_margin(Margin::symmetric(16, 7))
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    vec2(modal_w - 32.0, 26.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let sel_count = st.selected_ids.len();
                    ui.label(
                        RichText::new(format!("批量管理模式 · 已选择 {sel_count} 项"))
                            .strong()
                            .size(12.0)
                            .color(Color32::from_rgb(0xFF, 0xC6, 0xC6)),
                    );

                    if ui.button("全选当前列表").clicked() {
                        for &idx in &filtered_indices {
                            if let Some(c) = st.cases.get(idx) {
                                st.selected_ids.insert(c.id.clone());
                            }
                        }
                    }
                    if ui.button("清空选择").clicked() {
                        st.selected_ids.clear();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let delete_btn = ui.add_enabled(
                            sel_count > 0,
                            egui::Button::new(
                                RichText::new(format!("删除已选 ({sel_count})"))
                                    .strong()
                                    .size(12.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(DANGER_BRIGHT)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(0.0, 24.0)),
                        );
                        if delete_btn.clicked() {
                            let targets: Vec<CaseEntry> = st
                                .cases
                                .iter()
                                .filter(|c| st.selected_ids.contains(&c.id))
                                .cloned()
                                .collect();
                            if !targets.is_empty() {
                                st.pending_delete = targets;
                            }
                        }
                    });
                    },
                );
            });
    }

    // Main Scrollable Thumbnail Card Grid
    let body_h = (modal_h - if st.batch_mode { 126.0 } else { 88.0 }).max(180.0);
    let inner_pad = 16.0;
    let avail_grid_w = (modal_w - inner_pad * 2.0 - 14.0).max(320.0);
    let cols = ((avail_grid_w / 320.0).floor() as usize).clamp(2, 4);
    let gap = 14.0;
    let card_w = ((avail_grid_w - gap * (cols.saturating_sub(1) as f32)) / (cols as f32))
        .floor()
        .max(220.0);

    Frame::new()
        .fill(MODAL_BG)
        .inner_margin(Margin::symmetric(inner_pad as i8, 12))
        .show(ui, |ui| {
            ui.set_min_size(vec2(modal_w - inner_pad * 2.0, body_h));
            ui.set_max_size(vec2(modal_w - inner_pad * 2.0, body_h));

            if filtered_indices.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        let empty_msg = if st.cases.is_empty() {
                            "当前 cases/ 案例库目录中暂无可识别的 UI 或 PBR 材质案例"
                        } else if !query.is_empty() {
                            "未找到匹配搜索关键词的案例"
                        } else {
                            "该分类下暂无案例"
                        };
                        ui.label(RichText::new(empty_msg).size(14.0).color(TEXT_MUTED));
                        ui.add_space(8.0);
                        if !query.is_empty() && ui.button("清空搜索条件").clicked() {
                            st.search_query.clear();
                        }
                    });
                });
            } else {
                // Clone the visible entries once so card rendering can borrow `st` mutably for textures/pins.
                let visible_cases: Vec<CaseEntry> = filtered_indices
                    .iter()
                    .filter_map(|&idx| st.cases.get(idx).cloned())
                    .collect();

                ScrollArea::vertical()
                    .id_salt("case_manager_gallery_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = gap;
                        for row in visible_cases.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for entry in row {
                                    let card_act = draw_case_card(ui, ctx, st, entry, card_w);
                                    if !matches!(card_act, ModalAction::None) {
                                        action = card_act;
                                    }
                                }
                            });
                        }
                        ui.add_space(8.0);
                    });
            }
        });

    // Footer Status Strip
    Frame::new()
        .fill(Color32::from_rgb(0x16, 0x18, 0x1D))
        .corner_radius(CornerRadius {
            nw: 0,
            ne: 0,
            sw: 10,
            se: 10,
        })
        .inner_margin(Margin::symmetric(16, 7))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(modal_w - 32.0, 20.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                let root_txt = st
                    .cases_root
                    .as_deref()
                    .map(path_display_slash)
                    .unwrap_or_else(|| "未检测到 cases/ 目录".to_owned());
                ui.label(
                    RichText::new(format!(
                        "显示 {} / {} 项 · 目录: {}",
                        filtered_indices.len(),
                        total_count,
                        root_txt
                    ))
                    .size(11.0)
                    .color(TEXT_MUTED),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("点击缩略图直接打开 · 悬停子界面/贴图通道可切换预览 · Esc 关闭")
                            .size(11.0)
                            .color(Color32::from_rgb(0x7B, 0x85, 0x97)),
                    );
                });
                },
            );
        });

    action
}

fn draw_case_card(
    ui: &mut Ui,
    ctx: &egui::Context,
    st: &mut CaseManagerState,
    entry: &CaseEntry,
    card_w: f32,
) -> ModalAction {
    let mut action = ModalAction::None;
    let is_selected = st.selected_ids.contains(&entry.id);

    // Resolve which preview image is currently active for this card (pinned screen/channel or default).
    let (active_preview_label, active_preview_path, active_screen_id) =
        if let Some((lbl, path, sid)) = st.pinned_preview.get(&entry.id) {
            (Some(lbl.clone()), Some(path.clone()), sid.clone())
        } else {
            (None, entry.preview_path.clone(), None)
        };

    let border_col = if is_selected {
        CARD_SELECT_BORDER
    } else {
        CARD_BORDER
    };

    let frame_resp = Frame::new()
        .fill(CARD_BG)
        .stroke(Stroke::new(if is_selected { 2.0 } else { 1.0 }, border_col))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
            ui.set_min_width(card_w);
            ui.set_max_width(card_w);
            ui.spacing_mut().item_spacing.y = 0.0;

            // 1. Thumbnail Banner (16:9 aspect)
            let thumb_h = (card_w * 0.5625).round().clamp(132.0, 210.0);
            let (thumb_rect, thumb_resp) =
                ui.allocate_exact_size(vec2(card_w, thumb_h), Sense::click());

            let painter = ui.painter();
            painter.rect_filled(
                thumb_rect,
                CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                },
                THUMB_BG,
            );

            if let Some(ref img_path) = active_preview_path {
                if let Some(tex) = st.request_or_get_thumb(ctx, img_path, CARD_THUMB_MAX_DIM) {
                    let tex_size = tex.size_vec2();
                    let fit_rect = aspect_fit_rect(thumb_rect.shrink(4.0), tex_size);
                    painter.image(
                        tex.id(),
                        fit_rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    painter.text(
                        thumb_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "正在加载缩略图...",
                        egui::FontId::proportional(11.5),
                        TEXT_MUTED,
                    );
                }
            } else {
                painter.text(
                    thumb_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "暂无预览缩略图",
                    egui::FontId::proportional(11.5),
                    TEXT_MUTED,
                );
            }

            // Subtle hover border highlight on thumbnail
            if thumb_resp.hovered() {
                painter.rect_stroke(
                    thumb_rect.shrink(1.0),
                    CornerRadius {
                        nw: 8,
                        ne: 8,
                        sw: 0,
                        se: 0,
                    },
                    Stroke::new(2.0, CARD_HOVER_BORDER),
                    StrokeKind::Inside,
                );
            }

            // Top-left floating pills: Category + Short ID
            let (cat_lbl, cat_bg) = match entry.category {
                CaseCategory::GameUi => ("游戏UI", ACCENT_UI),
                CaseCategory::PbrMaterial => ("PBR贴图", ACCENT_PBR),
            };
            let short_id = short_case_number(&entry.id);
            let pill_y = thumb_rect.min.y + 8.0;
            let next_x = draw_overlay_pill(
                painter,
                pos2(thumb_rect.min.x + 8.0, pill_y),
                cat_lbl,
                cat_bg,
                Color32::WHITE,
            );
            draw_overlay_pill(
                painter,
                pos2(next_x + 5.0, pill_y),
                &short_id,
                Color32::from_rgba_unmultiplied(18, 20, 26, 215),
                Color32::from_rgb(0xFB, 0xCF, 0x7A),
            );

            // Top-right floating pill: Summary Badge or Batch Select indicator
            if st.batch_mode {
                let mark = if is_selected { "√ 已选" } else { "+ 选择" };
                let mark_bg = if is_selected {
                    DANGER_BRIGHT
                } else {
                    Color32::from_rgba_unmultiplied(24, 27, 34, 220)
                };
                draw_overlay_pill_right(
                    painter,
                    pos2(thumb_rect.max.x - 8.0, pill_y),
                    mark,
                    mark_bg,
                    Color32::WHITE,
                );
            } else if let Some(ref badge) = entry.summary_badge {
                draw_overlay_pill_right(
                    painter,
                    pos2(thumb_rect.max.x - 8.0, pill_y),
                    badge,
                    Color32::from_rgba_unmultiplied(18, 20, 26, 210),
                    Color32::from_rgb(0xD8, 0xE2, 0xF0),
                );
            }

            // Bottom-left active preview indicator when switched to a sub-screen or channel
            if let Some(ref active_lbl) = active_preview_label {
                draw_overlay_pill(
                    painter,
                    pos2(thumb_rect.min.x + 8.0, thumb_rect.max.y - 24.0),
                    &format!("预览: {active_lbl}"),
                    Color32::from_rgba_unmultiplied(20, 24, 32, 220),
                    Color32::from_rgb(0x9C, 0xD2, 0xFF),
                );
            }

            if thumb_resp.clicked() {
                if st.batch_mode {
                    if is_selected {
                        st.selected_ids.remove(&entry.id);
                    } else {
                        st.selected_ids.insert(entry.id.clone());
                    }
                } else {
                    action = ModalAction::OpenCase {
                        case_id: entry.id.clone(),
                        screen_id: active_screen_id.clone(),
                    };
                }
            }

            // 2. Card Metadata + Sub-screen / Channel Switcher + Action Footer
            Frame::new()
                .inner_margin(Margin::symmetric(10, 9))
                .show(ui, |ui| {
                    let inner_w = (card_w - 20.0).max(160.0);
                    ui.vertical(|ui| {
                    ui.set_min_width(inner_w);
                    ui.set_max_width(inner_w);
                    ui.spacing_mut().item_spacing.y = 6.0;

                    // Title (clean 1-line truncated + full tooltip)
                    let display_title = truncate_chars(&entry.title, 28);
                    ui.add(
                        egui::Label::new(
                            RichText::new(display_title)
                                .strong()
                                .size(12.5)
                                .color(TEXT_PRIMARY),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&entry.title);

                    // Folder ID & creation date
                    let meta_line = match &entry.created_at {
                        Some(dt) => format!("{} · {dt}", entry.id),
                        None => entry.id.clone(),
                    };
                    ui.add(
                        egui::Label::new(RichText::new(meta_line).size(10.5).color(TEXT_MUTED))
                            .truncate(),
                    );

                    // Interactive sub-screen pills (Game UI) or PBR channel pills (PBR Material)
                    ui.allocate_ui_with_layout(
                        vec2(inner_w, 46.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                    if entry.category == CaseCategory::GameUi && !entry.screens.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                            if entry.preview_path.is_some() {
                                let is_cur = active_preview_label.is_none();
                                let btn = chip_button(ui, "总览", is_cur);
                                if btn.hovered() || btn.clicked() {
                                    st.pinned_preview.remove(&entry.id);
                                }
                            }
                            for scr in entry.screens.iter().take(5) {
                                let chip_lbl = short_screen_chip(&scr.title, &scr.id);
                                let is_cur = active_screen_id.as_deref() == Some(scr.id.as_str());
                                let resp = chip_button(ui, &chip_lbl, is_cur)
                                    .on_hover_text(format!("{}（悬停预览，点击直接打开）", scr.title));
                                if resp.hovered()
                                    && let Some(ref sp) = scr.preview_path
                                {
                                    st.pinned_preview.insert(
                                        entry.id.clone(),
                                        (chip_lbl.clone(), sp.clone(), Some(scr.id.clone())),
                                    );
                                }
                                if resp.clicked() {
                                    action = ModalAction::OpenCase {
                                        case_id: entry.id.clone(),
                                        screen_id: Some(scr.id.clone()),
                                    };
                                }
                            }
                            if entry.screens.len() > 5 {
                                ui.label(
                                    RichText::new(format!("+{}", entry.screens.len() - 5))
                                        .size(10.0)
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                    } else if entry.category == CaseCategory::PbrMaterial && !entry.extra_previews.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                            for (idx, (ch_lbl, ch_path)) in entry.extra_previews.iter().take(5).enumerate() {
                                let is_cur = match &active_preview_label {
                                    Some(l) => l == ch_lbl,
                                    None => idx == 0,
                                };
                                let resp = chip_button(ui, ch_lbl, is_cur)
                                    .on_hover_text(format!("预览 {ch_lbl} 贴图通道"));
                                if resp.hovered() || resp.clicked() {
                                    st.pinned_preview.insert(
                                        entry.id.clone(),
                                        (ch_lbl.clone(), ch_path.clone(), None),
                                    );
                                }
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new("单工程直接打开")
                                .size(10.5)
                                .color(Color32::from_rgb(0x70, 0x7A, 0x8C)),
                        );
                    }
                        },
                    );

                    ui.add_space(2.0);

                    // Footer action buttons: Open | Zoom | Folder | Delete
                    ui.allocate_ui_with_layout(
                        vec2(inner_w, 26.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let open_lbl = match entry.category {
                            CaseCategory::GameUi => "打开 UI",
                            CaseCategory::PbrMaterial => "打开材质图",
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(open_lbl).strong().size(11.5).color(Color32::WHITE),
                                )
                                .fill(ACCENT_PRIMARY)
                                .corner_radius(CornerRadius::same(4))
                                .min_size(vec2(72.0, 24.0)),
                            )
                            .clicked()
                        {
                            action = ModalAction::OpenCase {
                                case_id: entry.id.clone(),
                                screen_id: active_screen_id.clone(),
                            };
                        }

                        if let Some(ref img_path) = active_preview_path
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("放大").size(11.5).color(TEXT_PRIMARY),
                                    )
                                    .fill(Color32::from_rgb(0x35, 0x3A, 0x46))
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(vec2(44.0, 24.0)),
                                )
                                .on_hover_text("大图查看高清预览")
                                .clicked()
                            {
                                st.lightbox = Some(LightboxTarget {
                                    case_id: entry.id.clone(),
                                    screen_id: active_screen_id.clone(),
                                    title: entry.title.clone(),
                                    subtitle: active_preview_label
                                        .clone()
                                        .unwrap_or_else(|| entry.id.clone()),
                                    image_path: img_path.clone(),
                                    folder_path: entry.dir.clone(),
                                });
                            }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("目录").size(11.5).color(TEXT_PRIMARY),
                                )
                                .fill(Color32::from_rgb(0x35, 0x3A, 0x46))
                                .corner_radius(CornerRadius::same(4))
                                .min_size(vec2(44.0, 24.0)),
                            )
                            .on_hover_text("在文件管理器中打开此案例目录")
                            .clicked()
                        {
                            action = ModalAction::OpenFolder(entry.dir.clone());
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("删除")
                                            .size(11.5)
                                            .color(Color32::from_rgb(0xFF, 0xB8, 0xBC)),
                                    )
                                    .fill(Color32::from_rgb(0x4F, 0x26, 0x2B))
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(vec2(46.0, 24.0)),
                                )
                                .on_hover_text("删除此案例（会弹出二次确认窗口）")
                                .clicked()
                            {
                                st.pending_delete = vec![entry.clone()];
                            }
                        });
                        },
                    );
                    });
                });
            });
        });

    let _ = frame_resp;
    action
}

fn show_lightbox_overlay(
    ctx: &egui::Context,
    st: &mut CaseManagerState,
    lb: &LightboxTarget,
    screen_rect: Rect,
) -> ModalAction {
    let mut action = ModalAction::None;
    let mut close_lightbox = false;

    let box_w = (screen_rect.width() * 0.84)
        .clamp(560.0, 1280.0)
        .min((screen_rect.width() - 24.0).max(320.0));
    let box_h = (screen_rect.height() * 0.84)
        .clamp(420.0, 820.0)
        .min((screen_rect.height() - 24.0).max(280.0));

    let lb_id = Id::unique("case_manager_lightbox_panel");
    let lb_frame = Frame::new()
        .fill(Color32::from_rgb(0x16, 0x18, 0x1E))
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x4B, 0x55, 0x69)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14));

    let modal_resp = egui::Modal::new(lb_id)
        .area(egui::Modal::default_area(lb_id).order(Order::Tooltip))
        .backdrop_color(Color32::from_black_alpha(205))
        .frame(lb_frame)
        .show(ctx, |ui| {
            ui.set_min_size(vec2(box_w - 28.0, box_h - 28.0));
            ui.set_max_size(vec2(box_w - 28.0, box_h - 28.0));

            ui.allocate_ui_with_layout(
                vec2(box_w - 28.0, 28.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(format!("{} · {}", lb.title, lb.subtitle))
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("关闭预览 (Esc)").clicked() {
                            close_lightbox = true;
                        }
                        if ui.button("打开目录").clicked() {
                            action = ModalAction::OpenFolder(lb.folder_path.clone());
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("直接打开案例")
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(ACCENT_PRIMARY),
                            )
                            .clicked()
                        {
                            action = ModalAction::OpenCase {
                                case_id: lb.case_id.clone(),
                                screen_id: lb.screen_id.clone(),
                            };
                            close_lightbox = true;
                        }
                    });
                },
            );

            ui.add_space(8.0);
            let img_area_size = vec2(box_w - 28.0, (box_h - 92.0).max(200.0));
            let (rect, _) = ui.allocate_exact_size(img_area_size, Sense::hover());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(6),
                Color32::from_rgb(0x0E, 0x10, 0x14),
            );

            if let Some(tex) = st.request_or_get_thumb(ctx, &lb.image_path, LIGHTBOX_MAX_DIM) {
                let fit = aspect_fit_rect(rect.shrink(6.0), tex.size_vec2());
                ui.painter().image(
                    tex.id(),
                    fit,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "正在解码高清预览图...",
                    egui::FontId::proportional(13.0),
                    TEXT_MUTED,
                );
            }

            ui.add_space(6.0);
            ui.label(
                RichText::new(path_display_slash(&lb.image_path))
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        });

    if modal_resp.backdrop_response.clicked() {
        close_lightbox = true;
    }

    if close_lightbox {
        st.close_lightbox();
    }
    action
}

fn show_delete_confirm_overlay(
    ctx: &egui::Context,
    st: &mut CaseManagerState,
    screen_rect: Rect,
) -> ModalAction {
    let mut action = ModalAction::None;
    let mut cancel = false;
    let pending = st.pending_delete.clone();

    let dlg_w = 520.0_f32.min((screen_rect.width() - 32.0).max(320.0));
    let dlg_id = Id::unique("case_manager_delete_dialog");
    let dlg_frame = Frame::new()
        .fill(Color32::from_rgb(0x21, 0x23, 0x2B))
        .stroke(Stroke::new(1.5, DANGER_BRIGHT))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(18));

    egui::Modal::new(dlg_id)
        .area(egui::Modal::default_area(dlg_id).order(Order::Tooltip))
        .backdrop_color(Color32::from_black_alpha(190))
        .frame(dlg_frame)
        .show(ctx, |ui| {
            ui.set_width(dlg_w - 36.0);
            ui.spacing_mut().item_spacing.y = 10.0;

            let headline = if pending.len() == 1 {
                "确认永久删除此案例？".to_owned()
            } else {
                format!("确认批量永久删除 {} 个案例？", pending.len())
            };
            ui.label(
                RichText::new(headline)
                    .strong()
                    .size(16.0)
                    .color(Color32::from_rgb(0xFF, 0x9E, 0xA4)),
            );

            ui.label(
                RichText::new(
                    "以下案例文件夹/工程文件将从本地磁盘永久移除，并自动清理 cases/index.json 与 cases/README.md 中的登记记录（不可撤销）：",
                )
                .size(12.0)
                .color(TEXT_PRIMARY),
            );

            Frame::new()
                .fill(Color32::from_rgb(0x16, 0x18, 0x1E))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("case_manager_delete_list")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for item in &pending {
                                let kind_tag = match item.category {
                                    CaseCategory::GameUi => "[游戏UI]",
                                    CaseCategory::PbrMaterial => "[PBR贴图]",
                                };
                                ui.label(
                                    RichText::new(format!("{kind_tag} {} — {}", item.id, item.title))
                                        .strong()
                                        .size(12.0)
                                        .color(TEXT_PRIMARY),
                                );
                                let target_path = item
                                    .loose_file
                                    .as_deref()
                                    .unwrap_or(item.dir.as_path());
                                ui.label(
                                    RichText::new(path_display_slash(target_path))
                                        .size(10.5)
                                        .color(TEXT_MUTED),
                                );
                                ui.add_space(4.0);
                            }
                        });
                });

            ui.allocate_ui_with_layout(
                vec2(dlg_w - 36.0, 30.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("确认永久删除")
                                    .strong()
                                    .size(12.5)
                                    .color(Color32::WHITE),
                            )
                            .fill(DANGER_BRIGHT)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(108.0, 28.0)),
                        )
                        .clicked()
                    {
                        action = ModalAction::ConfirmDelete(pending.clone());
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("取消").size(12.5).color(TEXT_PRIMARY),
                            )
                            .fill(Color32::from_rgb(0x36, 0x3B, 0x47))
                            .corner_radius(CornerRadius::same(5))
                            .min_size(vec2(72.0, 28.0)),
                        )
                        .clicked()
                    {
                        cancel = true;
                    }
                },
            );
        });

    if cancel {
        st.pending_delete.clear();
    }
    action
}

fn apply_modal_action(app: &mut PhotocraftApp, ctx: &egui::Context, action: ModalAction) {
    match action {
        ModalAction::None => {}
        ModalAction::Close => {
            app.case_manager.close();
        }
        ModalAction::Refresh => {
            app.case_manager.refresh_from_disk(true);
            app.ui_studio.refresh_case_library();
            app.material_studio.refresh_case_library();
            let count = app.case_manager.cases_count();
            post_manager_toast(
                app,
                "已刷新案例与贴图库",
                &format!("共扫描到 {count} 个案例"),
                Tone::Neutral,
            );
        }
        ModalAction::OpenCasesRoot => {
            if let Some(root) = app.case_manager.cases_root.clone() {
                if let Err(err) = open_folder_in_file_manager(&root) {
                    post_manager_toast(app, "打开案例库目录失败", &err, Tone::Bad);
                }
            } else {
                post_manager_toast(app, "未找到案例库目录", "请确认工作区存在 cases/ 文件夹", Tone::Bad);
            }
        }
        ModalAction::OpenFolder(dir) => {
            if let Err(err) = open_folder_in_file_manager(&dir) {
                post_manager_toast(app, "打开目录失败", &err, Tone::Bad);
            }
        }
        ModalAction::OpenCase { case_id, screen_id } => {
            let entry_opt = app
                .case_manager
                .cases
                .iter()
                .find(|c| c.id == case_id)
                .cloned();
            if let Some(entry) = entry_opt {
                match open_case(app, Some(ctx), &entry, screen_id.as_deref()) {
                    Ok(_) => {
                        app.case_manager.close();
                    }
                    Err(err) => {
                        post_manager_toast(app, "载入案例失败", &err, Tone::Bad);
                    }
                }
            } else {
                post_manager_toast(app, "载入案例失败", &format!("未找到案例 `{case_id}`"), Tone::Bad);
            }
        }
        ModalAction::ConfirmDelete(entries) => {
            app.case_manager.pending_delete.clear();
            let Some(root) = app.case_manager.cases_root.clone() else {
                post_manager_toast(app, "删除失败", "无法定位 cases/ 根目录", Tone::Bad);
                return;
            };
            let mut deleted_count = 0usize;
            let mut errors: Vec<String> = Vec::new();
            for entry in entries {
                match delete_case_entry(&root, &entry) {
                    Ok(()) => {
                        app.case_manager.evict_case_thumbs(&entry);
                        app.case_manager.selected_ids.remove(&entry.id);
                        app.case_manager.pinned_preview.remove(&entry.id);
                        deleted_count += 1;
                    }
                    Err(err) => {
                        errors.push(format!("{}: {err}", entry.id));
                    }
                }
            }
            app.case_manager.refresh_from_disk(false);
            app.ui_studio.refresh_case_library();
            app.material_studio.refresh_case_library();
            if errors.is_empty() {
                post_manager_toast(
                    app,
                    "已删除案例",
                    &format!("成功永久删除 {deleted_count} 个案例并已同步更新索引"),
                    Tone::Neutral,
                );
            } else {
                post_manager_toast(
                    app,
                    &format!("删除完成（成功 {deleted_count}，失败 {}）", errors.len()),
                    &errors.join("；"),
                    Tone::Bad,
                );
            }
            ctx.request_repaint();
        }
    }
}

fn post_manager_toast(app: &mut PhotocraftApp, title: &str, detail: &str, tone: Tone) {
    app.ui.status = format!("{title} — {detail}");
    app.ui.status_error = matches!(tone, Tone::Bad);
    crate::notices::post(app, title.to_owned(), vec![detail.to_owned()], tone, None);
}

fn chip_button(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active {
        Color32::from_rgb(0x2D, 0x57, 0x8F)
    } else {
        Color32::from_rgb(0x2E, 0x33, 0x3E)
    };
    let text_col = if active {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xBC, 0xC6, 0xD6)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(10.5).color(text_col))
            .wrap_mode(egui::TextWrapMode::Extend)
            .fill(fill)
            .corner_radius(CornerRadius::same(4))
            .min_size(vec2(0.0, 20.0)),
    )
}

fn draw_overlay_pill(
    painter: &egui::Painter,
    min: egui::Pos2,
    text: &str,
    bg: Color32,
    fg: Color32,
) -> f32 {
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(10.5), fg);
    let pad_x = 6.0;
    let pad_y = 2.5;
    let size = vec2(galley.size().x + pad_x * 2.0, galley.size().y + pad_y * 2.0);
    let rect = Rect::from_min_size(min, size);
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.galley(pos2(rect.min.x + pad_x, rect.min.y + pad_y), galley, fg);
    rect.max.x
}

fn draw_overlay_pill_right(
    painter: &egui::Painter,
    top_right: egui::Pos2,
    text: &str,
    bg: Color32,
    fg: Color32,
) {
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(10.5), fg);
    let pad_x = 6.0;
    let pad_y = 2.5;
    let size = vec2(galley.size().x + pad_x * 2.0, galley.size().y + pad_y * 2.0);
    let rect = Rect::from_min_size(pos2(top_right.x - size.x, top_right.y), size);
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.galley(pos2(rect.min.x + pad_x, rect.min.y + pad_y), galley, fg);
}

fn aspect_fit_rect(bounds: Rect, img_size: Vec2) -> Rect {
    if img_size.x <= 0.0 || img_size.y <= 0.0 || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return bounds;
    }
    let scale = (bounds.width() / img_size.x).min(bounds.height() / img_size.y);
    let size = img_size * scale;
    Rect::from_center_size(bounds.center(), size)
}

fn short_case_number(id: &str) -> String {
    let prefix: String = id.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !prefix.is_empty() {
        format!("#{prefix}")
    } else {
        truncate_chars(id, 10)
    }
}

fn short_screen_chip(title: &str, id: &str) -> String {
    let before_paren = title
        .split(['(', '（'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(id);
    let mut parts = before_paren
        .split('·')
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let combined = match (parts.next(), parts.next()) {
        (Some(first), Some(second)) if first.chars().all(|c| c.is_ascii_digit()) => {
            format!("{first} {second}")
        }
        (Some(first), _) => first.to_owned(),
        _ => id.to_owned(),
    };
    truncate_chars(&combined, 10)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_owned()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Decode a PNG/JPG/WebP file and downscale with crisp area-box averaging so thumbnails of 2K/4K
/// UI showcases and PBR sheets stay sharp and anti-aliased.
#[cfg(not(target_arch = "wasm32"))]
fn decode_thumbnail_box(path: &Path, max_dim: u32) -> Option<ColorImage> {
    const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let decode_opts = photocraft_codecs::DecodeOptions {
        limits: photocraft_codecs::Limits {
            max_width: 8192,
            max_height: 8192,
            max_pixels: 8192 * 8192,
            max_alloc: 8192 * 8192 * 4,
        },
        ..Default::default()
    };
    let decoded = photocraft_codecs::decode_with(&bytes, &decode_opts).ok()?;
    let (w, h) = decoded.dimensions();
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return None;
    }
    let rgba = decoded.convert(
        photocraft_codecs::ChannelLayout::Rgba,
        photocraft_codecs::SampleType::U8,
    );
    downsample_rgba_box(w, h, rgba.data(), max_dim)
}

#[cfg(not(target_arch = "wasm32"))]
fn downsample_rgba_box(w: u32, h: u32, src: &[u8], max_dim: u32) -> Option<ColorImage> {
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if w == 0 || h == 0 || src.len() != expected || max_dim == 0 {
        return None;
    }
    let (tw, th) = if w > max_dim || h > max_dim {
        let scale = (max_dim as f32) / (w.max(h) as f32);
        (
            ((w as f32) * scale).round().max(1.0) as u32,
            ((h as f32) * scale).round().max(1.0) as u32,
        )
    } else {
        (w, h)
    };
    if tw == w && th == h {
        return Some(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], src));
    }

    let mut out = vec![0u8; (tw as usize) * (th as usize) * 4];
    let x_ratio = (w as f32) / (tw as f32);
    let y_ratio = (h as f32) / (th as f32);
    let wu = w as usize;
    let hu = h as usize;
    let twu = tw as usize;
    let thu = th as usize;

    for ty in 0..thu {
        let sy0 = ((ty as f32) * y_ratio).floor() as usize;
        let sy1 = (((ty + 1) as f32) * y_ratio).ceil().max((sy0 + 1) as f32) as usize;
        let sy1 = sy1.min(hu);
        for tx in 0..twu {
            let sx0 = ((tx as f32) * x_ratio).floor() as usize;
            let sx1 = (((tx + 1) as f32) * x_ratio).ceil().max((sx0 + 1) as f32) as usize;
            let sx1 = sx1.min(wu);

            let mut sr: u64 = 0;
            let mut sg: u64 = 0;
            let mut sb: u64 = 0;
            let mut sa: u64 = 0;
            let mut count: u64 = 0;

            for sy in sy0..sy1 {
                let row_off = sy * wu * 4;
                for sx in sx0..sx1 {
                    let i = row_off + sx * 4;
                    if let Some(px) = src.get(i..i + 4) {
                        sr += px[0] as u64;
                        sg += px[1] as u64;
                        sb += px[2] as u64;
                        sa += px[3] as u64;
                        count += 1;
                    }
                }
            }
            if let Some(denom) = std::num::NonZeroU64::new(count) {
                let half = denom.get() / 2;
                let dst_i = (ty * twu + tx) * 4;
                if let Some(dst) = out.get_mut(dst_i..dst_i + 4) {
                    dst[0] = ((sr + half) / denom) as u8;
                    dst[1] = ((sg + half) / denom) as u8;
                    dst[2] = ((sb + half) / denom) as u8;
                    dst[3] = ((sa + half) / denom) as u8;
                }
            }
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([twu, thu], &out))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        CARD_THUMB_MAX_DIM, CaseFilterTab, CaseManagerState, LIGHTBOX_MAX_DIM,
        MAX_THUMB_CACHE_ENTRIES, ThumbCacheKey, ThumbState, downsample_rgba_box,
        short_case_number, short_screen_chip,
    };

    #[test]
    fn box_downsampler_preserves_color_and_bounds() {
        // 4x2 solid crimson image -> downsampled to max_dim 2 -> 2x1 identical crimson.
        let mut src = Vec::with_capacity(4 * 2 * 4);
        for _ in 0..8 {
            src.extend_from_slice(&[200, 60, 80, 255]);
        }
        let img = downsample_rgba_box(4, 2, &src, 2);
        assert!(img.is_some());
        if let Some(cimg) = img {
            assert_eq!(cimg.size, [2, 1]);
            assert_eq!(cimg.pixels[0].to_array(), [200, 60, 80, 255]);
        }
    }

    #[test]
    fn filter_tab_matching_and_short_labels() {
        assert_eq!(CaseFilterTab::from_str_loose("game_ui"), Some(CaseFilterTab::GameUi));
        assert_eq!(CaseFilterTab::from_str_loose("pbr"), Some(CaseFilterTab::PbrMaterial));
        assert_eq!(CaseFilterTab::from_str_loose("all"), Some(CaseFilterTab::All));
        assert_eq!(short_case_number("009_peach_island_storybook_ui"), "#009");
        assert_eq!(
            short_screen_chip("01 · 晴日手账 · 海岛委托 (1280×720)", "01_sunny_island_journal"),
            "01 晴日手账"
        );
    }

    #[test]
    fn thumb_cache_enforces_lru_cap_and_close_evicts_lightbox_textures() {
        let mut st = CaseManagerState::default();
        let ctx = egui::Context::default();

        // Insert more than MAX_THUMB_CACHE_ENTRIES (96) thumbnails and verify LRU eviction bounds cache size.
        for i in 0..(MAX_THUMB_CACHE_ENTRIES + 24) {
            let tex = ctx.load_texture(
                format!("lru_{i}"),
                egui::ColorImage::filled([2, 2], egui::Color32::GRAY),
                egui::TextureOptions::NEAREST,
            );
            st.insert_thumb_entry(
                ThumbCacheKey {
                    path: PathBuf::from(format!("case_{i}.png")),
                    max_dim: CARD_THUMB_MAX_DIM,
                },
                ThumbState::Ready(tex),
            );
        }
        assert_eq!(st.thumbs.len(), MAX_THUMB_CACHE_ENTRIES);
        assert!(
            !st.thumbs.contains_key(&ThumbCacheKey {
                path: PathBuf::from("case_0.png"),
                max_dim: CARD_THUMB_MAX_DIM,
            }),
            "oldest entry must be evicted by LRU"
        );

        // Insert a large Lightbox texture and verify close() evicts LIGHTBOX_MAX_DIM entries
        // while keeping small card thumbnails intact.
        let lb_key = ThumbCacheKey {
            path: PathBuf::from("lightbox_hero.png"),
            max_dim: LIGHTBOX_MAX_DIM,
        };
        let lb_tex = ctx.load_texture(
            "lb",
            egui::ColorImage::filled([4, 4], egui::Color32::WHITE),
            egui::TextureOptions::LINEAR,
        );
        st.insert_thumb_entry(lb_key.clone(), ThumbState::Ready(lb_tex));
        assert!(st.thumbs.contains_key(&lb_key));

        st.close();
        assert!(
            !st.thumbs.contains_key(&lb_key),
            "close() must evict LIGHTBOX_MAX_DIM textures"
        );
        assert!(
            !st.thumbs.is_empty(),
            "card thumbnails remain cached after close()"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn thumb_worker_drops_stale_generations_and_joins_cleanly_on_drop() {
        let mut st = CaseManagerState::default();
        let ctx = egui::Context::default();
        let worker = super::ThumbWorker::spawn();
        assert!(worker.is_some());
        st.worker = worker;

        let stale_gen = st.thumb_generation;
        let stale_key = ThumbCacheKey {
            path: PathBuf::from("nonexistent_stale_preview.png"),
            max_dim: CARD_THUMB_MAX_DIM,
        };
        if let Some(w) = st.worker.as_ref() {
            assert!(
                w.send(super::ThumbRequestMsg {
                    generation: stale_gen,
                    key: stale_key.clone(),
                    ctx: ctx.clone(),
                })
                .is_ok()
            );
        }
        // Bump generation (simulating Refresh) before polling; stale result must be discarded.
        st.thumb_generation = st.thumb_generation.wrapping_add(1);
        std::thread::sleep(std::time::Duration::from_millis(40));
        st.poll_thumbs(&ctx);
        assert!(
            !st.thumbs.contains_key(&stale_key),
            "stale decode from older generation must be discarded"
        );

        // Explicit drop must close tx and join thread without hanging.
        drop(st.worker.take());
    }

    #[test]
    fn modal_stays_above_backdrop_across_reopen_and_center_clicks() {
        let ctx = egui::Context::default();
        let mut st = CaseManagerState::default();
        st.open = true;

        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0));
        let run_pass = |ctx: &egui::Context, raw: egui::RawInput, f: &mut dyn FnMut(&mut egui::Ui)| {
            let mut out = ctx.run_ui(raw, f);
            out.textures_delta.clear();
        };
        let click_at = |ctx: &egui::Context, st: &mut CaseManagerState, pos: egui::Pos2| -> bool {
            let mut closed = false;
            for pressed in [true, false] {
                let raw = egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                };
                run_pass(ctx, raw, &mut |ui| {
                    let act = super::draw_modal_layers(st, ui.ctx());
                    if matches!(act, super::ModalAction::Close) {
                        closed = true;
                    }
                });
            }
            closed
        };

        // Settle initial sizing pass.
        for _ in 0..3 {
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            run_pass(&ctx, raw, &mut |ui| {
                let _ = super::draw_modal_layers(&mut st, ui.ctx());
            });
        }

        // 1. Clicking inside the modal center must NOT close it.
        assert!(
            !click_at(&ctx, &mut st, screen.center()),
            "clicking inside the modal panel must not trigger backdrop close"
        );

        // 2. Clicking outside on the dimmed backdrop closes it.
        assert!(
            click_at(&ctx, &mut st, egui::pos2(8.0, 8.0)),
            "clicking outside the modal panel should close it"
        );

        // 3. Re-open after closing via backdrop click (this previously buried the modal
        //    under the separate `case_manager_scrim` Area on `Order::Foreground`).
        run_pass(
            &ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            &mut |_| {},
        );
        for _ in 0..3 {
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            run_pass(&ctx, raw, &mut |ui| {
                let _ = super::draw_modal_layers(&mut st, ui.ctx());
            });
        }

        // 4. Clicking inside the reopened modal center must STILL NOT close it.
        assert!(
            !click_at(&ctx, &mut st, screen.center()),
            "reopened modal must remain interactive above its backdrop"
        );
    }
}
