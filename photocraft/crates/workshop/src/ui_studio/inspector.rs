//! Pane 3 (Right): Dual-Tab Property Inspector (`属性检查器`).
//! - Tab 1 (`当前控件`): Individual single-widget inspector matching every `UINode` variant plus
//!   universal `LayoutProps` and root canvas settings.
//! - Tab 2 (`风格 DNA`): Delegates to [`super::style_inspector::show_style_dna_editor`].

use craft_ui_composer::{
    Align, AnchorItem, AnchorPoint, BubbleTail, ButtonVariant, Color, DockPane, Edges,
    FunctionalRole, InteractionState, ItemRarity, Justify, LabelRole, LayoutProps, LayoutTree,
    LuminanceKey, MaterialShadowProfile, PanelStyle, ProgressStyle, SizeSpec, SlotEmblem,
    SlotFrameStyle, SplitDirection, StrokeGrammar, StyleDNA, TextAlign, TextSpan, TrackClip,
    TrackClipStyle, UINode, UISpec, derive_chromatic_outline, evaluate_color_guardrails,
    resolve_functional_energy,
};
use egui::{
    CollapsingHeader, Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Slider, Stroke,
    Vec2,
};

use super::ops::{
    InspectorTab, breadcrumb_text, dropdown_select, layout_at, node_at_mut, node_display_label,
    node_id_mut, node_layout_mut, node_type_badge,
};
use super::style_inspector::{color_swatch, show_style_dna_editor};

/// Outcome of one frame of the Right Inspector panel.
#[derive(Default)]
pub struct InspectorOutput {
    pub spec_changed: bool,
    pub style_changed: bool,
    pub select_parent: bool,
}

#[derive(Clone, Copy)]
struct PaletteQuick {
    accent_primary: Color,
    danger: Color,
    success: Color,
}

/// Render the Right Inspector pane (`属性检查器`).
pub fn show_inspector(
    ui: &mut egui::Ui,
    tab: &mut InspectorTab,
    uniform_padding: &mut bool,
    spec: &mut UISpec,
    style: &mut StyleDNA,
    selected_path: &[usize],
    layout: Option<&LayoutTree>,
) -> InspectorOutput {
    let mut out = InspectorOutput::default();

    // Header + 2-tab switcher
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("属性检查器")
                .strong()
                .size(13.0)
                .color(Color32::from_rgb(0xEA, 0xEE, 0xF5)),
        );
    });
    ui.add_space(4.0);

    ui.columns(2, |cols| {
        let w0 = cols[0].available_width();
        let w1 = cols[1].available_width();
        if cols[0]
            .add_sized(
                Vec2::new(w0, 26.0),
                egui::Button::selectable(*tab == InspectorTab::Widget, RichText::new("当前控件").size(12.5)),
            )
            .clicked()
        {
            *tab = InspectorTab::Widget;
        }
        if cols[1]
            .add_sized(
                Vec2::new(w1, 26.0),
                egui::Button::selectable(*tab == InspectorTab::StyleDna, RichText::new("风格 DNA").size(12.5)),
            )
            .clicked()
        {
            *tab = InspectorTab::StyleDna;
        }
    });
    ui.separator();

    ScrollArea::vertical()
        .id_salt(("ui_studio_inspector_scroll", *tab as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            match *tab {
                InspectorTab::Widget => {
                    show_widget_tab(ui, uniform_padding, spec, style, selected_path, layout, &mut out);
                }
                InspectorTab::StyleDna => {
                    out.style_changed |= show_style_dna_color_policy_section(ui, style);
                    out.style_changed |= show_style_dna_v3_section(ui, style);
                    out.style_changed |= show_style_dna_editor(ui, style);
                }
            }
            ui.add_space(12.0);
        });

    out
}

fn show_widget_tab(
    ui: &mut egui::Ui,
    uniform_padding: &mut bool,
    spec: &mut UISpec,
    style: &mut StyleDNA,
    selected_path: &[usize],
    layout: Option<&LayoutTree>,
    out: &mut InspectorOutput,
) {
    let breadcrumb = breadcrumb_text(&spec.root, selected_path);
    let resolved_rect = layout
        .and_then(|tree| layout_at(&tree.root, selected_path))
        .map(|ln| ln.rect);
    let palette_quick = PaletteQuick {
        accent_primary: style.palette.accent_primary,
        danger: style.palette.danger,
        success: style.palette.success,
    };

    let Some(node) = node_at_mut(&mut spec.root, selected_path) else {
        ui.label(RichText::new("未选中有效控件，请在左侧层级树或画布中点击控件。").color(Color32::from_rgb(0xB0, 0xB8, 0xC6)));
        return;
    };

    let (badge, badge_col) = node_type_badge(node);
    let display = node_display_label(node);

    // Selected widget summary card
    Frame::NONE
        .fill(Color32::from_rgb(0x26, 0x2A, 0x32))
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x3B, 0x42, 0x4E)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("[{badge}]")).strong().color(badge_col).size(12.5));
                ui.label(RichText::new(display).strong().color(Color32::from_rgb(0xF0, 0xF4, 0xFA)).size(12.5));
                if !selected_path.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("↑ 选中父级").clicked() {
                            out.select_parent = true;
                        }
                    });
                }
            });
            ui.label(
                RichText::new(breadcrumb)
                    .size(10.5)
                    .color(Color32::from_rgb(0x8D, 0x98, 0xAA)),
            );
            if let Some(r) = resolved_rect {
                ui.label(
                    RichText::new(format!(
                        "实际布局: X {:.0} · Y {:.0} · {:.0}×{:.0} px",
                        r.x, r.y, r.width, r.height
                    ))
                    .size(10.5)
                    .color(Color32::from_rgb(0xFF, 0xCF, 0x82)),
                );
            }
        });

    // Dedicated per-widget property editor
    CollapsingHeader::new(RichText::new("控件专属属性").strong().size(12.5))
        .id_salt("ui_insp_specific")
        .default_open(true)
        .show(ui, |ui| {
            out.spec_changed |= show_node_specific_props(ui, node, uniform_padding, palette_quick);
        });

    // Universal layout properties
    CollapsingHeader::new(RichText::new("通用布局属性 (LayoutProps)").strong().size(12.5))
        .id_salt("ui_insp_layout")
        .default_open(true)
        .show(ui, |ui| {
            out.spec_changed |= show_common_layout_props(ui, node);
        });

    // Root-only canvas size & backdrop editor
    if selected_path.is_empty() {
        CollapsingHeader::new(RichText::new("画布总尺寸与背景").strong().size(12.5))
            .id_salt("ui_insp_canvas_root")
            .default_open(true)
            .show(ui, |ui| {
                let (spec_ch, style_ch) = show_root_canvas_props(ui, spec, style);
                out.spec_changed |= spec_ch;
                out.style_changed |= style_ch;
            });
    }
}

fn show_root_canvas_props(
    ui: &mut egui::Ui,
    spec: &mut UISpec,
    style: &mut StyleDNA,
) -> (bool, bool) {
    let mut spec_ch = false;
    let mut style_ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([68.0, 18.0], egui::Label::new(RichText::new("方案名称").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(&mut style.name).desired_width(ui.available_width()))
            .changed()
        {
            if style.name.trim().is_empty() {
                style.name = "custom_ui".to_owned();
            }
            style_ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([68.0, 18.0], egui::Label::new(RichText::new("画布宽度").size(11.5)));
        if ui
            .add(Slider::new(&mut spec.canvas_width, 320..=1920).suffix(" px"))
            .changed()
        {
            spec_ch = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_sized([68.0, 18.0], egui::Label::new(RichText::new("画布高度").size(11.5)));
        if ui
            .add(Slider::new(&mut spec.canvas_height, 320..=1920).suffix(" px"))
            .changed()
        {
            spec_ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_bg = spec.backdrop_color.is_some();
        if ui.checkbox(&mut has_bg, "画布背景色").changed() {
            spec.backdrop_color = if has_bg {
                Some(Color::rgb(20, 24, 32))
            } else {
                None
            };
            spec_ch = true;
        }
        if let Some(ref mut col) = spec.backdrop_color {
            spec_ch |= color_swatch(ui, col, true);
        } else {
            ui.label(RichText::new("透明 PNG 导出").size(11.0).color(Color32::from_rgb(0x88, 0x92, 0xA0)));
        }
    });

    if spec.backdrop_color.is_some() && ui.checkbox(&mut spec.backdrop_vignette, "启用氛围晕影背景").changed() {
        spec_ch = true;
    }

    (spec_ch, style_ch)
}

fn show_common_layout_props(ui: &mut egui::Ui, node: &mut UINode) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("控件 ID").size(11.5)));
        let id = node_id_mut(node);
        if ui
            .add(egui::TextEdit::singleline(id).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });

    let lp = node_layout_mut(node);
    ch |= show_size_spec_row(ui, "宽度模式", &mut lp.width, 16.0..=1600.0);
    ch |= show_size_spec_row(ui, "高度模式", &mut lp.height, 8.0..=1200.0);

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("弹性权重").size(11.5)));
        if ui
            .add(Slider::new(&mut lp.weight, 0.0..=4.0).clamping(egui::SliderClamping::Always))
            .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("最小尺寸").size(11.5)));
        ui.label(RichText::new("宽").size(11.0));
        if ui
            .add(egui::DragValue::new(&mut lp.min_width).range(0.0..=1600.0).speed(1.0).suffix("px"))
            .changed()
        {
            ch = true;
        }
        ui.label(RichText::new("高").size(11.0));
        if ui
            .add(egui::DragValue::new(&mut lp.min_height).range(0.0..=1200.0).speed(1.0).suffix("px"))
            .changed()
        {
            ch = true;
        }
    });

    ch
}

