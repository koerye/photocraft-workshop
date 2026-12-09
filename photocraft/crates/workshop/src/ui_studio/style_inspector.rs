//! Tab 2 of Right Inspector: Global `StyleDNA` Live Editor (`风格 DNA`).
//! Edits all 15 semantic palette tokens, geometry & corner ornaments, procedural micro-surface
//! material, pseudo-3D heightfield lighting, and typography sizing with instant live re-bake.

use craft_ui_composer::{
    BevelProfile, Color, CornerStyle, HeroCrownStyle, OrnamentKind, StyleDNA, SurfaceKind,
};
use egui::{CollapsingHeader, Color32, DragValue, RichText, Slider};
use egui::color_picker::{Alpha, color_edit_button_srgba};

use super::ops::{dropdown_select, from_egui_color, to_egui_color};

/// Render the full Global `StyleDNA` editor; returns `true` when any parameter changed.
pub fn show_style_dna_editor(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.label(RichText::new("风格名称").size(11.5).color(Color32::from_rgb(0xA6, 0xB0, 0xC0)));
        if ui
            .add(egui::TextEdit::singleline(&mut style.name).desired_width(ui.available_width()))
            .changed()
        {
            if style.name.trim().is_empty() {
                style.name = "custom_ui_style".to_owned();
            }
            changed = true;
        }
    });
    ui.add_space(4.0);

    CollapsingHeader::new(RichText::new("视觉层级与破框冠饰 (StyleDNA v2)").strong().size(12.5))
        .id_salt("ui_dna_hierarchy")
        .default_open(true)
        .show(ui, |ui| {
            changed |= show_hierarchy_section(ui, style);
        });

    CollapsingHeader::new(RichText::new("配色方案 (15 项语义色板)").strong().size(12.5))
        .id_salt("ui_dna_palette")
        .default_open(true)
        .show(ui, |ui| {
            changed |= show_palette_grid(ui, style);
        });

    CollapsingHeader::new(RichText::new("轮廓与角饰 (Geometry)").strong().size(12.5))
        .id_salt("ui_dna_geometry")
        .default_open(true)
        .show(ui, |ui| {
            changed |= show_geometry_section(ui, style);
        });

    CollapsingHeader::new(RichText::new("表面材质 (Surface)").strong().size(12.5))
        .id_salt("ui_dna_surface")
        .default_open(false)
        .show(ui, |ui| {
            changed |= show_surface_section(ui, style);
        });

    CollapsingHeader::new(RichText::new("伪 3D 光照 (Lighting)").strong().size(12.5))
        .id_salt("ui_dna_lighting")
        .default_open(false)
        .show(ui, |ui| {
            changed |= show_lighting_section(ui, style);
        });

    CollapsingHeader::new(RichText::new("字号与排版 (Typography)").strong().size(12.5))
        .id_salt("ui_dna_typography")
        .default_open(false)
        .show(ui, |ui| {
            changed |= show_typography_section(ui, style);
        });

    changed
}

/// Reusable color swatch widget editing a `craft_ui_composer::Color`.
pub fn color_swatch(ui: &mut egui::Ui, color: &mut Color, allow_alpha: bool) -> bool {
    let mut c32 = to_egui_color(*color);
    let alpha = if allow_alpha {
        Alpha::OnlyBlend
    } else {
        Alpha::Opaque
    };
    let resp = color_edit_button_srgba(ui, &mut c32, alpha);
    if resp.changed() {
        let mut next = from_egui_color(c32);
        if !allow_alpha {
            next.a = 255;
        }
        if next != *color {
            *color = next;
            return true;
        }
    }
    false
}

fn swatch_item(ui: &mut egui::Ui, label: &str, color: &mut Color, allow_alpha: bool) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ch |= color_swatch(ui, color, allow_alpha);
        ui.label(RichText::new(label).size(11.5));
    });
    ch
}

