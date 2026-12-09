//! Pure data model, preset definitions, recursive widget-tree CRUD (`Vec<usize>` paths),
//! solved `LayoutTree` hit-testing, 9-slice guide resolution, and layered export/PhotoCraft handoff
//! for the Game UI Studio workspace.

use std::path::PathBuf;

use craft::theme::variant::Tone;
use craft_ui_composer::{
    Align, AnchorItem, AnchorPoint, AssetAnchor, BubbleTail, ButtonVariant, Color, DockPane, Edges,
    ExportManifest, InteractionState, ItemRarity, Justify, LabelRole, LayoutNode, LayoutProps,
    PanelStyle, ProgressStyle, Rect, RenderOutcome, RenderedLayers, ScreenArchetype, SizeSpec,
    SlotEmblem, SlotFrameStyle, SplitDirection, SpriteStampSpec, StyleDNA, TextAlign, UINode,
    UISpec, chibi_cartoon_pop, compose_screen, dark_fantasy_gold, export_layered_output,
    scifi_mecha_neon, stylized_glass_rpg, vintage_emerald_rpg, wuxia_ink, xianxia_chibi,
};
use egui::Color32;
use serde_json::json;

use photocraft_ui_egui::PhotocraftApp;
use crate::WorkshopPlugin;

/// Built-in commercial Game UI style presets (including 4 calibrated from the user's 10 references).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresetKey {
    #[default]
    XianxiaChibi,
    WuxiaInk,
    VintageEmeraldRpg,
    ChibiCartoonPop,
    DarkFantasyGold,
    SciFiMechaNeon,
    StylizedGlassRpg,
}

impl PresetKey {
    pub const ALL: [Self; 7] = [
        Self::XianxiaChibi,
        Self::WuxiaInk,
        Self::VintageEmeraldRpg,
        Self::ChibiCartoonPop,
        Self::DarkFantasyGold,
        Self::SciFiMechaNeon,
        Self::StylizedGlassRpg,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::XianxiaChibi => "xianxia_chibi",
            Self::WuxiaInk => "wuxia_ink",
            Self::VintageEmeraldRpg => "vintage_emerald_rpg",
            Self::ChibiCartoonPop => "chibi_cartoon_pop",
            Self::DarkFantasyGold => "dark_fantasy_gold",
            Self::SciFiMechaNeon => "scifi_mecha_neon",
            Self::StylizedGlassRpg => "stylized_glass_rpg",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::XianxiaChibi => "修仙Q版国风 (xianxia_chibi)",
            Self::WuxiaInk => "水墨武侠 (wuxia_ink)",
            Self::VintageEmeraldRpg => "翡翠复古RPG (vintage_emerald)",
            Self::ChibiCartoonPop => "潮流卡通Q版 (chibi_cartoon)",
            Self::DarkFantasyGold => "暗黑奇幻鎏金 (dark_fantasy)",
            Self::SciFiMechaNeon => "科幻机甲霓虹 (scifi_mecha)",
            Self::StylizedGlassRpg => "幻想毛玻璃 (stylized_glass)",
        }
    }

    pub fn from_slug(preset: &str) -> Self {
        let lower = preset.trim().to_ascii_lowercase();
        if lower.contains("wuxia") || lower.contains("ink") {
            Self::WuxiaInk
        } else if lower.contains("emerald") || lower.contains("vintage") {
            Self::VintageEmeraldRpg
        } else if lower.contains("cartoon") || lower.contains("pop") {
            Self::ChibiCartoonPop
        } else if lower.contains("dark") || lower.contains("fantasy") || lower.contains("gold") {
            Self::DarkFantasyGold
        } else if lower.contains("scifi") || lower.contains("mecha") || lower.contains("neon") {
            Self::SciFiMechaNeon
        } else if lower.contains("glass") || lower.contains("stylized") {
            Self::StylizedGlassRpg
        } else {
            Self::XianxiaChibi
        }
    }

    pub fn build_style(self) -> StyleDNA {
        match self {
            Self::XianxiaChibi => xianxia_chibi(),
            Self::WuxiaInk => wuxia_ink(),
            Self::VintageEmeraldRpg => vintage_emerald_rpg(),
            Self::ChibiCartoonPop => chibi_cartoon_pop(),
            Self::DarkFantasyGold => dark_fantasy_gold(),
            Self::SciFiMechaNeon => scifi_mecha_neon(),
            Self::StylizedGlassRpg => stylized_glass_rpg(),
        }
    }

    pub fn build_style_and_screen(self, archetype: ScreenArchetype, variant: usize) -> (StyleDNA, UISpec) {
        let style = self.build_style();
        let spec = compose_screen(archetype, &style, variant);
        (style, spec)
    }
}

/// Target slot inside `StyleDNA.asset_kit` when pulling the active PhotoCraft PS document live from RAM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsStampTarget {
    HeroCrown,
    SelectedSlotIcon,
    ClearAll,
}

/// Flatten the active PhotoCraft PS document directly in RAM and inject it into `style.asset_kit`
/// so artists can hand-paint custom crowns/icons in PS and see them composited live inside UI Studio.
pub fn import_ps_stamp_into_asset_kit(
    ws: &mut WorkshopPlugin,
    app: &mut PhotocraftApp,
    target: PsStampTarget,
) -> bool {
    if target == PsStampTarget::ClearAll {
        ws.ui_studio.style_mut().asset_kit.hero_crown = None;
        ws.ui_studio.style_mut().asset_kit.close_badge = None;
        ws.ui_studio.style_mut().asset_kit.corner_tl = None;
        ws.ui_studio.style_mut().asset_kit.corner_tr = None;
        ws.ui_studio.style_mut().asset_kit.corner_bl = None;
        ws.ui_studio.style_mut().asset_kit.corner_br = None;
        ws.ui_studio.style_mut().asset_kit.footer_crest = None;
        ws.ui_studio.style_mut().asset_kit.icon_stamps.clear();
        let msg = "已清除自定义 PS 饰件贴片，恢复程序化冠饰与图标".to_owned();
        app.ui.status = msg.clone();
        app.ui.status_error = false;
        photocraft_ui_egui::notices::post(app, msg, Vec::new(), Tone::Neutral, None);
        return true;
    }

    let flat_res: Result<(String, u32, u32, Vec<u8>), String> = (|| {
        let st = app
            .session
            .active()
            .ok_or_else(|| "图像编辑区当前没有打开的文档，请先在“图像与无缝”中绘制或打开贴片".to_owned())?;
        let flat = photocraft_compose::flatten(&st.doc);
        let w = flat.rect.width();
        let h = flat.rect.height();
        if w == 0 || h == 0 || flat.px.len() != (w as usize).saturating_mul(h as usize) {
            return Err("当前 PS 文档像素为空或尺寸无效".to_owned());
        }
        let mut raw = Vec::with_capacity(flat.px.len().saturating_mul(4));
        for p in &flat.px {
            raw.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
            raw.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
            raw.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
            raw.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        Ok((st.doc.name.clone(), w, h, raw))
    })();

    match flat_res {
        Ok((doc_name, w, h, raw)) => {
            let anchor = match target {
                PsStampTarget::HeroCrown => AssetAnchor::TopStraddle,
                PsStampTarget::SelectedSlotIcon => AssetAnchor::CenterFill,
                PsStampTarget::ClearAll => AssetAnchor::TopStraddle,
            };
            let Some(stamp) = SpriteStampSpec::from_rgba_raw(w, h, raw, anchor) else {
                app.ui.status = "转换 PS 图层为饰件贴片失败".to_owned();
                app.ui.status_error = true;
                return false;
            };
            match target {
                PsStampTarget::HeroCrown => {
                    ws.ui_studio.style_mut().asset_kit.hero_crown = Some(stamp);
                    let msg = format!("已将 PS 文档「{doc_name}」({w}×{h}) 设为顶部破框冠饰");
                    app.ui.status = msg.clone();
                    app.ui.status_error = false;
                    photocraft_ui_egui::notices::post(app, msg, Vec::new(), Tone::Neutral, None);
                }
                PsStampTarget::SelectedSlotIcon => {
                    let key = ws.ui_studio.bind_selected_stamp_key();
                    ws.ui_studio
                        .style_mut()
                        .asset_kit
                        .icon_stamps
                        .insert(key.clone(), stamp);
                    let msg = format!("已将 PS 文档「{doc_name}」({w}×{h}) 绑定到图标槽位 `{key}`");
                    app.ui.status = msg.clone();
                    app.ui.status_error = false;
                    photocraft_ui_egui::notices::post(app, msg, Vec::new(), Tone::Neutral, None);
                }
                PsStampTarget::ClearAll => {}
            }
            true
        }
        Err(err) => {
            app.ui.status = err.clone();
            app.ui.status_error = true;
            photocraft_ui_egui::notices::post(app, err, Vec::new(), Tone::Bad, None);
            false
        }
    }
}

/// Seven separated RGBA layers exported by `craft-ui-composer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayerSlot {
    DropShadow,
    BaseSurface,
    MicroTexture,
    BevelLighting,
    Ornaments,
    ComponentsOverlay,
    Typography,
}

