use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::craft_primitives::{ContourPolicy, SurfaceEdgeSpec, WidgetInteractionState};
use crate::error::Result;
use crate::node_skin::NodeSkin;

/// Axis sizing rule for Auto-Layout nodes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SizeSpec {
    /// Measure intrinsic content size automatically.
    #[default]
    Auto,
    /// Stretch to occupy remaining parent space proportionally to `weight`.
    Fill,
    /// Fixed size in logical pixels.
    Fixed(f32),
}

/// Cross-axis alignment inside containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
}

/// Main-axis distribution inside `Column` and `Row` containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
}

/// Four-sided padding in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Edges {
    #[serde(default)]
    pub top: f32,
    #[serde(default)]
    pub right: f32,
    #[serde(default)]
    pub bottom: f32,
    #[serde(default)]
    pub left: f32,
}

impl Edges {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    #[inline]
    pub const fn all(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    #[inline]
    pub const fn symmetric(vertical: f32, horizontal: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    #[inline]
    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    #[inline]
    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    #[inline]
    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

/// Shared layout parameters available on every `UINode`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutProps {
    #[serde(default)]
    pub width: SizeSpec,
    #[serde(default)]
    pub height: SizeSpec,
    #[serde(default)]
    pub padding: Edges,
    #[serde(default)]
    pub gap: f32,
    #[serde(default)]
    pub align: Align,
    #[serde(default)]
    pub justify: Justify,
    #[serde(default = "default_weight")]
    pub weight: f32,
    #[serde(default)]
    pub min_width: f32,
    #[serde(default)]
    pub min_height: f32,
    /// Optional UI-IR semantic node identifier preserved into `*_ui_bounds.json`.
    #[serde(default)]
    pub semantic_id: Option<String>,
    /// Optional runtime data-binding path (e.g. `"player.hp"`, `"track[0].mute"`).
    #[serde(default)]
    pub data_binding: Option<String>,
}

const fn default_weight() -> f32 {
    1.0
}

impl Default for LayoutProps {
    fn default() -> Self {
        Self {
            width: SizeSpec::Auto,
            height: SizeSpec::Auto,
            padding: Edges::ZERO,
            gap: 0.0,
            align: Align::Stretch,
            justify: Justify::Start,
            weight: 1.0,
            min_width: 0.0,
            min_height: 0.0,
            semantic_id: None,
            data_binding: None,
        }
    }
}

/// Semantic button visual hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Danger,
    Ghost,
}

/// Interactive visual state for buttons and interactive controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InteractionState {
    #[default]
    Normal,
    Hover,
    Pressed,
    Disabled,
}

/// Semantic fill theme for `ProgressBar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProgressStyle {
    Health,
    Mana,
    Energy,
    Xp,
    #[default]
    Accent,
}

/// RPG / Game item rarity coding for `IconSlot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemRarity {
    #[default]
    Common,
    Rare,
    Epic,
    Legendary,
}

/// Visual frame style for `IconSlot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SlotFrameStyle {
    /// Classic RPG rarity-colored sculpted slot frame (default, 100% backward-compatible).
    #[default]
    RpgRarity,
    /// Soft warm cream recessed tile (`#FFFBF0` -> `#F1DCC0`) with `1.8px` warm tan `#D6B486` border
    /// and no RPG rarity tint; only `ItemRarity::Legendary` adds a bright golden `#FFCB05` `3.2px` selection ring + glow.
    CleanCozy,
    /// Draws zero tile box/border — composites only the icon stamp/emblem plus optional badge/label/alert dot.
    Borderless,
    /// Cozy upward-arched eggshell/pebble card (`#FFFDF8` -> `#E9C79B`) with `2.8px` ink outline,
    /// subtle inner cream highlight, and top-rounded arch silhouette (`r_top = w*0.44, r_bot = 14px`).
    ArchTab,
}

