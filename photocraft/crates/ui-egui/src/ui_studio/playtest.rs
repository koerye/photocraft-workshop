//! Live Hands-On Playtest & Usability Lab (`实机体验模式`) for Game UI Studio.
//!
//! Inspired by `ui-moments` tactile micro-interactions combined with commercial game UI
//! ergonomics testing, this module turns any `UISpec` + `StyleDNA` into a live, playable,
//! non-destructive interactive sandbox running at 60–144 FPS:
//! - **Non-destructive sandbox**: entering Playtest snapshots the author's `UISpec` and restores
//!   it verbatim on exit (or applies playtest changes back only if explicitly requested).
//! - **Tactile micro-interactions**: damped hover/press springs, click ripples, sparkle bursts,
//!   Hold-to-Confirm rings on `Danger` buttons, sliding `TabBar` & `ToggleSwitch` feedback,
//!   continuous 60 FPS `Slider` & `ProgressBar` scrubbing, `IconSlot` drag-and-drop swapping &
//!   radial skill cooldown sweeps, `ListItem` selection/claim bursts, `Panel [×]` dismiss/reopen,
//!   `MiniRadar` scanline + tactical pings, `TimelineTrack` mute/solo/playhead, `EqCurve` drag,
//!   plus keyboard (`Tab`/`Shift+Tab`/`Enter`/`Space`/`1-9`/`R`/`Esc`) navigation.
//! - **Real-world usability audit (`实用性体检`)**: device viewport & notch/home-bar safe-area
//!   simulation (`DesktopNative` / `GameWindow16x9` / `MobileLandscape` / `HandheldDeck`),
//!   44px hit-target & 8px mis-tap spacing audit, dual-thumb reach arcs, localization `×1.45`
//!   text-expansion stress test, click-trail heatmap, and one-click jump back to Edit Mode on any
//!   flagged control.

use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::{PI, TAU};
use std::path::Path;

use craft_ui_composer::{
    AnchorItem, ButtonVariant, ContrastReport, InteractionState, LayoutNode, LayoutTree, NodeSkin,
    PanelStyle, Rect as UiRect, SizeSpec, StyleDNA, UINode, UISpec, WidgetInteractionState,
};
use egui::{
    Align2, Color32, CornerRadius, FontId, Frame, Key, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};
use web_time::Instant;

use super::canvas::CanvasCamera;
use super::ops::{
    node_at, node_at_mut, node_children, node_children_mut, node_display_label, node_type_badge,
};
use crate::studio_project::CaseEntry;

const PLAYTEST_BG: Color32 = Color32::from_rgb(0x11, 0x13, 0x18);
pub(super) const PLAYTEST_PANEL_BG: Color32 = Color32::from_rgb(0x1B, 0x1E, 0x26);
const PLAYTEST_CARD_BG: Color32 = Color32::from_rgb(0x23, 0x27, 0x32);
const PLAYTEST_BORDER: Color32 = Color32::from_rgb(0x34, 0x3A, 0x48);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF0, 0xF3, 0xF8);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x95, 0xA0, 0xB4);
const GOOD_GREEN: Color32 = Color32::from_rgb(0x36, 0xC9, 0x8A);
const WARN_AMBER: Color32 = Color32::from_rgb(0xF4, 0xB4, 0x44);
const BAD_RED: Color32 = Color32::from_rgb(0xEF, 0x5A, 0x62);
const ACCENT_CYAN: Color32 = Color32::from_rgb(0x46, 0xC8, 0xF5);
const ACCENT_GOLD: Color32 = Color32::from_rgb(0xFF, 0xC8, 0x4A);

/// Duration required to hold a `Danger` button to confirm when `hold_danger_to_confirm` is active.
const DANGER_HOLD_SECS: f32 = 0.65;
/// Duration of an `IconSlot` cast cooldown sweep in seconds.
const SLOT_COOLDOWN_SECS: f32 = 3.2;
/// Maximum interactive log entries retained in the Playtest Console.
const MAX_EVENT_LOG: usize = 28;
/// Maximum click-trail dots retained for heatmap visualization.
const MAX_CLICK_TRAIL: usize = 36;

/// Target device / viewport framing simulated during live Playtest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeviceProfile {
    /// Clean 1:1 desktop preview centered in a distraction-free dark stage.
    #[default]
    DesktopNative,
    /// Simulated PC 16:9 game window with animated stylized world backdrop behind transparent HUDs.
    GameWindow,
    /// Landscape smartphone (`19.5:9` bezel) with left Dynamic Island / Notch & bottom Home Indicator safe areas.
    MobileLandscape,
    /// Landscape handheld console (Steam Deck / Switch style) with dual-thumb reach zone ergonomics.
    HandheldDeck,
}

impl DeviceProfile {
    pub const ALL: [Self; 4] = [
        Self::DesktopNative,
        Self::GameWindow,
        Self::MobileLandscape,
        Self::HandheldDeck,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::DesktopNative => "desktop",
            Self::GameWindow => "game_window",
            Self::MobileLandscape => "mobile",
            Self::HandheldDeck => "handheld",
        }
    }

    pub fn from_str_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "desktop" | "native" | "pc" => Some(Self::DesktopNative),
            "game" | "game_window" | "window" | "backdrop" => Some(Self::GameWindow),
            "mobile" | "phone" | "ios" | "android" => Some(Self::MobileLandscape),
            "handheld" | "deck" | "steamdeck" | "switch" => Some(Self::HandheldDeck),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DesktopNative => "原画桌面",
            Self::GameWindow => "游戏实景",
            Self::MobileLandscape => "手机横屏",
            Self::HandheldDeck => "掌机视口",
        }
    }

    pub fn min_recommended_px(self) -> f32 {
        match self {
            Self::DesktopNative | Self::GameWindow => 36.0,
            Self::MobileLandscape | Self::HandheldDeck => 44.0,
        }
    }

    pub fn has_mobile_safe_areas(self) -> bool {
        matches!(self, Self::MobileLandscape)
    }

    pub fn show_animated_world(self) -> bool {
        matches!(self, Self::GameWindow | Self::MobileLandscape | Self::HandheldDeck)
    }
}

/// Interactive role extracted from the live `UISpec` + `LayoutTree`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InteractiveKind {
    Button {
        variant: ButtonVariant,
        disabled: bool,
    },
    TabItem {
        tab_index: usize,
        tab_label: String,
    },
    SkinnedTab {
        group: String,
    },
    ToggleSwitch,
    Slider {
        full_track: bool,
    },
    ProgressBar,
    IconSlot {
        slot_ordinal: usize,
    },
    ListItem {
        has_action: bool,
    },
    PanelClose,
    TimelineTrack,
    MiniRadar,
    EqCurve,
}

/// One resolved clickable/draggable target inside the current canvas.
#[derive(Clone, Debug)]
pub struct InteractiveTarget {
    pub path: Vec<usize>,
    pub sub_index: usize,
    pub key: String,
    pub label: String,
    pub badge: &'static str,
    pub rect: UiRect,
    pub kind: InteractiveKind,
}

/// Ergonomic hit-size rating for one interactive target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetSizeGrade {
    Good,
    Tight,
    TooSmall,
}

/// Actionable usability finding surfaced in the Playtest Console.
#[derive(Clone, Debug)]
pub struct UsabilityIssue {
    pub severity: IssueSeverity,
    pub path: Vec<usize>,
    pub rect: UiRect,
    pub title: String,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueSeverity {
    Error,
    Warning,
}

/// Quantitative ergonomics & practicality audit for the active screen.
#[derive(Clone, Debug, Default)]
pub struct UsabilityAudit {
    pub total_targets: usize,
    pub good_targets: usize,
    pub tight_targets: usize,
    pub too_small_targets: usize,
    pub crowded_pair_count: usize,
    pub safe_area_collisions: usize,
    pub out_of_bounds_count: usize,
    pub wcag_passed: bool,
    pub wcag_min_ratio: f32,
    pub usability_score: u8,
    pub verdict_zh: &'static str,
    pub issues: Vec<UsabilityIssue>,
    pub crowded_lines: Vec<([f32; 2], [f32; 2])>,
    pub safe_rects_ui: Vec<(String, UiRect)>,
}

#[derive(Clone, Copy, Debug, Default)]
struct SpringState {
    hover: f32,
    press: f32,
    pulse: f32,
}

#[derive(Clone, Debug)]
struct ClickRipple {
    center_ui: [f32; 2],
    started_at: Instant,
    color: Color32,
    max_radius_ui: f32,
}

#[derive(Clone, Debug)]
struct SparkleBurst {
    center_ui: [f32; 2],
    started_at: Instant,
    color: Color32,
    count: usize,
}

#[derive(Clone, Debug)]
struct DangerHold {
    target_key: String,
    label: String,
    rect: UiRect,
    started_at: Instant,
    completed: bool,
}

#[derive(Clone, Debug)]
struct ActiveSlotDrag {
    source_path: Vec<usize>,
    source_label: String,
    start_ui: [f32; 2],
    current_ui: [f32; 2],
    dragging: bool,
}

#[derive(Clone, Debug)]
struct ActiveScrub {
    path: Vec<usize>,
    rect: UiRect,
    is_progress_bar: bool,
    full_track: bool,
}

#[derive(Clone, Debug)]
struct RadarPing {
    center_ui: [f32; 2],
    started_at: Instant,
}

#[derive(Clone, Debug)]
struct InCanvasToast {
    text: String,
    accent: Color32,
    started_at: Instant,
}

#[derive(Clone, Debug)]
pub struct PlaytestLogEntry {
    pub timestamp_sec: f32,
    pub summary: String,
    pub accent: Color32,
}

/// Deferred command emitted by the Playtest Canvas or Console back to `ui_studio/mod.rs`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PlaytestCommand {
    #[default]
    None,
    ExitToEdit,
    JumpToEditWidget(Vec<usize>),
    ApplySandboxToDesign,
    ResetSandbox,
    SwitchCaseScreen {
        case_id: String,
        screen_id: String,
    },
    ToggleTextStress,
    SimulateProgressDelta(i32),
    ToggleProgressWave,
}

/// Persistent state for the live Playtest & Usability Lab.
pub struct PlaytestState {
    /// Snapshot of the author's original `UISpec` captured when entering Playtest.
    saved_design_spec: Option<UISpec>,
    /// Pre-text-stress sandbox spec so toggling `×1.45` text stress on/off is lossless.
    pre_stress_spec: Option<UISpec>,
    pub device: DeviceProfile,
    pub show_hit_targets: bool,
    pub show_thumb_zones: bool,
    pub show_click_trail: bool,
    pub tactile_fx_enabled: bool,
    pub hold_danger_to_confirm: bool,
    pub text_stress_enabled: bool,
    pub progress_wave_active: bool,
    pub console_collapsed: bool,
    pub dialog_dismissed: bool,

    started_at: Instant,
    last_frame_at: Instant,
    hovered_key: Option<String>,
    focused_index: Option<usize>,
    highlighted_issue_path: Option<(Vec<usize>, Instant)>,
    springs: HashMap<String, SpringState>,
    ripples: Vec<ClickRipple>,
    bursts: Vec<SparkleBurst>,
    radar_pings: Vec<RadarPing>,
    cooldowns: HashMap<Vec<usize>, Instant>,
    claimed_list_items: HashSet<Vec<usize>>,
    selected_skinned_groups: HashMap<String, String>,
    skinned_toggle_states: HashMap<String, bool>,
    tested_keys: HashSet<String>,
    click_trail: VecDeque<[f32; 2]>,
    event_log: VecDeque<PlaytestLogEntry>,
    toast: Option<InCanvasToast>,
    danger_hold: Option<DangerHold>,
    slot_drag: Option<ActiveSlotDrag>,
    active_scrub: Option<ActiveScrub>,
    last_wave_step_at: Instant,
    pub audit: UsabilityAudit,
    /// Number of interactive events fired during this playtest session.
    pub interaction_count: u64,
}

impl Default for PlaytestState {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            saved_design_spec: None,
            pre_stress_spec: None,
            device: DeviceProfile::DesktopNative,
            show_hit_targets: false,
            show_thumb_zones: false,
            show_click_trail: false,
            tactile_fx_enabled: true,
            hold_danger_to_confirm: true,
            text_stress_enabled: false,
            progress_wave_active: false,
            console_collapsed: false,
            dialog_dismissed: false,
            started_at: now,
            last_frame_at: now,
            hovered_key: None,
            focused_index: None,
            highlighted_issue_path: None,
            springs: HashMap::new(),
            ripples: Vec::new(),
            bursts: Vec::new(),
            radar_pings: Vec::new(),
            cooldowns: HashMap::new(),
            claimed_list_items: HashSet::new(),
            selected_skinned_groups: HashMap::new(),
            skinned_toggle_states: HashMap::new(),
            tested_keys: HashSet::new(),
            click_trail: VecDeque::new(),
            event_log: VecDeque::new(),
            toast: None,
            danger_hold: None,
            slot_drag: None,
            active_scrub: None,
            last_wave_step_at: now,
            audit: UsabilityAudit::default(),
            interaction_count: 0,
        }
    }
}

impl PlaytestState {
    /// Snapshot the current design spec and start a clean Playtest session.
    pub fn enter(&mut self, current_spec: &UISpec, layout: Option<&LayoutTree>, contrast: Option<&ContrastReport>) {
        if self.saved_design_spec.is_none() {
            self.saved_design_spec = Some(current_spec.clone());
        }
        self.pre_stress_spec = None;
        self.text_stress_enabled = false;
        self.progress_wave_active = false;
        self.dialog_dismissed = false;
        self.started_at = Instant::now();
        self.last_frame_at = self.started_at;
        self.hovered_key = None;
        self.focused_index = None;
        self.highlighted_issue_path = None;
        self.springs.clear();
        self.ripples.clear();
        self.bursts.clear();
        self.radar_pings.clear();
        self.cooldowns.clear();
        self.claimed_list_items.clear();
        self.selected_skinned_groups.clear();
        self.skinned_toggle_states.clear();
        self.tested_keys.clear();
        self.click_trail.clear();
        self.event_log.clear();
        self.danger_hold = None;
        self.slot_drag = None;
        self.active_scrub = None;
        self.interaction_count = 0;
        self.push_toast("进入实机体验模式 — 可直接点击按钮、切换标签、拖动滑条与槽位", ACCENT_CYAN);
        self.push_log("已进入实机体验（非破坏沙盒，退出自动还原原设计）", ACCENT_CYAN);
        if let Some(lt) = layout {
            self.recompute_audit(current_spec, lt, contrast);
        }
    }

    /// Exit Playtest and return the saved original design `UISpec` so zero edits leak back.
    pub fn exit_and_restore(&mut self) -> Option<UISpec> {
        self.pre_stress_spec = None;
        self.text_stress_enabled = false;
        self.progress_wave_active = false;
        self.dialog_dismissed = false;
        self.danger_hold = None;
        self.slot_drag = None;
        self.active_scrub = None;
        self.saved_design_spec.take()
    }

    /// Commit current sandbox state as the new design (stripping any temporary `×1.45` text stress
    /// first) and return the pre-playtest snapshot for Undo history.
    pub fn commit_sandbox_as_design(&mut self, current_spec: &mut UISpec) -> Option<UISpec> {
        if self.text_stress_enabled
            && let Some(clean) = self.pre_stress_spec.take()
        {
            *current_spec = clean;
            self.text_stress_enabled = false;
        }
        self.dialog_dismissed = false;
        self.progress_wave_active = false;
        self.danger_hold = None;
        self.slot_drag = None;
        self.active_scrub = None;
        self.saved_design_spec.take()
    }

    /// Reset sandbox back to the original snapshot while staying inside Playtest mode.
    pub fn reset_sandbox(&mut self) -> Option<UISpec> {
        self.pre_stress_spec = None;
        self.text_stress_enabled = false;
        self.progress_wave_active = false;
        self.dialog_dismissed = false;
        self.cooldowns.clear();
        self.claimed_list_items.clear();
        self.selected_skinned_groups.clear();
        self.skinned_toggle_states.clear();
        self.danger_hold = None;
        self.slot_drag = None;
        self.active_scrub = None;
        self.click_trail.clear();
        self.push_toast("已重置沙盒至初始设计状态", ACCENT_CYAN);
        self.push_log("重置沙盒状态", ACCENT_CYAN);
        self.saved_design_spec.clone()
    }

    /// Refresh the saved snapshot when a new preset/case screen is opened while already in Playtest.
    pub fn rebind_new_screen(
        &mut self,
        new_spec: &UISpec,
        layout: Option<&LayoutTree>,
        contrast: Option<&ContrastReport>,
    ) {
        self.saved_design_spec = Some(new_spec.clone());
        self.pre_stress_spec = None;
        self.text_stress_enabled = false;
        self.dialog_dismissed = false;
        self.cooldowns.clear();
        self.claimed_list_items.clear();
        self.selected_skinned_groups.clear();
        self.skinned_toggle_states.clear();
        self.tested_keys.clear();
        self.focused_index = None;
        self.danger_hold = None;
        self.slot_drag = None;
        self.active_scrub = None;
        if let Some(lt) = layout {
            self.recompute_audit(new_spec, lt, contrast);
        }
    }

    /// Toggle `×1.45` localization text-expansion stress test cleanly without losing original copy.
    pub fn toggle_text_stress(&mut self, spec: &mut UISpec) -> bool {
        if self.text_stress_enabled {
            if let Some(clean) = self.pre_stress_spec.take() {
                *spec = clean;
            }
            self.text_stress_enabled = false;
            self.push_toast("已关闭长文案膨胀压测，恢复原文案", ACCENT_CYAN);
            self.push_log("关闭长文案 ×1.45 压测", TEXT_MUTED);
            true
        } else {
            self.pre_stress_spec = Some(spec.clone());
            expand_node_text_recursive(&mut spec.root);
            self.text_stress_enabled = true;
            self.push_toast("已开启长文案压测 (×1.45) — 观察按钮与标题是否溢出", WARN_AMBER);
            self.push_log("开启长文案 ×1.45 压测（本地化膨胀模拟）", WARN_AMBER);
            true
        }
    }