fn show_size_spec_row(
    ui: &mut egui::Ui,
    label: &str,
    spec: &mut SizeSpec,
    px_range: std::ops::RangeInclusive<f32>,
) -> bool {
    let mut ch = false;
    let mode_tag = match *spec {
        SizeSpec::Auto => 0_u8,
        SizeSpec::Fill => 1_u8,
        SizeSpec::Fixed(_) => 2_u8,
    };
    let mut picked = mode_tag;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new(label).size(11.5)));
        dropdown_select(ui, 134.0, &mut picked, &[0, 1, 2], size_mode_zh);
    });

    if picked != mode_tag {
        *spec = match picked {
            0 => SizeSpec::Auto,
            1 => SizeSpec::Fill,
            _ => SizeSpec::Fixed(120.0),
        };
        ch = true;
    }

    if let SizeSpec::Fixed(ref mut px) = *spec {
        ui.horizontal(|ui| {
            ui.add_space(68.0);
            if ui
                .add(Slider::new(px, px_range).clamping(egui::SliderClamping::Always).suffix(" px"))
                .changed()
            {
                ch = true;
            }
        });
    }
    ch
}

fn size_mode_zh(tag: u8) -> &'static str {
    match tag {
        0 => "自动 Auto",
        1 => "填满 Fill",
        _ => "固定像素 Fixed",
    }
}

fn show_node_specific_props(
    ui: &mut egui::Ui,
    node: &mut UINode,
    uniform_padding: &mut bool,
    palette: PaletteQuick,
) -> bool {
    match node {
        UINode::Panel {
            title,
            panel_style,
            nine_slice,
            close_button,
            bubble_tail,
            layout,
            ..
        } => show_panel_props(
            ui,
            title,
            panel_style,
            nine_slice,
            close_button,
            bubble_tail,
            layout,
            uniform_padding,
        ),
        UINode::Button {
            label,
            variant,
            state,
            text_align,
            ..
        } => show_button_props(ui, label, variant, state, text_align),
        UINode::Label {
            text,
            role,
            align,
            color_override,
            ..
        } => show_label_props(ui, text, role, align, color_override),
        UINode::ProgressBar {
            value,
            label,
            fill_style,
            segments,
            ..
        } => show_progress_props(ui, value, label, fill_style, segments),
        UINode::IconSlot {
            rarity,
            badge,
            emblem,
            label,
            stamp_key,
            frame_style,
            alert_dot,
            ..
        } => show_icon_slot_props(
            ui,
            rarity,
            badge,
            emblem,
            label,
            stamp_key,
            frame_style,
            alert_dot,
        ),
        UINode::TabBar {
            tabs,
            active_index,
            notification_dots,
            ..
        } => show_tab_bar_props(ui, tabs, active_index, notification_dots),
        UINode::Badge { text, accent, .. } => show_badge_props(ui, text, accent, palette),
        UINode::Grid {
            columns, layout, ..
        } => show_grid_props(ui, columns, layout, uniform_padding),
        UINode::Row { layout, .. }
        | UINode::Column { layout, .. }
        | UINode::Stack { layout, .. } => show_container_layout_props(ui, layout, uniform_padding),
        UINode::Divider { title, layout, .. } => show_divider_props(ui, title, layout),
        UINode::ToggleSwitch {
            label,
            description,
            checked,
            ..
        } => show_toggle_props(ui, label, description, checked),
        UINode::Slider {
            label,
            value,
            value_text,
            ..
        } => show_slider_props(ui, label, value, value_text),
        UINode::ListItem {
            title,
            subtitle,
            badge_text,
            action_label,
            selected,
            emblem,
            stamp_key,
            pill_style,
            ..
        } => show_list_item_props(
            ui,
            title,
            subtitle,
            badge_text,
            action_label,
            selected,
            emblem,
            stamp_key,
            pill_style,
        ),
        UINode::HeroStage {
            title,
            subtitle,
            level_badge,
            stars,
            max_stars,
            emblem,
            power_text,
            ..
        } => show_hero_stage_props(
            ui,
            title,
            subtitle,
            level_badge,
            stars,
            max_stars,
            emblem,
            power_text,
        ),
        UINode::AnchorOverlay { items, layout, .. } => {
            show_anchor_overlay_props(ui, items, layout, uniform_padding)
        }
        UINode::DockSplit {
            direction,
            divider_width,
            panes,
            layout,
            ..
        } => show_dock_split_props(ui, direction, divider_width, panes, layout, uniform_padding),
        UINode::RichText {
            spans, role, align, ..
        } => show_rich_text_props(ui, spans, role, align, palette),
        UINode::TimelineTrack {
            name,
            muted,
            solo,
            accent,
            beat_divisions,
            clips,
            show_ruler,
            playhead,
            clip_style,
            ..
        } => show_timeline_track_props(
            ui,
            name,
            muted,
            solo,
            accent,
            beat_divisions,
            clips,
            show_ruler,
            playhead,
            clip_style,
            palette,
        ),
        UINode::MiniRadar {
            zone_label,
            ping_text,
            accent,
            enemies,
            allies,
            ..
        } => show_mini_radar_props(ui, zone_label, ping_text, accent, enemies, allies, palette),
        UINode::HeroStat {
            value_text,
            unit_text,
            caption,
            accent,
            align,
            ..
        } => show_hero_stat_props(ui, value_text, unit_text, caption, accent, align, palette),
        UINode::EqCurve {
            title,
            accent,
            points,
            ..
        } => show_eq_curve_props(ui, title, accent, points, palette),
    }
}

#[allow(clippy::too_many_arguments)]
fn show_panel_props(
    ui: &mut egui::Ui,
    title: &mut Option<String>,
    panel_style: &mut PanelStyle,
    nine_slice: &mut bool,
    close_button: &mut Option<bool>,
    bubble_tail: &mut BubbleTail,
    layout: &mut LayoutProps,
    uniform_padding: &mut bool,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        let mut has_title = title.is_some();
        if ui.checkbox(&mut has_title, "面板标题").changed() {
            *title = if has_title {
                Some("面板标题".to_owned())
            } else {
                None
            };
            ch = true;
        }
    });
    if let Some(ref mut t) = *title
        && ui
            .add(egui::TextEdit::singleline(t).desired_width(ui.available_width()))
            .changed()
    {
        ch = true;
    }

    ui.horizontal(|ui| {
        ui.label(RichText::new("视觉层级").size(11.5));
        ch |= dropdown_select(
            ui,
            174.0,
            panel_style,
            &[
                PanelStyle::Elevated,
                PanelStyle::SectionCard,
                PanelStyle::HeroBanner,
                PanelStyle::Recessed,
                PanelStyle::Frameless,
                PanelStyle::Hairline,
                PanelStyle::FloatingPill,
                PanelStyle::SpeechBubble,
                PanelStyle::ToolbarStrip,
            ],
            panel_style_zh,
        );
    });

    if *panel_style == PanelStyle::SpeechBubble {
        ui.horizontal(|ui| {
            ui.label(RichText::new("气泡指向").size(11.5));
            ch |= dropdown_select(
                ui,
                174.0,
                bubble_tail,
                &[
                    BubbleTail::None,
                    BubbleTail::BottomLeft,
                    BubbleTail::BottomCenter,
                    BubbleTail::BottomRight,
                    BubbleTail::TopLeft,
                    BubbleTail::Left,
                ],
                bubble_tail_zh,
            );
        });
    }

    ui.horizontal(|ui| {
        let mut show_close = close_button.unwrap_or(false);
        if ui.checkbox(&mut show_close, "显示破框关闭钮 (×)").changed() {
            *close_button = Some(show_close);
            ch = true;
        }
    });

    if ui
        .checkbox(nine_slice, "9-Slice 安全保护（四角不拉伸）")
        .changed()
    {
        ch = true;
    }

    ui.separator();
    ch |= show_container_layout_props(ui, layout, uniform_padding);
    ch
}

fn panel_style_zh(s: PanelStyle) -> &'static str {
    match s {
        PanelStyle::Elevated => "主框架 HeroFrame",
        PanelStyle::SectionCard => "轻量内容卡 SectionCard",
        PanelStyle::HeroBanner => "焦点头横幅 HeroBanner",
        PanelStyle::Recessed => "凹陷槽 Recessed",
        PanelStyle::Frameless => "无框 Frameless",
        PanelStyle::Hairline => "极细线 Hairline",
        PanelStyle::FloatingPill => "悬浮胶囊 FloatingPill",
        PanelStyle::SpeechBubble => "漫画气泡 SpeechBubble",
        PanelStyle::ToolbarStrip => "工具条 ToolbarStrip",
    }
}