impl LayerSlot {
    pub const ALL: [Self; 7] = [
        Self::DropShadow,
        Self::BaseSurface,
        Self::MicroTexture,
        Self::BevelLighting,
        Self::Ornaments,
        Self::ComponentsOverlay,
        Self::Typography,
    ];

    pub fn index(self) -> usize {
        match self {
            Self::DropShadow => 0,
            Self::BaseSurface => 1,
            Self::MicroTexture => 2,
            Self::BevelLighting => 3,
            Self::Ornaments => 4,
            Self::ComponentsOverlay => 5,
            Self::Typography => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DropShadow => "01_投影与外发光",
            Self::BaseSurface => "02_基底与边框",
            Self::MicroTexture => "03_微表面肌理",
            Self::BevelLighting => "04_伪3D光照倒角",
            Self::Ornaments => "05_角饰纹样",
            Self::ComponentsOverlay => "06_控件内容层",
            Self::Typography => "07_独立文字层",
        }
    }

    pub fn rgba_slice(self, layers: &RenderedLayers) -> (u32, u32, &[u8]) {
        let img = match self {
            Self::DropShadow => &layers.drop_shadow,
            Self::BaseSurface => &layers.base_surface,
            Self::MicroTexture => &layers.micro_texture,
            Self::BevelLighting => &layers.bevel_lighting,
            Self::Ornaments => &layers.ornaments,
            Self::ComponentsOverlay => &layers.components_overlay,
            Self::Typography => &layers.typography,
        };
        (img.width(), img.height(), img.as_raw())
    }
}

/// Preview mode displayed in the center studio canvas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewMode {
    #[default]
    MainCanvas,
    Playtest,
    StressSheet,
    SingleLayer(LayerSlot),
}

/// Active tab inside the right Inspector panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Widget,
    StyleDna,
}

/// Widget archetypes that can be inserted from the Hierarchy `+ 添加控件` menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetKind {
    Button,
    Label,
    ProgressBar,
    IconSlot,
    Badge,
    TabBar,
    Divider,
    ToggleSwitch,
    Slider,
    ListItem,
    HeroStage,
    Panel,
    Row,
    Column,
    Grid,
    MiniRadar,
    HeroStat,
    EqCurve,
}

impl WidgetKind {
    pub const ALL: [Self; 18] = [
        Self::Button,
        Self::Label,
        Self::ProgressBar,
        Self::IconSlot,
        Self::Badge,
        Self::TabBar,
        Self::Divider,
        Self::ToggleSwitch,
        Self::Slider,
        Self::ListItem,
        Self::HeroStage,
        Self::MiniRadar,
        Self::HeroStat,
        Self::EqCurve,
        Self::Panel,
        Self::Row,
        Self::Column,
        Self::Grid,
    ];

    pub fn menu_label_zh(self) -> &'static str {
        match self {
            Self::Button => "按钮 Button",
            Self::Label => "文字 Label",
            Self::ProgressBar => "进度条 ProgressBar",
            Self::IconSlot => "图标槽位 IconSlot",
            Self::Badge => "徽章 Badge",
            Self::TabBar => "标签栏 TabBar",
            Self::Divider => "分隔线 Divider",
            Self::ToggleSwitch => "开关行 ToggleSwitch",
            Self::Slider => "滑条行 Slider",
            Self::ListItem => "列表条目 ListItem",
            Self::HeroStage => "主视觉展台 HeroStage",
            Self::MiniRadar => "战术雷达 MiniRadar",
            Self::HeroStat => "大号数值 HeroStat",
            Self::EqCurve => "EQ 频响曲线 EqCurve",
            Self::Panel => "内容卡片 Panel",
            Self::Row => "横排容器 Row",
            Self::Column => "纵列容器 Column",
            Self::Grid => "网格容器 Grid",
        }
    }
}

/// Convert `craft_ui_composer::Color` to egui `Color32` (unmultiplied sRGBA).
#[inline]
pub fn to_egui_color(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Convert egui `Color32` back to `craft_ui_composer::Color` (unmultiplied sRGBA).
#[inline]
pub fn from_egui_color(c: Color32) -> Color {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    Color::rgba(r, g, b, a)
}

/// Reusable popup-backed dropdown selector (avoids `egui::ComboBox` per workspace `clippy.toml`).
pub fn dropdown_select<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    width: f32,
    current: &mut T,
    options: &[T],
    label_of: impl Fn(T) -> &'static str,
) -> bool {
    let mut changed = false;
    let btn_text = format!("{}  ", label_of(*current));
    let resp = ui.add_sized(
        egui::Vec2::new(width, 22.0),
        egui::Button::new(egui::RichText::new(btn_text).size(11.5)),
    );
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(width);
        for &opt in options {
            let selected = *current == opt;
            if ui.selectable_label(selected, label_of(opt)).clicked() {
                if !selected {
                    *current = opt;
                    changed = true;
                }
                ui.close();
            }
        }
    });
    changed
}

/// Returns a short Chinese type badge and its distinct accent color for a `UINode`.
pub fn node_type_badge(node: &UINode) -> (&'static str, Color32) {
    match node {
        UINode::Panel { .. } => ("面板", Color32::from_rgb(0xD4, 0xA2, 0x4C)),
        UINode::TabBar { .. } => ("标签栏", Color32::from_rgb(0x4E, 0xB8, 0xD8)),
        UINode::Button { .. } => ("按钮", Color32::from_rgb(0x52, 0xB7, 0x88)),
        UINode::ProgressBar { .. } => ("进度条", Color32::from_rgb(0xE0, 0x6C, 0x75)),
        UINode::IconSlot { .. } => ("灵宝格", Color32::from_rgb(0xB3, 0x88, 0xEB)),
        UINode::Badge { .. } => ("徽章", Color32::from_rgb(0xF0, 0x8A, 0x5D)),
        UINode::Label { .. } => ("文字", Color32::from_rgb(0x90, 0xB8, 0xE8)),
        UINode::Divider { .. } => ("分隔线", Color32::from_rgb(0x88, 0x92, 0xA0)),
        UINode::ToggleSwitch { .. } => ("开关", Color32::from_rgb(0x4E, 0xC9, 0x8F)),
        UINode::Slider { .. } => ("滑条", Color32::from_rgb(0x64, 0xB5, 0xF6)),
        UINode::ListItem { .. } => ("条目", Color32::from_rgb(0xE8, 0xA8, 0x5C)),
        UINode::HeroStage { .. } => ("主视觉", Color32::from_rgb(0xF6, 0xC8, 0x52)),
        UINode::Row { .. } => ("横排", Color32::from_rgb(0x6C, 0x9A, 0x8B)),
        UINode::Column { .. } => ("纵列", Color32::from_rgb(0x7B, 0x8D, 0xAB)),
        UINode::Stack { .. } => ("叠层", Color32::from_rgb(0x9E, 0x82, 0xB0)),
        UINode::Grid { .. } => ("网格", Color32::from_rgb(0x5C, 0xA4, 0xA9)),
        UINode::AnchorOverlay { .. } => ("锚点层", Color32::from_rgb(0x38, 0xBD, 0xF8)),
        UINode::DockSplit { .. } => ("分栏区", Color32::from_rgb(0x81, 0x8C, 0xF8)),
        UINode::RichText { .. } => ("富文本", Color32::from_rgb(0xA7, 0x8B, 0xFA)),
        UINode::TimelineTrack { .. } => ("时间轨", Color32::from_rgb(0x34, 0xD3, 0x99)),
        UINode::MiniRadar { .. } => ("战术雷达", Color32::from_rgb(0x22, 0xD3, 0xEE)),
        UINode::HeroStat { .. } => ("大号数值", Color32::from_rgb(0xFB, 0xBF, 0x24)),
        UINode::EqCurve { .. } => ("EQ曲线", Color32::from_rgb(0xF4, 0x72, 0xB6)),
    }
}