    /// Recompute the quantitative usability audit for the active screen and device profile.
    pub fn recompute_audit(
        &mut self,
        spec: &UISpec,
        layout: &LayoutTree,
        contrast: Option<&ContrastReport>,
    ) {
        let targets = collect_interactive_targets(&spec.root, &layout.root);
        self.audit = evaluate_usability_audit(
            &targets,
            layout.canvas_width as f32,
            layout.canvas_height as f32,
            self.device,
            contrast,
        );
    }

    pub fn tested_count(&self) -> usize {
        self.tested_keys.len()
    }

    pub fn log_entries(&self) -> &VecDeque<PlaytestLogEntry> {
        &self.event_log
    }

    pub fn has_saved_snapshot(&self) -> bool {
        self.saved_design_spec.is_some()
    }

    fn push_toast(&mut self, text: impl Into<String>, accent: Color32) {
        self.toast = Some(InCanvasToast {
            text: text.into(),
            accent,
            started_at: Instant::now(),
        });
    }

    fn push_log(&mut self, summary: impl Into<String>, accent: Color32) {
        let elapsed = self.started_at.elapsed().as_secs_f32();
        self.event_log.push_front(PlaytestLogEntry {
            timestamp_sec: elapsed,
            summary: summary.into(),
            accent,
        });
        while self.event_log.len() > MAX_EVENT_LOG {
            self.event_log.pop_back();
        }
    }

    fn spawn_ripple(&mut self, center_ui: [f32; 2], color: Color32, max_radius_ui: f32) {
        if !self.tactile_fx_enabled {
            return;
        }
        self.ripples.push(ClickRipple {
            center_ui,
            started_at: Instant::now(),
            color,
            max_radius_ui: max_radius_ui.clamp(22.0, 96.0),
        });
    }

    fn spawn_burst(&mut self, center_ui: [f32; 2], color: Color32, count: usize) {
        if !self.tactile_fx_enabled {
            return;
        }
        self.bursts.push(SparkleBurst {
            center_ui,
            started_at: Instant::now(),
            color,
            count,
        });
    }

    fn record_click_point(&mut self, ui_pos: [f32; 2]) {
        self.click_trail.push_back(ui_pos);
        while self.click_trail.len() > MAX_CLICK_TRAIL {
            self.click_trail.pop_front();
        }
    }

    /// Programmatically simulate clicking a target widget (also used by unit tests & MCP).
    pub fn trigger_target_by_path(
        &mut self,
        spec: &mut UISpec,
        layout: &LayoutTree,
        path: &[usize],
        sub_index: usize,
    ) -> bool {
        let targets = collect_interactive_targets(&spec.root, &layout.root);
        let Some(target) = targets
            .iter()
            .find(|t| t.path == path && t.sub_index == sub_index)
            .or_else(|| targets.iter().find(|t| t.path == path))
            .cloned()
        else {
            return false;
        };
        let center = [
            target.rect.x + target.rect.width * 0.5,
            target.rect.y + target.rect.height * 0.5,
        ];
        self.activate_target(spec, &target, center, false)
    }

    /// Execute real interactive behavior for a clicked/activated widget. Returns `true` if `spec` mutated.
    fn activate_target(
        &mut self,
        spec: &mut UISpec,
        target: &InteractiveTarget,
        click_ui: [f32; 2],
        secondary: bool,
    ) -> bool {
        self.tested_keys.insert(target.key.clone());
        self.interaction_count = self.interaction_count.saturating_add(1);
        self.record_click_point(click_ui);
        let spring = self.springs.entry(target.key.clone()).or_default();
        spring.pulse = 1.0;

        let grade = grade_target_size(target.rect, self.device);
        let size_note = match grade {
            TargetSizeGrade::Good => "热区优良",
            TargetSizeGrade::Tight => "热区偏紧",
            TargetSizeGrade::TooSmall => "热区过小!",
        };

        match &target.kind {
            InteractiveKind::Button { variant, disabled } => {
                if *disabled {
                    self.spawn_ripple(click_ui, TEXT_MUTED, 26.0);
                    self.push_toast(format!("禁用按钮「{}」无法触发", target.label), TEXT_MUTED);
                    self.push_log(format!("尝试点击禁用按钮「{}」", target.label), TEXT_MUTED);
                    return false;
                }
                let color = match variant {
                    ButtonVariant::Primary => ACCENT_GOLD,
                    ButtonVariant::Danger => BAD_RED,
                    ButtonVariant::Secondary => ACCENT_CYAN,
                    ButtonVariant::Ghost => TEXT_PRIMARY,
                };
                self.spawn_ripple(click_ui, color, (target.rect.width * 0.42).max(34.0));
                if matches!(variant, ButtonVariant::Primary | ButtonVariant::Danger) {
                    self.spawn_burst(click_ui, color, 10);
                }
                if let Some(UINode::Button { state, widget_state, .. }) =
                    node_at_mut(&mut spec.root, &target.path)
                {
                    *state = InteractionState::Pressed;
                    *widget_state = Some(WidgetInteractionState::Pressed);
                }
                self.push_toast(
                    format!(
                        "触发按钮「{}」({:.0}×{:.0}px · {size_note})",
                        target.label, target.rect.width, target.rect.height
                    ),
                    color,
                );
                self.push_log(
                    format!("点击按钮「{}」[{size_note}]", target.label),
                    color,
                );
                true
            }
            InteractiveKind::TabItem { tab_index, tab_label } => {
                self.spawn_ripple(click_ui, ACCENT_CYAN, 40.0);
                let mut mutated = false;
                if let Some(UINode::TabBar {
                    active_index,
                    notification_dots,
                    ..
                }) = node_at_mut(&mut spec.root, &target.path)
                {
                    if *active_index != *tab_index {
                        *active_index = *tab_index;
                        mutated = true;
                    }
                    let before = notification_dots.len();
                    notification_dots.retain(|&idx| idx != *tab_index);
                    if notification_dots.len() != before {
                        mutated = true;
                    }
                }
                self.push_toast(
                    format!("切换标签页 →「{tab_label}」({size_note})"),
                    ACCENT_CYAN,
                );
                self.push_log(format!("切换标签「{tab_label}」"), ACCENT_CYAN);
                mutated
            }
            InteractiveKind::SkinnedTab { group } => {
                self.spawn_ripple(click_ui, ACCENT_CYAN, 42.0);
                self.selected_skinned_groups
                    .insert(group.clone(), target.key.clone());
                let mutated = dismiss_overlapping_skinned_dot(&mut spec.root, &target.path, target.rect);
                self.push_toast(
                    format!("切换标签页 →「{}」({size_note})", target.label),
                    ACCENT_CYAN,
                );
                self.push_log(format!("切换标签「{}」", target.label), ACCENT_CYAN);
                mutated
            }
            InteractiveKind::ToggleSwitch => {
                let mut next_state = false;
                let mut mutated = false;
                match node_at_mut(&mut spec.root, &target.path) {
                    Some(UINode::ToggleSwitch { checked, .. }) => {
                        *checked = !*checked;
                        next_state = *checked;
                        mutated = true;
                    }
                    Some(UINode::Panel { skin, .. }) => {
                        if let Some(swapped_to_on) = toggle_skinned_switch_ornament(skin) {
                            next_state = swapped_to_on;
                            self.skinned_toggle_states.insert(target.key.clone(), next_state);
                            mutated = true;
                        } else {
                            let cur = self
                                .skinned_toggle_states
                                .get(&target.key)
                                .copied()
                                .unwrap_or(true);
                            next_state = !cur;
                            self.skinned_toggle_states.insert(target.key.clone(), next_state);
                        }
                    }
                    _ => {}
                }
                let col = if next_state { GOOD_GREEN } else { TEXT_MUTED };
                self.spawn_ripple(click_ui, col, 36.0);
                if next_state {
                    self.spawn_burst(click_ui, GOOD_GREEN, 6);
                }
                let state_zh = if next_state { "开启" } else { "关闭" };
                self.push_toast(format!("开关「{}」→ {state_zh}", target.label), col);
                self.push_log(format!("切换开关「{}」→ {state_zh}", target.label), col);
                mutated
            }
            InteractiveKind::Slider { full_track } => {
                let frac = slider_fraction_from_x(target.rect, click_ui[0], *full_track);
                self.apply_slider_value(spec, &target.path, frac);
                self.spawn_ripple(click_ui, ACCENT_CYAN, 26.0);
                self.push_toast(
                    format!("调节滑条「{}」→ {:.0}%", target.label, frac * 100.0),
                    ACCENT_CYAN,
                );
                self.push_log(
                    format!("调节滑条「{}」→ {:.0}%", target.label, frac * 100.0),
                    ACCENT_CYAN,
                );
                true
            }
            InteractiveKind::ProgressBar => {
                let frac = ((click_ui[0] - target.rect.x) / target.rect.width.max(1.0)).clamp(0.0, 1.0);
                self.apply_progress_value(spec, &target.path, frac);
                self.spawn_ripple(click_ui, GOOD_GREEN, 30.0);
                self.push_toast(
                    format!("测试进度条「{}」→ {:.0}%", target.label, frac * 100.0),
                    GOOD_GREEN,
                );
                self.push_log(
                    format!("进度条「{}」→ {:.0}%", target.label, frac * 100.0),
                    GOOD_GREEN,
                );
                true
            }
            InteractiveKind::IconSlot { slot_ordinal } => {
                if secondary {
                    // Right-click / double-click / hotkey casts skill & starts radial cooldown sweep!
                    self.cooldowns.insert(target.path.clone(), Instant::now());
                    self.spawn_ripple(click_ui, ACCENT_GOLD, 48.0);
                    self.spawn_burst(click_ui, ACCENT_GOLD, 12);
                    if let Some(UINode::IconSlot {
                        alert_dot,
                        interaction_state,
                        ..
                    }) = node_at_mut(&mut spec.root, &target.path)
                    {
                        *alert_dot = false;
                        *interaction_state = WidgetInteractionState::Cooldown {
                            remaining_sec: SLOT_COOLDOWN_SECS,
                            ratio: 1.0,
                        };
                    }
                    self.push_toast(
                        format!("施放槽位 #{slot_ordinal}「{}」· 冷却 {:.1}s", target.label, SLOT_COOLDOWN_SECS),
                        ACCENT_GOLD,
                    );
                    self.push_log(
                        format!("施放技能/道具槽 #{slot_ordinal}「{}」", target.label),
                        ACCENT_GOLD,
                    );
                    true
                } else {
                    // Left-click selects/focuses slot and clears unread red alert_dot.
                    self.spawn_ripple(click_ui, ACCENT_GOLD, 34.0);
                    clear_sibling_slot_focus(&mut spec.root, &target.path);
                    let mut mutated = false;
                    match node_at_mut(&mut spec.root, &target.path) {
                        Some(UINode::IconSlot {
                            alert_dot,
                            interaction_state,
                            ..
                        }) => {
                            *alert_dot = false;
                            *interaction_state = WidgetInteractionState::Focus;
                            mutated = true;
                        }
                        Some(UINode::Panel { .. }) => {
                            self.selected_skinned_groups
                                .insert("skinned_slot".to_owned(), target.key.clone());
                            mutated = select_skinned_slot_ornament(&mut spec.root, &target.path);
                        }
                        _ => {}
                    }
                    self.push_toast(
                        format!(
                            "选中槽位 #{slot_ordinal}「{}」· 右键/双击触发冷却，拖拽可交换",
                            target.label
                        ),
                        ACCENT_GOLD,
                    );
                    self.push_log(
                        format!("选中槽位 #{slot_ordinal}「{}」", target.label),
                        ACCENT_GOLD,
                    );
                    mutated
                }
            }
            InteractiveKind::ListItem { has_action } => {
                let clicked_action_zone = *has_action
                    && click_ui[0] >= target.rect.x + target.rect.width * 0.72;
                if clicked_action_zone {
                    let already = !self.claimed_list_items.insert(target.path.clone());
                    self.spawn_ripple(click_ui, GOOD_GREEN, 38.0);
                    self.spawn_burst(click_ui, GOOD_GREEN, 10);
                    if let Some(UINode::ListItem { action_label, .. }) =
                        node_at_mut(&mut spec.root, &target.path)
                    {
                        if already {
                            self.claimed_list_items.remove(&target.path);
                            *action_label = Some("领取".to_owned());
                        } else {
                            *action_label = Some("已完成".to_owned());
                        }
                    }
                    let msg = if already {
                        format!("重置条目「{}」操作态", target.label)
                    } else {
                        format!("执行条目「{}」快捷操作 ✓", target.label)
                    };
                    self.push_toast(msg.clone(), GOOD_GREEN);
                    self.push_log(msg, GOOD_GREEN);
                    true
                } else {
                    self.spawn_ripple(click_ui, ACCENT_CYAN, 36.0);
                    let mutated = select_list_item_radio(&mut spec.root, &target.path);
                    if !mutated {
                        self.selected_skinned_groups
                            .insert("skinned_list".to_owned(), target.key.clone());
                    }
                    self.push_toast(format!("选中列表条目「{}」", target.label), ACCENT_CYAN);
                    self.push_log(format!("选中条目「{}」", target.label), ACCENT_CYAN);
                    mutated
                }
            }
            InteractiveKind::PanelClose => {
                self.dialog_dismissed = true;
                self.spawn_ripple(click_ui, WARN_AMBER, 36.0);
                self.push_toast("已点击关闭按钮 (×) — 点击画布中央可重新唤出界面", WARN_AMBER);
                self.push_log("点击面板关闭按钮 (×)", WARN_AMBER);
                false
            }
            InteractiveKind::TimelineTrack => {
                let header_w = (target.rect.width * 0.22).clamp(90.0, 160.0);
                if click_ui[0] < target.rect.x + header_w {
                    let is_solo_half = click_ui[0] > target.rect.x + header_w * 0.55;
                    if let Some(UINode::TimelineTrack { muted, solo, .. }) =
                        node_at_mut(&mut spec.root, &target.path)
                    {
                        if is_solo_half {
                            *solo = !*solo;
                        } else {
                            *muted = !*muted;
                        }
                    }
                    self.spawn_ripple(click_ui, GOOD_GREEN, 28.0);
                    self.push_toast(format!("切换音轨「{}」M/S 状态", target.label), GOOD_GREEN);
                    self.push_log(format!("切换音轨「{}」M/S", target.label), GOOD_GREEN);
                } else {
                    let lane_x = target.rect.x + header_w;
                    let lane_w = (target.rect.width - header_w).max(1.0);
                    let ph = ((click_ui[0] - lane_x) / lane_w).clamp(0.0, 1.0);
                    if let Some(UINode::TimelineTrack { playhead, .. }) =
                        node_at_mut(&mut spec.root, &target.path)
                    {
                        *playhead = Some(ph);
                    }
                    self.push_toast(
                        format!("定位音轨「{}」播放头 → {:.0}%", target.label, ph * 100.0),
                        ACCENT_CYAN,
                    );
                }
                true
            }
            InteractiveKind::MiniRadar => {
                self.radar_pings.push(RadarPing {
                    center_ui: click_ui,
                    started_at: Instant::now(),
                });
                self.spawn_ripple(click_ui, ACCENT_CYAN, 42.0);
                self.push_toast(format!("战术雷达「{}」发送标记 Ping", target.label), ACCENT_CYAN);
                self.push_log(format!("雷达标记 Ping ({:.0},{:.0})", click_ui[0], click_ui[1]), ACCENT_CYAN);
                false
            }
            InteractiveKind::EqCurve => {
                let nx = ((click_ui[0] - target.rect.x) / target.rect.width.max(1.0)).clamp(0.05, 0.95);
                let ny = 1.0 - ((click_ui[1] - target.rect.y) / target.rect.height.max(1.0)).clamp(0.08, 0.92);
                if let Some(UINode::EqCurve { points, .. }) = node_at_mut(&mut spec.root, &target.path)
                    && let Some(nearest) = points.iter_mut().min_by(|a, b| {
                        let da = (a[0] - nx).abs();
                        let db = (b[0] - nx).abs();
                        da.total_cmp(&db)
                    })
                {
                    nearest[0] = nx;
                    nearest[1] = ny;
                }
                self.spawn_ripple(click_ui, Color32::from_rgb(0xF4, 0x72, 0xB6), 30.0);
                self.push_toast(
                    format!("调整 EQ 频点 ({:.0}%, {:.1} dB)", nx * 100.0, (ny - 0.5) * 24.0),
                    Color32::from_rgb(0xF4, 0x72, 0xB6),
                );
                true
            }
        }
    }

    fn apply_slider_value(&mut self, spec: &mut UISpec, path: &[usize], frac: f32) {
        let clamped = frac.clamp(0.0, 1.0);
        if let Some(UINode::Slider { value, value_text, .. }) = node_at_mut(&mut spec.root, path) {
            *value = clamped;
            *value_text = Some(format!("{:.0}%", clamped * 100.0));
            return;
        }
        apply_skinned_slider_value(&mut spec.root, path, clamped);
    }

    fn apply_progress_value(&mut self, spec: &mut UISpec, path: &[usize], frac: f32) {
        let clamped = frac.clamp(0.0, 1.0);
        if let Some(UINode::ProgressBar { value, label, .. }) = node_at_mut(&mut spec.root, path) {
            *value = clamped;
            if let Some(lbl) = label.as_mut()
                && lbl.contains('%')
            {
                *lbl = format!("{:.0}%", clamped * 100.0);
            }
            return;
        }
        apply_skinned_progress_value(&mut spec.root, path, clamped);
    }
}

/// Output from one frame of the Playtest Canvas.
#[derive(Default)]
pub struct PlaytestCanvasOut {
    pub spec_mutated: bool,
    pub dragging_continuous: bool,
    pub command: PlaytestCommand,
}