fn show_palette_grid(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let p = &mut style.palette;
    let mut ch = false;
    egui::Grid::new("ui_studio_palette_grid")
        .num_columns(2)
        .spacing([8.0, 5.0])
        .show(ui, |ui| {
            ch |= swatch_item(ui, "背景主色", &mut p.bg_primary, true);
            ch |= swatch_item(ui, "背景辅色", &mut p.bg_secondary, true);
            ui.end_row();

            ch |= swatch_item(ui, "抬升面", &mut p.surface_elevated, true);
            ch |= swatch_item(ui, "外框色", &mut p.frame_outer, false);
            ui.end_row();

            ch |= swatch_item(ui, "内框色", &mut p.frame_inner, false);
            ch |= swatch_item(ui, "边框高光", &mut p.frame_highlight, false);
            ui.end_row();

            ch |= swatch_item(ui, "主强调色", &mut p.accent_primary, false);
            ch |= swatch_item(ui, "辅强调色", &mut p.accent_secondary, false);
            ui.end_row();

            ch |= swatch_item(ui, "发光色", &mut p.accent_glow, false);
            ch |= swatch_item(ui, "主文字", &mut p.text_primary, false);
            ui.end_row();

            ch |= swatch_item(ui, "辅文字", &mut p.text_secondary, false);
            ch |= swatch_item(ui, "禁用文字", &mut p.text_disabled, false);
            ui.end_row();

            ch |= swatch_item(ui, "阴影色", &mut p.shadow_color, false);
            ch |= swatch_item(ui, "危险色", &mut p.danger, false);
            ui.end_row();

            ch |= swatch_item(ui, "成功色", &mut p.success, false);
            ui.label("");
            ui.end_row();
        });
    ch
}

fn show_geometry_section(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let g = &mut style.geometry;
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.label(RichText::new("角型").size(11.5));
        ch |= dropdown_select(
            ui,
            156.0,
            &mut g.corner_style,
            &[
                CornerStyle::Rounded,
                CornerStyle::Chamfer,
                CornerStyle::Notched,
                CornerStyle::ShieldHex,
                CornerStyle::Pill,
                CornerStyle::GothicArch,
            ],
            corner_style_zh,
        );
    });

    ch |= slider_row(ui, "圆角半径", &mut g.corner_radius, 0.0..=36.0, " px");
    ch |= slider_row(ui, "外框宽", &mut g.outer_border_width, 0.0..=14.0, " px");
    ch |= slider_row(ui, "内框宽", &mut g.inner_border_width, 0.0..=8.0, " px");
    ch |= slider_row(ui, "内框缩进", &mut g.inner_inset, 0.0..=12.0, " px");
    ch |= slider_row(ui, "水墨描边宽度", &mut g.ink_outline_width, 0.0..=6.0, " px");

    ui.horizontal(|ui| {
        let mut custom_ink = g.ink_outline_color.is_some();
        if ui.checkbox(&mut custom_ink, "水墨描边色").changed() {
            g.ink_outline_color = if custom_ink {
                Some(Color::rgb(61, 52, 43))
            } else {
                None
            };
            ch = true;
        }
        if let Some(ref mut ink_col) = g.ink_outline_color {
            ch |= color_swatch(ui, ink_col, false);
        } else {
            ui.label(RichText::new("默认暖墨 #3D342B").size(11.0).color(Color32::from_rgb(0x88, 0x92, 0xA0)));
        }
    });

    ui.horizontal(|ui| {
        ui.label(RichText::new("角饰样式").size(11.5));
        ch |= dropdown_select(
            ui,
            162.0,
            &mut g.ornament,
            &[
                OrnamentKind::None,
                OrnamentKind::CornerBrackets,
                OrnamentKind::Rivets,
                OrnamentKind::FiligreeDiamond,
                OrnamentKind::TechNotches,
                OrnamentKind::GlowBars,
                OrnamentKind::RuyiClouds,
                OrnamentKind::InkCrossCorners,
                OrnamentKind::EmeraldFiligree,
            ],
            ornament_kind_zh,
        );
    });

    ch |= slider_row(ui, "角饰尺寸", &mut g.ornament_size, 0.0..=24.0, " px");
    ch
}

fn show_surface_section(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let s = &mut style.surface;
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.label(RichText::new("肌理类型").size(11.5));
        ch |= dropdown_select(
            ui,
            166.0,
            &mut s.kind,
            &[
                SurfaceKind::Smooth,
                SurfaceKind::BrushedMetal,
                SurfaceKind::HammeredMetal,
                SurfaceKind::CarvedStone,
                SurfaceKind::Parchment,
                SurfaceKind::FrostedGlass,
                SurfaceKind::CarbonWeave,
                SurfaceKind::Leather,
                SurfaceKind::RicePaper,
            ],
            surface_kind_zh,
        );
    });

    ch |= slider_row(ui, "肌理强度", &mut s.grain_strength, 0.0..=1.5, "");
    ch |= slider_row(ui, "肌理缩放", &mut s.grain_scale, 0.3..=3.0, "");
    ch |= slider_row(ui, "顶部提亮", &mut s.gradient_top_boost, 0.0..=0.5, "");
    ch |= slider_row(ui, "底部压暗", &mut s.gradient_bottom_shade, 0.0..=0.5, "");

    ui.horizontal(|ui| {
        ui.label(RichText::new("随机种子").size(11.5));
        if ui
            .add(DragValue::new(&mut s.seed).speed(1.0).range(0..=999_999))
            .changed()
        {
            ch = true;
        }
        if ui.small_button("换一个").clicked() {
            s.seed = s.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) % 100_000;
            ch = true;
        }
    });
    ch
}