fn bubble_tail_zh(t: BubbleTail) -> &'static str {
    match t {
        BubbleTail::None => "无指向 None",
        BubbleTail::BottomLeft => "左下 BottomLeft",
        BubbleTail::BottomCenter => "居中下指 (BottomCenter)",
        BubbleTail::BottomRight => "右下 BottomRight",
        BubbleTail::TopLeft => "左上 TopLeft",
        BubbleTail::Left => "左侧 Left",
    }
}

fn show_button_props(
    ui: &mut egui::Ui,
    label: &mut String,
    variant: &mut ButtonVariant,
    state: &mut InteractionState,
    text_align: &mut Option<TextAlign>,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("按钮文字").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(label).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("按钮变体").size(11.5)));
        ch |= dropdown_select(
            ui,
            152.0,
            variant,
            &[
                ButtonVariant::Primary,
                ButtonVariant::Secondary,
                ButtonVariant::Danger,
                ButtonVariant::Ghost,
            ],
            button_variant_zh,
        );
    });

    ui.label(RichText::new("文字对齐").size(11.5).color(Color32::from_rgb(0xB4, 0xBE, 0xCE)));
    ui.columns(4, |cols| {
        let aligns = [
            (None, "自动"),
            (Some(TextAlign::Left), "左对齐"),
            (Some(TextAlign::Center), "居中"),
            (Some(TextAlign::Right), "右对齐"),
        ];
        for (i, (target, lbl)) in aligns.into_iter().enumerate() {
            let w = cols[i].available_width();
            if cols[i]
                .add_sized(
                    Vec2::new(w, 22.0),
                    egui::Button::selectable(*text_align == target, RichText::new(lbl).size(11.5)),
                )
                .clicked()
                && *text_align != target
            {
                *text_align = target;
                ch = true;
            }
        }
    });

    ui.label(RichText::new("交互状态预览（实时切换 4 态）").size(11.5).color(Color32::from_rgb(0xB4, 0xBE, 0xCE)));
    ui.columns(4, |cols| {
        let items = [
            (InteractionState::Normal, "常态"),
            (InteractionState::Hover, "悬停"),
            (InteractionState::Pressed, "按下"),
            (InteractionState::Disabled, "禁用"),
        ];
        for (i, (st, lbl)) in items.into_iter().enumerate() {
            let w = cols[i].available_width();
            if cols[i]
                .add_sized(
                    Vec2::new(w, 24.0),
                    egui::Button::selectable(*state == st, RichText::new(lbl).size(11.5)),
                )
                .clicked()
            {
                *state = st;
                ch = true;
            }
        }
    });

    ch
}

fn show_label_props(
    ui: &mut egui::Ui,
    text: &mut String,
    role: &mut LabelRole,
    align: &mut TextAlign,
    color_override: &mut Option<Color>,
) -> bool {
    let mut ch = false;

    ui.label(RichText::new("文字内容").size(11.5));
    if ui
        .add(egui::TextEdit::singleline(text).desired_width(ui.available_width()))
        .changed()
    {
        ch = true;
    }

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("字级角色").size(11.5)));
        ch |= dropdown_select(
            ui,
            148.0,
            role,
            &[
                LabelRole::Title,
                LabelRole::Subtitle,
                LabelRole::Body,
                LabelRole::Caption,
            ],
            label_role_zh,
        );
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("文字对齐").size(11.5)));
        if ui.selectable_value(align, TextAlign::Left, "左对齐").changed() {
            ch = true;
        }
        if ui.selectable_value(align, TextAlign::Center, "居中").changed() {
            ch = true;
        }
        if ui.selectable_value(align, TextAlign::Right, "右对齐").changed() {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_col = color_override.is_some();
        if ui.checkbox(&mut has_col, "自定义文字色").changed() {
            *color_override = if has_col {
                Some(Color::rgb(245, 224, 152))
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut c) = *color_override {
            ch |= color_swatch(ui, c, false);
        }
    });

    ch
}

fn show_progress_props(
    ui: &mut egui::Ui,
    value: &mut f32,
    label: &mut Option<String>,
    fill_style: &mut ProgressStyle,
    segments: &mut Option<u32>,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        let mut has_lbl = label.is_some();
        if ui.checkbox(&mut has_lbl, "条内标签").changed() {
            *label = if has_lbl {
                Some("进度 75 / 100".to_owned())
            } else {
                None
            };
            ch = true;
        }
    });
    if let Some(ref mut txt) = *label
        && ui
            .add(egui::TextEdit::singleline(txt).desired_width(ui.available_width()))
            .changed()
    {
        ch = true;
    }

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("进度数值").size(11.5)));
        let mut pct = (*value * 100.0).clamp(0.0, 100.0);
        if ui
            .add(Slider::new(&mut pct, 0.0..=100.0).suffix("%").fixed_decimals(0))
            .changed()
        {
            *value = (pct / 100.0).clamp(0.0, 1.0);
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("颜色风格").size(11.5)));
        ch |= dropdown_select(
            ui,
            148.0,
            fill_style,
            &[
                ProgressStyle::Health,
                ProgressStyle::Mana,
                ProgressStyle::Energy,
                ProgressStyle::Xp,
                ProgressStyle::Accent,
            ],
            progress_style_zh,
        );
    });

    let mut seg_val = segments.unwrap_or(0);
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("分段刻度").size(11.5)));
        if ui
            .add(Slider::new(&mut seg_val, 0..=12).suffix(" 段"))
            .changed()
        {
            *segments = if seg_val == 0 { None } else { Some(seg_val) };
            ch = true;
        }
    });

    ch
}

#[allow(clippy::too_many_arguments)]
fn show_icon_slot_props(
    ui: &mut egui::Ui,
    rarity: &mut ItemRarity,
    badge: &mut Option<String>,
    emblem: &mut SlotEmblem,
    label: &mut Option<String>,
    stamp_key: &mut Option<String>,
    frame_style: &mut SlotFrameStyle,
    alert_dot: &mut bool,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        let mut has_lbl = label.is_some();
        if ui.checkbox(&mut has_lbl, "槽位名称").changed() {
            *label = if has_lbl {
                Some("聚灵丹".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut txt) = *label
            && ui
                .add(egui::TextEdit::singleline(txt).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_badge = badge.is_some();
        if ui.checkbox(&mut has_badge, "右下角标").changed() {
            *badge = if has_badge {
                Some("+6".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut txt) = *badge
            && ui
                .add(egui::TextEdit::singleline(txt).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("框架风格").size(11.5)));
        ch |= dropdown_select(
            ui,
            168.0,
            frame_style,
            &[
                SlotFrameStyle::RpgRarity,
                SlotFrameStyle::CleanCozy,
                SlotFrameStyle::Borderless,
                SlotFrameStyle::ArchTab,
            ],
            slot_frame_style_zh,
        );
    });

    if ui.checkbox(alert_dot, "红点提示 (!)").changed() {
        ch = true;
    }

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("品质稀有度").size(11.5)));
        ch |= dropdown_select(
            ui,
            148.0,
            rarity,
            &[
                ItemRarity::Common,
                ItemRarity::Rare,
                ItemRarity::Epic,
                ItemRarity::Legendary,
            ],
            rarity_zh,
        );
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("图标样式").size(11.5)));
        ch |= dropdown_select(ui, 168.0, emblem, ALL_SLOT_EMBLEMS, emblem_zh);
    });

    if let Some(key) = stamp_key.as_deref() {
        ui.label(
            RichText::new(format!("已绑定 PS 贴片键：{key}"))
                .size(11.0)
                .color(Color32::from_rgb(0x86, 0xEF, 0xAC)),
        );
    }

    ch
}

fn show_tab_bar_props(
    ui: &mut egui::Ui,
    tabs: &mut Vec<String>,
    active_index: &mut usize,
    notification_dots: &mut Vec<usize>,
) -> bool {
    let mut ch = false;
    let mut remove_idx: Option<usize> = None;

    ui.label(
        RichText::new("页签列表（点击单选激活 · 勾选朱砂红点）")
            .size(11.0)
            .color(Color32::from_rgb(0x9A, 0xA6, 0xB8)),
    );

    let tab_count = tabs.len();
    for (idx, tab_name) in tabs.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let is_active = *active_index == idx;
            if ui
                .radio(is_active, "")
                .on_hover_text("设为当前激活页签")
                .clicked()
            {
                *active_index = idx;
                ch = true;
            }

            if ui
                .add(egui::TextEdit::singleline(tab_name).desired_width((ui.available_width() - 88.0).max(60.0)))
                .changed()
            {
                ch = true;
            }

            let mut has_dot = notification_dots.contains(&idx);
            if ui
                .checkbox(&mut has_dot, "红点")
                .on_hover_text("在此页签右上角显示朱砂红点提示")
                .changed()
            {
                if has_dot {
                    if !notification_dots.contains(&idx) {
                        notification_dots.push(idx);
                        notification_dots.sort_unstable();
                    }
                } else {
                    notification_dots.retain(|&d| d != idx);
                }
                ch = true;
            }

            if ui
                .add_enabled(tab_count > 1, egui::Button::new("×").small())
                .on_hover_text("删除此页签")
                .clicked()
            {
                remove_idx = Some(idx);
            }
        });
    }

    if let Some(rm) = remove_idx
        && tabs.len() > 1
        && rm < tabs.len()
    {
        tabs.remove(rm);
        if *active_index >= tabs.len() {
            *active_index = tabs.len().saturating_sub(1);
        }
        notification_dots.retain(|&d| d != rm);
        for d in notification_dots.iter_mut() {
            if *d > rm {
                *d -= 1;
            }
        }
        ch = true;
    }

    if ui.small_button("+ 添加页签").clicked() {
        tabs.push(format!("页签{}", tabs.len() + 1));
        ch = true;
    }

    ch
}