/// Render the center interactive Playtest Showcase Stage (`实机体验画布`).
#[allow(clippy::too_many_arguments, clippy::cognitive_complexity)]
pub fn show_playtest_canvas(
    ui: &mut Ui,
    camera: &mut CanvasCamera,
    state: &mut PlaytestState,
    spec: &mut UISpec,
    style: &StyleDNA,
    layout: Option<&LayoutTree>,
    contrast: Option<&ContrastReport>,
    active_texture: Option<&TextureHandle>,
    checker_texture: Option<&TextureHandle>,
    last_bake_ms: f32,
    is_baking: bool,
) -> PlaytestCanvasOut {
    let mut out = PlaytestCanvasOut::default();
    let now = Instant::now();
    let dt = now.duration_since(state.last_frame_at).as_secs_f32().clamp(0.001, 0.05);
    state.last_frame_at = now;

    // 1. Update active progress wave animation (periodic gentle bounce across 15%..95%)
    if state.progress_wave_active && now.duration_since(state.last_wave_step_at).as_secs_f32() >= 0.14 {
        state.last_wave_step_at = now;
        let t = state.started_at.elapsed().as_secs_f32();
        let wave = 0.55 + 0.40 * (t * 1.65).sin();
        if set_all_progress_bars(&mut spec.root, wave) {
            out.spec_mutated = true;
            out.dragging_continuous = true;
        }
    }

    // 2. Expire finished skill cooldowns cleanly (restoring Default state + ready burst!)
    let finished_cds: Vec<Vec<usize>> = state
        .cooldowns
        .iter()
        .filter(|(_, start)| now.duration_since(**start).as_secs_f32() >= SLOT_COOLDOWN_SECS)
        .map(|(p, _)| p.clone())
        .collect();
    for path in finished_cds {
        state.cooldowns.remove(&path);
        if let Some(UINode::IconSlot { interaction_state, .. }) = node_at_mut(&mut spec.root, &path) {
            *interaction_state = WidgetInteractionState::Default;
            out.spec_mutated = true;
        }
        if let Some(lt) = layout
            && let Some(ln) = super::ops::layout_at(&lt.root, &path)
        {
            state.spawn_burst(
                [ln.rect.x + ln.rect.width * 0.5, ln.rect.y + ln.rect.height * 0.5],
                GOOD_GREEN,
                8,
            );
        }
    }

    let viewport = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(viewport, Sense::click_and_drag());
    let painter = ui.painter_at(viewport);
    painter.rect_filled(viewport, CornerRadius::ZERO, PLAYTEST_BG);

    let Some(tex) = active_texture else {
        painter.text(
            viewport.center(),
            Align2::CENTER_CENTER,
            "正在准备实机体验画面…",
            FontId::proportional(14.0),
            TEXT_MUTED,
        );
        return out;
    };

    let logical_px = if let Some(lt) = layout {
        vec2(lt.canvas_width as f32, lt.canvas_height as f32)
    } else {
        tex.size_vec2()
    };
    if logical_px.x < 1.0 || logical_px.y < 1.0 {
        return out;
    }

    if camera.fit_requested {
        let pad = match state.device {
            DeviceProfile::MobileLandscape | DeviceProfile::HandheldDeck => 96.0,
            DeviceProfile::DesktopNative | DeviceProfile::GameWindow => 52.0,
        };
        let avail_w = (viewport.width() - pad).max(64.0);
        let avail_h = (viewport.height() - pad).max(64.0);
        camera.zoom = (avail_w / logical_px.x).min(avail_h / logical_px.y).clamp(0.35, 2.2);
        camera.pan = Vec2::ZERO;
        camera.fit_requested = false;
    }

    // Middle-drag pans & wheel zooms smoothly (left-drag is reserved for live UI interactions!)
    if response.dragged_by(egui::PointerButton::Middle) {
        camera.pan += response.drag_delta();
    }
    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.1 {
            let old_zoom = camera.zoom;
            let factor = (1.0 + scroll_y * 0.0018).clamp(0.75, 1.35);
            let new_zoom = (old_zoom * factor).clamp(0.35, 2.5);
            if let Some(pointer) = response.hover_pos() {
                let rel = pointer - (viewport.center() + camera.pan);
                camera.pan -= rel * (new_zoom / old_zoom.max(0.01) - 1.0);
            }
            camera.zoom = new_zoom;
        }
    }

    let img_rect = Rect::from_center_size(viewport.center() + camera.pan, logical_px * camera.zoom);
    let zoom = camera.zoom;

    // 3. Draw simulated device bezel & animated stylized game-world backdrop
    draw_device_bezel_back(&painter, img_rect, state.device, state.started_at.elapsed().as_secs_f32());
    if !state.device.show_animated_world() {
        if let Some(ct) = checker_texture {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(img_rect.width() / 24.0, img_rect.height() / 24.0));
            painter.image(ct.id(), img_rect, uv, Color32::from_gray(210));
        } else {
            painter.rect_filled(img_rect, CornerRadius::ZERO, Color32::from_rgb(0x1E, 0x20, 0x26));
        }
    }

    // 4. Draw live baked UI texture (or dismissed-dialog restore overlay!)
    let mut targets: Vec<InteractiveTarget> = Vec::new();
    if let Some(lt) = layout {
        targets = collect_interactive_targets(&spec.root, &lt.root);
        state.audit = evaluate_usability_audit(
            &targets,
            logical_px.x,
            logical_px.y,
            state.device,
            contrast,
        );
    }

    if state.dialog_dismissed {
        painter.rect_filled(
            img_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0x0C, 0x10, 0x18, 175),
        );
        let btn_rect = Rect::from_center_size(img_rect.center(), vec2(230.0, 42.0));
        let hovered_reopen = response.hover_pos().is_some_and(|p| btn_rect.contains(p));
        painter.rect_filled(
            btn_rect,
            CornerRadius::same(8),
            if hovered_reopen {
                Color32::from_rgb(0x2F, 0x82, 0xEB)
            } else {
                Color32::from_rgb(0x25, 0x6B, 0xC4)
            },
        );
        painter.rect_stroke(
            btn_rect,
            CornerRadius::same(8),
            Stroke::new(1.5, ACCENT_CYAN),
            StrokeKind::Inside,
        );
        painter.text(
            btn_rect.center(),
            Align2::CENTER_CENTER,
            "弹窗已关闭 · 点击重新唤出界面",
            FontId::proportional(13.0),
            Color32::WHITE,
        );
        if response.clicked() && hovered_reopen {
            state.dialog_dismissed = false;
            state.push_toast("已重新唤出主界面", GOOD_GREEN);
            state.push_log("重新唤出界面", GOOD_GREEN);
        }
    } else {
        painter.image(
            tex.id(),
            img_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        // 5. Handle live pointer, drag, hold-to-confirm, and keyboard interaction!
        let pointer_ui = response
            .hover_pos()
            .or_else(|| ui.input(|i| i.pointer.interact_pos()))
            .and_then(|p| {
                let ux = (p.x - img_rect.left()) / zoom.max(0.01);
                let uy = (p.y - img_rect.top()) / zoom.max(0.01);
                if ux >= 0.0 && uy >= 0.0 && ux <= logical_px.x && uy <= logical_px.y {
                    Some([ux, uy])
                } else {
                    None
                }
            });

        let hovered_target = pointer_ui.and_then(|pt| pick_interactive_target(&targets, pt));
        state.hovered_key = hovered_target.as_ref().map(|t| t.key.clone());

        if hovered_target.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // Keyboard playtesting: Tab / Shift+Tab focus, Enter/Space trigger, 1-9 cast IconSlots, R reset, Esc exit.
        if !ui.ctx().egui_wants_keyboard_input() {
            handle_playtest_keyboard(ui, state, spec, &targets, &mut out);
        }

        // Pointer primary/secondary interactions
        let primary_down = ui.input(|i| i.pointer.primary_down());
        let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
        let primary_released = ui.input(|i| i.pointer.primary_released());
        let secondary_clicked = response.secondary_clicked();
        let double_clicked = response.double_clicked();

        // A. Active Slider / ProgressBar continuous drag scrubbing
        if let Some(scrub) = state.active_scrub.clone() {
            if primary_down {
                if let Some(pt) = pointer_ui {
                    if scrub.is_progress_bar {
                        let f = ((pt[0] - scrub.rect.x) / scrub.rect.width.max(1.0)).clamp(0.0, 1.0);
                        state.apply_progress_value(spec, &scrub.path, f);
                    } else {
                        let f = slider_fraction_from_x(scrub.rect, pt[0], scrub.full_track);
                        state.apply_slider_value(spec, &scrub.path, f);
                    }
                    out.spec_mutated = true;
                    out.dragging_continuous = true;
                }
            } else {
                state.active_scrub = None;
            }
        }
        // B. Active IconSlot drag-and-drop swapping
        else if let Some(mut drag) = state.slot_drag.clone() {
            if primary_down {
                if let Some(pt) = pointer_ui {
                    drag.current_ui = pt;
                    let dist = ((pt[0] - drag.start_ui[0]).powi(2) + (pt[1] - drag.start_ui[1]).powi(2)).sqrt();
                    if dist > 10.0 {
                        drag.dragging = true;
                    }
                }
                state.slot_drag = Some(drag);
            } else {
                state.slot_drag = None;
                if drag.dragging {
                    if let Some(dst) = hovered_target
                        .as_ref()
                        .filter(|t| matches!(t.kind, InteractiveKind::IconSlot { .. }) && t.path != drag.source_path)
                    {
                        if swap_icon_slots(&mut spec.root, &drag.source_path, &dst.path) {
                            out.spec_mutated = true;
                            let center = [dst.rect.x + dst.rect.width * 0.5, dst.rect.y + dst.rect.height * 0.5];
                            state.spawn_burst(center, ACCENT_GOLD, 10);
                            state.push_toast(
                                format!("槽位交换成功：「{}」⇄「{}」", drag.source_label, dst.label),
                                ACCENT_GOLD,
                            );
                            state.push_log(
                                format!("拖拽交换槽位：「{}」⇄「{}」", drag.source_label, dst.label),
                                ACCENT_GOLD,
                            );
                        }
                    } else {
                        state.push_toast("松开未落在目标槽位上，拖拽已弹回", TEXT_MUTED);
                    }
                } else if let Some(t) = hovered_target.as_ref()
                    && let Some(pt) = pointer_ui
                    && state.activate_target(spec, t, pt, double_clicked)
                {
                    out.spec_mutated = true;
                }
            }
        }
        // C. Active Hold-to-Confirm on Danger buttons (`ui-moments` tactile safety ring!)
        else if let Some(mut hold) = state.danger_hold.clone() {
            let still_over = hovered_target.as_ref().is_some_and(|t| t.key == hold.target_key);
            if primary_down && still_over && !hold.completed {
                let prog = (now.duration_since(hold.started_at).as_secs_f32() / DANGER_HOLD_SECS).clamp(0.0, 1.0);
                if prog >= 1.0 {
                    hold.completed = true;
                    state.danger_hold = Some(hold.clone());
                    let center = [hold.rect.x + hold.rect.width * 0.5, hold.rect.y + hold.rect.height * 0.5];
                    if let Some(target) = targets.iter().find(|t| t.key == hold.target_key).cloned()
                        && state.activate_target(spec, &target, center, false)
                    {
                        out.spec_mutated = true;
                    }
                } else {
                    state.danger_hold = Some(hold);
                }
            } else {
                if !hold.completed && primary_released {
                    state.push_toast(
                        format!("高危按钮「{}」需长按 {:.2}s 确认（防误触）", hold.label, DANGER_HOLD_SECS),
                        WARN_AMBER,
                    );
                    state.push_log(format!("短按高危按钮「{}」被防误触拦截", hold.label), WARN_AMBER);
                }
                state.danger_hold = None;
            }
        }
        // D. Fresh pointer press/click dispatch
        else if let (Some(target), Some(pt)) = (hovered_target.as_ref(), pointer_ui) {
            if secondary_clicked && matches!(target.kind, InteractiveKind::IconSlot { .. }) {
                if state.activate_target(spec, target, pt, true) {
                    out.spec_mutated = true;
                }
            } else if primary_pressed {
                match target.kind {
                    InteractiveKind::Slider { full_track } => {
                        state.active_scrub = Some(ActiveScrub {
                            path: target.path.clone(),
                            rect: target.rect,
                            is_progress_bar: false,
                            full_track,
                        });
                        let f = slider_fraction_from_x(target.rect, pt[0], full_track);
                        state.apply_slider_value(spec, &target.path, f);
                        state.tested_keys.insert(target.key.clone());
                        state.interaction_count = state.interaction_count.saturating_add(1);
                        out.spec_mutated = true;
                        out.dragging_continuous = true;
                    }
                    InteractiveKind::ProgressBar => {
                        state.active_scrub = Some(ActiveScrub {
                            path: target.path.clone(),
                            rect: target.rect,
                            is_progress_bar: true,
                            full_track: true,
                        });
                        let f = ((pt[0] - target.rect.x) / target.rect.width.max(1.0)).clamp(0.0, 1.0);
                        state.apply_progress_value(spec, &target.path, f);
                        state.tested_keys.insert(target.key.clone());
                        state.interaction_count = state.interaction_count.saturating_add(1);
                        out.spec_mutated = true;
                        out.dragging_continuous = true;
                    }
                    InteractiveKind::IconSlot { .. } => {
                        state.slot_drag = Some(ActiveSlotDrag {
                            source_path: target.path.clone(),
                            source_label: target.label.clone(),
                            start_ui: pt,
                            current_ui: pt,
                            dragging: false,
                        });
                    }
                    InteractiveKind::Button {
                        variant: ButtonVariant::Danger,
                        disabled: false,
                    } if state.hold_danger_to_confirm => {
                        state.danger_hold = Some(DangerHold {
                            target_key: target.key.clone(),
                            label: target.label.clone(),
                            rect: target.rect,
                            started_at: Instant::now(),
                            completed: false,
                        });
                    }
                    _ => {}
                }
            } else if response.clicked() {
                if !matches!(
                    target.kind,
                    InteractiveKind::Slider { .. }
                        | InteractiveKind::ProgressBar
                        | InteractiveKind::IconSlot { .. }
                ) && state.activate_target(spec, target, pt, false)
                {
                    out.spec_mutated = true;
                }
            } else if double_clicked
                && matches!(target.kind, InteractiveKind::IconSlot { .. })
                && state.activate_target(spec, target, pt, true)
            {
                out.spec_mutated = true;
            }
        }

        // Release pressed button state cleanly when mouse lifts so Button returns to visual Normal.
        if primary_released && reset_pressed_buttons(&mut spec.root) {
            out.spec_mutated = true;
        }

        // 6. Step damped springs & prune expired animations
        let mut animating = state.progress_wave_active
            || !state.cooldowns.is_empty()
            || state.danger_hold.is_some()
            || state.slot_drag.as_ref().is_some_and(|d| d.dragging)
            || state.device.show_animated_world();

        for target in &targets {
            let entry = state.springs.entry(target.key.clone()).or_default();
            let is_hov = state.hovered_key.as_deref() == Some(target.key.as_str());
            let is_prs = is_hov && primary_down;
            let rate = 1.0 - (-16.0 * dt).exp();
            let h_target = if is_hov { 1.0 } else { 0.0 };
            let p_target = if is_prs { 1.0 } else { 0.0 };
            entry.hover += (h_target - entry.hover) * rate;
            entry.press += (p_target - entry.press) * (1.0 - (-22.0 * dt).exp());
            entry.pulse = (entry.pulse - dt * 2.6).max(0.0);
            if (entry.hover - h_target).abs() > 0.01
                || (entry.press - p_target).abs() > 0.01
                || entry.pulse > 0.01
            {
                animating = true;
            }
        }
        state
            .ripples
            .retain(|r| now.duration_since(r.started_at).as_secs_f32() < 0.48);
        state
            .bursts
            .retain(|b| now.duration_since(b.started_at).as_secs_f32() < 0.56);
        state
            .radar_pings
            .retain(|p| now.duration_since(p.started_at).as_secs_f32() < 1.15);
        if !state.ripples.is_empty() || !state.bursts.is_empty() || !state.radar_pings.is_empty() {
            animating = true;
        }
        if let Some(ref toast) = state.toast {
            if now.duration_since(toast.started_at).as_secs_f32() < 2.6 {
                animating = true;
            } else {
                state.toast = None;
            }
        }
        if let Some((_, t)) = &state.highlighted_issue_path {
            if now.duration_since(*t).as_secs_f32() < 2.0 {
                animating = true;
            } else {
                state.highlighted_issue_path = None;
            }
        }

        // 7. Paint real-time 60fps tactile micro-interactions & usability overlays!
        draw_tactile_overlays(
            &painter,
            img_rect,
            zoom,
            state,
            &targets,
            style,
            now,
        );

        if state.show_thumb_zones {
            draw_thumb_reach_overlay(&painter, img_rect);
        }
        if state.show_hit_targets {
            draw_hit_target_audit_overlay(&painter, img_rect, zoom, &targets, &state.audit, state.device);
        }
        if state.show_click_trail {
            draw_click_trail_overlay(&painter, img_rect, zoom, &state.click_trail);
        }

        // Request smooth repaint ONLY when an animation or live effect is active (0% idle CPU!).
        let has_radar = targets
            .iter()
            .any(|t| matches!(t.kind, InteractiveKind::MiniRadar));
        if animating || has_radar {
            ui.ctx().request_repaint();
        }
    }

    // 8. Draw mobile notch / Dynamic Island / Home Indicator overlay ON TOP of UI to expose occlusion!
    draw_device_safe_areas_front(&painter, img_rect, zoom, &state.audit.safe_rects_ui, state.device);

    // 9. Draw in-canvas floating action feedback toast & bottom playtest status pill
    if let Some(ref toast) = state.toast {
        let age = now.duration_since(toast.started_at).as_secs_f32();
        let alpha = if age < 0.14 {
            age / 0.14
        } else if age > 2.0 {
            ((2.6 - age) / 0.6).clamp(0.0, 1.0)
        } else {
            1.0
        };
        draw_top_toast(&painter, viewport, &toast.text, toast.accent, alpha);
    }

    draw_playtest_bottom_pill(
        &painter,
        viewport,
        logical_px,
        zoom,
        state,
        last_bake_ms,
        is_baking,
    );

    out
}