fn show_lighting_section(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let l = &mut style.lighting;
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.label(RichText::new("倒角剖面").size(11.5));
        ch |= dropdown_select(
            ui,
            152.0,
            &mut l.bevel_profile,
            &[
                BevelProfile::Round,
                BevelProfile::Chisel,
                BevelProfile::Stepped,
                BevelProfile::Pillow,
                BevelProfile::Recessed,
            ],
            bevel_profile_zh,
        );
    });

    ch |= slider_row(ui, "倒角宽度", &mut l.bevel_width, 0.0..=18.0, " px");
    ch |= slider_row(ui, "倒角高度", &mut l.bevel_height, 0.0..=6.0, "");
    ch |= slider_row(ui, "金属度", &mut l.metallic, 0.0..=1.0, "");
    ch |= slider_row(ui, "粗糙度", &mut l.roughness, 0.02..=1.0, "");
    ch |= slider_row(ui, "高光强度", &mut l.specular_strength, 0.0..=2.0, "");
    ch |= slider_row(ui, "轮廓光", &mut l.rim_light_strength, 0.0..=2.0, "");
    ch |= slider_row(ui, "内腔 AO", &mut l.inner_ao_strength, 0.0..=1.5, "");
    ch |= slider_row(ui, "光源方位", &mut l.light_azimuth_deg, -180.0..=180.0, "°");
    ch |= slider_row(ui, "光源仰角", &mut l.light_elevation_deg, 10.0..=85.0, "°");

    ui.separator();
    ch |= slider_row(ui, "投影 X 偏移", &mut l.drop_shadow_offset[0], -16.0..=16.0, " px");
    ch |= slider_row(ui, "投影 Y 偏移", &mut l.drop_shadow_offset[1], -16.0..=16.0, " px");
    ch |= slider_row(ui, "投影模糊", &mut l.drop_shadow_blur, 0.0..=24.0, " px");
    ch |= slider_row(ui, "投影不透明度", &mut l.drop_shadow_opacity, 0.0..=1.0, "");
    ch |= slider_row(ui, "外发光半径", &mut l.outer_glow_radius, 0.0..=24.0, " px");
    ch |= slider_row(ui, "外发光强度", &mut l.outer_glow_strength, 0.0..=1.5, "");
    ch
}

fn show_typography_section(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let t = &mut style.typography;
    let mut ch = false;
    ch |= slider_row(ui, "标题字号", &mut t.title_size, 10.0..=44.0, " px");
    ch |= slider_row(ui, "正文字号", &mut t.body_size, 8.0..=30.0, " px");
    ch |= slider_row(ui, "标签字号", &mut t.label_size, 8.0..=24.0, " px");
    ch |= slider_row(ui, "文字描边宽度", &mut t.text_outline_width, 0.0..=3.0, " px");
    ch |= slider_row(ui, "文字阴影 X", &mut t.text_shadow_offset[0], -5.0..=5.0, " px");
    ch |= slider_row(ui, "文字阴影 Y", &mut t.text_shadow_offset[1], -5.0..=5.0, " px");
    ch
}

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    val: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([76.0, 18.0], egui::Label::new(RichText::new(label).size(11.5)));
        let mut s = Slider::new(val, range).clamping(egui::SliderClamping::Always);
        if !suffix.is_empty() {
            s = s.suffix(suffix);
        }
        if ui.add(s).changed() {
            ch = true;
        }
    });
    ch
}

fn corner_style_zh(c: CornerStyle) -> &'static str {
    match c {
        CornerStyle::Rounded => "圆角 Rounded",
        CornerStyle::Chamfer => "切角 Chamfer",
        CornerStyle::Notched => "缺口 Notched",
        CornerStyle::ShieldHex => "六边盾 ShieldHex",
        CornerStyle::Pill => "胶囊 Pill",
        CornerStyle::GothicArch => "哥特拱 GothicArch",
    }
}