fn show_badge_props(
    ui: &mut egui::Ui,
    text: &mut String,
    accent: &mut Option<Color>,
    palette: PaletteQuick,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("徽章文字").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(text).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });

    ui.label(RichText::new("语义样式").size(11.5));
    ui.columns(4, |cols| {
        let presets = [
            ("主题", Some(palette.accent_primary)),
            ("危险", Some(palette.danger)),
            ("成功", Some(palette.success)),
            ("中性", None),
        ];
        for (i, (name, target)) in presets.into_iter().enumerate() {
            let selected = *accent == target;
            let w = cols[i].available_width();
            if cols[i]
                .add_sized(
                    Vec2::new(w, 22.0),
                    egui::Button::selectable(selected, RichText::new(name).size(11.5)),
                )
                .clicked()
            {
                *accent = target;
                ch = true;
            }
        }
    });

    ui.horizontal(|ui| {
        let mut custom = accent.is_some();
        if ui.checkbox(&mut custom, "徽章强调色").changed() {
            *accent = if custom {
                Some(palette.accent_primary)
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut col) = *accent {
            ch |= color_swatch(ui, col, false);
        }
    });

    ch
}

fn show_grid_props(
    ui: &mut egui::Ui,
    columns: &mut usize,
    layout: &mut LayoutProps,
    uniform_padding: &mut bool,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("网格列数").size(11.5)));
        if ui.add(Slider::new(columns, 1..=8).suffix(" 列")).changed() {
            ch = true;
        }
    });
    ch |= show_container_layout_props(ui, layout, uniform_padding);
    ch
}

fn show_container_layout_props(
    ui: &mut egui::Ui,
    layout: &mut LayoutProps,
    uniform_padding: &mut bool,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("子项间距").size(11.5)));
        if ui
            .add(Slider::new(&mut layout.gap, 0.0..=64.0).suffix(" px"))
            .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("内边距").size(11.5)));
        ui.checkbox(uniform_padding, "四边统一");
    });
    ch |= show_padding_editor(ui, &mut layout.padding, *uniform_padding);

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("交叉对齐").size(11.5)));
        ch |= dropdown_select(
            ui,
            142.0,
            &mut layout.align,
            &[Align::Start, Align::Center, Align::End, Align::Stretch],
            align_zh,
        );
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("主轴分布").size(11.5)));
        ch |= dropdown_select(
            ui,
            148.0,
            &mut layout.justify,
            &[
                Justify::Start,
                Justify::Center,
                Justify::End,
                Justify::SpaceBetween,
            ],
            justify_zh,
        );
    });

    ch
}

fn show_padding_editor(ui: &mut egui::Ui, edges: &mut Edges, uniform: bool) -> bool {
    let mut ch = false;
    if uniform {
        let mut all = edges.top;
        ui.horizontal(|ui| {
            ui.add_space(68.0);
            if ui.add(Slider::new(&mut all, 0.0..=80.0).suffix(" px")).changed() {
                *edges = Edges::all(all);
                ch = true;
            }
        });
    } else {
        egui::Grid::new("ui_pad_edges")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("上").size(11.0));
                    if ui.add(egui::DragValue::new(&mut edges.top).range(0.0..=120.0).suffix("px")).changed() {
                        ch = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("下").size(11.0));
                    if ui.add(egui::DragValue::new(&mut edges.bottom).range(0.0..=120.0).suffix("px")).changed() {
                        ch = true;
                    }
                });
                ui.end_row();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("左").size(11.0));
                    if ui.add(egui::DragValue::new(&mut edges.left).range(0.0..=120.0).suffix("px")).changed() {
                        ch = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("右").size(11.0));
                    if ui.add(egui::DragValue::new(&mut edges.right).range(0.0..=120.0).suffix("px")).changed() {
                        ch = true;
                    }
                });
                ui.end_row();
            });
    }
    ch
}

fn show_divider_props(
    ui: &mut egui::Ui,
    title: &mut Option<String>,
    layout: &mut LayoutProps,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        let mut has_title = title.is_some();
        if ui.checkbox(&mut has_title, "分组标签").changed() {
            *title = if has_title {
                Some("分组标题".to_owned())
            } else {
                None
            };
            layout.height = SizeSpec::Fixed(if has_title { 24.0 } else { 14.0 });
            ch = true;
        }
        if let Some(ref mut t) = *title
            && ui
                .add(egui::TextEdit::singleline(t).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("快捷高度").size(11.5));
        for &(lbl, h) in &[("细线 12px", 12.0_f32), ("标签 24px", 24.0), ("宽距 30px", 30.0)] {
            if ui.small_button(lbl).clicked() {
                layout.height = SizeSpec::Fixed(h);
                ch = true;
            }
        }
    });
    ch
}

fn show_toggle_props(
    ui: &mut egui::Ui,
    label: &mut String,
    description: &mut Option<String>,
    checked: &mut bool,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("开关名称").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(label).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        let mut has_desc = description.is_some();
        if ui.checkbox(&mut has_desc, "补充说明").changed() {
            *description = if has_desc {
                Some("开启后生效".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut d) = *description
            && ui
                .add(egui::TextEdit::singleline(d).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    if ui.checkbox(checked, "默认开启 (ON)").changed() {
        ch = true;
    }
    ch
}

fn show_slider_props(
    ui: &mut egui::Ui,
    label: &mut String,
    value: &mut f32,
    value_text: &mut Option<String>,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("参数名称").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(label).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("当前进度").size(11.5)));
        let mut pct = (*value * 100.0).clamp(0.0, 100.0);
        if ui.add(Slider::new(&mut pct, 0.0..=100.0).suffix("%")).changed() {
            *value = (pct / 100.0).clamp(0.0, 1.0);
            *value_text = Some(format!("{}%", pct.round() as u32));
            ch = true;
        }
    });
    ch
}