/// Render the sleek right-hand Playtest & Usability Lab Console (`实机体验体检栏`).
pub fn show_playtest_console(
    ui: &mut Ui,
    state: &mut PlaytestState,
    active_case: Option<&CaseEntry>,
    active_screen_id: Option<&str>,
) -> PlaytestCommand {
    let mut cmd = PlaytestCommand::None;

    ScrollArea::vertical()
        .id_salt("ui_playtest_console_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;

            // Header + Quick Exit / Reset
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("实机体验与实用性体检")
                        .strong()
                        .size(13.5)
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("返回编辑").size(11.0).color(TEXT_PRIMARY))
                                .fill(Color32::from_rgb(0x36, 0x3C, 0x48))
                                .corner_radius(CornerRadius::same(4)),
                        )
                        .clicked()
                    {
                        cmd = PlaytestCommand::ExitToEdit;
                    }
                });
            });

            // 1. Usability Score Card
            let score = state.audit.usability_score;
            let score_col = if score >= 88 {
                GOOD_GREEN
            } else if score >= 70 {
                WARN_AMBER
            } else {
                BAD_RED
            };
            Frame::new()
                .fill(PLAYTEST_CARD_BG)
                .stroke(Stroke::new(1.0, PLAYTEST_BORDER))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{score}"))
                                .strong()
                                .size(26.0)
                                .color(score_col),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("实用性评分 · {}", state.audit.verdict_zh))
                                    .strong()
                                    .size(12.0)
                                    .color(score_col),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "可交互 {} 项 · 已实测 {} 项 · 触发 {} 次",
                                    state.audit.total_targets,
                                    state.tested_keys.len().min(state.audit.total_targets),
                                    state.interaction_count
                                ))
                                .size(10.5)
                                .color(TEXT_MUTED),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        metric_badge(
                            ui,
                            &format!("热区优良 {}/{}", state.audit.good_targets, state.audit.total_targets),
                            if state.audit.too_small_targets == 0 { GOOD_GREEN } else { BAD_RED },
                        );
                        metric_badge(
                            ui,
                            &format!("防误触间距 {}", if state.audit.crowded_pair_count == 0 { "通过" } else { "过挤!" }),
                            if state.audit.crowded_pair_count == 0 { GOOD_GREEN } else { WARN_AMBER },
                        );
                        if state.device.has_mobile_safe_areas() {
                            metric_badge(
                                ui,
                                &format!("安全区遮挡 {}", state.audit.safe_area_collisions),
                                if state.audit.safe_area_collisions == 0 { GOOD_GREEN } else { BAD_RED },
                            );
                        }
                        metric_badge(
                            ui,
                            &format!(
                                "WCAG {:.2}:1",
                                state.audit.wcag_min_ratio
                            ),
                            if state.audit.wcag_passed { GOOD_GREEN } else { BAD_RED },
                        );
                    });
                });

            // 2. Device & Viewport Simulator
            section_card(ui, "设备视口与安全区模拟", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    for dev in DeviceProfile::ALL {
                        let active = state.device == dev;
                        let fill = if active {
                            Color32::from_rgb(0x26, 0x6D, 0xB8)
                        } else {
                            Color32::from_rgb(0x2E, 0x33, 0x40)
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(dev.label_zh())
                                        .size(11.0)
                                        .color(if active { Color32::WHITE } else { TEXT_PRIMARY }),
                                )
                                .fill(fill)
                                .corner_radius(CornerRadius::same(4))
                                .min_size(vec2(62.0, 23.0)),
                            )
                            .clicked()
                        {
                            state.device = dev;
                        }
                    }
                });
            });

            // 3. Visual Ergonomic Overlays & Tactile Controls
            section_card(ui, "体检透视层与交互手感", |ui| {
                ui.checkbox(&mut state.show_hit_targets, "热区尺寸与防误触间距透视 (44px 标尺)");
                ui.checkbox(&mut state.show_thumb_zones, "双拇指可达性热区弧线 (手游/掌机)");
                ui.checkbox(&mut state.show_click_trail, "点击热力轨迹连线");
                ui.checkbox(&mut state.tactile_fx_enabled, "微交互动效反馈 (弹簧/涟漪/粒子)");
                ui.checkbox(&mut state.hold_danger_to_confirm, "高危按钮长按 0.65s 确认防误触");
            });

            // 4. Practical Stress Simulators
            section_card(ui, "实战压力模拟 (测出隐患)", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    let stress_fill = if state.text_stress_enabled {
                        Color32::from_rgb(0x9A, 0x5B, 0x1A)
                    } else {
                        Color32::from_rgb(0x31, 0x36, 0x43)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if state.text_stress_enabled {
                                    "关闭长文案 ×1.45"
                                } else {
                                    "长文案压测 ×1.45"
                                })
                                .size(11.0)
                                .color(Color32::WHITE),
                            )
                            .fill(stress_fill)
                            .corner_radius(CornerRadius::same(4)),
                        )
                        .on_hover_text("模拟德/俄语本地化或更长中文文案，检查溢出与截断")
                        .clicked()
                    {
                        cmd = PlaytestCommand::ToggleTextStress;
                    }

                    if ui
                        .button(RichText::new("血条 -15%").size(11.0))
                        .on_hover_text("模拟受击，检查低进度下数值对比度")
                        .clicked()
                    {
                        cmd = PlaytestCommand::SimulateProgressDelta(-15);
                    }
                    if ui
                        .button(RichText::new("血条 +20%").size(11.0))
                        .on_hover_text("模拟回复")
                        .clicked()
                    {
                        cmd = PlaytestCommand::SimulateProgressDelta(20);
                    }
                    let wave_fill = if state.progress_wave_active {
                        Color32::from_rgb(0x24, 0x6E, 0x5A)
                    } else {
                        Color32::from_rgb(0x31, 0x36, 0x43)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if state.progress_wave_active { "停止波浪" } else { "动态充能" })
                                    .size(11.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(wave_fill)
                            .corner_radius(CornerRadius::same(4)),
                        )
                        .clicked()
                    {
                        cmd = PlaytestCommand::ToggleProgressWave;
                    }
                });
            });

            // 5. Multi-Screen Case Flow Switcher (when a multi-screen case is loaded!)
            if let Some(case) = active_case
                && case.screens.len() > 1
            {
                section_card(ui, &format!("多屏联动切换 ({} 屏)", case.screens.len()), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for scr in &case.screens {
                            let is_cur = active_screen_id == Some(scr.id.as_str());
                            let fill = if is_cur {
                                Color32::from_rgb(0x23, 0x7A, 0x6F)
                            } else {
                                Color32::from_rgb(0x2E, 0x33, 0x40)
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(&scr.title)
                                            .size(10.5)
                                            .color(if is_cur { Color32::WHITE } else { TEXT_PRIMARY }),
                                    )
                                    .fill(fill)
                                    .corner_radius(CornerRadius::same(4)),
                                )
                                .clicked()
                                && !is_cur
                            {
                                cmd = PlaytestCommand::SwitchCaseScreen {
                                    case_id: case.id.clone(),
                                    screen_id: scr.id.clone(),
                                };
                            }
                        }
                    });
                });
            }

            // 6. Actionable Ergonomic Issues List (click to pulse on canvas or jump straight to edit!)
            section_card(
                ui,
                &format!("实用性诊断清单 ({})", state.audit.issues.len()),
                |ui| {
                    if state.audit.issues.is_empty() {
                        ui.label(
                            RichText::new("✓ 当前视口下未发现热区过小、误触过挤或安全区遮挡问题。")
                                .size(11.0)
                                .color(GOOD_GREEN),
                        );
                    } else {
                        for issue in state.audit.issues.iter().take(8) {
                            let badge_col = match issue.severity {
                                IssueSeverity::Error => BAD_RED,
                                IssueSeverity::Warning => WARN_AMBER,
                            };
                            Frame::new()
                                .fill(Color32::from_rgb(0x1C, 0x1F, 0x28))
                                .stroke(Stroke::new(1.0, badge_col.linear_multiply(0.45)))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(Margin::symmetric(7, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&issue.title)
                                                .strong()
                                                .size(11.0)
                                                .color(badge_col),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if !issue.path.is_empty()
                                                && ui
                                                    .small_button("去修改")
                                                    .on_hover_text("返回编辑模式并直接选中该控件")
                                                    .clicked()
                                            {
                                                cmd = PlaytestCommand::JumpToEditWidget(issue.path.clone());
                                            }
                                            if !issue.path.is_empty()
                                                && ui
                                                    .small_button("高亮")
                                                    .on_hover_text("在实机画布上闪烁定位此控件")
                                                    .clicked()
                                            {
                                                state.highlighted_issue_path =
                                                    Some((issue.path.clone(), Instant::now()));
                                            }
                                        });
                                    });
                                    ui.label(
                                        RichText::new(&issue.detail).size(10.5).color(TEXT_MUTED),
                                    );
                                });
                        }
                    }
                },
            );

            // 7. Live Interaction Feed + Sandbox Controls
            section_card(ui, "实时交互反馈日志", |ui| {
                if state.event_log.is_empty() {
                    ui.label(
                        RichText::new("点击画布中的按钮、标签、开关、滑条或槽位，即可看到交互记录。")
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );
                } else {
                    for entry in state.event_log.iter().take(8) {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{:>5.1}s", entry.timestamp_sec))
                                    .size(10.0)
                                    .color(Color32::from_rgb(0x6E, 0x77, 0x88)),
                            );
                            ui.label(RichText::new(&entry.summary).size(10.5).color(entry.accent));
                        });
                    }
                }
            });

            // Bottom sandbox actions
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("重置沙盒 (R)").size(11.0).color(TEXT_PRIMARY))
                            .fill(Color32::from_rgb(0x31, 0x36, 0x43))
                            .corner_radius(CornerRadius::same(4)),
                    )
                    .clicked()
                {
                    cmd = PlaytestCommand::ResetSandbox;
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("应用当前状态到设计")
                                .size(11.0)
                                .color(Color32::from_rgb(0xC6, 0xF6, 0xDF)),
                        )
                        .fill(Color32::from_rgb(0x21, 0x5B, 0x47))
                        .corner_radius(CornerRadius::same(4)),
                    )
                    .on_hover_text("将你在实机中切换后的标签/开关/滑条/槽位状态保留回正式设计并退出试玩")
                    .clicked()
                {
                    cmd = PlaytestCommand::ApplySandboxToDesign;
                }
            });

            ui.label(
                RichText::new("快捷键：Tab 焦点切换 · Enter/Space 触发 · 1-9 施放槽位 · 右键/双击槽位冷却 · 拖拽槽位互换 · Esc 退出")
                    .size(10.0)
                    .color(Color32::from_rgb(0x72, 0x7D, 0x90)),
            );
        });

    cmd
}

// ---------------------------------------------------------------------------
// Interactive Target Extraction & Quantitative Usability Audit
// ---------------------------------------------------------------------------

/// Collect all clickable / draggable / focusable interactive controls from `UISpec` + `LayoutTree`.
pub fn collect_interactive_targets(root: &UINode, layout_root: &LayoutNode) -> Vec<InteractiveTarget> {
    let mut out = Vec::new();
    let mut path = Vec::new();
    let mut slot_counter = 0usize;
    walk_targets(root, layout_root, None, &mut path, &mut slot_counter, &mut out);
    out
}

fn walk_targets(
    node: &UINode,
    ln: &LayoutNode,
    parent_overlay: Option<(&[AnchorItem], &[LayoutNode])>,
    path: &mut Vec<usize>,
    slot_counter: &mut usize,
    out: &mut Vec<InteractiveTarget>,
) {
    let (badge, _) = node_type_badge(node);
    let label = node_display_label(node);

    match node {
        UINode::Button {
            variant,
            state,
            widget_state,
            ..
        } => {
            let disabled = *state == InteractionState::Disabled
                || *widget_state == Some(WidgetInteractionState::Disabled);
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::Button {
                    variant: *variant,
                    disabled,
                },
            });
        }
        UINode::TabBar { tabs, .. } if !tabs.is_empty() => {
            let n = tabs.len();
            let seg_w = ln.rect.width / (n as f32);
            for (idx, t_lbl) in tabs.iter().enumerate() {
                let r = UiRect {
                    x: ln.rect.x + seg_w * (idx as f32),
                    y: ln.rect.y,
                    width: seg_w,
                    height: ln.rect.height,
                };
                out.push(InteractiveTarget {
                    path: path.clone(),
                    sub_index: idx,
                    key: make_target_key(path, idx),
                    label: t_lbl.clone(),
                    badge: "标签",
                    rect: r,
                    kind: InteractiveKind::TabItem {
                        tab_index: idx,
                        tab_label: t_lbl.clone(),
                    },
                });
            }
        }
        UINode::ToggleSwitch { .. } => {
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::ToggleSwitch,
            });
        }
        UINode::Slider { .. } => {
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::Slider { full_track: false },
            });
        }
        UINode::ProgressBar { .. } => {
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::ProgressBar,
            });
        }
        UINode::IconSlot { .. } => {
            *slot_counter += 1;
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::IconSlot {
                    slot_ordinal: *slot_counter,
                },
            });
        }
        UINode::ListItem { action_label, .. } => {
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::ListItem {
                    has_action: action_label.as_deref().is_some_and(|s| !s.trim().is_empty()),
                },
            });
        }
        UINode::Panel {
            id,
            close_button,
            panel_style,
            title,
            skin,
            children,
            ..
        } => {
            let show_close = close_button.unwrap_or(
                *panel_style == PanelStyle::Elevated && title.is_some() && path.len() <= 1,
            );
            if show_close && ln.rect.width >= 160.0 && ln.rect.height >= 100.0 {
                let close_sz = 38.0_f32;
                let close_r = UiRect {
                    x: ln.rect.x + ln.rect.width - close_sz * 0.85,
                    y: (ln.rect.y - close_sz * 0.25).max(0.0),
                    width: close_sz,
                    height: close_sz,
                };
                out.push(InteractiveTarget {
                    path: path.clone(),
                    sub_index: 999,
                    key: make_target_key(path, 999),
                    label: "关闭弹窗 (×)".to_owned(),
                    badge: "关闭",
                    rect: close_r,
                    kind: InteractiveKind::PanelClose,
                });
            } else if children.is_empty()
                && let Some(sk) = skin.as_ref()
                && let Some((kind, skinned_badge, mut rect)) =
                    classify_skinned_panel(id, sk, ln.rect, slot_counter)
            {
                // For skinned sliders (e.g. `set_st0` + sibling `set_sk0` knob), expand vertical hit
                // footprint to include the sculpted knob so drag ergonomics & audit reflect reality.
                if matches!(kind, InteractiveKind::Slider { full_track: true })
                    && let Some(knob_rect) = find_skinned_slider_knob_rect(parent_overlay, id)
                {
                    let top = rect.y.min(knob_rect.y);
                    let bottom = (rect.y + rect.height).max(knob_rect.y + knob_rect.height);
                    rect.y = top;
                    rect.height = bottom - top;
                }
                let display_label = resolve_skinned_display_label(
                    parent_overlay,
                    id,
                    title.as_deref(),
                    rect,
                    &kind,
                );
                out.push(InteractiveTarget {
                    path: path.clone(),
                    sub_index: 0,
                    key: make_target_key(path, 0),
                    label: display_label,
                    badge: skinned_badge,
                    rect,
                    kind,
                });
            }
        }
        UINode::TimelineTrack { .. } => {
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::TimelineTrack,
            });
        }
        UINode::MiniRadar { .. } => {
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::MiniRadar,
            });
        }
        UINode::EqCurve { .. } => {
            out.push(InteractiveTarget {
                path: path.clone(),
                sub_index: 0,
                key: make_target_key(path, 0),
                label,
                badge,
                rect: ln.rect,
                kind: InteractiveKind::EqCurve,
            });
        }
        _ => {}
    }

    if let UINode::AnchorOverlay { items, .. } = node {
        let overlay_ctx = Some((items.as_slice(), ln.children.as_slice()));
        for (idx, item) in items.iter().enumerate() {
            if let Some(child_ln) = ln.children.get(idx) {
                path.push(idx);
                walk_targets(&item.node, child_ln, overlay_ctx, path, slot_counter, out);
                path.pop();
            }
        }
        return;
    }

    if let Some(kids) = node_children(node) {
        for (idx, child) in kids.iter().enumerate() {
            if let Some(child_ln) = ln.children.get(idx) {
                path.push(idx);
                walk_targets(child, child_ln, None, path, slot_counter, out);
                path.pop();
            }
        }
    }
}

fn make_target_key(path: &[usize], sub_index: usize) -> String {
    let mut s = String::with_capacity(path.len() * 3 + 4);
    for (i, p) in path.iter().enumerate() {
        if i > 0 {
            s.push('.');
        }
        s.push_str(&p.to_string());
    }
    s.push('#');
    s.push_str(&sub_index.to_string());
    s
}

fn pick_interactive_target(targets: &[InteractiveTarget], pt: [f32; 2]) -> Option<InteractiveTarget> {
    // Reverse order picks topmost/innermost visual control first (and PanelClose above panels).
    targets
        .iter()
        .rev()
        .find(|t| {
            pt[0] >= t.rect.x
                && pt[0] <= t.rect.x + t.rect.width
                && pt[1] >= t.rect.y
                && pt[1] <= t.rect.y + t.rect.height
        })
        .cloned()
}