/// Human-readable short display label for a `UINode` in the Hierarchy tree and canvas tooltip.
pub fn node_display_label(node: &UINode) -> String {
    let fallback = |id: &str, default_name: &str| -> String {
        if id.trim().is_empty() {
            default_name.to_owned()
        } else {
            id.to_owned()
        }
    };
    match node {
        UINode::Panel { id, title, .. } => title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| fallback(id, "无标题面板")),
        UINode::Button { id, label, .. } => {
            if label.trim().is_empty() {
                fallback(id, "按钮")
            } else {
                label.clone()
            }
        }
        UINode::Label { id, text, .. } => {
            if text.trim().is_empty() {
                fallback(id, "空文字")
            } else {
                truncate_chars(text, 22)
            }
        }
        UINode::ProgressBar { id, label, value, .. } => label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| truncate_chars(s, 22))
            .unwrap_or_else(|| format!("{} ({:.0}%)", fallback(id, "进度条"), value * 100.0)),
        UINode::IconSlot { id, label, .. } => label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| fallback(id, "灵宝槽")),
        UINode::TabBar { id, tabs, .. } => {
            if tabs.is_empty() {
                fallback(id, "空标签栏")
            } else {
                truncate_chars(&tabs.join(" / "), 22)
            }
        }
        UINode::Badge { id, text, .. } => {
            if text.trim().is_empty() {
                fallback(id, "徽章")
            } else {
                text.clone()
            }
        }
        UINode::Divider { id, title, .. } => title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| fallback(id, "分隔线")),
        UINode::ToggleSwitch { id, label, .. } => {
            if label.trim().is_empty() {
                fallback(id, "开关")
            } else {
                truncate_chars(label, 22)
            }
        }
        UINode::Slider { id, label, .. } => {
            if label.trim().is_empty() {
                fallback(id, "滑条")
            } else {
                truncate_chars(label, 22)
            }
        }
        UINode::ListItem { id, title, .. } => {
            if title.trim().is_empty() {
                fallback(id, "列表条目")
            } else {
                truncate_chars(title, 22)
            }
        }
        UINode::HeroStage { id, title, .. } => {
            if title.trim().is_empty() {
                fallback(id, "主视觉展台")
            } else {
                truncate_chars(title, 22)
            }
        }
        UINode::Row { id, children, .. } => format!("{} ({})", fallback(id, "横排"), children.len()),
        UINode::Column { id, children, .. } => {
            format!("{} ({})", fallback(id, "纵列"), children.len())
        }
        UINode::Stack { id, children, .. } => {
            format!("{} ({})", fallback(id, "叠层"), children.len())
        }
        UINode::Grid {
            id,
            columns,
            children,
            ..
        } => format!("{} ({}列·{}项)", fallback(id, "网格"), columns, children.len()),
        UINode::AnchorOverlay { id, items, .. } => {
            format!("{} ({}项)", fallback(id, "锚点层"), items.len())
        }
        UINode::DockSplit {
            id,
            direction,
            panes,
            ..
        } => {
            let dir_zh = match direction {
                SplitDirection::Horizontal => "左右",
                SplitDirection::Vertical => "上下",
            };
            format!("{} ({}·{}栏)", fallback(id, "分栏区"), dir_zh, panes.len())
        }
        UINode::RichText { id, spans, .. } => {
            let combined: String = spans
                .iter()
                .map(|sp| {
                    if sp.keycap_bg.is_some() {
                        format!("[{}]", sp.text)
                    } else {
                        sp.text.clone()
                    }
                })
                .collect();
            if combined.trim().is_empty() {
                fallback(id, "富文本")
            } else {
                truncate_chars(&combined, 22)
            }
        }
        UINode::TimelineTrack {
            id, name, clips, ..
        } => {
            let title = if name.trim().is_empty() {
                fallback(id, "时间轨")
            } else {
                truncate_chars(name, 16)
            };
            format!("{title} ({}片段)", clips.len())
        }
        UINode::MiniRadar {
            id,
            zone_label,
            ping_text,
            ..
        } => {
            let base = if zone_label.trim().is_empty() {
                fallback(id, "战术雷达")
            } else {
                truncate_chars(zone_label, 16)
            };
            match ping_text.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(ping) => format!("{base} · {ping}"),
                None => base,
            }
        }
        UINode::HeroStat {
            id,
            value_text,
            unit_text,
            caption,
            ..
        } => {
            if value_text.trim().is_empty() {
                caption
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| truncate_chars(s, 22))
                    .unwrap_or_else(|| fallback(id, "大号数值"))
            } else {
                let combined = match unit_text.as_deref().filter(|s| !s.trim().is_empty()) {
                    Some(unit) => format!("{value_text} {unit}"),
                    None => value_text.clone(),
                };
                truncate_chars(&combined, 22)
            }
        }
        UINode::EqCurve {
            id, title, points, ..
        } => {
            let name = title
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| truncate_chars(s, 16))
                .unwrap_or_else(|| fallback(id, "EQ曲线"));
            format!("{name} ({}频段)", points.len())
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// Read-only view over a container node's child `UINode`s (supporting `Vec<UINode>`,
/// `AnchorOverlay.items`, and `DockSplit.panes` uniformly with zero allocations).
#[derive(Clone, Copy)]
pub enum NodeChildren<'a> {
    Nodes(&'a [UINode]),
    AnchorItems(&'a [AnchorItem]),
    DockPanes(&'a [DockPane]),
}

impl<'a> NodeChildren<'a> {
    #[inline]
    pub fn len(self) -> usize {
        match self {
            Self::Nodes(s) => s.len(),
            Self::AnchorItems(s) => s.len(),
            Self::DockPanes(s) => s.len(),
        }
    }

    #[inline]
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn get(self, idx: usize) -> Option<&'a UINode> {
        match self {
            Self::Nodes(s) => s.get(idx),
            Self::AnchorItems(s) => s.get(idx).map(|item| item.node.as_ref()),
            Self::DockPanes(s) => s.get(idx).map(|pane| pane.node.as_ref()),
        }
    }

    #[inline]
    pub fn iter(self) -> NodeChildrenIter<'a> {
        NodeChildrenIter {
            children: self,
            idx: 0,
        }
    }
}

/// Iterator yielding immutable `&UINode` references from a [`NodeChildren`] view.
pub struct NodeChildrenIter<'a> {
    children: NodeChildren<'a>,
    idx: usize,
}

impl<'a> Iterator for NodeChildrenIter<'a> {
    type Item = &'a UINode;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let item = self.children.get(self.idx)?;
        self.idx += 1;
        Some(item)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.children.len().saturating_sub(self.idx);
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for NodeChildrenIter<'_> {}

/// Mutable view over a container node's children for tree lookup and structural CRUD.
pub enum NodeChildrenMut<'a> {
    Nodes(&'a mut Vec<UINode>),
    AnchorItems(&'a mut Vec<AnchorItem>),
    DockPanes(&'a mut Vec<DockPane>),
}

impl<'a> NodeChildrenMut<'a> {
    #[inline]
    pub fn len(&self) -> usize {
        match self {
            Self::Nodes(v) => v.len(),
            Self::AnchorItems(v) => v.len(),
            Self::DockPanes(v) => v.len(),
        }
    }

    #[inline]
    pub fn into_child_mut(self, idx: usize) -> Option<&'a mut UINode> {
        match self {
            Self::Nodes(v) => v.get_mut(idx),
            Self::AnchorItems(v) => v.get_mut(idx).map(|item| item.node.as_mut()),
            Self::DockPanes(v) => v.get_mut(idx).map(|pane| pane.node.as_mut()),
        }
    }

    pub fn push_node(&mut self, node: UINode) {
        match self {
            Self::Nodes(v) => v.push(node),
            Self::AnchorItems(v) => v.push(AnchorItem { rotation_deg: 0.0, overlap_group: None,
                anchor: AnchorPoint::TopLeft,
                offset_x: 16.0,
                offset_y: 16.0,
                width: SizeSpec::Auto,
                height: SizeSpec::Auto,
                node: Box::new(node),
            }),
            Self::DockPanes(v) => v.push(DockPane {
                ratio: 1.0,
                min_size: 120.0,
                node: Box::new(node),
            }),
        }
    }

    pub fn insert_node(&mut self, idx: usize, node: UINode) {
        match self {
            Self::Nodes(v) => v.insert(idx, node),
            Self::AnchorItems(v) => v.insert(
                idx,
                AnchorItem { rotation_deg: 0.0, overlap_group: None,
                    anchor: AnchorPoint::TopLeft,
                    offset_x: 16.0,
                    offset_y: 16.0,
                    width: SizeSpec::Auto,
                    height: SizeSpec::Auto,
                    node: Box::new(node),
                },
            ),
            Self::DockPanes(v) => v.insert(
                idx,
                DockPane {
                    ratio: 1.0,
                    min_size: 120.0,
                    node: Box::new(node),
                },
            ),
        }
    }

    pub fn duplicate_at(&mut self, idx: usize, serial: usize) -> Option<usize> {
        match self {
            Self::Nodes(v) => {
                let mut copy = v.get(idx)?.clone();
                suffix_ids_recursive(&mut copy, serial);
                let insert_at = (idx + 1).min(v.len());
                v.insert(insert_at, copy);
                Some(insert_at)
            }
            Self::AnchorItems(v) => {
                let mut copy = v.get(idx)?.clone();
                suffix_ids_recursive(&mut copy.node, serial);
                let insert_at = (idx + 1).min(v.len());
                v.insert(insert_at, copy);
                Some(insert_at)
            }
            Self::DockPanes(v) => {
                let mut copy = v.get(idx)?.clone();
                suffix_ids_recursive(&mut copy.node, serial);
                let insert_at = (idx + 1).min(v.len());
                v.insert(insert_at, copy);
                Some(insert_at)
            }
        }
    }

    pub fn swap(&mut self, a: usize, b: usize) {
        match self {
            Self::Nodes(v) => v.swap(a, b),
            Self::AnchorItems(v) => v.swap(a, b),
            Self::DockPanes(v) => v.swap(a, b),
        }
    }

    pub fn remove(&mut self, idx: usize) {
        match self {
            Self::Nodes(v) => {
                v.remove(idx);
            }
            Self::AnchorItems(v) => {
                v.remove(idx);
            }
            Self::DockPanes(v) => {
                v.remove(idx);
            }
        }
    }

    pub fn for_each_mut(&mut self, mut f: impl FnMut(&mut UINode)) {
        match self {
            Self::Nodes(v) => {
                for ch in v.iter_mut() {
                    f(ch);
                }
            }
            Self::AnchorItems(v) => {
                for item in v.iter_mut() {
                    f(&mut item.node);
                }
            }
            Self::DockPanes(v) => {
                for pane in v.iter_mut() {
                    f(&mut pane.node);
                }
            }
        }
    }
}

/// Returns an immutable child view if `node` is a container variant.
pub fn node_children(node: &UINode) -> Option<NodeChildren<'_>> {
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. }
        | UINode::Panel { children, .. } => Some(NodeChildren::Nodes(children)),
        UINode::AnchorOverlay { items, .. } => Some(NodeChildren::AnchorItems(items)),
        UINode::DockSplit { panes, .. } => Some(NodeChildren::DockPanes(panes)),
        UINode::Button { .. }
        | UINode::ProgressBar { .. }
        | UINode::IconSlot { .. }
        | UINode::TabBar { .. }
        | UINode::Badge { .. }
        | UINode::Divider { .. }
        | UINode::Label { .. }
        | UINode::ToggleSwitch { .. }
        | UINode::Slider { .. }
        | UINode::ListItem { .. }
        | UINode::HeroStage { .. }
        | UINode::RichText { .. }
        | UINode::TimelineTrack { .. }
        | UINode::MiniRadar { .. }
        | UINode::HeroStat { .. }
        | UINode::EqCurve { .. } => None,
    }
}