#[allow(clippy::too_many_arguments)]
fn show_list_item_props(
    ui: &mut egui::Ui,
    title: &mut String,
    subtitle: &mut Option<String>,
    badge_text: &mut Option<String>,
    action_label: &mut Option<String>,
    selected: &mut bool,
    emblem: &mut SlotEmblem,
    stamp_key: &mut Option<String>,
    pill_style: &mut bool,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("条目标题").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(title).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        let mut has_sub = subtitle.is_some();
        if ui.checkbox(&mut has_sub, "副标题").changed() {
            *subtitle = if has_sub {
                Some("条目摘要信息".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut s) = *subtitle
            && ui
                .add(egui::TextEdit::singleline(s).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        let mut has_b = badge_text.is_some();
        if ui.checkbox(&mut has_b, "状态徽章").changed() {
            *badge_text = if has_b { Some("普通".to_owned()) } else { None };
            ch = true;
        }
        if let Some(ref mut b) = *badge_text
            && ui
                .add(egui::TextEdit::singleline(b).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        let mut has_act = action_label.is_some();
        if ui.checkbox(&mut has_act, "行内按钮").changed() {
            *action_label = if has_act { Some("前往".to_owned()) } else { None };
            ch = true;
        }
        if let Some(ref mut a) = *action_label
            && ui
                .add(egui::TextEdit::singleline(a).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    if ui.checkbox(selected, "当前高亮选中态").changed() {
        ch = true;
    }
    if ui.checkbox(pill_style, "全圆胶囊样式").changed() {
        ch = true;
    }
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("前置图标").size(11.5)));
        ch |= dropdown_select(ui, 168.0, emblem, ALL_SLOT_EMBLEMS, emblem_zh);
    });
    ui.label(RichText::new("自定义贴图键 (stamp_key)").size(11.5));
    let mut key_buf = stamp_key.clone().unwrap_or_default();
    if ui
        .add(
            egui::TextEdit::singleline(&mut key_buf)
                .hint_text("留空则使用前置图标 (emblem)")
                .desired_width(ui.available_width()),
        )
        .changed()
    {
        *stamp_key = if key_buf.trim().is_empty() {
            None
        } else {
            Some(key_buf)
        };
        ch = true;
    }
    ch
}

#[allow(clippy::too_many_arguments)]
fn show_hero_stage_props(
    ui: &mut egui::Ui,
    title: &mut String,
    subtitle: &mut Option<String>,
    level_badge: &mut Option<String>,
    stars: &mut u8,
    max_stars: &mut u8,
    emblem: &mut SlotEmblem,
    power_text: &mut Option<String>,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("主视觉标题").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(title).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        let mut has_sub = subtitle.is_some();
        if ui.checkbox(&mut has_sub, "副标题").changed() {
            *subtitle = if has_sub {
                Some("仙品法宝 · 灵脉共鸣".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut s) = *subtitle
            && ui
                .add(egui::TextEdit::singleline(s).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        let mut has_lvl = level_badge.is_some();
        if ui.checkbox(&mut has_lvl, "角标等级").changed() {
            *level_badge = if has_lvl { Some("Lv.23".to_owned()) } else { None };
            ch = true;
        }
        if let Some(ref mut l) = *level_badge
            && ui
                .add(egui::TextEdit::singleline(l).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        let mut has_pow = power_text.is_some();
        if ui.checkbox(&mut has_pow, "战力胶囊").changed() {
            *power_text = if has_pow {
                Some("战力 186,400".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut p) = *power_text
            && ui
                .add(egui::TextEdit::singleline(p).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("当前星级").size(11.5)));
        if ui.add(Slider::new(stars, 0..=8).suffix(" 星")).changed() {
            if *stars > *max_stars {
                *max_stars = *stars;
            }
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("星级上限").size(11.5)));
        if ui.add(Slider::new(max_stars, 0..=8).suffix(" 星")).changed() {
            if *stars > *max_stars {
                *stars = *max_stars;
            }
            ch = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("中心徽章").size(11.5)));
        ch |= dropdown_select(ui, 168.0, emblem, ALL_SLOT_EMBLEMS, emblem_zh);
    });
    ch
}

fn button_variant_zh(v: ButtonVariant) -> &'static str {
    match v {
        ButtonVariant::Primary => "主按钮 Primary",
        ButtonVariant::Secondary => "次按钮 Secondary",
        ButtonVariant::Danger => "危险 Danger",
        ButtonVariant::Ghost => "幽灵 Ghost",
    }
}

fn label_role_zh(r: LabelRole) -> &'static str {
    match r {
        LabelRole::Title => "标题 Title",
        LabelRole::Subtitle => "副标题 Subtitle",
        LabelRole::Body => "正文 Body",
        LabelRole::Caption => "注释 Caption",
    }
}

fn progress_style_zh(s: ProgressStyle) -> &'static str {
    match s {
        ProgressStyle::Health => "生命红 Health",
        ProgressStyle::Mana => "灵气青 Mana",
        ProgressStyle::Energy => "能量金 Energy",
        ProgressStyle::Xp => "经验绿 Xp",
        ProgressStyle::Accent => "主题色 Accent",
    }
}

fn rarity_zh(r: ItemRarity) -> &'static str {
    match r {
        ItemRarity::Common => "普通 Common",
        ItemRarity::Rare => "稀有 Rare",
        ItemRarity::Epic => "史诗 Epic",
        ItemRarity::Legendary => "传说 Legendary",
    }
}

fn slot_frame_style_zh(s: SlotFrameStyle) -> &'static str {
    match s {
        SlotFrameStyle::RpgRarity => "RPG 品质框",
        SlotFrameStyle::CleanCozy => "海岛柔和",
        SlotFrameStyle::Borderless => "无框纯图",
        SlotFrameStyle::ArchTab => "拱顶卡片",
    }
}

const ALL_SLOT_EMBLEMS: &[SlotEmblem] = &[
    SlotEmblem::Auto,
    SlotEmblem::ElixirGourd,
    SlotEmblem::JadeSword,
    SlotEmblem::Talisman,
    SlotEmblem::SpiritLotus,
    SlotEmblem::Sword,
    SlotEmblem::Shield,
    SlotEmblem::Crystal,
    SlotEmblem::Potion,
    SlotEmblem::Core,
    SlotEmblem::Star,
    SlotEmblem::Boot,
    SlotEmblem::Staff,
    SlotEmblem::Armor,
    SlotEmblem::Ring,
    SlotEmblem::Scroll,
    SlotEmblem::Ore,
    SlotEmblem::Bolt,
    SlotEmblem::Crosshair,
    SlotEmblem::DashArrow,
    SlotEmblem::None,
];

fn emblem_zh(e: SlotEmblem) -> &'static str {
    match e {
        SlotEmblem::Auto => "自动匹配 Auto",
        SlotEmblem::ElixirGourd => "聚灵丹 ElixirGourd",
        SlotEmblem::JadeSword => "青莲剑 JadeSword",
        SlotEmblem::Talisman => "御风符 Talisman",
        SlotEmblem::SpiritLotus => "九转金丹 SpiritLotus",
        SlotEmblem::Sword => "利剑 Sword",
        SlotEmblem::Shield => "盾牌 Shield",
        SlotEmblem::Crystal => "宝石水晶 Crystal",
        SlotEmblem::Potion => "药瓶 Potion",
        SlotEmblem::Core => "核心 Core",
        SlotEmblem::Star => "星辰 Star",
        SlotEmblem::Boot => "战靴 Boot",
        SlotEmblem::Staff => "法杖 Staff",
        SlotEmblem::Armor => "护甲 Armor",
        SlotEmblem::Ring => "指环 Ring",
        SlotEmblem::Scroll => "卷轴 Scroll",
        SlotEmblem::Ore => "矿石 Ore",
        SlotEmblem::Bolt => "雷电 Bolt",
        SlotEmblem::Crosshair => "准星 Crosshair",
        SlotEmblem::DashArrow => "冲刺箭 DashArrow",
        SlotEmblem::None => "无图标 None",
    }
}

fn align_zh(a: Align) -> &'static str {
    match a {
        Align::Start => "起点 Start",
        Align::Center => "居中 Center",
        Align::End => "终点 End",
        Align::Stretch => "拉伸 Stretch",
    }
}

fn justify_zh(j: Justify) -> &'static str {
    match j {
        Justify::Start => "起点 Start",
        Justify::Center => "居中 Center",
        Justify::End => "终点 End",
        Justify::SpaceBetween => "两端对齐 SpaceBetween",
    }
}