/// Evaluate hit-target ergonomics, mis-tap spacing, safe-area occlusion, and overall Usability Score.
pub fn evaluate_usability_audit(
    targets: &[InteractiveTarget],
    canvas_w: f32,
    canvas_h: f32,
    device: DeviceProfile,
    contrast: Option<&ContrastReport>,
) -> UsabilityAudit {
    let mut audit = UsabilityAudit {
        total_targets: targets.len(),
        wcag_passed: contrast.map(|c| c.all_passed).unwrap_or(true),
        wcag_min_ratio: contrast.map(|c| c.min_ratio).unwrap_or(7.0),
        ..UsabilityAudit::default()
    };

    // Build mobile safe-area exclusion zones in logical UI coordinates when simulating MobileLandscape.
    if device.has_mobile_safe_areas() {
        let island_w = (canvas_w * 0.036).clamp(32.0, 56.0);
        let island_h = (canvas_h * 0.34).clamp(140.0, 280.0);
        audit.safe_rects_ui.push((
            "灵动岛/刘海安全区".to_owned(),
            UiRect {
                x: 8.0,
                y: (canvas_h - island_h) * 0.5,
                width: island_w,
                height: island_h,
            },
        ));
        let home_w = canvas_w * 0.34;
        let home_h = (canvas_h * 0.034).clamp(20.0, 32.0);
        audit.safe_rects_ui.push((
            "底部手势条安全区".to_owned(),
            UiRect {
                x: (canvas_w - home_w) * 0.5,
                y: canvas_h - home_h,
                width: home_w,
                height: home_h,
            },
        ));
    }

    for t in targets {
        let grade = grade_target_for_audit(t, device);

        match grade {
            TargetSizeGrade::Good => audit.good_targets += 1,
            TargetSizeGrade::Tight => {
                audit.tight_targets += 1;
                if matches!(device, DeviceProfile::MobileLandscape | DeviceProfile::HandheldDeck) {
                    audit.issues.push(UsabilityIssue {
                        severity: IssueSeverity::Warning,
                        path: t.path.clone(),
                        rect: t.rect,
                        title: format!("热区偏紧 · {}", t.label),
                        detail: format!(
                            "当前 {:.0}×{:.0}px，移动端/掌机建议 ≥ 44×44px",
                            t.rect.width, t.rect.height
                        ),
                    });
                }
            }
            TargetSizeGrade::TooSmall => {
                audit.too_small_targets += 1;
                audit.issues.push(UsabilityIssue {
                    severity: IssueSeverity::Error,
                    path: t.path.clone(),
                    rect: t.rect,
                    title: format!("热区过小 · {}", t.label),
                    detail: format!(
                        "当前仅 {:.0}×{:.0}px（低于 32px 易误触），建议加高或增加内边距",
                        t.rect.width, t.rect.height
                    ),
                });
            }
        }

        // Canvas out-of-bounds clipping check
        if t.rect.x < -2.0
            || t.rect.y < -2.0
            || t.rect.x + t.rect.width > canvas_w + 2.0
            || t.rect.y + t.rect.height > canvas_h + 2.0
        {
            audit.out_of_bounds_count += 1;
            audit.issues.push(UsabilityIssue {
                severity: IssueSeverity::Error,
                path: t.path.clone(),
                rect: t.rect,
                title: format!("越界裁切 · {}", t.label),
                detail: format!(
                    "控件超出 {:.0}×{:.0} 画布边界，实机边缘将被截断",
                    canvas_w, canvas_h
                ),
            });
        }

        // Mobile notch / home bar safe-area collision check
        for (zone_name, zone_rect) in &audit.safe_rects_ui {
            if rects_intersect(t.rect, *zone_rect) {
                audit.safe_area_collisions += 1;
                audit.issues.push(UsabilityIssue {
                    severity: IssueSeverity::Error,
                    path: t.path.clone(),
                    rect: t.rect,
                    title: format!("安全区遮挡 · {}", t.label),
                    detail: format!("与「{zone_name}」重叠，手机横屏下会被刘海或手势条遮挡"),
                });
                break;
            }
        }
    }

    // Mis-tap spacing audit: check distinct sibling/neighbor interactive controls with gap in (0.5, 6.0) px
    // (Skip adjacent tabs in the same TabBar since segmented tab bars intentionally touch.)
    for i in 0..targets.len() {
        for j in (i + 1)..targets.len() {
            let a = &targets[i];
            let b = &targets[j];
            if a.path == b.path {
                continue;
            }
            if matches!(a.kind, InteractiveKind::ProgressBar | InteractiveKind::MiniRadar)
                || matches!(b.kind, InteractiveKind::ProgressBar | InteractiveKind::MiniRadar)
            {
                continue;
            }
            if let Some(gap) = edge_gap_px(a.rect, b.rect)
                && gap > 0.5
                && gap < 6.0
            {
                audit.crowded_pair_count += 1;
                audit.crowded_lines.push((
                    [a.rect.x + a.rect.width * 0.5, a.rect.y + a.rect.height * 0.5],
                    [b.rect.x + b.rect.width * 0.5, b.rect.y + b.rect.height * 0.5],
                ));
                if audit.crowded_pair_count <= 3 {
                    audit.issues.push(UsabilityIssue {
                        severity: IssueSeverity::Warning,
                        path: a.path.clone(),
                        rect: a.rect,
                        title: format!("间距偏挤 ({gap:.1}px)"),
                        detail: format!("「{}」与「{}」间距不足 6px，手指快速点击易误触", a.label, b.label),
                    });
                }
            }
        }
    }

    if !audit.wcag_passed {
        audit.issues.push(UsabilityIssue {
            severity: IssueSeverity::Error,
            path: Vec::new(),
            rect: UiRect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
            title: "文字对比度未达 WCAG 标准".to_owned(),
            detail: format!("最低对比度仅 {:.2}:1（建议 ≥ 4.5:1），强光环境下难以辨认", audit.wcag_min_ratio),
        });
    }

    // Composite 0–100 Usability Score
    let mut penalty = 0i32;
    penalty += (audit.too_small_targets as i32 * 10).min(36);
    penalty += (audit.tight_targets as i32 * 2).min(12);
    penalty += (audit.crowded_pair_count as i32 * 4).min(16);
    penalty += (audit.safe_area_collisions as i32 * 12).min(28);
    penalty += (audit.out_of_bounds_count as i32 * 14).min(28);
    if !audit.wcag_passed {
        penalty += 15;
    }
    audit.usability_score = (100 - penalty).clamp(0, 100) as u8;
    audit.verdict_zh = if audit.usability_score >= 90 {
        "实机好用"
    } else if audit.usability_score >= 75 {
        "基本可用，建议微调"
    } else {
        "存在实用性隐患"
    };

    audit
}

pub fn grade_target_for_audit(t: &InteractiveTarget, device: DeviceProfile) -> TargetSizeGrade {
    if matches!(t.kind, InteractiveKind::ProgressBar) {
        if t.rect.height >= 16.0 {
            TargetSizeGrade::Good
        } else {
            TargetSizeGrade::Tight
        }
    } else {
        grade_target_size(t.rect, device)
    }
}

pub fn grade_target_size(r: UiRect, device: DeviceProfile) -> TargetSizeGrade {
    let min_side = r.width.min(r.height);
    let good_floor = device.min_recommended_px();
    if min_side >= good_floor {
        TargetSizeGrade::Good
    } else if min_side >= 32.0 {
        TargetSizeGrade::Tight
    } else {
        TargetSizeGrade::TooSmall
    }
}

fn rects_intersect(a: UiRect, b: UiRect) -> bool {
    a.x < b.x + b.width
        && a.x + a.width > b.x
        && a.y < b.y + b.height
        && a.y + a.height > b.y
}

fn edge_gap_px(a: UiRect, b: UiRect) -> Option<f32> {
    let dx = (a.x - (b.x + b.width)).max(b.x - (a.x + a.width));
    let dy = (a.y - (b.y + b.height)).max(b.y - (a.y + a.height));
    if dx < 0.0 && dy < 0.0 {
        // Overlapping (e.g., nested widget inside container) — not a sibling spacing gap.
        return None;
    }
    let gap = if dx >= 0.0 && dy >= 0.0 {
        (dx * dx + dy * dy).sqrt()
    } else {
        dx.max(dy)
    };
    Some(gap)
}

// ---------------------------------------------------------------------------
// Tactile Micro-Interaction & Diagnostic Painters
// ---------------------------------------------------------------------------

#[inline]
fn ui_to_screen_rect(img_rect: Rect, zoom: f32, r: UiRect) -> Rect {
    Rect::from_min_size(
        pos2(img_rect.left() + r.x * zoom, img_rect.top() + r.y * zoom),
        vec2(r.width * zoom, r.height * zoom),
    )
}

#[inline]
fn ui_to_screen_pos(img_rect: Rect, zoom: f32, p: [f32; 2]) -> Pos2 {
    pos2(img_rect.left() + p[0] * zoom, img_rect.top() + p[1] * zoom)
}

fn draw_device_bezel_back(painter: &egui::Painter, img_rect: Rect, device: DeviceProfile, elapsed: f32) {
    match device {
        DeviceProfile::DesktopNative => {
            painter.rect_stroke(
                img_rect.expand(1.5),
                CornerRadius::same(4),
                Stroke::new(1.5, Color32::from_rgb(0x36, 0x3C, 0x4A)),
                StrokeKind::Outside,
            );
        }
        DeviceProfile::GameWindow => {
            let outer = img_rect.expand(6.0);
            painter.rect_filled(outer, CornerRadius::same(8), Color32::from_rgb(0x18, 0x1B, 0x22));
            painter.rect_stroke(
                outer,
                CornerRadius::same(8),
                Stroke::new(1.5, Color32::from_rgb(0x41, 0x4A, 0x5C)),
                StrokeKind::Inside,
            );
            draw_animated_game_world_bg(painter, img_rect, elapsed);
        }
        DeviceProfile::MobileLandscape => {
            let bezel = img_rect.expand2(vec2(28.0, 14.0));
            painter.rect_filled(bezel, CornerRadius::same(28), Color32::from_rgb(0x09, 0x0B, 0x0E));
            painter.rect_stroke(
                bezel,
                CornerRadius::same(28),
                Stroke::new(2.5, Color32::from_rgb(0x3C, 0x43, 0x52)),
                StrokeKind::Inside,
            );
            draw_animated_game_world_bg(painter, img_rect, elapsed);
        }
        DeviceProfile::HandheldDeck => {
            let bezel = img_rect.expand2(vec2(46.0, 18.0));
            painter.rect_filled(bezel, CornerRadius::same(22), Color32::from_rgb(0x12, 0x15, 0x1B));
            painter.rect_stroke(
                bezel,
                CornerRadius::same(22),
                Stroke::new(2.5, Color32::from_rgb(0x3A, 0x42, 0x52)),
                StrokeKind::Inside,
            );
            // Subtle tactile thumbstick silhouettes on left & right grips
            let l_stick = pos2(bezel.left() + 22.0, bezel.center().y - 36.0);
            let r_stick = pos2(bezel.right() - 22.0, bezel.center().y - 36.0);
            for c in [l_stick, r_stick] {
                painter.circle_filled(c, 13.0, Color32::from_rgb(0x1D, 0x21, 0x2A));
                painter.circle_stroke(c, 13.0, Stroke::new(1.5, Color32::from_rgb(0x42, 0x4B, 0x5C)));
            }
            draw_animated_game_world_bg(painter, img_rect, elapsed);
        }
    }
}

/// Soft animated coastal/fantasy world gradient behind transparent HUD screens so designers can
/// verify contrast & visual separation over a moving game scene!
fn draw_animated_game_world_bg(painter: &egui::Painter, rect: Rect, elapsed: f32) {
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(0x28, 0x4D, 0x6B));
    let horizon_y = rect.top() + rect.height() * 0.56;
    let sea_rect = Rect::from_min_max(pos2(rect.left(), horizon_y), rect.max);
    painter.rect_filled(sea_rect, CornerRadius::ZERO, Color32::from_rgb(0x1E, 0x67, 0x7A));

    // Gentle moving clouds & sunlit shimmer waves
    let drift = (elapsed * 18.0) % (rect.width() + 200.0);
    for idx in 0..4 {
        let cx = rect.left() - 100.0 + ((drift + (idx as f32) * (rect.width() * 0.28)) % (rect.width() + 200.0));
        let cy = rect.top() + rect.height() * (0.16 + 0.08 * (idx % 3) as f32);
        let r = rect.width() * (0.045 + 0.012 * (idx % 2) as f32);
        painter.circle_filled(
            pos2(cx, cy),
            r,
            Color32::from_rgba_unmultiplied(0xFF, 0xF8, 0xEA, 28),
        );
    }
    for row in 0..5 {
        let wy = horizon_y + 18.0 + (row as f32) * (rect.height() * 0.08);
        let phase = (elapsed * (1.2 + row as f32 * 0.2)).sin() * 24.0;
        let x0 = rect.left() + rect.width() * 0.15 + phase;
        let x1 = x0 + rect.width() * 0.22;
        painter.line_segment(
            [pos2(x0, wy), pos2(x1, wy)],
            Stroke::new(2.0, Color32::from_rgba_unmultiplied(0xC8, 0xF4, 0xFF, 32)),
        );
    }
}

fn draw_device_safe_areas_front(
    painter: &egui::Painter,
    img_rect: Rect,
    zoom: f32,
    safe_rects: &[(String, UiRect)],
    device: DeviceProfile,
) {
    if !device.has_mobile_safe_areas() {
        return;
    }
    for (name, r) in safe_rects {
        let sr = ui_to_screen_rect(img_rect, zoom, *r);
        let is_island = name.contains("灵动岛");
        let corner = if is_island {
            CornerRadius::same((sr.width() * 0.45).round() as u8)
        } else {
            CornerRadius::same(4)
        };
        painter.rect_filled(
            sr,
            corner,
            Color32::from_rgba_unmultiplied(0x0B, 0x0C, 0x10, if is_island { 228 } else { 150 }),
        );
        painter.rect_stroke(
            sr,
            corner,
            Stroke::new(1.5, Color32::from_rgba_unmultiplied(0xEF, 0x5A, 0x62, 210)),
            StrokeKind::Inside,
        );
        if !is_island {
            // Crisp white iOS/Android Home Indicator bar
            let bar = Rect::from_center_size(
                pos2(sr.center().x, sr.bottom() - 7.0),
                vec2((sr.width() * 0.72).max(60.0), 4.5),
            );
            painter.rect_filled(bar, CornerRadius::same(3), Color32::from_rgba_unmultiplied(245, 248, 255, 220));
        }
    }
}