/// Optional procedural vector emblem rendered inside an `IconSlot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SlotEmblem {
    #[default]
    Auto,
    Sword,
    Shield,
    Crystal,
    Potion,
    Core,
    Star,
    /// Q-version Chinese Xianxia jade elixir gourd / pill bottle (`聚灵丹`).
    ElixirGourd,
    /// Q-version Chinese Xianxia flying lotus sword (`青莲剑`).
    JadeSword,
    /// Q-version Chinese Daoist imperial talisman scroll (`御风符`).
    Talisman,
    /// Q-version Chinese Xianxia golden spirit lotus / elixir pill (`九转金丹`).
    SpiritLotus,
    /// Curved fantasy/leather winged boot silhouette.
    Boot,
    /// Diagonal wooden/crystal mage staff with glowing orb tip.
    Staff,
    /// Stylized RPG chestplate / robe tunic silhouette with shoulder pauldrons & collar.
    Armor,
    /// Ornate golden band with faceted top gem.
    Ring,
    /// Rolled parchment scroll with wooden rod ends & tied ribbon.
    Scroll,
    /// Faceted angular crystal/metal ore nugget cluster.
    Ore,
    /// Sharp esports lightning bolt — tactical flash/dash icon.
    Bolt,
    /// Crisp 4-tick tactical targeting reticle circle + center dot — ultimate/overdrive icon.
    Crosshair,
    /// Sleek forward double-chevron speed arrow — tactical dash icon.
    DashArrow,
    None,
}

/// Visual elevation mode for `Panel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PanelStyle {
    /// Primary elevated shell (renders as sculpted `HeroFrame` at root, or lifted card when nested).
    #[default]
    Elevated,
    /// Softly recessed well for slots, meters, and secondary trays.
    Recessed,
    /// Calm de-weighted inner content card with thin hairline/stitched border and zero outer drop shadow.
    SectionCard,
    /// Warm luminous focal banner card for top-level Hero/Guild/Character highlights.
    HeroBanner,
    /// Zero border/shadow frameless container with optional subtle tint (T6 minimalist & T5 workspace groups).
    Frameless,
    /// Clean 1px crisp border, flat surface, zero bevel/shadow (T5 DAW & T6 flat settings).
    Hairline,
    /// Full capsule pill with optional comic outer halo (T4 HUD & comic badges).
    FloatingPill,
    /// Comic dialogue panel with optional integrated pointer tail.
    SpeechBubble,
    /// Flush top/bottom pro desktop toolbar strip with crisp 1px edge divider.
    ToolbarStrip,
}

/// Optional pointer tail orientation for `PanelStyle::SpeechBubble`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BubbleTail {
    #[default]
    None,
    BottomLeft,
    BottomCenter,
    BottomRight,
    TopLeft,
    Left,
}

/// Nine-point anchor for free-positioned HUD / overlay clusters inside `AnchorOverlay`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnchorPoint {
    #[default]
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

/// Single anchored child inside an `AnchorOverlay`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnchorItem {
    #[serde(default)]
    pub anchor: AnchorPoint,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default)]
    pub width: SizeSpec,
    #[serde(default)]
    pub height: SizeSpec,
    /// Optional rotation angle in degrees around the anchored item's center (ideal for fanned cards
    /// and hand-inked tilted card stacks; `0.0` takes the fast orthogonal path).
    #[serde(default)]
    pub rotation_deg: f32,
    /// Optional intentional overlap group name (e.g., `"hand_fan"`). Siblings sharing the same
    /// group may overlap intentionally while preserving 7-layer z-masking and non-group overlap gates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap_group: Option<String>,
    pub node: Box<UINode>,
}

/// Split axis for `DockSplit` workspace containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SplitDirection {
    #[default]
    Horizontal,
    Vertical,
}

const fn default_divider_width() -> f32 {
    2.0
}

const fn default_pane_ratio() -> f32 {
    1.0
}

/// Single proportional pane inside a `DockSplit` container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockPane {
    #[serde(default = "default_pane_ratio")]
    pub ratio: f32,
    #[serde(default)]
    pub min_size: f32,
    pub node: Box<UINode>,
}

/// Inline styled text span (supporting color highlights and keycap pill badges) inside `RichText`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextSpan {
    pub text: String,
    #[serde(default)]
    pub color: Option<Color>,
    #[serde(default)]
    pub keycap_bg: Option<Color>,
}

const fn default_beats() -> u32 {
    16
}

/// Visual rendering style for `TimelineTrack` clip interiors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrackClipStyle {
    #[default]
    Waveform,
    MidiNotes,
    Percussion,
}

/// Audio/MIDI clip segment placed along a `TimelineTrack` lane (`start` & `duration` normalized `0.0..=1.0`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackClip {
    pub start: f32,
    pub duration: f32,
    pub label: String,
    #[serde(default)]
    pub color: Option<Color>,
}

/// Typographic hierarchy role for `Label`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LabelRole {
    Title,
    Subtitle,
    #[default]
    Body,
    Caption,
}