/// Returns a mutable child view if `node` is a container variant.
pub fn node_children_mut(node: &mut UINode) -> Option<NodeChildrenMut<'_>> {
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. }
        | UINode::Panel { children, .. } => Some(NodeChildrenMut::Nodes(children)),
        UINode::AnchorOverlay { items, .. } => Some(NodeChildrenMut::AnchorItems(items)),
        UINode::DockSplit { panes, .. } => Some(NodeChildrenMut::DockPanes(panes)),
        UINode::Button { .. }
        | UINode::ProgressBar { .. }
        | UINode::IconSlot { .. }
        | UINode::TabBar { .. }
        | UINode::Badge { .. }
        | UINode::Divider { .. }
        | UINode::Label { .. }
        | UINode::ToggleSwitch { .. }
        | UINode::Slider { .. }
        | UINode::ListItem { .. }
        | UINode::HeroStage { .. }
        | UINode::RichText { .. }
        | UINode::TimelineTrack { .. }
        | UINode::MiniRadar { .. }
        | UINode::HeroStat { .. }
        | UINode::EqCurve { .. } => None,
    }
}

/// Mutable reference to a node's `id` string.
pub fn node_id_mut(node: &mut UINode) -> &mut String {
    match node {
        UINode::Column { id, .. }
        | UINode::Row { id, .. }
        | UINode::Stack { id, .. }
        | UINode::Grid { id, .. }
        | UINode::Panel { id, .. }
        | UINode::Button { id, .. }
        | UINode::ProgressBar { id, .. }
        | UINode::IconSlot { id, .. }
        | UINode::TabBar { id, .. }
        | UINode::Badge { id, .. }
        | UINode::Divider { id, .. }
        | UINode::Label { id, .. }
        | UINode::ToggleSwitch { id, .. }
        | UINode::Slider { id, .. }
        | UINode::ListItem { id, .. }
        | UINode::HeroStage { id, .. }
        | UINode::AnchorOverlay { id, .. }
        | UINode::DockSplit { id, .. }
        | UINode::RichText { id, .. }
        | UINode::TimelineTrack { id, .. }
        | UINode::MiniRadar { id, .. }
        | UINode::HeroStat { id, .. }
        | UINode::EqCurve { id, .. } => id,
    }
}

/// Mutable reference to a node's `LayoutProps`.
pub fn node_layout_mut(node: &mut UINode) -> &mut LayoutProps {
    match node {
        UINode::Column { layout, .. }
        | UINode::Row { layout, .. }
        | UINode::Stack { layout, .. }
        | UINode::Grid { layout, .. }
        | UINode::Panel { layout, .. }
        | UINode::Button { layout, .. }
        | UINode::ProgressBar { layout, .. }
        | UINode::IconSlot { layout, .. }
        | UINode::TabBar { layout, .. }
        | UINode::Badge { layout, .. }
        | UINode::Divider { layout, .. }
        | UINode::Label { layout, .. }
        | UINode::ToggleSwitch { layout, .. }
        | UINode::Slider { layout, .. }
        | UINode::ListItem { layout, .. }
        | UINode::HeroStage { layout, .. }
        | UINode::AnchorOverlay { layout, .. }
        | UINode::DockSplit { layout, .. }
        | UINode::RichText { layout, .. }
        | UINode::TimelineTrack { layout, .. }
        | UINode::MiniRadar { layout, .. }
        | UINode::HeroStat { layout, .. }
        | UINode::EqCurve { layout, .. } => layout,
    }
}

/// Look up an immutable `UINode` by its stable `Vec<usize>` tree path (`[]` = root).
pub fn node_at<'a>(root: &'a UINode, path: &[usize]) -> Option<&'a UINode> {
    let mut cur = root;
    for &idx in path {
        cur = node_children(cur)?.get(idx)?;
    }
    Some(cur)
}

/// Look up a mutable `UINode` by its stable `Vec<usize>` tree path (`[]` = root).
pub fn node_at_mut<'a>(root: &'a mut UINode, path: &[usize]) -> Option<&'a mut UINode> {
    let mut cur = root;
    for &idx in path {
        cur = node_children_mut(cur)?.into_child_mut(idx)?;
    }
    Some(cur)
}

/// Look up a resolved `LayoutNode` matching the parallel `Vec<usize>` tree path.
pub fn layout_at<'a>(root: &'a LayoutNode, path: &[usize]) -> Option<&'a LayoutNode> {
    let mut cur = root;
    for &idx in path {
        cur = cur.children.get(idx)?;
    }
    Some(cur)
}

/// Count total nodes in the UI tree.
pub fn count_nodes(node: &UINode) -> usize {
    let sub = node_children(node).map_or(0, |kids| kids.iter().map(count_nodes).sum());
    1 + sub
}

/// Build a breadcrumb string along `path` (e.g. `根节点 › 仙盟灵殿 › 前往修炼`).
pub fn breadcrumb_text(root: &UINode, path: &[usize]) -> String {
    let mut parts = Vec::with_capacity(path.len() + 1);
    let mut cur = root;
    parts.push(node_display_label(cur));
    for &idx in path {
        if let Some(next) = node_children(cur).and_then(|kids| kids.get(idx)) {
            parts.push(node_display_label(next));
            cur = next;
        } else {
            break;
        }
    }
    parts.join(" › ")
}