fn draw_tactile_overlays(
    painter: &egui::Painter,
    img_rect: Rect,
    zoom: f32,
    state: &PlaytestState,
    targets: &[InteractiveTarget],
    style: &StyleDNA,
    now: Instant,
) {
    let accent = Color32::from_rgb(
        style.palette.accent_primary.r,
        style.palette.accent_primary.g,
        style.palette.accent_primary.b,
    );

    // 1. Per-widget spring hover glow, press squash indicator, and MiniRadar scanline
    for (idx, target) in targets.iter().enumerate() {
        let sr = ui_to_screen_rect(img_rect, zoom, target.rect);

        // Continuous subtle radar sweep inside MiniRadar
        if matches!(target.kind, InteractiveKind::MiniRadar) {
            let angle = state.started_at.elapsed().as_secs_f32() * 1.9;
            let rad = (sr.width().min(sr.height()) * 0.36).max(16.0);
            let center = sr.center();
            let tip = pos2(center.x + angle.cos() * rad, center.y + angle.sin() * rad);
            painter.line_segment(
                [center, tip],
                Stroke::new(2.0, Color32::from_rgba_unmultiplied(0x22, 0xD3, 0xEE, 175)),
            );
        }

        if state.tactile_fx_enabled
            && let Some(sp) = state.springs.get(&target.key)
            && (sp.hover > 0.02 || sp.press > 0.02 || sp.pulse > 0.02)
        {
            let glow_alpha = ((sp.hover * 110.0 + sp.pulse * 120.0).clamp(0.0, 220.0)) as u8;
            let press_inset = sp.press * 2.5 * zoom;
            let r = sr.shrink(press_inset);
            let corner = CornerRadius::same((6.0 * zoom).clamp(3.0, 14.0) as u8);
            let rim_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), glow_alpha);
            painter.rect_stroke(r.expand(1.5), corner, Stroke::new(2.0, rim_col), StrokeKind::Outside);
            if sp.press > 0.05 {
                let veil = (sp.press * 36.0).clamp(0.0, 48.0) as u8;
                painter.rect_filled(r, corner, Color32::from_black_alpha(veil));
            }
        }

        // Active selection indicator for CraftSVG skinned tabs / list cards
        if state
            .selected_skinned_groups
            .values()
            .any(|k| k == &target.key)
        {
            let sel_col = if matches!(target.kind, InteractiveKind::SkinnedTab { .. }) {
                ACCENT_CYAN
            } else {
                ACCENT_GOLD
            };
            let corner = CornerRadius::same((8.0 * zoom).clamp(4.0, 14.0) as u8);
            painter.rect_stroke(
                sr.expand(1.5),
                corner,
                Stroke::new(2.5, sel_col),
                StrokeKind::Outside,
            );
            if matches!(target.kind, InteractiveKind::SkinnedTab { .. }) {
                let bar_y = sr.bottom() - 2.0;
                painter.line_segment(
                    [pos2(sr.left() + 8.0, bar_y), pos2(sr.right() - 8.0, bar_y)],
                    Stroke::new(3.0, Color32::WHITE),
                );
            }
        }

        // Keyboard Focus Ring (`Tab` navigation)
        if state.focused_index == Some(idx) {
            let pulse = 0.65 + 0.35 * (state.started_at.elapsed().as_secs_f32() * 5.0).sin();
            let col = Color32::from_rgba_unmultiplied(0x46, 0xC8, 0xF5, (pulse * 240.0) as u8);
            painter.rect_stroke(
                sr.expand(3.0),
                CornerRadius::same(6),
                Stroke::new(2.5, col),
                StrokeKind::Outside,
            );
        }

        // Highlighted Issue Beacon (clicked "高亮" in the Console)
        if let Some((ref issue_path, t0)) = state.highlighted_issue_path
            && issue_path == &target.path
        {
            let blink = (now.duration_since(t0).as_secs_f32() * 8.0).sin().abs();
            let col = Color32::from_rgba_unmultiplied(0xEF, 0x5A, 0x62, (120.0 + blink * 135.0) as u8);
            painter.rect_stroke(
                sr.expand(4.0 + blink * 3.0),
                CornerRadius::same(6),
                Stroke::new(3.0, col),
                StrokeKind::Outside,
            );
        }

        // Live Radial Skill Cooldown Sweep on IconSlots
        if let Some(cd_start) = state.cooldowns.get(&target.path) {
            let elapsed = now.duration_since(*cd_start).as_secs_f32();
            let rem = (SLOT_COOLDOWN_SECS - elapsed).max(0.0);
            let frac = (rem / SLOT_COOLDOWN_SECS).clamp(0.0, 1.0);
            if frac > 0.0 {
                painter.rect_filled(
                    sr.shrink(2.0),
                    CornerRadius::same(6),
                    Color32::from_black_alpha(135),
                );
                draw_radial_arc(
                    painter,
                    sr.center(),
                    sr.width().min(sr.height()) * 0.36,
                    frac,
                    Stroke::new(3.2, ACCENT_GOLD),
                );
                painter.text(
                    sr.center(),
                    Align2::CENTER_CENTER,
                    format!("{rem:.1}s"),
                    FontId::proportional((13.0 * zoom).clamp(10.0, 18.0)),
                    Color32::WHITE,
                );
            }
        }
    }

    // 2. Danger Hold-to-Confirm circular progress ring
    if let Some(ref hold) = state.danger_hold {
        let prog = (now.duration_since(hold.started_at).as_secs_f32() / DANGER_HOLD_SECS).clamp(0.0, 1.0);
        let sr = ui_to_screen_rect(img_rect, zoom, hold.rect);
        let fill_w = sr.width() * prog;
        painter.rect_filled(
            Rect::from_min_size(sr.min, vec2(fill_w, sr.height())),
            CornerRadius::same(6),
            Color32::from_rgba_unmultiplied(0xEF, 0x5A, 0x62, 115),
        );
        draw_radial_arc(
            painter,
            sr.center(),
            (sr.height() * 0.42).clamp(14.0, 26.0),
            prog,
            Stroke::new(3.5, Color32::WHITE),
        );
        painter.text(
            pos2(sr.center().x, sr.top() - 12.0),
            Align2::CENTER_BOTTOM,
            format!("长按确认 {:.0}%", prog * 100.0),
            FontId::proportional(11.5),
            Color32::from_rgb(0xFF, 0xC4, 0xC8),
        );
    }

    // 3. Active IconSlot Drag-and-Drop Ghost Card
    if let Some(ref drag) = state.slot_drag
        && drag.dragging
    {
        let p = ui_to_screen_pos(img_rect, zoom, drag.current_ui);
        let ghost = Rect::from_center_size(p, vec2(62.0 * zoom, 62.0 * zoom));
        painter.rect_filled(
            ghost,
            CornerRadius::same(8),
            Color32::from_rgba_unmultiplied(0x25, 0x2C, 0x3A, 210),
        );
        painter.rect_stroke(
            ghost,
            CornerRadius::same(8),
            Stroke::new(2.0, ACCENT_GOLD),
            StrokeKind::Inside,
        );
        painter.text(
            ghost.center(),
            Align2::CENTER_CENTER,
            &drag.source_label,
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    }

    // 4. Expanding Click Ripples (`Ripple Pad` feel)
    for r in &state.ripples {
        let t = (now.duration_since(r.started_at).as_secs_f32() / 0.48).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let rad = (6.0 + r.max_radius_ui * ease) * zoom;
        let alpha = ((1.0 - t) * 200.0) as u8;
        let col = Color32::from_rgba_unmultiplied(r.color.r(), r.color.g(), r.color.b(), alpha);
        painter.circle_stroke(ui_to_screen_pos(img_rect, zoom, r.center_ui), rad, Stroke::new(2.2 * (1.0 - t * 0.5), col));
    }

    // 5. Sparkle Micro-Bursts (`Like Burst` feel)
    for b in &state.bursts {
        let t = (now.duration_since(b.started_at).as_secs_f32() / 0.56).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(2);
        let center = ui_to_screen_pos(img_rect, zoom, b.center_ui);
        let alpha = ((1.0 - t) * 235.0) as u8;
        let col = Color32::from_rgba_unmultiplied(b.color.r(), b.color.g(), b.color.b(), alpha);
        for i in 0..b.count {
            let ang = (i as f32 / b.count.max(1) as f32) * TAU + 0.35;
            let dist = (10.0 + 34.0 * ease) * zoom;
            let pt = pos2(center.x + ang.cos() * dist, center.y + ang.sin() * dist);
            let dot_r = (3.4 * (1.0 - t * 0.65) * zoom).clamp(1.2, 4.5);
            painter.circle_filled(pt, dot_r, col);
        }
    }

    // 6. Radar tactical pings
    for ping in &state.radar_pings {
        let t = (now.duration_since(ping.started_at).as_secs_f32() / 1.15).clamp(0.0, 1.0);
        let center = ui_to_screen_pos(img_rect, zoom, ping.center_ui);
        let alpha = ((1.0 - t) * 220.0) as u8;
        painter.circle_stroke(
            center,
            (4.0 + t * 28.0) * zoom,
            Stroke::new(2.0, Color32::from_rgba_unmultiplied(0x22, 0xD3, 0xEE, alpha)),
        );
    }
}

fn draw_radial_arc(painter: &egui::Painter, center: Pos2, radius: f32, frac: f32, stroke: Stroke) {
    let steps = 28usize;
    let max_step = ((steps as f32) * frac.clamp(0.0, 1.0)).ceil() as usize;
    if max_step < 1 {
        return;
    }
    let start_ang = -PI * 0.5;
    let mut prev = pos2(
        center.x + start_ang.cos() * radius,
        center.y + start_ang.sin() * radius,
    );
    for s in 1..=max_step {
        let f = (s as f32 / steps as f32).min(frac);
        let ang = start_ang + f * TAU;
        let cur = pos2(center.x + ang.cos() * radius, center.y + ang.sin() * radius);
        painter.line_segment([prev, cur], stroke);
        prev = cur;
    }
}

fn draw_hit_target_audit_overlay(
    painter: &egui::Painter,
    img_rect: Rect,
    zoom: f32,
    targets: &[InteractiveTarget],
    audit: &UsabilityAudit,
    device: DeviceProfile,
) {
    let tag_font = FontId::proportional(9.5);
    for t in targets {
        let sr = ui_to_screen_rect(img_rect, zoom, t.rect);
        let grade = grade_target_for_audit(t, device);
        let col = match grade {
            TargetSizeGrade::Good => GOOD_GREEN,
            TargetSizeGrade::Tight => WARN_AMBER,
            TargetSizeGrade::TooSmall => BAD_RED,
        };
        painter.rect_filled(
            sr,
            CornerRadius::same(3),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26),
        );
        painter.rect_stroke(sr, CornerRadius::same(3), Stroke::new(1.5, col), StrokeKind::Inside);

        let dim_txt = format!("{:.0}×{:.0}", t.rect.width, t.rect.height);
        let g = painter.layout_no_wrap(dim_txt, tag_font.clone(), Color32::WHITE);
        let tag_r = Rect::from_min_size(sr.min + vec2(2.0, 2.0), g.size() + vec2(5.0, 2.0));
        painter.rect_filled(
            tag_r,
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 205),
        );
        painter.galley(tag_r.min + vec2(2.5, 1.0), g, Color32::WHITE);
    }

    // Highlight cramped pairs with bright warning connector lines
    for (a, b) in &audit.crowded_lines {
        painter.line_segment(
            [ui_to_screen_pos(img_rect, zoom, *a), ui_to_screen_pos(img_rect, zoom, *b)],
            Stroke::new(2.0, Color32::from_rgba_unmultiplied(0xEF, 0x5A, 0x62, 210)),
        );
    }
}

/// Draw ergonomic Dual-Thumb reach arcs from bottom-left and bottom-right corners.
fn draw_thumb_reach_overlay(painter: &egui::Painter, img_rect: Rect) {
    let easy_r = img_rect.height() * 0.44;
    let stretch_r = img_rect.height() * 0.68;
    let corners = [
        (img_rect.left_bottom(), -PI * 0.5, 0.0),
        (img_rect.right_bottom(), -PI, -PI * 0.5),
    ];
    for (origin, a0, a1) in corners {
        draw_arc_fan(
            painter,
            origin,
            stretch_r,
            a0,
            a1,
            Stroke::new(1.6, Color32::from_rgba_unmultiplied(0xF4, 0xB4, 0x44, 150)),
        );
        draw_arc_fan(
            painter,
            origin,
            easy_r,
            a0,
            a1,
            Stroke::new(2.0, Color32::from_rgba_unmultiplied(0x36, 0xC9, 0x8A, 185)),
        );
    }
    let badge = Rect::from_min_size(img_rect.left_top() + vec2(10.0, 10.0), vec2(204.0, 22.0));
    painter.rect_filled(badge, CornerRadius::same(4), Color32::from_black_alpha(180));
    painter.text(
        badge.center(),
        Align2::CENTER_CENTER,
        "绿弧=单手轻松区 · 黄弧=伸展可达区",
        FontId::proportional(10.5),
        GOOD_GREEN,
    );
}

fn draw_arc_fan(painter: &egui::Painter, origin: Pos2, radius: f32, a0: f32, a1: f32, stroke: Stroke) {
    let steps = 24usize;
    let mut prev = pos2(origin.x + a0.cos() * radius, origin.y + a0.sin() * radius);
    for s in 1..=steps {
        let f = s as f32 / steps as f32;
        let a = a0 + (a1 - a0) * f;
        let cur = pos2(origin.x + a.cos() * radius, origin.y + a.sin() * radius);
        painter.line_segment([prev, cur], stroke);
        prev = cur;
    }
}

fn draw_click_trail_overlay(
    painter: &egui::Painter,
    img_rect: Rect,
    zoom: f32,
    trail: &VecDeque<[f32; 2]>,
) {
    let mut prev: Option<Pos2> = None;
    for (i, pt) in trail.iter().enumerate() {
        let sp = ui_to_screen_pos(img_rect, zoom, *pt);
        if let Some(p0) = prev {
            painter.line_segment(
                [p0, sp],
                Stroke::new(1.3, Color32::from_rgba_unmultiplied(0x46, 0xC8, 0xF5, 110)),
            );
        }
        painter.circle_filled(sp, 6.0, Color32::from_rgba_unmultiplied(0x46, 0xC8, 0xF5, 195));
        painter.text(
            sp,
            Align2::CENTER_CENTER,
            format!("{}", i + 1),
            FontId::proportional(9.0),
            Color32::from_rgb(0x0B, 0x0F, 0x16),
        );
        prev = Some(sp);
    }
}

fn draw_top_toast(painter: &egui::Painter, viewport: Rect, text: &str, accent: Color32, alpha: f32) {
    let a = (alpha.clamp(0.0, 1.0) * 235.0) as u8;
    let fg = Color32::from_rgba_unmultiplied(245, 248, 255, a);
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(12.0), fg);
    let pad = vec2(14.0, 6.0);
    let size = galley.size() + pad * 2.0;
    let pill = Rect::from_center_size(pos2(viewport.center().x, viewport.top() + 26.0), size);
    painter.rect_filled(
        pill,
        CornerRadius::same(14),
        Color32::from_rgba_unmultiplied(0x13, 0x16, 0x1E, a),
    );
    painter.rect_stroke(
        pill,
        CornerRadius::same(14),
        Stroke::new(1.5, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), a)),
        StrokeKind::Inside,
    );
    painter.galley(pill.min + pad, galley, fg);
}

fn draw_playtest_bottom_pill(
    painter: &egui::Painter,
    viewport: Rect,
    logical_px: Vec2,
    zoom: f32,
    state: &PlaytestState,
    last_bake_ms: f32,
    is_baking: bool,
) {
    let status = if is_baking {
        "画面更新中…".to_owned()
    } else if last_bake_ms > 0.0 {
        format!("{last_bake_ms:.0} ms")
    } else {
        "就绪".to_owned()
    };
    let text = format!(
        "实机体验 · {}  |  {:.0}×{:.0} px ({:.0}%)  |  实用性 {}/100  |  已交互 {}/{}  |  {}  |  滚轮缩放 · 中键平移 · Esc 返回编辑",
        state.device.label_zh(),
        logical_px.x,
        logical_px.y,
        zoom * 100.0,
        state.audit.usability_score,
        state.tested_keys.len().min(state.audit.total_targets),
        state.audit.total_targets,
        status,
    );
    let fg = Color32::from_rgb(0xC2, 0xCC, 0xDC);
    let galley = painter.layout_no_wrap(text, FontId::proportional(11.0), fg);
    let pad = vec2(10.0, 4.0);
    let size = galley.size() + pad * 2.0;
    let pill = Rect::from_min_size(
        pos2(viewport.left() + 10.0, viewport.bottom() - size.y - 8.0),
        size,
    );
    painter.rect_filled(
        pill,
        CornerRadius::same(5),
        Color32::from_rgba_unmultiplied(0x12, 0x15, 0x1C, 224),
    );
    painter.rect_stroke(
        pill,
        CornerRadius::same(5),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x36, 0xC9, 0x8A, 110)),
        StrokeKind::Inside,
    );
    painter.galley(pill.min + pad, galley, fg);
}

// ---------------------------------------------------------------------------
// Keyboard & Spec Sandbox Helpers
// ---------------------------------------------------------------------------

fn handle_playtest_keyboard(
    ui: &Ui,
    state: &mut PlaytestState,
    spec: &mut UISpec,
    targets: &[InteractiveTarget],
    out: &mut PlaytestCanvasOut,
) {
    let mut esc = false;
    let mut tab_next = false;
    let mut tab_prev = false;
    let mut trigger_focused = false;
    let mut reset_key = false;
    let mut num_slot: Option<usize> = None;

    ui.ctx().input_mut(|i| {
        if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
            esc = true;
        }
        if i.consume_key(egui::Modifiers::SHIFT, Key::Tab) {
            tab_prev = true;
        } else if i.consume_key(egui::Modifiers::NONE, Key::Tab) {
            tab_next = true;
        }
        if i.consume_key(egui::Modifiers::NONE, Key::Enter)
            || i.consume_key(egui::Modifiers::NONE, Key::Space)
        {
            trigger_focused = true;
        }
        if i.consume_key(egui::Modifiers::NONE, Key::R) {
            reset_key = true;
        }
        let digit_keys = [
            (Key::Num1, 1usize),
            (Key::Num2, 2),
            (Key::Num3, 3),
            (Key::Num4, 4),
            (Key::Num5, 5),
            (Key::Num6, 6),
            (Key::Num7, 7),
            (Key::Num8, 8),
            (Key::Num9, 9),
        ];
        for (k, ord) in digit_keys {
            if i.consume_key(egui::Modifiers::NONE, k) {
                num_slot = Some(ord);
                break;
            }
        }
    });

    if esc {
        out.command = PlaytestCommand::ExitToEdit;
        return;
    }
    if reset_key {
        out.command = PlaytestCommand::ResetSandbox;
        return;
    }
    if !targets.is_empty() {
        if tab_next {
            let next = state
                .focused_index
                .map(|i| (i + 1) % targets.len())
                .unwrap_or(0);
            state.focused_index = Some(next);
            if let Some(t) = targets.get(next) {
                state.push_toast(format!("键盘焦点 → [{}] {}", t.badge, t.label), ACCENT_CYAN);
            }
        } else if tab_prev {
            let prev = state
                .focused_index
                .map(|i| if i == 0 { targets.len() - 1 } else { i - 1 })
                .unwrap_or(targets.len() - 1);
            state.focused_index = Some(prev);
            if let Some(t) = targets.get(prev) {
                state.push_toast(format!("键盘焦点 → [{}] {}", t.badge, t.label), ACCENT_CYAN);
            }
        }
        if trigger_focused
            && let Some(idx) = state.focused_index
            && let Some(target) = targets.get(idx).cloned()
        {
            let center = [
                target.rect.x + target.rect.width * 0.5,
                target.rect.y + target.rect.height * 0.5,
            ];
            if state.activate_target(spec, &target, center, false) {
                out.spec_mutated = true;
            }
        }
    }
    if let Some(ord) = num_slot
        && let Some(target) = targets
            .iter()
            .find(|t| matches!(t.kind, InteractiveKind::IconSlot { slot_ordinal } if slot_ordinal == ord))
            .cloned()
    {
        let center = [
            target.rect.x + target.rect.width * 0.5,
            target.rect.y + target.rect.height * 0.5,
        ];
        if state.activate_target(spec, &target, center, true) {
            out.spec_mutated = true;
        }
    }
}