fn show_style_dna_color_policy_section(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let mut ch = false;
    CollapsingHeader::new(RichText::new("感知配色智能 (Color Intelligence v2)").strong().size(12.5))
        .id_salt("ui_dna_color_intel_v2")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized([76.0, 18.0], egui::Label::new(RichText::new("配色策略版本").size(11.5)));
                let mut ver_choice = if style.hierarchy.color_policy_version >= 2 { 2_u8 } else { 0_u8 };
                if dropdown_select(ui, 168.0, &mut ver_choice, &[0_u8, 2_u8], color_policy_version_zh) {
                    style.hierarchy.color_policy_version = ver_choice;
                    ch = true;
                }
            });

            ui.horizontal(|ui| {
                ui.add_sized([76.0, 18.0], egui::Label::new(RichText::new("明度架构").size(11.5)));
                ch |= dropdown_select(
                    ui,
                    168.0,
                    &mut style.hierarchy.luminance_key,
                    &[
                        None,
                        Some(LuminanceKey::HighKeySunlit),
                        Some(LuminanceKey::SplitChiaroscuro),
                        Some(LuminanceKey::LowKeyLuminous),
                    ],
                    luminance_key_opt_zh,
                );
            });

            ui.horizontal(|ui| {
                ui.add_sized([76.0, 18.0], egui::Label::new(RichText::new("材质阴影曲线").size(11.5)));
                ch |= dropdown_select(
                    ui,
                    168.0,
                    &mut style.hierarchy.shadow_material,
                    &[
                        None,
                        Some(MaterialShadowProfile::WoodCedar),
                        Some(MaterialShadowProfile::CandyEnamel),
                        Some(MaterialShadowProfile::ParchmentPaper),
                        Some(MaterialShadowProfile::CyberMetal),
                        Some(MaterialShadowProfile::GemGloss),
                    ],
                    shadow_material_opt_zh,
                );
            });

            if style.uses_color_policy_v2() {
                let cg = evaluate_color_guardrails(style, None);
                if cg.all_passed() {
                    ui.label(
                        RichText::new(format!(
                            "✓ OKLCH 护栏通过 · ΔL={:.2} · CTA ΔE={:.2}",
                            cg.stage_anchor_delta_l, cg.primary_cta_delta_e_vs_stage
                        ))
                        .size(10.5)
                        .color(Color32::from_rgb(0x88, 0xDF, 0x8A)),
                    );
                } else if let Some(first_warn) = cg.warnings.first() {
                    ui.label(
                        RichText::new(format!("⚠ {first_warn}"))
                            .size(10.5)
                            .color(Color32::from_rgb(0xFF, 0xC4, 0x70)),
                    );
                }
            } else {
                ui.label(
                    RichText::new("当前为 v0 旧版兼容路径，切换至 v2 启用 Hybrid OKLCH 抗压暗。")
                        .size(10.5)
                        .color(Color32::from_rgb(0x96, 0xA0, 0xB2)),
                );
            }

            // Function-First Visual Semantics & Live OKLCH Chromatic Outline Derivation (v5.1)
            ui.add_space(4.0);
            CollapsingHeader::new(
                RichText::new("功能语义边界 & 同色系描边推算 (v5.1)")
                    .size(11.5)
                    .color(Color32::from_rgb(0xD8, 0xE2, 0xF0)),
            )
            .id_salt("ui_dna_functional_semantics_v51")
            .default_open(false)
            .show(ui, |ui| {
                let lum_key = style
                    .hierarchy
                    .luminance_key
                    .unwrap_or(LuminanceKey::HighKeySunlit);
                let mat_prof = style
                    .hierarchy
                    .shadow_material
                    .unwrap_or(MaterialShadowProfile::CandyEnamel);
                let is_high_key = matches!(lum_key, LuminanceKey::HighKeySunlit);

                ui.label(
                    RichText::new("同色系厚壳描边建议（避免统一深黑线拉平层级）：")
                        .size(10.5)
                        .color(Color32::from_rgb(0x9A, 0xA8, 0xBC)),
                );
                for (lbl, fill_col) in [
                    ("主强调", style.palette.accent_primary),
                    ("辅强调", style.palette.accent_secondary),
                    ("成功绿", style.palette.success),
                    ("警示红", style.palette.danger),
                ] {
                    let bezel = derive_chromatic_outline(fill_col, mat_prof, is_high_key);
                    let out_col = Color::from_hex(&bezel.outline_hex).unwrap_or(fill_col);
                    ui.horizontal(|ui| {
                        ui.add_sized([42.0, 16.0], egui::Label::new(RichText::new(lbl).size(10.5)));
                        let (r1, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            r1,
                            CornerRadius::same(3),
                            Color32::from_rgb(fill_col.r, fill_col.g, fill_col.b),
                        );
                        ui.label(RichText::new("→").size(10.5));
                        let (r2, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            r2,
                            CornerRadius::same(3),
                            Color32::from_rgb(out_col.r, out_col.g, out_col.b),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} ({:.1}:1)",
                                bezel.outline_hex, bezel.outline_contrast_vs_fill
                            ))
                            .monospace()
                            .size(10.0)
                            .color(Color32::from_rgb(0xC8, 0xD2, 0xE0)),
                        );
                    });
                }

                ui.add_space(4.0);
                ui.label(
                    RichText::new("功能驱动能量规则（先定功能，再给光效）：")
                        .size(10.5)
                        .color(Color32::from_rgb(0x9A, 0xA8, 0xBC)),
                );
                for role in [
                    FunctionalRole::UrgentRewardClaim,
                    FunctionalRole::GridSelectionCursor,
                    FunctionalRole::DetailInspectShowcase,
                    FunctionalRole::SettingsFormSection,
                ] {
                    let b = resolve_functional_energy(role, lum_key);
                    let tag = if b.allow_sunburst_rays {
                        "✦ 允许放射光/聚光"
                    } else if b.selection_rim_only {
                        "▢ 仅亮边选框·禁光效"
                    } else {
                        "● 静谧内底·禁射线"
                    };
                    let col = if b.allow_sunburst_rays {
                        Color32::from_rgb(0xFF, 0xCF, 0x70)
                    } else {
                        Color32::from_rgb(0x88, 0xDF, 0xB0)
                    };
                    ui.label(
                        RichText::new(format!("· {} → {}", role.label_zh(), tag))
                            .size(10.0)
                            .color(col),
                    )
                    .on_hover_text(b.rationale_zh);
                }
            });
        });
    ui.add_space(2.0);
    ch
}

fn color_policy_version_zh(ver: u8) -> &'static str {
    if ver >= 2 {
        "v2 感知抗压暗 (Hybrid OKLCH)"
    } else {
        "v0 旧版兼容 (Legacy)"
    }
}

fn luminance_key_opt_zh(k: Option<LuminanceKey>) -> &'static str {
    match k {
        None => "自动推断 Auto",
        Some(LuminanceKey::HighKeySunlit) => "日光高调 HighKeySunlit",
        Some(LuminanceKey::SplitChiaroscuro) => "明暗分离 SplitChiaroscuro",
        Some(LuminanceKey::LowKeyLuminous) => "暗夜发光 LowKeyLuminous",
    }
}

fn shadow_material_opt_zh(m: Option<MaterialShadowProfile>) -> &'static str {
    match m {
        None => "自动推断 Auto",
        Some(MaterialShadowProfile::WoodCedar) => "杉木红褐 WoodCedar",
        Some(MaterialShadowProfile::CandyEnamel) => "糖果珐琅 CandyEnamel",
        Some(MaterialShadowProfile::ParchmentPaper) => "手绘羊皮 ParchmentPaper",
        Some(MaterialShadowProfile::CyberMetal) => "机甲冷钢 CyberMetal",
        Some(MaterialShadowProfile::GemGloss) => "宝石光泽 GemGloss",
    }
}

fn show_style_dna_v3_section(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let mut ch = false;
    CollapsingHeader::new(RichText::new("描边语法与视觉预算 (StyleDNA v3)").strong().size(12.5))
        .id_salt("ui_dna_v3_stroke")
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized([68.0, 18.0], egui::Label::new(RichText::new("描边语法").size(11.5)));
                ch |= dropdown_select(
                    ui,
                    174.0,
                    &mut style.geometry.stroke_grammar,
                    &[
                        StrokeGrammar::Default,
                        StrokeGrammar::None,
                        StrokeGrammar::Hairline,
                        StrokeGrammar::ComicWobble,
                        StrokeGrammar::DoubleInkHalo,
                        StrokeGrammar::InkBrush,
                        StrokeGrammar::Neon,
                    ],
                    stroke_grammar_zh,
                );
            });

            let budget = &mut style.hierarchy.visual_budget;
            ui.horizontal(|ui| {
                ui.add_sized([68.0, 18.0], egui::Label::new(RichText::new("装饰预算").size(11.5)));
                if ui
                    .add(Slider::new(&mut budget.ornament, 0.0..=1.0).clamping(egui::SliderClamping::Always))
                    .changed()
                {
                    ch = true;
                }
            });
            if ui
                .checkbox(&mut budget.allow_borderless_subpanels, "允许无框子面板 (borderless)")
                .changed()
            {
                ch = true;
            }
            ui.horizontal(|ui| {
                let mut has_halo = budget.outer_halo_color.is_some();
                if ui.checkbox(&mut has_halo, "漫画外跳框色").changed() {
                    budget.outer_halo_color = if has_halo {
                        Some(Color::rgb(245, 240, 232))
                    } else {
                        None
                    };
                    ch = true;
                }
                if let Some(ref mut col) = budget.outer_halo_color {
                    ch |= color_swatch(ui, col, true);
                }
            });
        });
    ui.add_space(2.0);
    ch
}

fn stroke_grammar_zh(g: StrokeGrammar) -> &'static str {
    match g {
        StrokeGrammar::Default => "默认 Default",
        StrokeGrammar::None => "无描边 None",
        StrokeGrammar::Hairline => "极细线 Hairline",
        StrokeGrammar::ComicWobble => "漫画手绘 ComicWobble",
        StrokeGrammar::DoubleInkHalo => "漫画双线跳框 DoubleInkHalo",
        StrokeGrammar::InkBrush => "水墨笔触 InkBrush",
        StrokeGrammar::Neon => "霓虹描边 Neon",
    }
}

fn show_anchor_overlay_props(
    ui: &mut egui::Ui,
    items: &mut [AnchorItem],
    layout: &mut LayoutProps,
    uniform_padding: &mut bool,
) -> bool {
    let mut ch = false;
    ui.label(
        RichText::new(format!("锚定子项（共 {} 项，可在左侧树直接点选子控件）", items.len()))
            .size(11.0)
            .color(Color32::from_rgb(0x9A, 0xA6, 0xB8)),
    );

    for (idx, item) in items.iter_mut().enumerate() {
        ch |= show_anchor_item_row(ui, idx, item);
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("内边距").size(11.5)));
        ui.checkbox(uniform_padding, "四边统一");
    });
    ch |= show_padding_editor(ui, &mut layout.padding, *uniform_padding);
    ch
}