/// Construct a sensible, immediately visible widget with Chinese defaults.
pub fn default_widget(kind: WidgetKind, style: &StyleDNA, serial: usize) -> UINode {
    let is_light = style.is_light_theme();
    match kind {
        WidgetKind::Button => UINode::Button { skin: None, visible_label: None,
            id: format!("btn_new_{serial}"),
            label: if is_light { "确认操作".to_owned() } else { "确认按钮".to_owned() },
            variant: ButtonVariant::Primary,
            state: InteractionState::Normal,
            widget_state: None,
            contour: None,
            surface_edge: None,
            text_align: None,
            layout: LayoutProps {
                width: SizeSpec::Fixed(160.0),
                height: SizeSpec::Fixed(46.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::Label => UINode::Label {
            id: format!("label_new_{serial}"),
            text: "新建文字说明".to_owned(),
            role: LabelRole::Body,
            align: TextAlign::Left,
            color_override: None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(24.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::ProgressBar => UINode::ProgressBar {
            id: format!("bar_new_{serial}"),
            value: 0.75,
            label: Some("能量 750 / 1,000".to_owned()),
            fill_style: ProgressStyle::Accent,
            segments: Some(8),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(28.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::IconSlot => UINode::IconSlot { skin: None,
            id: format!("slot_new_{serial}"),
            rarity: ItemRarity::Epic,
            badge: Some("+1".to_owned()),
            emblem: if is_light { SlotEmblem::ElixirGourd } else { SlotEmblem::Crystal },
            label: Some(if is_light { "灵丹".to_owned() } else { "新装备".to_owned() }),
            stamp_key: None,
            frame_style: SlotFrameStyle::default(),
            alert_dot: false,
            contour: None,
            surface_edge: None,
            interaction_state: Default::default(),
            layout: LayoutProps {
                width: SizeSpec::Fixed(96.0),
                height: SizeSpec::Fixed(104.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::Badge => UINode::Badge {
            id: format!("badge_new_{serial}"),
            text: "新标签".to_owned(),
            accent: Some(style.palette.accent_primary),
            layout: LayoutProps {
                width: SizeSpec::Fixed(80.0),
                height: SizeSpec::Fixed(26.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::TabBar => UINode::TabBar {
            id: format!("tabs_new_{serial}"),
            tabs: vec!["总览".to_owned(), "属性".to_owned(), "强化".to_owned()],
            active_index: 0,
            notification_dots: vec![1],
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(40.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::Divider => UINode::Divider {
            id: format!("divider_new_{serial}"),
            title: Some("分组标题".to_owned()),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(24.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::ToggleSwitch => UINode::ToggleSwitch {
            id: format!("toggle_new_{serial}"),
            label: "功能开关".to_owned(),
            description: Some("开启后启用国风粒子与柔光特效".to_owned()),
            checked: true,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(56.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::Slider => UINode::Slider {
            id: format!("slider_new_{serial}"),
            label: "音效强度".to_owned(),
            value: 0.75,
            value_text: Some("75%".to_owned()),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(56.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::ListItem => UINode::ListItem {
            id: format!("item_new_{serial}"),
            title: "宗门历练委托".to_owned(),
            subtitle: Some("主线 · 前往灵脉秘境肃清妖气".to_owned()),
            badge_text: Some("普通".to_owned()),
            action_label: None,
            selected: false,
            accent: Some(style.palette.accent_secondary),
            emblem: SlotEmblem::JadeSword,
            stamp_key: None,
            pill_style: false,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(68.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::HeroStage => UINode::HeroStage {
            id: format!("hero_new_{serial}"),
            title: "青莲破云剑".to_owned(),
            subtitle: Some("九品仙器 · 本命法宝".to_owned()),
            level_badge: Some("Lv.23".to_owned()),
            stars: 4,
            max_stars: 5,
            emblem: SlotEmblem::JadeSword,
            power_text: Some("战力 +5,020".to_owned()),
            stamp_key: None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(240.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::Panel => UINode::Panel {
            id: format!("panel_new_{serial}"),
            title: None,
            panel_style: PanelStyle::SectionCard,
            nine_slice: true,
            close_button: Some(false),
            skin: None,
            bubble_tail: BubbleTail::default(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(140.0),
                padding: Edges::symmetric(12.0, 14.0),
                gap: 8.0,
                align: Align::Stretch,
                justify: Justify::Start,
                ..LayoutProps::default()
            },
            children: Vec::new(),
        },
        WidgetKind::Row => UINode::Row {
            id: format!("row_new_{serial}"),
            skin: None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Auto,
                gap: 10.0,
                align: Align::Center,
                justify: Justify::Start,
                ..LayoutProps::default()
            },
            children: Vec::new(),
        },
        WidgetKind::Column => UINode::Column {
            id: format!("col_new_{serial}"),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Auto,
                gap: 10.0,
                align: Align::Stretch,
                justify: Justify::Start,
                ..LayoutProps::default()
            },
            children: Vec::new(),
        },
        WidgetKind::Grid => UINode::Grid {
            id: format!("grid_new_{serial}"),
            columns: 2,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Auto,
                gap: 10.0,
                align: Align::Center,
                justify: Justify::Start,
                ..LayoutProps::default()
            },
            children: Vec::new(),
        },
        WidgetKind::MiniRadar => UINode::MiniRadar {
            id: format!("radar_new_{serial}"),
            zone_label: "SECTOR A".to_owned(),
            ping_text: Some("24 ms".to_owned()),
            accent: Some(style.palette.accent_primary),
            enemies: vec![[0.68, 0.32], [0.34, 0.72]],
            allies: vec![[0.45, 0.42]],
            layout: LayoutProps {
                width: SizeSpec::Fixed(180.0),
                height: SizeSpec::Fixed(180.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::HeroStat => UINode::HeroStat {
            id: format!("stat_new_{serial}"),
            value_text: "128".to_owned(),
            unit_text: Some("BPM".to_owned()),
            caption: Some("主数值指标".to_owned()),
            accent: Some(style.palette.accent_primary),
            align: TextAlign::Left,
            layout: LayoutProps {
                width: SizeSpec::Fixed(160.0),
                height: SizeSpec::Fixed(64.0),
                ..LayoutProps::default()
            },
        },
        WidgetKind::EqCurve => UINode::EqCurve {
            id: format!("eq_new_{serial}"),
            title: Some("Parametric EQ".to_owned()),
            accent: Some(style.palette.accent_primary),
            points: vec![
                [0.12, 0.42],
                [0.34, 0.68],
                [0.58, 0.46],
                [0.82, 0.64],
            ],
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(120.0),
                ..LayoutProps::default()
            },
        },
    }
}

/// Insert a new widget as a child of `selected` (if container) or as the next sibling (if leaf).
/// Returns the path of the newly inserted widget.
pub fn add_widget(
    root: &mut UINode,
    selected: &[usize],
    kind: WidgetKind,
    style: &StyleDNA,
    serial: usize,
) -> Option<Vec<usize>> {
    let widget = default_widget(kind, style, serial);
    // If selected node is a container, append as its last child.
    if let Some(target) = node_at_mut(root, selected)
        && let Some(mut children) = node_children_mut(target)
    {
        children.push_node(widget);
        let mut new_path = selected.to_vec();
        new_path.push(children.len().saturating_sub(1));
        return Some(new_path);
    }
    // Otherwise insert right after the selected leaf inside its parent container.
    let (&leaf_idx, parent_path) = selected.split_last()?;
    let parent = node_at_mut(root, parent_path)?;
    let mut siblings = node_children_mut(parent)?;
    let insert_at = (leaf_idx + 1).min(siblings.len());
    siblings.insert_node(insert_at, widget);
    let mut new_path = parent_path.to_vec();
    new_path.push(insert_at);
    Some(new_path)
}

/// Duplicate a selected non-root widget as the next sibling with a unique suffixed ID.
pub fn duplicate_widget(
    root: &mut UINode,
    selected: &[usize],
    serial: usize,
) -> Option<Vec<usize>> {
    let (&idx, parent_path) = selected.split_last()?;
    let parent = node_at_mut(root, parent_path)?;
    let mut siblings = node_children_mut(parent)?;
    let insert_at = siblings.duplicate_at(idx, serial)?;
    let mut new_path = parent_path.to_vec();
    new_path.push(insert_at);
    Some(new_path)
}

fn suffix_ids_recursive(node: &mut UINode, serial: usize) {
    let id = node_id_mut(node);
    if id.is_empty() {
        *id = format!("copy_{serial}");
    } else {
        *id = format!("{id}_copy{serial}");
    }
    if let Some(mut children) = node_children_mut(node) {
        children.for_each_mut(|ch| suffix_ids_recursive(ch, serial));
    }
}

/// Whether the selected non-root widget can move earlier among its siblings.
pub fn can_move_up(root: &UINode, selected: &[usize]) -> bool {
    let Some((&idx, parent_path)) = selected.split_last() else {
        return false;
    };
    idx > 0
        && node_at(root, parent_path)
            .and_then(node_children)
            .is_some_and(|s| idx < s.len())
}

/// Whether the selected non-root widget can move later among its siblings.
pub fn can_move_down(root: &UINode, selected: &[usize]) -> bool {
    let Some((&idx, parent_path)) = selected.split_last() else {
        return false;
    };
    node_at(root, parent_path)
        .and_then(node_children)
        .is_some_and(|s| idx + 1 < s.len())
}

/// Swap the selected non-root widget one slot up among its siblings.
pub fn move_widget_up(root: &mut UINode, selected: &[usize]) -> Option<Vec<usize>> {
    let (&idx, parent_path) = selected.split_last()?;
    if idx == 0 {
        return None;
    }
    let mut siblings = node_at_mut(root, parent_path).and_then(node_children_mut)?;
    if idx >= siblings.len() {
        return None;
    }
    siblings.swap(idx - 1, idx);
    let mut next = parent_path.to_vec();
    next.push(idx - 1);
    Some(next)
}

/// Swap the selected non-root widget one slot down among its siblings.
pub fn move_widget_down(root: &mut UINode, selected: &[usize]) -> Option<Vec<usize>> {
    let (&idx, parent_path) = selected.split_last()?;
    let mut siblings = node_at_mut(root, parent_path).and_then(node_children_mut)?;
    if idx + 1 >= siblings.len() {
        return None;
    }
    siblings.swap(idx, idx + 1);
    let mut next = parent_path.to_vec();
    next.push(idx + 1);
    Some(next)
}

/// Delete the selected non-root widget and safely return its parent path.
pub fn delete_widget(root: &mut UINode, selected: &[usize]) -> Option<Vec<usize>> {
    let (&idx, parent_path) = selected.split_last()?;
    let mut siblings = node_at_mut(root, parent_path).and_then(node_children_mut)?;
    if idx >= siblings.len() {
        return None;
    }
    siblings.remove(idx);
    Some(parent_path.to_vec())
}

/// Direct canvas hit-test on a solved `LayoutNode` tree.
/// Walks children in reverse paint order and returns the deepest (innermost) widget whose `rect`
/// contains `(x, y)` in UI-pixel coordinates.
pub fn hit_test_layout(root: &LayoutNode, x: f32, y: f32) -> Option<Vec<usize>> {
    if !rect_contains(root.rect, x, y) {
        return None;
    }
    let mut path = Vec::new();
    hit_test_rec(root, x, y, &mut path);
    Some(path)
}

fn hit_test_rec(node: &LayoutNode, x: f32, y: f32, path: &mut Vec<usize>) {
    for (idx, child) in node.children.iter().enumerate().rev() {
        if rect_contains(child.rect, x, y) {
            path.push(idx);
            hit_test_rec(child, x, y, path);
            return;
        }
    }
}

#[inline]
pub fn rect_contains(r: Rect, x: f32, y: f32) -> bool {
    r.width > 0.0
        && r.height > 0.0
        && x >= r.x
        && x <= r.right()
        && y >= r.y
        && y <= r.bottom()
}

/// Resolve the best Panel rect for drawing 9-Slice cut guides:
/// 1) selected node if it is a Panel,
/// 2) nearest ancestor Panel of `selected`,
/// 3) first Panel anywhere in the tree,
/// 4) fallback to root rect.
pub fn find_nine_slice_target(root: &UINode, layout: &LayoutNode, selected: &[usize]) -> Rect {
    for depth in (0..=selected.len()).rev() {
        let prefix = &selected[..depth];
        if let Some(UINode::Panel { .. }) = node_at(root, prefix)
            && let Some(ln) = layout_at(layout, prefix)
        {
            return ln.rect;
        }
    }
    find_first_panel_rect(root, layout).unwrap_or(layout.rect)
}

fn find_first_panel_rect(node: &UINode, layout: &LayoutNode) -> Option<Rect> {
    if matches!(node, UINode::Panel { .. }) {
        return Some(layout.rect);
    }
    let children = node_children(node)?;
    for (ch, cl) in children.iter().zip(layout.children.iter()) {
        if let Some(found) = find_first_panel_rect(ch, cl) {
            return Some(found);
        }
    }
    None
}

/// Export all 7 RGBA layers + composite + 9-slice + PhotoCraft recipe + `style_dna.json` + `ui_spec.json`
/// into `~/Documents/PhotoCraftExports/UiStudio/<stem>_<ts>/`.
#[cfg(not(target_arch = "wasm32"))]
pub fn export_ui_bundle(
    outcome: &RenderOutcome,
    style: &StyleDNA,
    spec: &UISpec,
    stem: &str,
) -> Result<(PathBuf, ExportManifest), String> {
    let safe_stem = sanitize_stem(stem);
    let out_dir = studio_export_dir(&safe_stem)?;
    let manifest =
        export_layered_output(outcome, &out_dir, &safe_stem).map_err(|e| e.to_string())?;

    let dna_json = style.to_json_pretty().map_err(|e| e.to_string())?;
    std::fs::write(out_dir.join("style_dna.json"), dna_json)
        .map_err(|e| format!("写入 style_dna.json 失败: {e}"))?;

    let spec_json = spec.to_json_pretty().map_err(|e| e.to_string())?;
    std::fs::write(out_dir.join("ui_spec.json"), spec_json)
        .map_err(|e| format!("写入 ui_spec.json 失败: {e}"))?;

    Ok((out_dir, manifest))
}

#[cfg(target_arch = "wasm32")]
pub fn export_ui_bundle(
    _outcome: &RenderOutcome,
    _style: &StyleDNA,
    _spec: &UISpec,
    _stem: &str,
) -> Result<(PathBuf, ExportManifest), String> {
    Err("浏览器端暂不支持直接导出到本地文件系统".to_owned())
}

/// Export 7 separated RGBA layers and hand them off to PhotoCraft's standard Photo editor
/// (`file.scripts.loadFilesIntoStack` with graceful fallback to `composite.png`), then switch mode.
pub fn send_to_photo_editor(
    app: &mut PhotocraftApp,
    ctx: &egui::Context,
    outcome: &RenderOutcome,
    style: &StyleDNA,
    spec: &UISpec,
    stem: &str,
) -> bool {
    match export_ui_bundle(outcome, style, spec, stem) {
        Ok((out_dir, manifest)) => {
            let comp_str = manifest.composite_png.to_string_lossy().into_owned();

            // Built in RAM: the layers are already in memory, and automation may not open ambient
            // paths (`file.scripts.loadFilesIntoStack` is refused there), which used to drop this
            // to the flat composite silently.
            let loaded_stack = match layered_ui_document(outcome, stem) {
                Ok(doc) => {
                    app.session.add_document(doc, None);
                    app.sync_views();
                    true
                }
                Err(_) => false,
            };
            if !loaded_stack && manifest.composite_png.is_file() {
                let _ = photocraft_ui_egui::menus::invoke(app, ctx, "file.open", json!({"path": comp_str}));
            }

            app.studio_mode = photocraft_ui_egui::StudioMode::Photo;
            let dir_str = out_dir.to_string_lossy().into_owned();
            let title = if loaded_stack {
                "已将 7 层独立 RGBA 图层发送到图像编辑"
            } else {
                "已将合成界面发送到图像编辑"
            };
            app.ui.status = format!("{title} — {dir_str}");
            app.ui.status_error = false;
            photocraft_ui_egui::notices::post(
                app,
                title,
                vec![format!("导出目录：{dir_str}")],
                Tone::Neutral,
                None,
            );
            loaded_stack
        }
        Err(err) => {
            let title = format!("发送到图像编辑失败：{err}");
            app.ui.status = title.clone();
            app.ui.status_error = true;
            photocraft_ui_egui::notices::post(app, title, Vec::new(), Tone::Bad, None);
            false
        }
    }
}

/// The 7 baked layers as one native 8-bit document, `01_drop_shadow` at the bottom.
fn layered_ui_document(outcome: &RenderOutcome, name: &str) -> Result<photocraft_doc::Document, String> {
    let (w, h) = outcome.composite.dimensions();
    let mut doc = photocraft_doc::Document::new(
        name,
        photocraft_geom::Size::new(w, h),
        photocraft_doc::ColorMode::Rgb,
        photocraft_doc::SampleType::U8,
    );
    let fmt = doc.pixel_format();
    let ch = fmt.channels();
    for (layer_name, img) in outcome.layers.named_layers() {
        if img.dimensions() != (w, h) {
            return Err(format!("layer `{layer_name}` is not {w}x{h}"));
        }
        let mut raw = Vec::with_capacity((w as usize) * (h as usize) * ch);
        for p in img.pixels() {
            let rgba = p.0.map(|c| f32::from(c) / 255.0);
            raw.extend_from_slice(&photocraft_raster::from_rgba(&fmt, rgba)[..ch]);
        }
        let mut surface = photocraft_raster::Surface::new(fmt);
        surface.write_region(doc.bounds(), &raw);
        doc.layers.push(photocraft_doc::Layer::new(
            layer_name,
            photocraft_doc::LayerContent::Raster(surface),
        ));
    }
    Ok(doc)
}

/// Export bundle to disk and surface a Chinese toast notice with the full output folder path.
pub fn export_with_notice(
    app: &mut PhotocraftApp,
    outcome: &RenderOutcome,
    style: &StyleDNA,
    spec: &UISpec,
    stem: &str,
) {
    match export_ui_bundle(outcome, style, spec, stem) {
        Ok((out_dir, manifest)) => {
            let dir_str = out_dir.to_string_lossy().into_owned();
            let title = "已导出 7 层 RGBA + 9-Slice + StyleDNA";
            let detail = format!(
                "包含 {} 张分层 PNG、9-Slice 元数据与 JSON 配方",
                manifest.layer_pngs.len()
            );
            app.ui.status = format!("{title} — {dir_str}");
            app.ui.status_error = false;
            photocraft_ui_egui::notices::post(
                app,
                title,
                vec![detail, format!("路径：{dir_str}")],
                Tone::Neutral,
                None,
            );
        }
        Err(err) => {
            let title = format!("导出游戏 UI 资产失败：{err}");
            app.ui.status = title.clone();
            app.ui.status_error = true;
            photocraft_ui_egui::notices::post(app, title, Vec::new(), Tone::Bad, None);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn sanitize_stem(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "game_ui".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn studio_export_dir(stem: &str) -> Result<PathBuf, String> {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .map(|home| home.join("Documents"))
        .filter(|docs| docs.is_dir())
        .map(|docs| docs.join("PhotoCraftExports").join("UiStudio"))
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|d| d.join("UiStudioExports")))
        })
        .unwrap_or_else(|| std::env::temp_dir().join("UiStudioExports"));
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dir = base.join(format!("{stem}_{ts}"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use craft_ui_composer::{
        AnchorItem, AnchorPoint, AssetAnchor, BubbleTail, ButtonVariant, DockPane, Edges,
        InteractionState, ItemRarity, LabelRole, LayoutProps, NodeSkin, PanelStyle, SizeSpec,
        SlotEmblem, SlotFrameStyle, SplitDirection, SpriteStampSpec, TextAlign, TextSpan,
        TrackClip, TrackClipStyle, UINode, UISpec, chibi_cartoon_pop, compile_ui, scifi_mecha_neon,
        xianxia_chibi,
    };

    use super::{
        WidgetKind, add_widget, breadcrumb_text, can_move_down, can_move_up, count_nodes,
        delete_widget, duplicate_widget, hit_test_layout, layout_at, move_widget_down,
        move_widget_up, node_at, node_at_mut, node_display_label, node_id_mut, node_layout_mut,
        node_type_badge,
    };

    #[test]
    fn uispec_v2_nodes_traverse_mutate_and_compile_cleanly() -> Result<(), String> {
        let style = xianxia_chibi();
        let rich = UINode::RichText {
            id: "prompt_hint".to_owned(),
            spans: vec![
                TextSpan {
                    text: "E".to_owned(),
                    color: None,
                    keycap_bg: Some(style.palette.accent_primary),
                },
                TextSpan {
                    text: " 交互拾取".to_owned(),
                    color: None,
                    keycap_bg: None,
                },
            ],
            role: LabelRole::Body,
            align: TextAlign::Left,
            layout: LayoutProps::default(),
        };
        let track = UINode::TimelineTrack {
            id: "bgm_track".to_owned(),
            name: "古筝主旋律".to_owned(),
            muted: false,
            solo: true,
            accent: Some(style.palette.accent_secondary),
            beat_divisions: 16,
            clips: vec![TrackClip {
                start: 0.1,
                duration: 0.4,
                label: "Intro".to_owned(),
                color: None,
            }],
            show_ruler: true,
            playhead: Some(0.35),
            clip_style: TrackClipStyle::Waveform,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(56.0),
                ..LayoutProps::default()
            },
        };
        let split = UINode::DockSplit {
            id: "workspace_split".to_owned(),
            direction: SplitDirection::Horizontal,
            divider_width: 2.0,
            layout: LayoutProps {
                width: SizeSpec::Fixed(520.0),
                height: SizeSpec::Fixed(96.0),
                ..LayoutProps::default()
            },
            panes: vec![
                DockPane {
                    ratio: 1.0,
                    min_size: 160.0,
                    node: Box::new(rich),
                },
                DockPane {
                    ratio: 2.0,
                    min_size: 200.0,
                    node: Box::new(track),
                },
            ],
        };
        let mut root = UINode::AnchorOverlay {
            id: "hud_root".to_owned(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                ..LayoutProps::default()
            },
            items: vec![AnchorItem { rotation_deg: 0.0, overlap_group: None,
                anchor: AnchorPoint::BottomCenter,
                offset_x: 0.0,
                offset_y: -24.0,
                width: SizeSpec::Fixed(520.0),
                height: SizeSpec::Fixed(96.0),
                node: Box::new(split),
            }],
        };

        assert_eq!(count_nodes(&root), 4);
        assert_eq!(node_type_badge(&root).0, "锚点层");
        assert!(node_display_label(&root).contains("1项"));

        let split_node = node_at(&root, &[0]).ok_or("missing DockSplit at [0]")?;
        assert_eq!(node_type_badge(split_node).0, "分栏区");
        assert!(node_display_label(split_node).contains("左右·2栏"));

        let rich_node = node_at(&root, &[0, 0]).ok_or("missing RichText at [0, 0]")?;
        assert_eq!(node_type_badge(rich_node).0, "富文本");
        assert!(node_display_label(rich_node).contains("[E] 交互拾取"));

        let track_node = node_at(&root, &[0, 1]).ok_or("missing TimelineTrack at [0, 1]")?;
        assert_eq!(node_type_badge(track_node).0, "时间轨");
        assert!(node_display_label(track_node).contains("古筝主旋律 (1片段)"));

        // Breadcrumb & mutable ID/layout accessors across AnchorOverlay -> DockSplit -> TimelineTrack
        let crumb = breadcrumb_text(&root, &[0, 1]);
        assert!(crumb.contains("hud_root") && crumb.contains("古筝主旋律"));
        if let Some(t) = node_at_mut(&mut root, &[0, 1]) {
            *node_id_mut(t) = "bgm_track_renamed".to_owned();
            node_layout_mut(t).min_height = 48.0;
        }
        assert_eq!(node_at(&root, &[0, 1]).map(UINode::id), Some("bgm_track_renamed"));

        // CRUD inside AnchorOverlay (inserts WidgetKind::Panel with skin: None & BubbleTail::default)
        let added_panel = add_widget(&mut root, &[], WidgetKind::Panel, &style, 7)
            .ok_or("add Panel into AnchorOverlay failed")?;
        assert_eq!(added_panel, vec![1]);
        assert_eq!(count_nodes(&root), 5);
        assert!(can_move_up(&root, &[1]));
        assert!(can_move_down(&root, &[0]));

        // Duplicate, reorder, and delete inside DockSplit
        let dup_pane = duplicate_widget(&mut root, &[0, 1], 8).ok_or("duplicate DockPane failed")?;
        assert_eq!(dup_pane, vec![0, 2]);
        assert_eq!(count_nodes(&root), 6);
        assert_eq!(move_widget_up(&mut root, &[0, 2]).as_deref(), Some([0, 1].as_slice()));
        assert_eq!(move_widget_down(&mut root, &[0, 1]).as_deref(), Some([0, 2].as_slice()));
        assert_eq!(delete_widget(&mut root, &[0, 2]).as_deref(), Some([0].as_slice()));
        assert_eq!(count_nodes(&root), 5);

        // Compile & verify LayoutNode <-> UINode path alignment via canvas hit testing
        let spec = UISpec {
            canvas_width: 800,
            canvas_height: 480,
            backdrop_color: None,
            backdrop_vignette: false,
            root,
        };
        let outcome = compile_ui(&spec, &style).map_err(|e| format!("compile_ui failed: {e}"))?;
        let track_layout = layout_at(&outcome.layout.root, &[0, 1])
            .ok_or("missing layout node for TimelineTrack at [0, 1]")?;
        assert_eq!(track_layout.id, "bgm_track_renamed");
        let hit = hit_test_layout(
            &outcome.layout.root,
            track_layout.rect.center_x(),
            track_layout.rect.center_y(),
        );
        assert_eq!(hit.as_deref(), Some([0, 1].as_slice()));
        Ok(())
    }

    #[test]
    fn uispec_v31_nodes_navigate_rename_mutate_and_compile_cleanly() -> Result<(), String> {
        let style = scifi_mecha_neon();
        let radar = UINode::MiniRadar {
            id: "tac_radar".to_owned(),
            zone_label: "ALPHA BAY".to_owned(),
            ping_text: Some("18 ms".to_owned()),
            accent: Some(style.palette.accent_primary),
            enemies: vec![[0.72, 0.28]],
            allies: vec![[0.38, 0.54]],
            layout: LayoutProps {
                width: SizeSpec::Fixed(180.0),
                height: SizeSpec::Fixed(180.0),
                ..LayoutProps::default()
            },
        };
        let hero_stat = UINode::HeroStat {
            id: "fps_stat".to_owned(),
            value_text: "144".to_owned(),
            unit_text: Some("FPS".to_owned()),
            caption: Some("帧率监视".to_owned()),
            accent: Some(style.palette.accent_secondary),
            align: TextAlign::Center,
            layout: LayoutProps {
                width: SizeSpec::Fixed(160.0),
                height: SizeSpec::Fixed(72.0),
                ..LayoutProps::default()
            },
        };
        let eq = UINode::EqCurve {
            id: "master_eq".to_owned(),
            title: Some("Master EQ".to_owned()),
            accent: Some(style.palette.accent_primary),
            points: vec![[0.15, 0.48], [0.50, 0.70], [0.85, 0.56]],
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(128.0),
                ..LayoutProps::default()
            },
        };
        let btn = UINode::Button { skin: None, visible_label: None,
            id: "align_btn".to_owned(),
            label: "左对齐操作".to_owned(),
            variant: ButtonVariant::Primary,
            state: InteractionState::Normal,
            widget_state: None,
            contour: None,
            surface_edge: None,
            text_align: Some(TextAlign::Left),
            layout: LayoutProps {
                width: SizeSpec::Fixed(180.0),
                height: SizeSpec::Fixed(40.0),
                ..LayoutProps::default()
            },
        };
        let slot = UINode::IconSlot { skin: None,
            id: "ult_slot".to_owned(),
            rarity: ItemRarity::Legendary,
            badge: Some("Q".to_owned()),
            emblem: SlotEmblem::Crosshair,
            label: Some("战术锁定".to_owned()),
            stamp_key: None,
            frame_style: SlotFrameStyle::default(),
            alert_dot: false,
            contour: None,
            surface_edge: None,
            interaction_state: Default::default(),
            layout: LayoutProps {
                width: SizeSpec::Fixed(84.0),
                height: SizeSpec::Fixed(88.0),
                ..LayoutProps::default()
            },
        };
        let mut root = UINode::Column {
            id: "v31_root".to_owned(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                gap: 10.0,
                ..LayoutProps::default()
            },
            children: vec![radar, hero_stat, eq, btn, slot],
        };

        assert_eq!(count_nodes(&root), 6);

        // Verify badges, display labels, and breadcrumbs for MiniRadar, HeroStat, and EqCurve
        let n_radar = node_at(&root, &[0]).ok_or("missing MiniRadar at [0]")?;
        assert_eq!(node_type_badge(n_radar).0, "战术雷达");
        assert_eq!(node_display_label(n_radar), "ALPHA BAY · 18 ms");
        assert!(breadcrumb_text(&root, &[0]).contains("ALPHA BAY · 18 ms"));

        let n_stat = node_at(&root, &[1]).ok_or("missing HeroStat at [1]")?;
        assert_eq!(node_type_badge(n_stat).0, "大号数值");
        assert_eq!(node_display_label(n_stat), "144 FPS");
        assert!(breadcrumb_text(&root, &[1]).contains("144 FPS"));

        let n_eq = node_at(&root, &[2]).ok_or("missing EqCurve at [2]")?;
        assert_eq!(node_type_badge(n_eq).0, "EQ曲线");
        assert_eq!(node_display_label(n_eq), "Master EQ (3频段)");
        assert!(breadcrumb_text(&root, &[2]).contains("Master EQ (3频段)"));

        // Mutate IDs & layouts via node_at_mut / node_id_mut / node_layout_mut
        for &(idx, new_id, min_h) in &[
            (0usize, "tac_radar_v2", 160.0_f32),
            (1usize, "fps_stat_v2", 64.0_f32),
            (2usize, "master_eq_v2", 112.0_f32),
        ] {
            let node = node_at_mut(&mut root, &[idx]).ok_or("missing v3.1 node for mutation")?;
            *node_id_mut(node) = new_id.to_owned();
            node_layout_mut(node).min_height = min_h;
            assert_eq!(node.id(), new_id);
            assert!((node.layout_props().min_height - min_h).abs() < 0.01);
        }

        // CRUD: add, duplicate, reorder, and delete v3.1 widgets
        let added_eq = add_widget(&mut root, &[], WidgetKind::EqCurve, &style, 11)
            .ok_or("add EqCurve failed")?;
        assert_eq!(added_eq, vec![5]);
        let dup_radar = duplicate_widget(&mut root, &[0], 12).ok_or("duplicate MiniRadar failed")?;
        assert_eq!(dup_radar, vec![1]);
        assert_eq!(count_nodes(&root), 8);
        assert_eq!(delete_widget(&mut root, &[1]).as_deref(), Some([].as_slice()));
        assert_eq!(delete_widget(&mut root, &[5]).as_deref(), Some([].as_slice()));
        assert_eq!(count_nodes(&root), 6);

        // Compile end-to-end and verify LayoutTree hit-testing for MiniRadar, HeroStat, and EqCurve
        let spec = UISpec {
            canvas_width: 640,
            canvas_height: 620,
            backdrop_color: None,
            backdrop_vignette: false,
            root,
        };
        let outcome = compile_ui(&spec, &style).map_err(|e| format!("compile_ui v3.1 failed: {e}"))?;
        for &(idx, expected_id) in &[(0usize, "tac_radar_v2"), (1, "fps_stat_v2"), (2, "master_eq_v2")] {
            let ln = layout_at(&outcome.layout.root, &[idx])
                .ok_or_else(|| format!("missing layout node for {expected_id}"))?;
            assert_eq!(ln.id, expected_id);
            let hit = hit_test_layout(&outcome.layout.root, ln.rect.center_x(), ln.rect.center_y());
            assert_eq!(hit.as_deref(), Some([idx].as_slice()));
        }
        Ok(())
    }

    #[test]
    fn uispec_v4_icon_slot_arch_tab_pill_list_item_and_bottom_center_tail_compile_cleanly()
    -> Result<(), String> {
        let mut style = chibi_cartoon_pop();
        let inline_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><circle cx="16" cy="16" r="12" fill="#46B86D" stroke="#3B2518" stroke-width="2.5"/></svg>"##;
        style.asset_kit.icon_stamps.insert(
            "island_leaf".to_owned(),
            SpriteStampSpec::from_svg_inline(inline_svg, AssetAnchor::CenterFill),
        );

        let arch_slot = UINode::IconSlot { skin: None,
            id: "tab_bag".to_owned(),
            rarity: ItemRarity::Rare,
            badge: Some("x3".to_owned()),
            emblem: SlotEmblem::Potion,
            label: Some("行囊".to_owned()),
            stamp_key: Some("island_leaf".to_owned()),
            frame_style: SlotFrameStyle::ArchTab,
            alert_dot: true,
            contour: None,
            surface_edge: None,
            interaction_state: Default::default(),
            layout: LayoutProps {
                width: SizeSpec::Fixed(92.0),
                height: SizeSpec::Fixed(104.0),
                ..LayoutProps::default()
            },
        };
        let pill_item = UINode::ListItem {
            id: "pill_quest".to_owned(),
            title: "采集热带椰果".to_owned(),
            subtitle: Some("进度 2 / 5".to_owned()),
            badge_text: Some("进行中".to_owned()),
            action_label: Some("前往".to_owned()),
            selected: true,
            accent: Some(style.palette.accent_primary),
            emblem: SlotEmblem::Star,
            stamp_key: Some("island_leaf".to_owned()),
            pill_style: true,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(64.0),
                ..LayoutProps::default()
            },
        };
        let bubble = UINode::Panel {
            id: "npc_bubble".to_owned(),
            title: None,
            panel_style: PanelStyle::SpeechBubble,
            nine_slice: false,
            close_button: Some(false),
            skin: Some(NodeSkin {
                svg_template: None,
                svg_template_path: None,
                ..NodeSkin::default()
            }),
            bubble_tail: BubbleTail::BottomCenter,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fixed(68.0),
                padding: Edges::symmetric(10.0, 16.0),
                ..LayoutProps::default()
            },
            children: vec![UINode::Label {
                id: "npc_line".to_owned(),
                text: "欢迎来到海岛集市！".to_owned(),
                role: LabelRole::Body,
                align: TextAlign::Center,
                color_override: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    ..LayoutProps::default()
                },
            }],
        };

        let mut root = UINode::Column {
            id: "v4_root".to_owned(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                padding: Edges::all(20.0),
                gap: 14.0,
                ..LayoutProps::default()
            },
            children: vec![arch_slot, pill_item, bubble],
        };

        // Also verify default_widget produces valid v4 IconSlot & ListItem nodes via add_widget
        let added_slot =
            add_widget(&mut root, &[], WidgetKind::IconSlot, &style, 21).ok_or("add IconSlot failed")?;
        let added_item =
            add_widget(&mut root, &[], WidgetKind::ListItem, &style, 22).ok_or("add ListItem failed")?;
        assert_eq!(added_slot, vec![3]);
        assert_eq!(added_item, vec![4]);
        assert_eq!(count_nodes(&root), 7);

        let spec = UISpec {
            canvas_width: 640,
            canvas_height: 540,
            backdrop_color: None,
            backdrop_vignette: false,
            root,
        };
        let outcome = compile_ui(&spec, &style).map_err(|e| format!("compile_ui v4 failed: {e}"))?;
        assert!(
            outcome.layout.warnings.is_empty(),
            "unexpected v4 layout warnings: {:?}",
            outcome.layout.warnings
        );
        for &(idx, expected_id) in &[(0usize, "tab_bag"), (1, "pill_quest"), (2, "npc_bubble")] {
            let ln = layout_at(&outcome.layout.root, &[idx])
                .ok_or_else(|| format!("missing v4 layout node for {expected_id}"))?;
            assert_eq!(ln.id, expected_id);
        }
        Ok(())
    }
}