fn slider_fraction_from_x(r: UiRect, x: f32, full_track: bool) -> f32 {
    if full_track {
        return ((x - r.x) / r.width.max(1.0)).clamp(0.0, 1.0);
    }
    // Matches `crowns_widgets::render_slider` horizontal track footprint (right half of row).
    let track_l = r.x + r.width * 0.42;
    let track_r = (r.x + r.width - 54.0).max(track_l + 24.0);
    ((x - track_l) / (track_r - track_l).max(1.0)).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// CraftSVG Mode 2 Skinned Panel Classification & Live Interaction Drivers
// ---------------------------------------------------------------------------

fn first_ornament_filename_lower(skin: &NodeSkin) -> String {
    skin.ornaments
        .iter()
        .filter_map(|o| o.path.as_deref())
        .next()
        .and_then(|p| Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Returns `true` when `id` starts with or contains `marker` followed exclusively by ASCII digits
/// (e.g., `matches_suffix_digits("set_st0", "_st") == true`, `matches_suffix_digits("bag_s14", "bag_s") == true`).
fn matches_suffix_digits(id: &str, marker: &str) -> bool {
    let Some(pos) = id.find(marker) else {
        return false;
    };
    let tail = &id[(pos + marker.len())..];
    !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit())
}

fn classify_skinned_panel(
    raw_id: &str,
    skin: &NodeSkin,
    rect: UiRect,
    slot_counter: &mut usize,
) -> Option<(InteractiveKind, &'static str, UiRect)> {
    if !skin.has_ornaments() && !skin.has_nine_slice_bg() && !skin.has_svg_skin() {
        return None;
    }
    if rect.width < 16.0 || rect.height < 16.0 || rect.width > 760.0 || rect.height > 240.0 {
        return None;
    }
    let id = raw_id.trim().to_ascii_lowercase();
    if id.is_empty() {
        return None;
    }
    let orn = first_ornament_filename_lower(skin);

    // 1. Explicitly exclude non-interactive chrome, props, backdrops, and sub-element overlays.
    let non_interactive_tokens = [
        "backdrop", "_bg", "_wood", "_board", "_page", "_thatch", "_plaque", "_ribbon",
        "_rib", "_lantern", "_barrel", "_surfboard", "_div", "_dot", "_label", "_crown",
        "_hmr", "_icon", "_badge", "_aff", "_pcard", "_loc", "_rest", "_box", "_cost",
        "_header", "_frame", "_scrim", "_vignette", "_shadow", "_fill", "_knob",
        "event_card", "title_", "section_", "_prog_f",
    ];
    if non_interactive_tokens.iter().any(|tok| id.contains(tok)) {
        return None;
    }
    if matches_suffix_digits(&id, "_sf")
        || matches_suffix_digits(&id, "_sk")
        || matches_suffix_digits(&id, "_ic")
        || matches_suffix_digits(&id, "_hic")
        || matches_suffix_digits(&id, "_tr")
        || matches_suffix_digits(&id, "_rb")
        || matches_suffix_digits(&id, "bag_q")
    {
        return None;
    }

    // 2. Close button (`jnl_btn_close`, `bag_btn_close`, `set_btn_close`, etc.)
    if id.ends_with("_close") || id.contains("btn_close") || orn.contains("close_") {
        return Some((InteractiveKind::PanelClose, "关闭", rect));
    }

    // 3. Skinned ToggleSwitch (`set_ts0`, `set_ts1`, `cht_tog`, or `sw_on.svg`/`sw_off.svg`)
    if orn.contains("sw_on")
        || orn.contains("sw_off")
        || id.contains("_toggle")
        || id.ends_with("_tog")
        || matches_suffix_digits(&id, "_ts")
    {
        return Some((InteractiveKind::ToggleSwitch, "开关", rect));
    }

    // 4. Skinned Slider (`set_st0..3` or `*slider*`)
    if id.contains("slider") || matches_suffix_digits(&id, "_st") {
        return Some((InteractiveKind::Slider { full_track: true }, "滑条", rect));
    }

    // 5. Skinned ProgressBar (`jnl_prog_t`, `hud_xp_bar`, `hud_q1_bar`)
    if id.contains("_prog_t")
        || ((id.ends_with("_xp_bar")
            || id.ends_with("_hp_bar")
            || id.ends_with("_mp_bar")
            || id.ends_with("_bar"))
            && !id.contains("nav_bar")
            && !id.contains("hotbar")
            && !id.contains("title_bar")
            && !id.contains("tab_bar"))
    {
        return Some((InteractiveKind::ProgressBar, "进度", rect));
    }

    // 6. Skinned Tabs (`jnl_tab_all/prog/claim`, `cht_t0..3`)
    if id.contains("_tab_")
        || id.ends_with("_tab")
        || matches_suffix_digits(&id, "_tab")
        || matches_suffix_digits(&id, "cht_t")
    {
        let group = if let Some(pos) = id.find("_tab") {
            id[..pos + 4].to_owned()
        } else if id.starts_with("cht_t") {
            "cht_t".to_owned()
        } else {
            "skinned_tab".to_owned()
        };
        return Some((InteractiveKind::SkinnedTab { group }, "标签", rect));
    }

    // 7. Skinned Inventory / Hotbar / Reward Slots (`bag_s0..26`, `bag_h0..8`, `hud_qslot_1..5`, `jnl_rw0..2`)
    if orn.contains("_slot_")
        || id.contains("_slot")
        || id.contains("_qslot_")
        || matches_suffix_digits(&id, "bag_s")
        || matches_suffix_digits(&id, "bag_h")
        || matches_suffix_digits(&id, "_rw")
    {
        *slot_counter += 1;
        return Some((
            InteractiveKind::IconSlot {
                slot_ordinal: *slot_counter,
            },
            "槽位",
            rect,
        ));
    }

    // 8. Skinned Action / Nav Buttons (`jnl_cta_*`, `set_b1..4`, `set_go`, `set_bk`, `hud_btn_*`, `hud_nav_*`, `cok_cta`, `cht_send`)
    if id.contains("_btn_")
        || id.ends_with("_btn")
        || id.contains("_cta")
        || id.contains("_nav_")
        || id.ends_with("_gbtn")
        || id.ends_with("_send")
        || id.ends_with("_gear")
        || id.ends_with("_go")
        || id.ends_with("_bk")
        || matches_suffix_digits(&id, "set_b")
        || matches_suffix_digits(&id, "_btn")
    {
        let variant = if id.contains("danger")
            || id.contains("delete")
            || id.contains("quit")
            || id.contains("reset")
            || id.ends_with("_bk")
        {
            ButtonVariant::Danger
        } else if id.contains("cta")
            || id.ends_with("_go")
            || id.ends_with("_send")
            || id.contains("primary")
            || id.contains("claim")
            || id.contains("buy")
            || id.contains("confirm")
        {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        return Some((
            InteractiveKind::Button {
                variant,
                disabled: false,
            },
            "按钮",
            rect,
        ));
    }

    // 9. Skinned Quest / Recipe / Checklist List Rows (`jnl_q1..4`, `jnl_r0..1`, `cok_r0..5`)
    if (matches_suffix_digits(&id, "jnl_q")
        || matches_suffix_digits(&id, "jnl_r")
        || matches_suffix_digits(&id, "cok_r")
        || id.contains("_quest_")
        || id.contains("_row_")
        || id.contains("_item_"))
        && rect.width >= 180.0
        && rect.height >= 34.0
    {
        return Some((
            InteractiveKind::ListItem { has_action: false },
            "条目",
            rect,
        ));
    }

    None
}

fn find_skinned_slider_knob_rect(
    parent_overlay: Option<(&[AnchorItem], &[LayoutNode])>,
    track_id: &str,
) -> Option<UiRect> {
    let (items, lns) = parent_overlay?;
    let knob_id = track_id.replace("_st", "_sk");
    if knob_id == track_id {
        return None;
    }
    for (idx, item) in items.iter().enumerate() {
        if item.node.id().eq_ignore_ascii_case(&knob_id)
            && let Some(kln) = lns.get(idx)
        {
            return Some(kln.rect);
        }
    }
    None
}

fn resolve_skinned_display_label(
    parent_overlay: Option<(&[AnchorItem], &[LayoutNode])>,
    id: &str,
    title: Option<&str>,
    rect: UiRect,
    kind: &InteractiveKind,
) -> String {
    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        return t.trim().to_owned();
    }
    if let Some((items, lns)) = parent_overlay {
        let mut inside_best: Option<(f32, String)> = None;
        let mut row_left_best: Option<(f32, String)> = None;
        let cy = rect.y + rect.height * 0.5;
        for (idx, item) in items.iter().enumerate() {
            let UINode::Label { text, .. } = item.node.as_ref() else {
                continue;
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some(lln) = lns.get(idx) else {
                continue;
            };
            let lr = lln.rect;
            let lcx = lr.x + lr.width * 0.5;
            let lcy = lr.y + lr.height * 0.5;
            if lcx >= rect.x - 4.0
                && lcx <= rect.x + rect.width + 4.0
                && lcy >= rect.y - 4.0
                && lcy <= rect.y + rect.height + 4.0
            {
                let dist = (lcy - cy).abs() + (lcx - (rect.x + rect.width * 0.5)).abs() * 0.2;
                if inside_best.as_ref().is_none_or(|(best_d, _)| dist < *best_d) {
                    inside_best = Some((dist, trimmed.to_owned()));
                }
            } else if matches!(kind, InteractiveKind::Slider { .. } | InteractiveKind::ToggleSwitch)
                && (lcy - cy).abs() <= 24.0
                && lr.x < rect.x
            {
                let gap = rect.x - (lr.x + lr.width);
                if (-12.0..=140.0).contains(&gap) {
                    let score = gap.abs() + (lcy - cy).abs() * 2.0;
                    if row_left_best.as_ref().is_none_or(|(best_d, _)| score < *best_d) {
                        row_left_best = Some((score, trimmed.to_owned()));
                    }
                }
            }
        }
        if let Some((_, txt)) = inside_best {
            return txt;
        }
        if let Some((_, txt)) = row_left_best {
            return txt;
        }
    }
    let low = id.to_ascii_lowercase();
    if low.ends_with("_close") || low.contains("btn_close") {
        "关闭弹窗 (×)".to_owned()
    } else if low.ends_with("_go") {
        "保存并继续".to_owned()
    } else if low.ends_with("_bk") {
        "返回 / 退出".to_owned()
    } else if low.ends_with("_send") {
        "发送消息".to_owned()
    } else if low.ends_with("_gear") {
        "设置".to_owned()
    } else {
        id.to_owned()
    }
}

fn toggle_skinned_switch_ornament(skin: &mut Option<NodeSkin>) -> Option<bool> {
    let sk = skin.as_mut()?;
    for orn in &mut sk.ornaments {
        let Some(path) = orn.path.as_mut() else {
            continue;
        };
        if path.contains("sw_on") {
            let alt = path.replace("sw_on", "sw_off");
            if Path::new(&alt).exists() {
                *path = alt;
                return Some(false);
            }
        } else if path.contains("sw_off") {
            let alt = path.replace("sw_off", "sw_on");
            if Path::new(&alt).exists() {
                *path = alt;
                return Some(true);
            }
        }
    }
    None
}

fn select_skinned_slot_ornament(root: &mut UINode, target_path: &[usize]) -> bool {
    let Some((&target_idx, parent_path)) = target_path.split_last() else {
        return false;
    };
    let Some(UINode::AnchorOverlay { items, .. }) = node_at_mut(root, parent_path) else {
        return false;
    };
    let mut sel_path_candidate: Option<String> = None;
    let mut idle_path_candidate: Option<String> = None;
    for item in items.iter() {
        if let UINode::Panel {
            skin: Some(sk), ..
        } = item.node.as_ref()
        {
            for o in &sk.ornaments {
                if let Some(p) = o.path.as_deref() {
                    if p.contains("slot_sel") {
                        sel_path_candidate = Some(p.to_owned());
                        let idle = p.replace("slot_sel", "slot_idle");
                        if Path::new(&idle).exists() {
                            idle_path_candidate = Some(idle);
                        }
                    } else if p.contains("slot_idle") {
                        idle_path_candidate = Some(p.to_owned());
                        let sel = p.replace("slot_idle", "slot_sel");
                        if Path::new(&sel).exists() {
                            sel_path_candidate = Some(sel);
                        }
                    }
                }
            }
        }
    }
    let (Some(sel_p), Some(idle_p)) = (sel_path_candidate, idle_path_candidate) else {
        return false;
    };
    let mut mutated = false;
    for (idx, item) in items.iter_mut().enumerate() {
        if let UINode::Panel {
            skin: Some(sk), ..
        } = item.node.as_mut()
        {
            for o in &mut sk.ornaments {
                if let Some(p) = o.path.as_mut()
                    && (p.contains("slot_sel") || p.contains("slot_idle"))
                {
                    let desired = if idx == target_idx { &sel_p } else { &idle_p };
                    if p != desired {
                        *p = desired.clone();
                        mutated = true;
                    }
                }
            }
        }
    }
    mutated
}

fn dismiss_overlapping_skinned_dot(root: &mut UINode, target_path: &[usize], rect: UiRect) -> bool {
    let Some((_, parent_path)) = target_path.split_last() else {
        return false;
    };
    let Some(UINode::AnchorOverlay { items, .. }) = node_at_mut(root, parent_path) else {
        return false;
    };
    let mut mutated = false;
    for item in items.iter_mut() {
        let id = item.node.id().to_ascii_lowercase();
        if !id.contains("_dot") {
            continue;
        }
        let w = match item.width {
            SizeSpec::Fixed(v) => v,
            _ => 16.0,
        };
        let h = match item.height {
            SizeSpec::Fixed(v) => v,
            _ => 16.0,
        };
        let cx = item.offset_x + w * 0.5;
        let cy = item.offset_y + h * 0.5;
        if cx >= rect.x - 16.0
            && cx <= rect.x + rect.width + 16.0
            && cy >= rect.y - 16.0
            && cy <= rect.y + rect.height + 16.0
            && let UINode::Panel {
                skin: Some(sk), ..
            } = item.node.as_mut()
        {
            for o in &mut sk.ornaments {
                if o.opacity > 0.01 {
                    o.opacity = 0.0;
                    mutated = true;
                }
            }
        }
    }
    mutated
}

fn apply_skinned_slider_value(root: &mut UINode, path: &[usize], clamped: f32) -> bool {
    let Some((&track_idx, parent_path)) = path.split_last() else {
        return false;
    };
    let Some(UINode::AnchorOverlay { items, .. }) = node_at_mut(root, parent_path) else {
        return false;
    };
    let Some(track_item) = items.get(track_idx) else {
        return false;
    };
    let track_id = track_item.node.id().to_owned();
    let track_x = track_item.offset_x;
    let track_w = match track_item.width {
        SizeSpec::Fixed(w) if w > 1.0 => w,
        _ => return false,
    };
    let fill_id = track_id.replace("_st", "_sf");
    let knob_id = track_id.replace("_st", "_sk");
    if fill_id == track_id && knob_id == track_id {
        return false;
    }
    let mut changed = false;
    for item in items.iter_mut() {
        let cur_id = item.node.id();
        if cur_id.eq_ignore_ascii_case(&fill_id) {
            let max_fill = (track_w - 4.0).max(16.0);
            item.width = SizeSpec::Fixed((max_fill * clamped).clamp(12.0, max_fill));
            changed = true;
        } else if cur_id.eq_ignore_ascii_case(&knob_id) {
            let knob_w = match item.width {
                SizeSpec::Fixed(w) => w,
                _ => 32.0,
            };
            let travel = (track_w - knob_w).max(1.0);
            item.offset_x = track_x + travel * clamped;
            changed = true;
        }
    }
    changed
}

fn apply_skinned_progress_value(root: &mut UINode, path: &[usize], clamped: f32) -> bool {
    let Some((&track_idx, parent_path)) = path.split_last() else {
        return false;
    };
    let Some(UINode::AnchorOverlay { items, .. }) = node_at_mut(root, parent_path) else {
        return false;
    };
    let Some(track_item) = items.get(track_idx) else {
        return false;
    };
    let track_id = track_item.node.id().to_owned();
    let track_w = match track_item.width {
        SizeSpec::Fixed(w) if w > 1.0 => w,
        _ => return false,
    };
    let fill_id = track_id.replace("_prog_t", "_prog_f");
    if fill_id == track_id {
        return false;
    }
    let mut changed = false;
    for item in items.iter_mut() {
        if item.node.id().eq_ignore_ascii_case(&fill_id) {
            let max_fill = (track_w - 4.0).max(12.0);
            item.width = SizeSpec::Fixed((max_fill * clamped).clamp(12.0, max_fill));
            changed = true;
        }
    }
    changed
}

fn reset_pressed_buttons(node: &mut UINode) -> bool {
    let mut changed = false;
    if let UINode::Button {
        state,
        widget_state,
        ..
    } = node
    {
        if *state == InteractionState::Pressed {
            *state = InteractionState::Normal;
            changed = true;
        }
        if *widget_state == Some(WidgetInteractionState::Pressed) {
            *widget_state = None;
            changed = true;
        }
    }
    if let Some(kids) = node_children_mut(node) {
        match kids {
            super::ops::NodeChildrenMut::Nodes(v) => {
                for c in v {
                    changed |= reset_pressed_buttons(c);
                }
            }
            super::ops::NodeChildrenMut::AnchorItems(v) => {
                for it in v {
                    changed |= reset_pressed_buttons(&mut it.node);
                }
            }
            super::ops::NodeChildrenMut::DockPanes(v) => {
                for p in v {
                    changed |= reset_pressed_buttons(&mut p.node);
                }
            }
        }
    }
    changed
}

fn clear_sibling_slot_focus(root: &mut UINode, target_path: &[usize]) {
    let Some((_, parent_path)) = target_path.split_last() else {
        return;
    };
    if let Some(parent) = node_at_mut(root, parent_path)
        && let Some(kids) = node_children_mut(parent)
    {
        let clear = |n: &mut UINode| {
            if let UINode::IconSlot { interaction_state, .. } = n
                && *interaction_state == WidgetInteractionState::Focus
            {
                *interaction_state = WidgetInteractionState::Default;
            }
        };
        match kids {
            super::ops::NodeChildrenMut::Nodes(v) => v.iter_mut().for_each(clear),
            super::ops::NodeChildrenMut::AnchorItems(v) => v.iter_mut().for_each(|i| clear(&mut i.node)),
            super::ops::NodeChildrenMut::DockPanes(v) => v.iter_mut().for_each(|p| clear(&mut p.node)),
        }
    }
}

fn select_list_item_radio(root: &mut UINode, target_path: &[usize]) -> bool {
    let mut touched_primitive = false;
    if let Some((&child_idx, parent_path)) = target_path.split_last()
        && let Some(parent) = node_at_mut(root, parent_path)
        && let Some(kids) = node_children_mut(parent)
    {
        let mut apply = |idx: usize, n: &mut UINode| {
            if let UINode::ListItem { selected, .. } = n {
                *selected = idx == child_idx;
                touched_primitive = true;
            }
        };
        match kids {
            super::ops::NodeChildrenMut::Nodes(v) => {
                for (i, c) in v.iter_mut().enumerate() {
                    apply(i, c);
                }
            }
            super::ops::NodeChildrenMut::AnchorItems(v) => {
                for (i, c) in v.iter_mut().enumerate() {
                    apply(i, &mut c.node);
                }
            }
            super::ops::NodeChildrenMut::DockPanes(v) => {
                for (i, c) in v.iter_mut().enumerate() {
                    apply(i, &mut c.node);
                }
            }
        }
    }
    touched_primitive
}

/// Swap item contents between two `IconSlot` widgets (or CraftSVG skinned slots inside an
/// `AnchorOverlay`) during live Drag-and-Drop playtesting.
pub fn swap_icon_slots(root: &mut UINode, path_a: &[usize], path_b: &[usize]) -> bool {
    if path_a == path_b {
        return false;
    }
    // 1. Primitive `UINode::IconSlot` swap
    if let (
        Some(UINode::IconSlot {
            rarity: ra,
            badge: ba,
            emblem: ea,
            label: la,
            stamp_key: sa,
            alert_dot: aa,
            ..
        }),
        Some(UINode::IconSlot {
            rarity: rb,
            badge: bb,
            emblem: eb,
            label: lb,
            stamp_key: sb,
            alert_dot: ab,
            ..
        }),
    ) = (node_at(root, path_a).cloned(), node_at(root, path_b).cloned())
    {
        if let Some(UINode::IconSlot {
            rarity,
            badge,
            emblem,
            label,
            stamp_key,
            alert_dot,
            ..
        }) = node_at_mut(root, path_a)
        {
            *rarity = rb;
            *badge = bb;
            *emblem = eb;
            *label = lb;
            *stamp_key = sb;
            *alert_dot = ab;
        }
        if let Some(UINode::IconSlot {
            rarity,
            badge,
            emblem,
            label,
            stamp_key,
            alert_dot,
            ..
        }) = node_at_mut(root, path_b)
        {
            *rarity = ra;
            *badge = ba;
            *emblem = ea;
            *label = la;
            *stamp_key = sa;
            *alert_dot = aa;
        }
        return true;
    }

    // 2. CraftSVG Mode 2 skinned slots inside the same `AnchorOverlay`:
    //    translate companion icon & quantity badge overlays cleanly between slot A and slot B!
    let (Some((&idx_a, parent_a)), Some((&idx_b, parent_b))) =
        (path_a.split_last(), path_b.split_last())
    else {
        return false;
    };
    if parent_a != parent_b {
        return false;
    }
    let Some(UINode::AnchorOverlay { items, .. }) = node_at_mut(root, parent_a) else {
        return false;
    };
    let (Some(slot_a), Some(slot_b)) = (items.get(idx_a), items.get(idx_b)) else {
        return false;
    };
    let rect_of = |it: &AnchorItem| -> UiRect {
        let w = match it.width {
            SizeSpec::Fixed(v) => v,
            _ => 80.0,
        };
        let h = match it.height {
            SizeSpec::Fixed(v) => v,
            _ => 80.0,
        };
        UiRect {
            x: it.offset_x,
            y: it.offset_y,
            width: w,
            height: h,
        }
    };
    let ra = rect_of(slot_a);
    let rb = rect_of(slot_b);
    let dx = rb.x - ra.x;
    let dy = rb.y - ra.y;

    let is_companion_overlay = |idx: usize, it: &AnchorItem| -> bool {
        if idx == idx_a || idx == idx_b {
            return false;
        }
        let id = it.node.id().to_ascii_lowercase();
        matches_suffix_digits(&id, "_ic")
            || matches_suffix_digits(&id, "_hic")
            || matches_suffix_digits(&id, "bag_q")
            || id.contains("_icon")
            || id.contains("_badge")
    };
    let mut in_a = Vec::new();
    let mut in_b = Vec::new();
    for (idx, it) in items.iter().enumerate() {
        if !is_companion_overlay(idx, it) {
            continue;
        }
        let r = rect_of(it);
        let cx = r.x + r.width * 0.5;
        let cy = r.y + r.height * 0.5;
        if cx >= ra.x && cx <= ra.x + ra.width && cy >= ra.y && cy <= ra.y + ra.height {
            in_a.push(idx);
        } else if cx >= rb.x && cx <= rb.x + rb.width && cy >= rb.y && cy <= rb.y + rb.height {
            in_b.push(idx);
        }
    }
    if in_a.is_empty() && in_b.is_empty() {
        return false;
    }
    for idx in in_a {
        if let Some(it) = items.get_mut(idx) {
            it.offset_x += dx;
            it.offset_y += dy;
        }
    }
    for idx in in_b {
        if let Some(it) = items.get_mut(idx) {
            it.offset_x -= dx;
            it.offset_y -= dy;
        }
    }
    true
}

/// Shift every `ProgressBar` (and skinned CraftSVG `*_prog_f` fill bar) by `delta_pct` percentage points.
pub fn bump_all_progress_bars(node: &mut UINode, delta_pct: i32) -> bool {
    let mut changed = false;
    match node {
        UINode::ProgressBar { value, label, .. } => {
            let next = (*value + (delta_pct as f32) / 100.0).clamp(0.0, 1.0);
            if (next - *value).abs() > 1e-4 {
                *value = next;
                if let Some(lbl) = label.as_mut()
                    && lbl.contains('%')
                {
                    *lbl = format!("{:.0}%", next * 100.0);
                }
                changed = true;
            }
        }
        UINode::AnchorOverlay { items, .. } => {
            let track_widths: HashMap<String, f32> = items
                .iter()
                .filter_map(|it| {
                    let id = it.node.id().to_ascii_lowercase();
                    if id.contains("_prog_t")
                        && let SizeSpec::Fixed(w) = it.width
                    {
                        Some((id.replace("_prog_t", "_prog_f"), (w - 4.0).max(16.0)))
                    } else {
                        None
                    }
                })
                .collect();
            for it in items.iter_mut() {
                let id = it.node.id().to_ascii_lowercase();
                if let Some(&max_w) = track_widths.get(&id)
                    && let SizeSpec::Fixed(cur_w) = it.width
                {
                    let cur_frac = (cur_w / max_w).clamp(0.0, 1.0);
                    let next_frac = (cur_frac + (delta_pct as f32) / 100.0).clamp(0.04, 1.0);
                    it.width = SizeSpec::Fixed((max_w * next_frac).max(12.0));
                    changed = true;
                }
            }
        }
        _ => {}
    }
    visit_children_mut(node, &mut |c| {
        changed |= bump_all_progress_bars(c, delta_pct);
    });
    changed
}

fn set_all_progress_bars(node: &mut UINode, next_val: f32) -> bool {
    let mut changed = false;
    match node {
        UINode::ProgressBar { value, label, .. } => {
            let clamped = next_val.clamp(0.05, 0.98);
            *value = clamped;
            if let Some(lbl) = label.as_mut()
                && lbl.contains('%')
            {
                *lbl = format!("{:.0}%", clamped * 100.0);
            }
            changed = true;
        }
        UINode::AnchorOverlay { items, .. } => {
            let track_widths: HashMap<String, f32> = items
                .iter()
                .filter_map(|it| {
                    let id = it.node.id().to_ascii_lowercase();
                    if id.contains("_prog_t")
                        && let SizeSpec::Fixed(w) = it.width
                    {
                        Some((id.replace("_prog_t", "_prog_f"), (w - 4.0).max(16.0)))
                    } else {
                        None
                    }
                })
                .collect();
            let clamped = next_val.clamp(0.05, 0.98);
            for it in items.iter_mut() {
                let id = it.node.id().to_ascii_lowercase();
                if let Some(&max_w) = track_widths.get(&id) {
                    it.width = SizeSpec::Fixed((max_w * clamped).max(12.0));
                    changed = true;
                }
            }
        }
        _ => {}
    }
    visit_children_mut(node, &mut |c| {
        changed |= set_all_progress_bars(c, next_val);
    });
    changed
}

fn expand_string_145(s: &str) -> String {
    if s.trim().is_empty() {
        return s.to_owned();
    }
    let chars: Vec<char> = s.chars().collect();
    let extra = ((chars.len() as f32) * 0.45).ceil().max(2.0) as usize;
    let is_cjk = chars.iter().any(|c| *c as u32 >= 0x4E00);
    let mut out = s.to_owned();
    if is_cjk {
        let filler = ['扩', '展', '压', '测', '文', '案', '加', '长'];
        for i in 0..extra.min(8) {
            out.push(filler[i % filler.len()]);
        }
    } else {
        out.push(' ');
        let pad = "extended";
        for ch in pad.chars().take(extra.min(8)) {
            out.push(ch);
        }
    }
    out
}

fn expand_node_text_recursive(node: &mut UINode) {
    match node {
        UINode::Button { label, .. } => *label = expand_string_145(label),
        UINode::Label { text, .. } => *text = expand_string_145(text),
        UINode::Badge { text, .. } => *text = expand_string_145(text),
        UINode::Panel { title: Some(t), .. } => *t = expand_string_145(t),
        UINode::TabBar { tabs, .. } => {
            for t in tabs {
                *t = expand_string_145(t);
            }
        }
        UINode::ToggleSwitch { label, .. } => *label = expand_string_145(label),
        UINode::Slider { label, .. } => *label = expand_string_145(label),
        UINode::ListItem { title, .. } => *title = expand_string_145(title),
        UINode::IconSlot { label: Some(l), .. } => *l = expand_string_145(l),
        _ => {}
    }
    visit_children_mut(node, &mut expand_node_text_recursive);
}

fn visit_children_mut(node: &mut UINode, f: &mut dyn FnMut(&mut UINode)) {
    if let Some(kids) = node_children_mut(node) {
        match kids {
            super::ops::NodeChildrenMut::Nodes(v) => {
                for c in v {
                    f(c);
                }
            }
            super::ops::NodeChildrenMut::AnchorItems(v) => {
                for it in v {
                    f(&mut it.node);
                }
            }
            super::ops::NodeChildrenMut::DockPanes(v) => {
                for p in v {
                    f(&mut p.node);
                }
            }
        }
    }
}

fn section_card(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PLAYTEST_CARD_BG)
        .stroke(Stroke::new(1.0, PLAYTEST_BORDER))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(11.5).color(TEXT_PRIMARY));
            ui.add_space(4.0);
            body(ui);
        });
}