fn show_hierarchy_section(ui: &mut egui::Ui, style: &mut StyleDNA) -> bool {
    let h = &mut style.hierarchy;
    let mut ch = false;

    ui.horizontal(|ui| {
        ui.label(RichText::new("破框冠饰").size(11.5));
        ch |= dropdown_select(
            ui,
            164.0,
            &mut h.hero_crown,
            &[
                HeroCrownStyle::None,
                HeroCrownStyle::XianxiaEave,
                HeroCrownStyle::ScrollRibbon,
                HeroCrownStyle::InkBrushFrame,
                HeroCrownStyle::CartoonPlaque,
            ],
            hero_crown_zh,
        );
    });

    if ui.checkbox(&mut h.close_button_straddle, "右上角破框关闭按钮 (×)").changed() {
        ch = true;
    }
    ch |= slider_row(ui, "子框降权", &mut h.subpanel_border_scale, 0.15..=1.0, "x");
    ch |= slider_row(ui, "子墨线降权", &mut h.subpanel_ink_scale, 0.0..=1.0, "x");
    if ui.checkbox(&mut h.subpanel_shadow_enabled, "子面板允许外投影").changed() {
        ch = true;
    }
    if ui.checkbox(&mut h.subpanel_dashed_stitch, "轻量卡片虚线手缝边").changed() {
        ch = true;
    }
    if ui.checkbox(&mut h.dotted_section_dividers, "点状引导分组线 (•••▸)").changed() {
        ch = true;
    }

    let stamp_cnt = style.asset_kit.configured_stamp_count();
    ui.label(
        RichText::new(format!(
            "AssetKit 自定义贴片：{} 个（可在顶部工具栏直接从 PS 导入）",
            stamp_cnt
        ))
        .size(11.0)
        .color(Color32::from_rgb(0x96, 0xA8, 0xBE)),
    );
    ch
}

fn hero_crown_zh(c: HeroCrownStyle) -> &'static str {
    match c {
        HeroCrownStyle::None => "无冠饰 None",
        HeroCrownStyle::XianxiaEave => "仙侠飞檐木框 XianxiaEave",
        HeroCrownStyle::ScrollRibbon => "复古燕尾卷轴 ScrollRibbon",
        HeroCrownStyle::InkBrushFrame => "水墨出头井框 InkBrush",
        HeroCrownStyle::CartoonPlaque => "Q版3D匾额 CartoonPlaque",
    }
}

fn ornament_kind_zh(o: OrnamentKind) -> &'static str {
    match o {
        OrnamentKind::None => "无 None",
        OrnamentKind::CornerBrackets => "金属包角 Brackets",
        OrnamentKind::Rivets => "铆钉 Rivets",
        OrnamentKind::FiligreeDiamond => "菱形花丝 Filigree",
        OrnamentKind::TechNotches => "科技缺口 TechNotches",
        OrnamentKind::GlowBars => "发光条 GlowBars",
        OrnamentKind::RuyiClouds => "祥云如意 RuyiClouds",
        OrnamentKind::InkCrossCorners => "水墨出头角 InkCross",
        OrnamentKind::EmeraldFiligree => "翡翠金花丝 Emerald",
    }
}

fn surface_kind_zh(s: SurfaceKind) -> &'static str {
    match s {
        SurfaceKind::Smooth => "平滑 Smooth",
        SurfaceKind::BrushedMetal => "拉丝金属 BrushedMetal",
        SurfaceKind::HammeredMetal => "锻打金属 HammeredMetal",
        SurfaceKind::CarvedStone => "石雕 CarvedStone",
        SurfaceKind::Parchment => "羊皮纸 Parchment",
        SurfaceKind::FrostedGlass => "毛玻璃 FrostedGlass",
        SurfaceKind::CarbonWeave => "碳纤维 CarbonWeave",
        SurfaceKind::Leather => "皮革 Leather",
        SurfaceKind::RicePaper => "宣纸水墨 RicePaper",
    }
}

fn bevel_profile_zh(b: BevelProfile) -> &'static str {
    match b {
        BevelProfile::Round => "圆润 Round",
        BevelProfile::Chisel => "凿切 Chisel",
        BevelProfile::Stepped => "阶梯 Stepped",
        BevelProfile::Pillow => "枕形 Pillow",
        BevelProfile::Recessed => "凹陷 Recessed",
    }
}