fn show_anchor_item_row(ui: &mut egui::Ui, idx: usize, item: &mut AnchorItem) -> bool {
    let mut ch = false;
    let (badge, badge_col) = node_type_badge(&item.node);
    let label = node_display_label(&item.node);
    ui.push_id(("anchor_item", idx), |ui| {
        Frame::NONE
            .fill(Color32::from_rgb(0x27, 0x2B, 0x33))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x36, 0x3C, 0x48)))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(6, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("#{}", idx + 1)).size(11.0).color(Color32::from_rgb(0x8D, 0x98, 0xAA)));
                    ui.label(RichText::new(format!("[{badge}]")).size(11.0).strong().color(badge_col));
                    ui.label(RichText::new(label).size(11.5));
                });
                ui.horizontal(|ui| {
                    ui.add_sized([52.0, 18.0], egui::Label::new(RichText::new("锚点").size(11.0)));
                    ch |= dropdown_select(
                        ui,
                        136.0,
                        &mut item.anchor,
                        &[
                            AnchorPoint::TopLeft,
                            AnchorPoint::TopCenter,
                            AnchorPoint::TopRight,
                            AnchorPoint::CenterLeft,
                            AnchorPoint::Center,
                            AnchorPoint::CenterRight,
                            AnchorPoint::BottomLeft,
                            AnchorPoint::BottomCenter,
                            AnchorPoint::BottomRight,
                        ],
                        anchor_point_zh,
                    );
                });
                ui.horizontal(|ui| {
                    ui.add_sized([52.0, 18.0], egui::Label::new(RichText::new("偏移").size(11.0)));
                    ui.label(RichText::new("X").size(11.0));
                    if ui
                        .add(
                            egui::DragValue::new(&mut item.offset_x)
                                .range(-4096.0..=4096.0)
                                .clamp_existing_to_range(false)
                                .speed(1.0)
                                .suffix("px"),
                        )
                        .changed()
                    {
                        ch = true;
                    }
                    ui.label(RichText::new("Y").size(11.0));
                    if ui
                        .add(
                            egui::DragValue::new(&mut item.offset_y)
                                .range(-4096.0..=4096.0)
                                .clamp_existing_to_range(false)
                                .speed(1.0)
                                .suffix("px"),
                        )
                        .changed()
                    {
                        ch = true;
                    }
                    ui.label(RichText::new("角").size(11.0));
                    if ui
                        .add(
                            egui::DragValue::new(&mut item.rotation_deg)
                                .range(-180.0..=180.0)
                                .clamp_existing_to_range(false)
                                .speed(0.5)
                                .suffix("°"),
                        )
                        .changed()
                    {
                        ch = true;
                    }
                });
            });
    });
    ch
}

fn anchor_point_zh(a: AnchorPoint) -> &'static str {
    match a {
        AnchorPoint::TopLeft => "左上 TopLeft",
        AnchorPoint::TopCenter => "中上 TopCenter",
        AnchorPoint::TopRight => "右上 TopRight",
        AnchorPoint::CenterLeft => "左中 CenterLeft",
        AnchorPoint::Center => "居中 Center",
        AnchorPoint::CenterRight => "右中 CenterRight",
        AnchorPoint::BottomLeft => "左下 BottomLeft",
        AnchorPoint::BottomCenter => "中下 BottomCenter",
        AnchorPoint::BottomRight => "右下 BottomRight",
    }
}

fn show_dock_split_props(
    ui: &mut egui::Ui,
    direction: &mut SplitDirection,
    divider_width: &mut f32,
    panes: &mut [DockPane],
    layout: &mut LayoutProps,
    uniform_padding: &mut bool,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("分割方向").size(11.5)));
        if ui
            .selectable_value(direction, SplitDirection::Horizontal, "左右分栏")
            .changed()
        {
            ch = true;
        }
        if ui
            .selectable_value(direction, SplitDirection::Vertical, "上下分栏")
            .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("分隔条宽").size(11.5)));
        if ui
            .add(Slider::new(divider_width, 0.0..=16.0).suffix(" px"))
            .changed()
        {
            ch = true;
        }
    });

    ui.label(
        RichText::new(format!("分栏配置（共 {} 栏）", panes.len()))
            .size(11.0)
            .color(Color32::from_rgb(0x9A, 0xA6, 0xB8)),
    );
    for (idx, pane) in panes.iter_mut().enumerate() {
        ch |= show_dock_pane_row(ui, idx, pane);
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("内边距").size(11.5)));
        ui.checkbox(uniform_padding, "四边统一");
    });
    ch |= show_padding_editor(ui, &mut layout.padding, *uniform_padding);
    ch
}

fn show_dock_pane_row(ui: &mut egui::Ui, idx: usize, pane: &mut DockPane) -> bool {
    let mut ch = false;
    let (badge, badge_col) = node_type_badge(&pane.node);
    let label = node_display_label(&pane.node);
    ui.push_id(("dock_pane", idx), |ui| {
        Frame::NONE
            .fill(Color32::from_rgb(0x27, 0x2B, 0x33))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x36, 0x3C, 0x48)))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("栏 {}", idx + 1)).size(11.0).color(Color32::from_rgb(0x8D, 0x98, 0xAA)));
                    ui.label(RichText::new(format!("[{badge}]")).size(11.0).strong().color(badge_col));
                    ui.label(RichText::new(label).size(11.5));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("比例").size(11.0));
                    if ui
                        .add(egui::DragValue::new(&mut pane.ratio).range(0.05..=10.0).speed(0.05))
                        .changed()
                    {
                        ch = true;
                    }
                    ui.label(RichText::new("最小").size(11.0));
                    if ui
                        .add(egui::DragValue::new(&mut pane.min_size).range(0.0..=1200.0).speed(2.0).suffix("px"))
                        .changed()
                    {
                        ch = true;
                    }
                });
            });
    });
    ch
}

fn show_rich_text_props(
    ui: &mut egui::Ui,
    spans: &mut Vec<TextSpan>,
    role: &mut LabelRole,
    align: &mut TextAlign,
    palette: PaletteQuick,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("字级角色").size(11.5)));
        ch |= dropdown_select(
            ui,
            148.0,
            role,
            &[
                LabelRole::Title,
                LabelRole::Subtitle,
                LabelRole::Body,
                LabelRole::Caption,
            ],
            label_role_zh,
        );
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("文字对齐").size(11.5)));
        if ui.selectable_value(align, TextAlign::Left, "左对齐").changed() {
            ch = true;
        }
        if ui.selectable_value(align, TextAlign::Center, "居中").changed() {
            ch = true;
        }
        if ui.selectable_value(align, TextAlign::Right, "右对齐").changed() {
            ch = true;
        }
    });

    ui.label(
        RichText::new(format!("文本片段（共 {} 段）", spans.len()))
            .size(11.0)
            .color(Color32::from_rgb(0x9A, 0xA6, 0xB8)),
    );

    let span_count = spans.len();
    let mut remove_idx: Option<usize> = None;
    for (idx, span) in spans.iter_mut().enumerate() {
        let (row_ch, want_rm) = show_rich_text_span_row(ui, idx, span, span_count > 1, palette);
        ch |= row_ch;
        if want_rm {
            remove_idx = Some(idx);
        }
    }

    if let Some(rm) = remove_idx
        && spans.len() > 1
        && rm < spans.len()
    {
        spans.remove(rm);
        ch = true;
    }

    ui.horizontal(|ui| {
        if ui.small_button("+ 添加文本段").clicked() {
            spans.push(TextSpan {
                text: "新片段".to_owned(),
                color: None,
                keycap_bg: None,
            });
            ch = true;
        }
        if ui.small_button("+ 添加按键胶囊").clicked() {
            spans.push(TextSpan {
                text: "E".to_owned(),
                color: None,
                keycap_bg: Some(palette.accent_primary),
            });
            ch = true;
        }
    });

    ch
}

fn show_rich_text_span_row(
    ui: &mut egui::Ui,
    idx: usize,
    span: &mut TextSpan,
    can_remove: bool,
    palette: PaletteQuick,
) -> (bool, bool) {
    let mut ch = false;
    let mut want_rm = false;
    ui.push_id(("rich_span", idx), |ui| {
        Frame::NONE
            .fill(Color32::from_rgb(0x27, 0x2B, 0x33))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x36, 0x3C, 0x48)))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut span.text)
                                .desired_width((ui.available_width() - 28.0).max(60.0)),
                        )
                        .changed()
                    {
                        ch = true;
                    }
                    if ui
                        .add_enabled(can_remove, egui::Button::new("×").small())
                        .on_hover_text("删除此文本片段")
                        .clicked()
                    {
                        want_rm = true;
                    }
                });
                ui.horizontal(|ui| {
                    let mut has_col = span.color.is_some();
                    if ui.checkbox(&mut has_col, "文字色").changed() {
                        span.color = if has_col {
                            Some(palette.accent_primary)
                        } else {
                            None
                        };
                        ch = true;
                    }
                    if let Some(ref mut c) = span.color {
                        ch |= color_swatch(ui, c, false);
                    }
                    let mut has_cap = span.keycap_bg.is_some();
                    if ui.checkbox(&mut has_cap, "按键底").changed() {
                        span.keycap_bg = if has_cap {
                            Some(palette.accent_primary)
                        } else {
                            None
                        };
                        ch = true;
                    }
                    if let Some(ref mut bg) = span.keycap_bg {
                        ch |= color_swatch(ui, bg, true);
                    }
                });
            });
    });
    (ch, want_rm)
}