/// Text horizontal alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Declarative Game UI component tree node.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum UINode {
    Column {
        #[serde(default)]
        id: String,
        #[serde(default)]
        layout: LayoutProps,
        #[serde(default)]
        children: Vec<UINode>,
    },
    Row {
        #[serde(default)]
        id: String,
        /// Optional per-container skin (e.g. `SandwichDockSkin` with 3-slice rail + start/end slot anchors).
        #[serde(default)]
        skin: Option<NodeSkin>,
        #[serde(default)]
        layout: LayoutProps,
        #[serde(default)]
        children: Vec<UINode>,
    },
    Stack {
        #[serde(default)]
        id: String,
        #[serde(default)]
        layout: LayoutProps,
        #[serde(default)]
        children: Vec<UINode>,
    },
    Grid {
        #[serde(default)]
        id: String,
        columns: usize,
        #[serde(default)]
        layout: LayoutProps,
        #[serde(default)]
        children: Vec<UINode>,
    },
    Panel {
        #[serde(default)]
        id: String,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        panel_style: PanelStyle,
        #[serde(default)]
        nine_slice: bool,
        /// Optional explicit toggle for the straddling top-right close badge (`None` follows `StyleDNA.hierarchy`).
        #[serde(default)]
        close_button: Option<bool>,
        /// Optional per-node 3-slice/9-slice skin, ornaments, and flat color overrides.
        #[serde(default)]
        skin: Option<NodeSkin>,
        /// Optional comic speech-bubble pointer tail orientation (used with `PanelStyle::SpeechBubble`).
        #[serde(default)]
        bubble_tail: BubbleTail,
        #[serde(default)]
        layout: LayoutProps,
        #[serde(default)]
        children: Vec<UINode>,
    },
    Button {
        #[serde(default)]
        id: String,
        label: String,
        #[serde(default)]
        variant: ButtonVariant,
        #[serde(default)]
        state: InteractionState,
        /// Primitive 4: Optional 6-state interaction override (`Hover`/`Pressed`/`Cooldown`/`Disabled`/`Focus`).
        #[serde(default)]
        widget_state: Option<WidgetInteractionState>,
        /// Primitive 1: Optional contour geometry policy (`FixedRounded`, `FixedCircle`, `CustomPath`, `ConstrainedDieCut`).
        #[serde(default)]
        contour: Option<ContourPolicy>,
        /// Primitive 2: Optional directional 2.5D thick extrusion lip, inner rim, contact AO, and paper grain.
        #[serde(default)]
        surface_edge: Option<SurfaceEdgeSpec>,
        #[serde(default)]
        text_align: Option<TextAlign>,
        /// Optional CraftSVG or sculpted PNG skin replacing the procedural button body. The engine
        /// still draws the label (unless `visible_label == Some(false)`), so the button keeps its
        /// CTA, accessible name, contrast and interaction semantics.
        #[serde(default)]
        skin: Option<NodeSkin>,
        /// When `Some(false)`, hides text rendering on icon-only sculpted medallion buttons while
        /// preserving `label` as the semantic/accessible name and interactive hitbox.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        visible_label: Option<bool>,
        #[serde(default)]
        layout: LayoutProps,
    },
    ProgressBar {
        #[serde(default)]
        id: String,
        value: f32,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        fill_style: ProgressStyle,
        #[serde(default)]
        segments: Option<u32>,
        #[serde(default)]
        layout: LayoutProps,
    },
    IconSlot {
        #[serde(default)]
        id: String,
        #[serde(default)]
        rarity: ItemRarity,
        #[serde(default)]
        badge: Option<String>,
        #[serde(default)]
        emblem: SlotEmblem,
        #[serde(default)]
        label: Option<String>,
        /// Optional key into `StyleDNA.asset_kit.icon_stamps` for hand-painted/PS-backed/SVG icon override.
        #[serde(default)]
        stamp_key: Option<String>,
        /// Frame style (`rpg_rarity`, `clean_cozy`, `borderless`, `arch_tab`).
        #[serde(default)]
        frame_style: SlotFrameStyle,
        /// When `true`, draws a crisp straddling red `#E5322E` notification badge (`!`) at top-right corner.
        #[serde(default)]
        alert_dot: bool,
        /// Primitive 1: Optional contour policy (`FixedRounded`, `FixedCircle`, `CustomPath`, `ConstrainedDieCut`).
        #[serde(default)]
        contour: Option<ContourPolicy>,
        /// Primitive 2: Optional directional 2.5D thick extrusion lip, inner rim, contact AO, and paper grain.
        #[serde(default)]
        surface_edge: Option<SurfaceEdgeSpec>,
        /// Primitive 4: Universal 6-state interaction visual (`Default`, `Hover`, `Pressed`, `Cooldown`, `Disabled`, `Focus`).
        #[serde(default)]
        interaction_state: WidgetInteractionState,
        /// Optional CraftSVG skin replacing the slot tile frame; the emblem / stamp, badge, label and
        /// alert dot are still drawn by the engine.
        #[serde(default)]
        skin: Option<NodeSkin>,
        #[serde(default)]
        layout: LayoutProps,
    },
    TabBar {
        #[serde(default)]
        id: String,
        tabs: Vec<String>,
        #[serde(default)]
        active_index: usize,
        /// Optional tab indices that display a crisp vermilion notification dot on their top-right corner.
        #[serde(default)]
        notification_dots: Vec<usize>,
        #[serde(default)]
        layout: LayoutProps,
    },
    Badge {
        #[serde(default)]
        id: String,
        text: String,
        #[serde(default)]
        accent: Option<Color>,
        #[serde(default)]
        layout: LayoutProps,
    },
    Divider {
        #[serde(default)]
        id: String,
        /// Optional section header title rendered as pill tag + dotted leader (`技能介绍 •••••▸`).
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        layout: LayoutProps,
    },
    Label {
        #[serde(default)]
        id: String,
        text: String,
        #[serde(default)]
        role: LabelRole,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        color_override: Option<Color>,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Interactive ON/OFF toggle row for Settings and gameplay preferences.
    ToggleSwitch {
        #[serde(default)]
        id: String,
        label: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        checked: bool,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Tactile horizontal slider row with active fill, thumb, and numeric display pill.
    Slider {
        #[serde(default)]
        id: String,
        label: String,
        /// Normalized slider position in `[0.0, 1.0]`.
        value: f32,
        #[serde(default)]
        value_text: Option<String>,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Clean commercial list row for Quest Logs, Leaderboards, and Guild Rosters.
    ListItem {
        #[serde(default)]
        id: String,
        title: String,
        #[serde(default)]
        subtitle: Option<String>,
        #[serde(default)]
        badge_text: Option<String>,
        #[serde(default)]
        action_label: Option<String>,
        #[serde(default)]
        selected: bool,
        #[serde(default)]
        accent: Option<Color>,
        #[serde(default)]
        emblem: SlotEmblem,
        /// Optional key into `StyleDNA.asset_kit.icon_stamps` for custom `.svg`/`.png` leading icon.
        #[serde(default)]
        stamp_key: Option<String>,
        /// When `true`, renders a full-pill warm biscuit-cream capsule with bold ink outline and drop shadow.
        #[serde(default)]
        pill_style: bool,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Dedicated Hero Visual Stage (sunburst halo + ornate circular medallion + star rating + power badge).
    HeroStage {
        #[serde(default)]
        id: String,
        title: String,
        #[serde(default)]
        subtitle: Option<String>,
        #[serde(default)]
        level_badge: Option<String>,
        #[serde(default)]
        stars: u8,
        #[serde(default)]
        max_stars: u8,
        #[serde(default)]
        emblem: SlotEmblem,
        #[serde(default)]
        power_text: Option<String>,
        /// Optional key into `StyleDNA.asset_kit.icon_stamps` for custom portrait/item art.
        #[serde(default)]
        stamp_key: Option<String>,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Free-positioned 9-anchor HUD / overlay canvas container (keeps center viewport unobstructed).
    AnchorOverlay {
        #[serde(default)]
        id: String,
        #[serde(default)]
        layout: LayoutProps,
        #[serde(default)]
        items: Vec<AnchorItem>,
    },
    /// Multi-pane proportional workspace split container with crisp divider rails (T5 DAW / Editors).
    DockSplit {
        #[serde(default)]
        id: String,
        #[serde(default)]
        direction: SplitDirection,
        #[serde(default = "default_divider_width")]
        divider_width: f32,
        #[serde(default)]
        layout: LayoutProps,
        #[serde(default)]
        panes: Vec<DockPane>,
    },
    /// Inline rich text with per-span color accents and tactile keycap badges (e.g. `[E] Interact`, `[Space] Jump`).
    RichText {
        #[serde(default)]
        id: String,
        #[serde(default)]
        spans: Vec<TextSpan>,
        #[serde(default)]
        role: LabelRole,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Pro DAW / sequencer horizontal track lane with studio header (`M`/`S` badges), beat grid, and waveform/MIDI/percussion clips.
    TimelineTrack {
        #[serde(default)]
        id: String,
        name: String,
        #[serde(default)]
        muted: bool,
        #[serde(default)]
        solo: bool,
        #[serde(default)]
        accent: Option<Color>,
        #[serde(default = "default_beats")]
        beat_divisions: u32,
        #[serde(default)]
        clips: Vec<TrackClip>,
        #[serde(default)]
        show_ruler: bool,
        #[serde(default)]
        playhead: Option<f32>,
        #[serde(default)]
        clip_style: TrackClipStyle,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Sleek translucent dark tactical radar / minimap with chamfered frame, architectural rooms,
    /// range rings, player FOV cone, ally/enemy blips, and zone/ping footer.
    MiniRadar {
        #[serde(default)]
        id: String,
        #[serde(default)]
        zone_label: String,
        #[serde(default)]
        ping_text: Option<String>,
        #[serde(default)]
        accent: Option<Color>,
        #[serde(default)]
        enemies: Vec<[f32; 2]>,
        #[serde(default)]
        allies: Vec<[f32; 2]>,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Bold glanceable large-scale numeric readout (`28..38px`) with secondary unit, caption, and optional accent bar.
    HeroStat {
        #[serde(default)]
        id: String,
        value_text: String,
        #[serde(default)]
        unit_text: Option<String>,
        #[serde(default)]
        caption: Option<String>,
        #[serde(default)]
        accent: Option<Color>,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        layout: LayoutProps,
    },
    /// Pro-audio Parametric EQ frequency-response graph with log-frequency grid, `0 dB` line,
    /// smooth cubic curve with translucent fill, and color-coded band control nodes.
    EqCurve {
        #[serde(default)]
        id: String,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        accent: Option<Color>,
        #[serde(default)]
        points: Vec<[f32; 2]>,
        #[serde(default)]
        layout: LayoutProps,
    },
}

impl UINode {
    pub fn id(&self) -> &str {
        match self {
            Self::Column { id, .. }
            | Self::Row { id, .. }
            | Self::Stack { id, .. }
            | Self::Grid { id, .. }
            | Self::Panel { id, .. }
            | Self::Button { id, .. }
            | Self::ProgressBar { id, .. }
            | Self::IconSlot { id, .. }
            | Self::TabBar { id, .. }
            | Self::Badge { id, .. }
            | Self::Divider { id, .. }
            | Self::Label { id, .. }
            | Self::ToggleSwitch { id, .. }
            | Self::Slider { id, .. }
            | Self::ListItem { id, .. }
            | Self::HeroStage { id, .. }
            | Self::AnchorOverlay { id, .. }
            | Self::DockSplit { id, .. }
            | Self::RichText { id, .. }
            | Self::TimelineTrack { id, .. }
            | Self::MiniRadar { id, .. }
            | Self::HeroStat { id, .. }
            | Self::EqCurve { id, .. } => id,
        }
    }

    pub fn layout_props(&self) -> &LayoutProps {
        match self {
            Self::Column { layout, .. }
            | Self::Row { layout, .. }
            | Self::Stack { layout, .. }
            | Self::Grid { layout, .. }
            | Self::Panel { layout, .. }
            | Self::Button { layout, .. }
            | Self::ProgressBar { layout, .. }
            | Self::IconSlot { layout, .. }
            | Self::TabBar { layout, .. }
            | Self::Badge { layout, .. }
            | Self::Divider { layout, .. }
            | Self::Label { layout, .. }
            | Self::ToggleSwitch { layout, .. }
            | Self::Slider { layout, .. }
            | Self::ListItem { layout, .. }
            | Self::HeroStage { layout, .. }
            | Self::AnchorOverlay { layout, .. }
            | Self::DockSplit { layout, .. }
            | Self::RichText { layout, .. }
            | Self::TimelineTrack { layout, .. }
            | Self::MiniRadar { layout, .. }
            | Self::HeroStat { layout, .. }
            | Self::EqCurve { layout, .. } => layout,
        }
    }
}

/// Top-level declarative Game UI specification document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UISpec {
    pub canvas_width: u32,
    pub canvas_height: u32,
    /// Optional backdrop fill behind the root UI (omit or `None` for transparent PNG export).
    #[serde(default)]
    pub backdrop_color: Option<Color>,
    /// Optional atmospheric radial vignette backdrop for screen showcases.
    #[serde(default)]
    pub backdrop_vignette: bool,
    pub root: UINode,
}

impl UISpec {
    pub fn from_json_file(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn from_json_str(json: &str) -> Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}