fn metric_badge(ui: &mut Ui, text: &str, col: Color32) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 34))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 145)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label(RichText::new(text).size(10.0).color(col));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_ui_composer::{ScreenArchetype, compose_screen, evaluate_contrast, solve_layout, text::FontEngine, xianxia_chibi};

    #[test]
    fn playtest_sandbox_is_non_destructive_and_handles_tabs_toggles_and_slot_swaps() {
        let style = xianxia_chibi();
        let mut spec = compose_screen(ScreenArchetype::Settings, &style, 0);
        let original_json = spec.to_json_pretty().unwrap_or_default();
        let fonts = FontEngine::from_typography(&style.typography, &style.name);
        let layout = solve_layout(&spec, &style, &fonts);
        let contrast = evaluate_contrast(&spec, &style);

        let mut pt = PlaytestState::default();
        pt.enter(&spec, Some(&layout), Some(&contrast));
        assert!(pt.has_saved_snapshot());
        assert!(pt.audit.total_targets > 0);
        assert!(pt.audit.usability_score > 0);

        // Toggle text-stress expansion on and off losslessly!
        assert!(pt.toggle_text_stress(&mut spec));
        assert!(pt.text_stress_enabled);
        assert_ne!(spec.to_json_pretty().unwrap_or_default(), original_json);
        assert!(pt.toggle_text_stress(&mut spec));
        assert!(!pt.text_stress_enabled);
        assert_eq!(spec.to_json_pretty().unwrap_or_default(), original_json);

        // Trigger a live ToggleSwitch inside Settings and verify mutation + non-destructive restore on exit!
        let targets = collect_interactive_targets(&spec.root, &layout.root);
        let toggle = targets
            .iter()
            .find(|t| matches!(t.kind, InteractiveKind::ToggleSwitch))
            .cloned();
        assert!(toggle.is_some(), "Settings archetype should expose at least one ToggleSwitch");
        if let Some(tg) = toggle {
            let mutated = pt.trigger_target_by_path(&mut spec, &layout, &tg.path, 0);
            assert!(mutated);
            assert!(pt.tested_count() >= 1);
            assert_ne!(spec.to_json_pretty().unwrap_or_default(), original_json);
        }

        // Exiting Playtest restores original author spec 100% untouched!
        let restored = pt.exit_and_restore();
        assert!(restored.is_some());
        if let Some(orig) = restored {
            assert_eq!(orig.to_json_pretty().unwrap_or_default(), original_json);
        }
    }

    #[test]
    fn mobile_safe_area_audit_flags_notch_overlap_and_tiny_targets() {
        let tiny_btn = InteractiveTarget {
            path: vec![0, 1],
            sub_index: 0,
            key: "0.1#0".to_owned(),
            label: "微小关闭".to_owned(),
            badge: "按钮",
            rect: UiRect {
                x: 12.0,
                y: 300.0,
                width: 24.0,
                height: 24.0,
            },
            kind: InteractiveKind::Button {
                variant: ButtonVariant::Secondary,
                disabled: false,
            },
        };
        let audit = evaluate_usability_audit(&[tiny_btn], 1280.0, 720.0, DeviceProfile::MobileLandscape, None);
        assert_eq!(audit.too_small_targets, 1);
        assert_eq!(audit.safe_area_collisions, 1);
        assert!(audit.usability_score < 85);
        assert!(!audit.issues.is_empty());
    }

    #[test]
    fn detects_and_interacts_with_real_craftsvg_commercial_case011_controls() {
        let case_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../cases/011_peach_island_sunlit_full_ui");
        if !case_root.exists() {
            return;
        }
        let style = StyleDNA::from_json_file(&case_root.join("style.json"))
            .unwrap_or_else(|_| xianxia_chibi());
        let fonts = FontEngine::from_typography(&style.typography, &style.name);

        // 1. Journal screen: tabs, quest rows, checklist rows, reward slots, progress bar, CTAs, close
        let jnl_spec = UISpec::from_json_file(&case_root.join("screens/01_sunny_island_journal/spec.json"));
        assert!(jnl_spec.is_ok(), "Case 011 journal spec should parse");
        if let Ok(mut spec) = jnl_spec {
            let layout = solve_layout(&spec, &style, &fonts);
            let targets = collect_interactive_targets(&spec.root, &layout.root);
            assert!(
                targets.len() >= 12,
                "Expected >= 12 skinned interactive controls in Case 011 Journal, got {}",
                targets.len()
            );
            assert!(
                targets.iter().any(|t| matches!(t.kind, InteractiveKind::SkinnedTab { .. })),
                "Journal should expose skinned tabs"
            );
            assert!(bump_all_progress_bars(&mut spec.root, -15));
        }

        // 2. Backpack screen: 27 inventory slots + 9 hotbar slots + close + live slot drag swap!
        let bag_spec = UISpec::from_json_file(&case_root.join("screens/03_island_backpack/spec.json"));
        assert!(bag_spec.is_ok(), "Case 011 backpack spec should parse");
        if let Ok(mut spec) = bag_spec {
            let layout = solve_layout(&spec, &style, &fonts);
            let targets = collect_interactive_targets(&spec.root, &layout.root);
            let slots: Vec<&InteractiveTarget> = targets
                .iter()
                .filter(|t| matches!(t.kind, InteractiveKind::IconSlot { .. }))
                .collect();
            assert!(
                slots.len() >= 30,
                "Expected >= 30 skinned slots in Case 011 Backpack, got {}",
                slots.len()
            );
            if let (Some(a), Some(b)) = (slots.first(), slots.get(5)) {
                assert!(swap_icon_slots(&mut spec.root, &a.path, &b.path));
            }
        }

        // 3. Settings screen: 4 sliders + 2 switches + 6 buttons + close, and live switch flip!
        let set_spec = UISpec::from_json_file(&case_root.join("screens/05_island_settings/spec.json"));
        assert!(set_spec.is_ok(), "Case 011 settings spec should parse");
        if let Ok(mut spec) = set_spec {
            let layout = solve_layout(&spec, &style, &fonts);
            let targets = collect_interactive_targets(&spec.root, &layout.root);
            assert!(
                targets.len() >= 12,
                "Expected >= 12 skinned controls in Case 011 Settings, got {}",
                targets.len()
            );
            let sw = targets
                .iter()
                .find(|t| matches!(t.kind, InteractiveKind::ToggleSwitch))
                .cloned();
            assert!(sw.is_some(), "Settings should expose skinned toggle switches");
            if let Some(tg) = sw {
                let before = spec.to_json_pretty().unwrap_or_default();
                let mut pt = PlaytestState::default();
                pt.enter(&spec, Some(&layout), None);
                let mutated = pt.trigger_target_by_path(&mut spec, &layout, &tg.path, 0);
                assert!(mutated, "Clicking skinned toggle should swap sw_on.svg <-> sw_off.svg");
                assert_ne!(spec.to_json_pretty().unwrap_or_default(), before);
            }
        }
    }
}