#[allow(clippy::too_many_arguments)]
fn show_timeline_track_props(
    ui: &mut egui::Ui,
    name: &mut String,
    muted: &mut bool,
    solo: &mut bool,
    accent: &mut Option<Color>,
    beat_divisions: &mut u32,
    clips: &mut Vec<TrackClip>,
    show_ruler: &mut bool,
    playhead: &mut Option<f32>,
    clip_style: &mut TrackClipStyle,
    palette: PaletteQuick,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("轨道名称").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(name).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("轨道开关").size(11.5)));
        if ui.checkbox(muted, "静音 (M)").changed() {
            ch = true;
        }
        if ui.checkbox(solo, "独奏 (S)").changed() {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("节拍细分").size(11.5)));
        if ui
            .add(Slider::new(beat_divisions, 1..=64).suffix(" 拍"))
            .changed()
        {
            ch = true;
        }
    });

    ch |= show_timeline_playback_props(ui, show_ruler, playhead, clip_style);

    ui.horizontal(|ui| {
        let mut has_acc = accent.is_some();
        if ui.checkbox(&mut has_acc, "轨道强调色").changed() {
            *accent = if has_acc {
                Some(palette.accent_primary)
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut c) = *accent {
            ch |= color_swatch(ui, c, false);
        }
    });

    ui.separator();
    ui.label(
        RichText::new(format!("轨道片段 Clips（共 {} 个）", clips.len()))
            .size(11.0)
            .color(Color32::from_rgb(0x9A, 0xA6, 0xB8)),
    );

    let mut remove_idx: Option<usize> = None;
    for (idx, clip) in clips.iter_mut().enumerate() {
        let (row_ch, want_rm) = show_timeline_clip_row(ui, idx, clip, palette);
        ch |= row_ch;
        if want_rm {
            remove_idx = Some(idx);
        }
    }
    if let Some(rm) = remove_idx
        && rm < clips.len()
    {
        clips.remove(rm);
        ch = true;
    }

    if ui.small_button("+ 添加片段 Clip").clicked() {
        clips.push(TrackClip {
            start: 0.0,
            duration: 0.25,
            label: format!("Clip {}", clips.len() + 1),
            color: None,
        });
        ch = true;
    }

    ch
}

fn show_timeline_playback_props(
    ui: &mut egui::Ui,
    show_ruler: &mut bool,
    playhead: &mut Option<f32>,
    clip_style: &mut TrackClipStyle,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([76.0, 18.0], egui::Label::new(RichText::new("轨道素材类型").size(11.5)));
        ch |= dropdown_select(
            ui,
            158.0,
            clip_style,
            &[
                TrackClipStyle::Waveform,
                TrackClipStyle::MidiNotes,
                TrackClipStyle::Percussion,
            ],
            track_clip_style_zh,
        );
    });

    if ui.checkbox(show_ruler, "显示小节标尺").changed() {
        ch = true;
    }

    ui.horizontal(|ui| {
        let mut has_ph = playhead.is_some();
        if ui.checkbox(&mut has_ph, "播放头位置").changed() {
            *playhead = if has_ph { Some(0.35) } else { None };
            ch = true;
        }
        if let Some(ref mut pos) = *playhead
            && ui
                .add(
                    Slider::new(pos, 0.0..=1.0)
                        .clamping(egui::SliderClamping::Always)
                        .fixed_decimals(2),
                )
                .changed()
        {
            ch = true;
        }
    });

    ch
}

fn track_clip_style_zh(s: TrackClipStyle) -> &'static str {
    match s {
        TrackClipStyle::Waveform => "波形 Waveform",
        TrackClipStyle::MidiNotes => "MIDI音符 MidiNotes",
        TrackClipStyle::Percussion => "打击乐 Percussion",
    }
}

fn show_mini_radar_props(
    ui: &mut egui::Ui,
    zone_label: &mut String,
    ping_text: &mut Option<String>,
    accent: &mut Option<Color>,
    enemies: &[[f32; 2]],
    allies: &[[f32; 2]],
    palette: PaletteQuick,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("区域标签").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(zone_label).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_ping = ping_text.is_some();
        if ui.checkbox(&mut has_ping, "延迟文本").changed() {
            *ping_text = if has_ping {
                Some("24 ms".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut p) = *ping_text
            && ui
                .add(egui::TextEdit::singleline(p).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_acc = accent.is_some();
        if ui.checkbox(&mut has_acc, "主题强调色").changed() {
            *accent = if has_acc {
                Some(palette.accent_primary)
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut c) = *accent {
            ch |= color_swatch(ui, c, false);
        }
    });

    ui.label(
        RichText::new(format!(
            "雷达信标：敌方 {} 个 · 友方 {} 个",
            enemies.len(),
            allies.len()
        ))
        .size(11.0)
        .color(Color32::from_rgb(0x9A, 0xA6, 0xB8)),
    );

    ch
}

fn show_hero_stat_props(
    ui: &mut egui::Ui,
    value_text: &mut String,
    unit_text: &mut Option<String>,
    caption: &mut Option<String>,
    accent: &mut Option<Color>,
    align: &mut TextAlign,
    palette: PaletteQuick,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("主数值").size(11.5)));
        if ui
            .add(egui::TextEdit::singleline(value_text).desired_width(ui.available_width()))
            .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_unit = unit_text.is_some();
        if ui.checkbox(&mut has_unit, "单位/副值").changed() {
            *unit_text = if has_unit {
                Some("BPM".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut u) = *unit_text
            && ui
                .add(egui::TextEdit::singleline(u).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_cap = caption.is_some();
        if ui.checkbox(&mut has_cap, "说明文字").changed() {
            *caption = if has_cap {
                Some("指标说明".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut cap) = *caption
            && ui
                .add(egui::TextEdit::singleline(cap).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        ui.add_sized([64.0, 18.0], egui::Label::new(RichText::new("文字对齐").size(11.5)));
        if ui.selectable_value(align, TextAlign::Left, "左对齐").changed() {
            ch = true;
        }
        if ui.selectable_value(align, TextAlign::Center, "居中").changed() {
            ch = true;
        }
        if ui.selectable_value(align, TextAlign::Right, "右对齐").changed() {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_acc = accent.is_some();
        if ui.checkbox(&mut has_acc, "强调色").changed() {
            *accent = if has_acc {
                Some(palette.accent_primary)
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut c) = *accent {
            ch |= color_swatch(ui, c, false);
        }
    });

    ch
}

fn show_eq_curve_props(
    ui: &mut egui::Ui,
    title: &mut Option<String>,
    accent: &mut Option<Color>,
    points: &[[f32; 2]],
    palette: PaletteQuick,
) -> bool {
    let mut ch = false;

    ui.horizontal(|ui| {
        let mut has_title = title.is_some();
        if ui.checkbox(&mut has_title, "标题").changed() {
            *title = if has_title {
                Some("Parametric EQ".to_owned())
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut t) = *title
            && ui
                .add(egui::TextEdit::singleline(t).desired_width(ui.available_width()))
                .changed()
        {
            ch = true;
        }
    });

    ui.horizontal(|ui| {
        let mut has_acc = accent.is_some();
        if ui.checkbox(&mut has_acc, "强调色").changed() {
            *accent = if has_acc {
                Some(palette.accent_primary)
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut c) = *accent {
            ch |= color_swatch(ui, c, false);
        }
    });

    let band_info = if points.is_empty() {
        "频段控制点：默认 5 频段（未自定义）".to_owned()
    } else {
        format!("频段控制点：{} 个频段控制点", points.len())
    };
    ui.label(
        RichText::new(band_info)
            .size(11.0)
            .color(Color32::from_rgb(0x9A, 0xA6, 0xB8)),
    );

    ch
}

fn show_timeline_clip_row(
    ui: &mut egui::Ui,
    idx: usize,
    clip: &mut TrackClip,
    palette: PaletteQuick,
) -> (bool, bool) {
    let mut ch = false;
    let mut want_rm = false;
    ui.push_id(("track_clip", idx), |ui| {
        Frame::NONE
            .fill(Color32::from_rgb(0x27, 0x2B, 0x33))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x36, 0x3C, 0x48)))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut clip.label)
                                .desired_width((ui.available_width() - 28.0).max(60.0)),
                        )
                        .changed()
                    {
                        ch = true;
                    }
                    if ui
                        .add(egui::Button::new("×").small())
                        .on_hover_text("删除此片段")
                        .clicked()
                    {
                        want_rm = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("起点").size(11.0));
                    if ui
                        .add(egui::DragValue::new(&mut clip.start).range(0.0..=1.0).speed(0.01))
                        .changed()
                    {
                        ch = true;
                    }
                    ui.label(RichText::new("时长").size(11.0));
                    if ui
                        .add(egui::DragValue::new(&mut clip.duration).range(0.02..=1.0).speed(0.01))
                        .changed()
                    {
                        ch = true;
                    }
                    let mut has_col = clip.color.is_some();
                    if ui.checkbox(&mut has_col, "色").changed() {
                        clip.color = if has_col {
                            Some(palette.accent_primary)
                        } else {
                            None
                        };
                        ch = true;
                    }
                    if let Some(ref mut c) = clip.color {
                        ch |= color_swatch(ui, c, false);
                    }
                });
            });
    });
    (ch, want_rm)
}
