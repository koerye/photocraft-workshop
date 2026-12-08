use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::baker::{
    LayerBuffer, RenderOutcome, bake_button_standalone, bake_panel_standalone, blend_over,
    compile_ui,
};
use crate::color::Color;
use crate::error::Result;
use crate::layout::{ContrastReport, Rect};
use crate::nineslice::{NineSliceBorder, NineSliceMetadata, render_nine_slice};
use crate::presets::sample_dialog_spec;
use crate::spec::{
    Align, ButtonVariant, Edges, InteractionState, ItemRarity, Justify, LayoutProps, ProgressStyle,
    SizeSpec, SlotEmblem, TextAlign, UINode, UISpec,
};
use crate::style_dna::StyleDNA;
use crate::text::{FontEngine, TextDrawParams};

/// Output of generating a Component 4-State + 9-Slice Stress Verification Sheet.
#[derive(Debug, Clone)]
pub struct StressSheetOutcome {
    pub sheet: RgbaImage,
    pub nine_slice: NineSliceMetadata,
    pub max_corner_channel_diff: u8,
    pub widget_contrast: ContrastReport,
}

/// Structured engine-ready bounding rect entry for Unity / Godot / Unreal UI prefab generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiComponentBound {
    pub id: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub interactive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_binding: Option<String>,
}

const fn default_bounds_scale() -> f32 {
    1.0
}

/// Complete engine-ready `ui_bounds.json` manifest recording logical canvas bounds,
/// HiDPI export scale & physical pixel dimensions, 9-slice metadata, and component rects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiBoundsManifest {
    pub canvas_width: u32,
    pub canvas_height: u32,
    #[serde(default = "default_bounds_scale")]
    pub scale: f32,
    #[serde(default)]
    pub pixel_width: u32,
    #[serde(default)]
    pub pixel_height: u32,
    pub nine_slice: NineSliceMetadata,
    pub components: Vec<UiComponentBound>,
}

/// Summary manifest returned by `export_layered_output`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportManifest {
    pub composite_png: PathBuf,
    pub layer_pngs: Vec<PathBuf>,
    pub photocraft_recipe_json: PathBuf,
    pub nine_slice_json: PathBuf,
    pub ui_bounds_json: PathBuf,
    pub report_json: PathBuf,
    pub wcag_all_passed: bool,
    pub wcag_min_ratio: f32,
    pub layout_warnings: Vec<String>,
}

fn flatten_layout_bounds(node: &crate::layout::LayoutNode, out: &mut Vec<UiComponentBound>) {
    let interactive = matches!(
        node.kind.as_str(),
        "button"
            | "tab_bar"
            | "icon_slot"
            | "toggle_switch"
            | "slider"
            | "list_item"
            | "timeline_track"
            | "eq_curve"
    );
    if !node.id.is_empty() || node.semantic_id.is_some() {
        out.push(UiComponentBound {
            id: node.id.clone(),
            kind: node.kind.clone(),
            x: node.rect.x,
            y: node.rect.y,
            width: node.rect.width,
            height: node.rect.height,
            interactive,
            semantic_id: node.semantic_id.clone(),
            data_binding: node.data_binding.clone(),
        });
    }
    for ch in &node.children {
        flatten_layout_bounds(ch, out);
    }
}

/// Render a full commercial Game Dialog Showcase screen for `style`.
pub fn render_dialog_showcase(style: &StyleDNA) -> Result<RenderOutcome> {
    let spec = sample_dialog_spec(style);
    compile_ui(&spec, style)
}

/// Render a studio verification contact sheet showing:
/// 1. 4-State Button Matrix (`Normal / Hover / Pressed / Disabled`) + Variants (`Secondary / Danger / Ghost`)
/// 2. Core Game Widgets (`TabBar`, `ProgressBar`s, 4 Rarity `IconSlot`s, `Badge`s)
/// 3. 9-Slice Stretch Stress Test (`1x Original` with dashed cut lines, `2.5x Wide Banner`,
///    `1.8x1.6 Large Modal`, `2.2x Tall Sidebar`) + exact 1:1 corner pixel delta check.
pub fn render_component_stress_sheet(style: &StyleDNA) -> Result<StressSheetOutcome> {
    style.validate()?;
    let sheet_w = 1440_u32;
    let sheet_h = 920_u32;
    let fonts = FontEngine::from_typography(&style.typography, &style.name);
    let mut canvas = LayerBuffer::new(sheet_w, sheet_h)?;
    fill_studio_backdrop(&mut canvas, style);

    // --- Section 2 first (so we can display WCAG pass badge in header) ---
    let widget_strip = build_widget_strip_spec(style);
    let widget_outcome = compile_ui(&widget_strip, style)?;

    // --- Header Bar ---
    draw_panel_box(
        &mut canvas,
        Rect::new(28.0, 18.0, sheet_w as f32 - 56.0, 56.0),
        Color::rgba(18, 22, 32, 235),
        style.palette.frame_outer.with_alpha(180),
    );
    draw_sheet_text(
        &mut canvas,
        &fonts,
        &format!("CRAFT UI VERIFICATION SHEET  ·  {}", style.name.to_uppercase()),
        Rect::new(46.0, 22.0, 740.0, 28.0),
        19.0,
        Color::rgb(245, 248, 255),
        TextAlign::Left,
    );
    let dna_tags = format!(
        "Corner: {:?}  |  Surface: {:?}  |  Bevel: {:?}  |  Ornament: {:?}  |  Metallic: {:.2}",
        style.geometry.corner_style,
        style.surface.kind,
        style.lighting.bevel_profile,
        style.geometry.ornament,
        style.lighting.metallic
    );
    draw_sheet_text(
        &mut canvas,
        &fonts,
        &dna_tags,
        Rect::new(46.0, 48.0, 960.0, 20.0),
        12.5,
        Color::rgb(168, 184, 208),
        TextAlign::Left,
    );

    let wcag_badge_col = if widget_outcome.contrast.all_passed {
        Color::rgb(34, 134, 82)
    } else {
        Color::rgb(188, 62, 54)
    };
    draw_panel_box(
        &mut canvas,
        Rect::new(sheet_w as f32 - 320.0, 28.0, 276.0, 34.0),
        wcag_badge_col,
        Color::rgba(255, 255, 255, 110),
    );
    let wcag_label = format!(
        "WCAG {}: MIN {:.2}:1",
        if widget_outcome.contrast.all_passed {
            "PASS"
        } else {
            "WARN"
        },
        widget_outcome.contrast.min_ratio
    );
    draw_sheet_text(
        &mut canvas,
        &fonts,
        &wcag_label,
        Rect::new(sheet_w as f32 - 316.0, 30.0, 268.0, 30.0),
        13.5,
        Color::WHITE,
        TextAlign::Center,
    );

    // --- Section 1: 4-State Button Matrix + Semantic Variants ---
    draw_section_header(
        &mut canvas,
        &fonts,
        "01 · INTERACTIVE 4-STATE BUTTONS (NORMAL / HOVER / PRESSED / DISABLED) & VARIANTS",
        36.0,
        90.0,
        style,
    );

    let is_xianxia = style.name.to_ascii_lowercase().contains("xianxia")
        || style.name.to_ascii_lowercase().contains("chibi");

    let states = if is_xianxia {
        [
            ("前往修炼 · 常态", "Normal", InteractionState::Normal),
            ("前往修炼 · 悬停", "Hover", InteractionState::Hover),
            ("前往修炼 · 按下", "Pressed", InteractionState::Pressed),
            ("前往修炼 · 禁用", "Disabled", InteractionState::Disabled),
        ]
    } else {
        [
            ("NORMAL", "Normal", InteractionState::Normal),
            ("HOVER", "Hover", InteractionState::Hover),
            ("PRESSED", "Pressed", InteractionState::Pressed),
            ("DISABLED", "Disabled", InteractionState::Disabled),
        ]
    };
    let btn_w = 240_u32;
    let btn_h = 68_u32;
    for (idx, (btn_label, caption, state)) in states.iter().enumerate() {
        let bx = 42 + idx as u32 * 268;
        let by = 122_u32;
        let (btn_img, _, _) =
            bake_button_standalone(style, btn_label, ButtonVariant::Primary, *state, btn_w, btn_h)?;
        blit_rgba_over(&mut canvas, &btn_img, bx, by);
        draw_sheet_text(
            &mut canvas,
            &fonts,
            &format!("Primary · {caption}"),
            Rect::new(bx as f32, (by + btn_h + 2) as f32, btn_w as f32, 18.0),
            11.5,
            Color::rgb(172, 186, 206),
            TextAlign::Center,
        );
    }

    // Secondary, Danger, Ghost variants on the right & second mini row
    let variants = if is_xianxia {
        [
            ("一键捐献", ButtonVariant::Secondary, InteractionState::Normal),
            ("关闭", ButtonVariant::Danger, InteractionState::Normal),
            ("仙盟日志", ButtonVariant::Ghost, InteractionState::Normal),
            ("朱砂悬停", ButtonVariant::Danger, InteractionState::Hover),
        ]
    } else {
        [
            ("SECONDARY", ButtonVariant::Secondary, InteractionState::Normal),
            ("DANGER", ButtonVariant::Danger, InteractionState::Normal),
            ("GHOST", ButtonVariant::Ghost, InteractionState::Normal),
            ("DANGER HOVER", ButtonVariant::Danger, InteractionState::Hover),
        ]
    };
    for (idx, (caption, variant, state)) in variants.iter().enumerate() {
        let bx = 42 + idx as u32 * 268;
        let by = 216_u32;
        let (btn_img, _, _) =
            bake_button_standalone(style, caption, *variant, *state, btn_w, btn_h)?;
        blit_rgba_over(&mut canvas, &btn_img, bx, by);
    }

    // Legend card on top right summarizing state lighting transforms
    draw_panel_box(
        &mut canvas,
        Rect::new(1126.0, 124.0, 282.0, 158.0),
        Color::rgba(16, 20, 30, 210),
        style.palette.frame_inner.with_alpha(180),
    );
    let notes = [
        "STATE TRANSFORMS:",
        "• Hover: +Luminance, +GGX, +Glow",
        "• Pressed: +2px Y, Inverted Bevel",
        "• Disabled: 72% Desat, Flat Rim",
        "• 7 Separated PSD Layers Ready",
        "• Zero Unwrapped Coordinates",
    ];
    for (i, line) in notes.iter().enumerate() {
        draw_sheet_text(
            &mut canvas,
            &fonts,
            line,
            Rect::new(1140.0, 134.0 + i as f32 * 23.0, 256.0, 20.0),
            if i == 0 { 12.5 } else { 11.5 },
            if i == 0 {
                style.palette.accent_glow
            } else {
                Color::rgb(194, 208, 226)
            },
            TextAlign::Left,
        );
    }

    // --- Section 2: Core Game Widgets Strip ---
    draw_section_header(
        &mut canvas,
        &fonts,
        "02 · GAME WIDGETS (TAB BAR · SEGMENTED PROGRESS BARS · 4 RARITY ICON SLOTS · BADGES)",
        36.0,
        304.0,
        style,
    );
    blit_rgba_over(&mut canvas, &widget_outcome.composite, 36, 334);

    // --- Section 3: 9-Slice Stress Test ---
    draw_section_header(
        &mut canvas,
        &fonts,
        "03 · 9-SLICE STRETCH STRESS TEST (1x CUT GUIDES · 2.5x WIDE · 1.8x1.6 MODAL · 2.2x TALL)",
        36.0,
        478.0,
        style,
    );

    let src_w = 180_u32;
    let src_h = 140_u32;
    let (panel_src, _, _, nine_meta) = bake_panel_standalone(style, src_w, src_h, false, true)?;
    let border = nine_meta.border;

    let wide = render_nine_slice(&panel_src, border, 450, 140)?;
    let modal = render_nine_slice(&panel_src, border, 324, 224)?;
    let tall = render_nine_slice(&panel_src, border, 180, 308)?;

    let max_diff = verify_corners_pixel_exact(&panel_src, &wide, border)
        .max(verify_corners_pixel_exact(&panel_src, &modal, border))
        .max(verify_corners_pixel_exact(&panel_src, &tall, border));

    // 3A. 1x Original with dashed 9-slice guide lines
    let orig_x = 40_u32;
    let orig_y = 532_u32;
    draw_sheet_text(
        &mut canvas,
        &fonts,
        "1x ORIGINAL (180x140)",
        Rect::new(orig_x as f32, 508.0, 180.0, 20.0),
        12.5,
        Color::rgb(220, 232, 248),
        TextAlign::Center,
    );
    blit_rgba_over(&mut canvas, &panel_src, orig_x, orig_y);
    draw_nine_slice_guides(&mut canvas, orig_x, orig_y, src_w, src_h, border);

    // Engine metadata callout under 1x Original
    draw_panel_box(
        &mut canvas,
        Rect::new(40.0, 688.0, 200.0, 154.0),
        Color::rgba(16, 20, 30, 220),
        Color::rgba(72, 214, 255, 140),
    );
    let meta_lines = [
        "9-SLICE ENGINE MARGINS",
        &format!(
            "L:{} R:{} T:{} B:{}",
            border.left, border.right, border.top, border.bottom
        ),
        &format!(
            "Unity: [{},{},{},{}]",
            nine_meta.unity_border[0],
            nine_meta.unity_border[1],
            nine_meta.unity_border[2],
            nine_meta.unity_border[3]
        ),
        &format!(
            "Godot: L{} T{} R{} B{}",
            nine_meta.godot_patch_margin.left,
            nine_meta.godot_patch_margin.top,
            nine_meta.godot_patch_margin.right,
            nine_meta.godot_patch_margin.bottom
        ),
        &format!(
            "Unreal: [{},{},{},{}]",
            nine_meta.unreal_slate_margin[0],
            nine_meta.unreal_slate_margin[1],
            nine_meta.unreal_slate_margin[2],
            nine_meta.unreal_slate_margin[3]
        ),
        &format!("Corner Pixel Delta: {max_diff} (EXACT)"),
    ];
    for (i, line) in meta_lines.iter().enumerate() {
        draw_sheet_text(
            &mut canvas,
            &fonts,
            line,
            Rect::new(50.0, 696.0 + i as f32 * 23.0, 182.0, 20.0),
            if i == 0 { 11.5 } else { 11.0 },
            if i == 5 && max_diff == 0 {
                Color::rgb(82, 232, 152)
            } else if i == 0 {
                Color::rgb(112, 224, 255)
            } else {
                Color::rgb(202, 214, 232)
            },
            TextAlign::Left,
        );
    }

    // 3B. 2.5x Wide Banner
    let wide_x = 264_u32;
    let wide_y = 532_u32;
    draw_sheet_text(
        &mut canvas,
        &fonts,
        "2.5x WIDE BANNER (450x140)",
        Rect::new(wide_x as f32, 508.0, 450.0, 20.0),
        12.5,
        Color::rgb(220, 232, 248),
        TextAlign::Center,
    );
    blit_rgba_over(&mut canvas, &wide, wide_x, wide_y);

    // 2x Magnified Top-Left Corner Zoom Check underneath Wide Banner
    draw_panel_box(
        &mut canvas,
        Rect::new(264.0, 688.0, 450.0, 154.0),
        Color::rgba(16, 20, 30, 215),
        style.palette.frame_inner.with_alpha(150),
    );
    draw_sheet_text(
        &mut canvas,
        &fonts,
        "2x MAGNIFIED TOP-LEFT CORNER CHECK (ZERO CORNER WARP)",
        Rect::new(278.0, 696.0, 422.0, 20.0),
        11.5,
        Color::rgb(186, 206, 230),
        TextAlign::Left,
    );
    let crop_w = border.left.clamp(24, 58);
    let crop_h = border.top.clamp(24, 52);
    blit_zoomed_crop(&mut canvas, &panel_src, 0, 0, crop_w, crop_h, 290, 724, 2);
    blit_zoomed_crop(&mut canvas, &wide, 0, 0, crop_w, crop_h, 450, 724, 2);
    draw_sheet_text(
        &mut canvas,
        &fonts,
        "1x Source TL",
        Rect::new(280.0, 724.0 + (crop_h * 2) as f32 + 2.0, (crop_w * 2 + 20) as f32, 16.0),
        10.5,
        Color::rgb(172, 188, 210),
        TextAlign::Center,
    );
    draw_sheet_text(
        &mut canvas,
        &fonts,
        "2.5x Stretched TL",
        Rect::new(440.0, 724.0 + (crop_h * 2) as f32 + 2.0, (crop_w * 2 + 20) as f32, 16.0),
        10.5,
        Color::rgb(172, 188, 210),
        TextAlign::Center,
    );
    draw_sheet_text(
        &mut canvas,
        &fonts,
        if max_diff == 0 {
            "1:1 PIXEL EXACT"
        } else {
            "CORNER DRIFT"
        },
        Rect::new(580.0, 756.0, 126.0, 24.0),
        12.0,
        if max_diff == 0 {
            Color::rgb(82, 236, 152)
        } else {
            Color::rgb(245, 96, 96)
        },
        TextAlign::Center,
    );

    // 3C. 1.8x x 1.6x Large Modal
    let modal_x = 746_u32;
    let modal_y = 532_u32;
    draw_sheet_text(
        &mut canvas,
        &fonts,
        "1.8x x 1.6x LARGE MODAL (324x224)",
        Rect::new(modal_x as f32, 508.0, 324.0, 20.0),
        12.5,
        Color::rgb(220, 232, 248),
        TextAlign::Center,
    );
    blit_rgba_over(&mut canvas, &modal, modal_x, modal_y);

    // 3D. 2.2x Tall Sidebar
    let tall_x = 1126_u32;
    let tall_y = 532_u32;
    draw_sheet_text(
        &mut canvas,
        &fonts,
        "2.2x TALL SIDEBAR (180x308)",
        Rect::new(tall_x as f32 - 20.0, 508.0, 220.0, 20.0),
        12.5,
        Color::rgb(220, 232, 248),
        TextAlign::Center,
    );
    blit_rgba_over(&mut canvas, &tall, tall_x, tall_y);

    Ok(StressSheetOutcome {
        sheet: canvas.to_rgba_image(),
        nine_slice: nine_meta,
        max_corner_channel_diff: max_diff,
        widget_contrast: widget_outcome.contrast,
    })
}

/// Export composite PNG, all 7 separated RGBA layer PNGs, PhotoCraft PSD recipe JSON,
/// 9-slice engine metadata JSON, and layout/WCAG verification report JSON.
pub fn export_layered_output(
    outcome: &RenderOutcome,
    out_dir: &Path,
    stem: &str,
) -> Result<ExportManifest> {
    std::fs::create_dir_all(out_dir)?;
    let layers_dir = out_dir.join("layers");
    std::fs::create_dir_all(&layers_dir)?;

    let composite_png = out_dir.join(format!("{stem}_composite.png"));
    outcome.composite.save(&composite_png)?;

    let mut layer_pngs = Vec::with_capacity(7);
    for (name, img) in outcome.layers.named_layers() {
        let path = layers_dir.join(format!("{name}.png"));
        img.save(&path)?;
        layer_pngs.push(path);
    }

    let photocraft_recipe_json = out_dir.join(format!("{stem}_photocraft_recipe.json"));
    std::fs::write(
        &photocraft_recipe_json,
        serde_json::to_string_pretty(&outcome.recipe)?,
    )?;

    let nine_slice_json = out_dir.join(format!("{stem}_nine_slice.json"));
    std::fs::write(
        &nine_slice_json,
        serde_json::to_string_pretty(&outcome.nine_slice)?,
    )?;

    #[derive(Serialize)]
    struct ReportPayload<'a> {
        layout_warnings: &'a [String],
        contrast: &'a ContrastReport,
        #[serde(skip_serializing_if = "Option::is_none")]
        render_audit: Option<&'a crate::render_audit::RenderAudit>,
    }

    let ui_bounds_json = out_dir.join(format!("{stem}_ui_bounds.json"));
    let mut components = Vec::new();
    flatten_layout_bounds(&outcome.layout.root, &mut components);
    let bounds_payload = UiBoundsManifest {
        canvas_width: outcome.layout.canvas_width,
        canvas_height: outcome.layout.canvas_height,
        scale: outcome.nine_slice.scale,
        pixel_width: outcome.composite.width(),
        pixel_height: outcome.composite.height(),
        nine_slice: outcome.nine_slice.clone(),
        components,
    };
    std::fs::write(
        &ui_bounds_json,
        serde_json::to_string_pretty(&bounds_payload)?,
    )?;

    let report_json = out_dir.join(format!("{stem}_report.json"));
    let payload = ReportPayload {
        layout_warnings: &outcome.layout.warnings,
        contrast: &outcome.contrast,
        render_audit: outcome.render_audit.as_ref(),
    };
    std::fs::write(&report_json, serde_json::to_string_pretty(&payload)?)?;

    Ok(ExportManifest {
        composite_png,
        layer_pngs,
        photocraft_recipe_json,
        nine_slice_json,
        ui_bounds_json,
        report_json,
        wcag_all_passed: outcome.contrast.all_passed,
        wcag_min_ratio: outcome.contrast.min_ratio,
        layout_warnings: outcome.layout.warnings.clone(),
    })
}

/// Measure maximum per-channel RGBA difference across all 4 protected corners between source and stretched image.
pub fn verify_corners_pixel_exact(
    src: &RgbaImage,
    stretched: &RgbaImage,
    border: NineSliceBorder,
) -> u8 {
    let (sw, sh) = src.dimensions();
    let (tw, th) = stretched.dimensions();
    let l = border.left.min(sw / 2).min(tw / 2);
    let r = border.right.min(sw / 2).min(tw / 2);
    let t = border.top.min(sh / 2).min(th / 2);
    let b = border.bottom.min(sh / 2).min(th / 2);

    let mut max_diff = 0_u8;
    let check = |sx: u32, sy: u32, dx: u32, dy: u32, max_d: &mut u8| {
        let a = src.get_pixel(sx, sy).0;
        let p = stretched.get_pixel(dx, dy).0;
        for c in 0..4 {
            let d = a[c].abs_diff(p[c]);
            if d > *max_d {
                *max_d = d;
            }
        }
    };

    // Top-Left
    for y in 0..t {
        for x in 0..l {
            check(x, y, x, y, &mut max_diff);
        }
    }
    // Top-Right
    for y in 0..t {
        for x in 0..r {
            check(sw - r + x, y, tw - r + x, y, &mut max_diff);
        }
    }
    // Bottom-Left
    for y in 0..b {
        for x in 0..l {
            check(x, sh - b + y, x, th - b + y, &mut max_diff);
        }
    }
    // Bottom-Right
    for y in 0..b {
        for x in 0..r {
            check(sw - r + x, sh - b + y, tw - r + x, th - b + y, &mut max_diff);
        }
    }

    max_diff
}

fn build_widget_strip_spec(style: &StyleDNA) -> UISpec {
    let is_light = style.is_light_theme();
    let is_xianxia = style.name.to_ascii_lowercase().contains("xianxia")
        || style.name.to_ascii_lowercase().contains("chibi");
    let strip_bg = if is_light {
        Color::rgba(238, 232, 214, 242)
    } else {
        Color::rgba(14, 18, 26, 220)
    };
    let tabs = if is_xianxia {
        vec!["大厅".to_owned(), "炼丹房".to_owned(), "宗门宝库".to_owned()]
    } else {
        vec!["GEAR".to_owned(), "SKILLS".to_owned(), "QUESTS".to_owned()]
    };
    let dots = if is_xianxia { vec![1] } else { Vec::new() };
    let (b1, b2, b3) = if is_xianxia {
        ("筑基圆满", "灵气充盈", "闭关中")
    } else {
        ("MYTHIC", "READY", "LOCKED")
    };
    let (hp_lbl, mp_lbl) = if is_xianxia {
        ("气血  2,580 / 3,000", "灵气  720 / 1,000")
    } else {
        ("HEALTH  2,520 / 3,000", "ENERGY  660 / 1,000")
    };
    let (s0, s1, s2, s3) = if is_xianxia {
        (
            ("x12", SlotEmblem::ElixirGourd, "聚灵丹"),
            ("+6", SlotEmblem::Talisman, "御风符"),
            ("九品", SlotEmblem::JadeSword, "青莲剑"),
            ("满阶", SlotEmblem::SpiritLotus, "九转金丹"),
        )
    } else {
        (
            ("x12", SlotEmblem::Shield, "Common"),
            ("+5", SlotEmblem::Potion, "Rare"),
            ("Lv.9", SlotEmblem::Crystal, "Epic"),
            ("MAX", SlotEmblem::Sword, "Legend"),
        )
    };

    UISpec {
        canvas_width: 1368,
        canvas_height: 126,
        backdrop_color: Some(strip_bg),
        backdrop_vignette: false,
        root: UINode::Row {
            id: "widget_strip".to_owned(),
            skin: None,
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                padding: Edges::symmetric(12.0, 16.0),
                gap: 20.0,
                align: Align::Center,
                justify: Justify::SpaceBetween,
                ..LayoutProps::default()
            },
            children: vec![
                UINode::Column {
                    id: "tabs_and_badges".to_owned(),
                    layout: LayoutProps {
                        width: SizeSpec::Fixed(370.0),
                        height: SizeSpec::Fill,
                        gap: 10.0,
                        align: Align::Stretch,
                        justify: Justify::Center,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::TabBar {
                            id: "strip_tabs".to_owned(),
                            tabs,
                            active_index: 0,
                            notification_dots: dots,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(38.0),
                                ..LayoutProps::default()
                            },
                        },
                        UINode::Row {
                            id: "badge_row".to_owned(),
                            skin: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(26.0),
                                gap: 10.0,
                                align: Align::Center,
                                ..LayoutProps::default()
                            },
                            children: vec![
                                UINode::Badge {
                                    id: "b_tier".to_owned(),
                                    text: b1.to_owned(),
                                    accent: Some(style.palette.accent_primary),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fixed(88.0),
                                        height: SizeSpec::Fixed(26.0),
                                        ..LayoutProps::default()
                                    },
                                },
                                UINode::Badge {
                                    id: "b_ready".to_owned(),
                                    text: b2.to_owned(),
                                    accent: Some(style.palette.success),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fixed(88.0),
                                        height: SizeSpec::Fixed(26.0),
                                        ..LayoutProps::default()
                                    },
                                },
                                UINode::Badge {
                                    id: "b_alert".to_owned(),
                                    text: b3.to_owned(),
                                    accent: Some(style.palette.danger),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fixed(84.0),
                                        height: SizeSpec::Fixed(26.0),
                                        ..LayoutProps::default()
                                    },
                                },
                            ],
                        },
                    ],
                },
                UINode::Column {
                    id: "bars_col".to_owned(),
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        gap: 10.0,
                        align: Align::Stretch,
                        justify: Justify::Center,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::ProgressBar {
                            id: "strip_hp".to_owned(),
                            value: 0.84,
                            label: Some(hp_lbl.to_owned()),
                            fill_style: ProgressStyle::Health,
                            segments: Some(10),
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(28.0),
                                ..LayoutProps::default()
                            },
                        },
                        UINode::ProgressBar {
                            id: "strip_mp".to_owned(),
                            value: 0.66,
                            label: Some(mp_lbl.to_owned()),
                            fill_style: ProgressStyle::Energy,
                            segments: Some(8),
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(28.0),
                                ..LayoutProps::default()
                            },
                        },
                        UINode::Divider {
                            id: "strip_div".to_owned(),
                            title: None,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fixed(14.0),
                                ..LayoutProps::default()
                            },
                        },
                    ],
                },
                UINode::Row {
                    id: "rarity_row".to_owned(),
                    skin: None,
                    layout: LayoutProps {
                        width: SizeSpec::Fixed(412.0),
                        height: SizeSpec::Fill,
                        gap: 12.0,
                        align: Align::Center,
                        justify: Justify::End,
                        ..LayoutProps::default()
                    },
                    children: vec![
                        UINode::IconSlot { skin: None,
                            id: "r_common".to_owned(),
                            rarity: ItemRarity::Common,
                            badge: Some(s0.0.to_owned()),
                            emblem: s0.1,
                            label: Some(s0.2.to_owned()),
                            stamp_key: None,
                            frame_style: crate::spec::SlotFrameStyle::default(),
                            alert_dot: false,
                            contour: None,
                            surface_edge: None,
                            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                            layout: LayoutProps {
                                width: SizeSpec::Fixed(92.0),
                                height: SizeSpec::Fixed(98.0),
                                ..LayoutProps::default()
                            },
                        },
                        UINode::IconSlot { skin: None,
                            id: "r_rare".to_owned(),
                            rarity: ItemRarity::Rare,
                            badge: Some(s1.0.to_owned()),
                            emblem: s1.1,
                            label: Some(s1.2.to_owned()),
                            stamp_key: None,
                            frame_style: crate::spec::SlotFrameStyle::default(),
                            alert_dot: false,
                            contour: None,
                            surface_edge: None,
                            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                            layout: LayoutProps {
                                width: SizeSpec::Fixed(92.0),
                                height: SizeSpec::Fixed(98.0),
                                ..LayoutProps::default()
                            },
                        },
                        UINode::IconSlot { skin: None,
                            id: "r_epic".to_owned(),
                            rarity: ItemRarity::Epic,
                            badge: Some(s2.0.to_owned()),
                            emblem: s2.1,
                            label: Some(s2.2.to_owned()),
                            stamp_key: None,
                            frame_style: crate::spec::SlotFrameStyle::default(),
                            alert_dot: false,
                            contour: None,
                            surface_edge: None,
                            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                            layout: LayoutProps {
                                width: SizeSpec::Fixed(92.0),
                                height: SizeSpec::Fixed(98.0),
                                ..LayoutProps::default()
                            },
                        },
                        UINode::IconSlot { skin: None,
                            id: "r_legend".to_owned(),
                            rarity: ItemRarity::Legendary,
                            badge: Some(s3.0.to_owned()),
                            emblem: s3.1,
                            label: Some(s3.2.to_owned()),
                            stamp_key: None,
                            frame_style: crate::spec::SlotFrameStyle::default(),
                            alert_dot: false,
                            contour: None,
                            surface_edge: None,
                            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                            layout: LayoutProps {
                                width: SizeSpec::Fixed(92.0),
                                height: SizeSpec::Fixed(98.0),
                                ..LayoutProps::default()
                            },
                        },
                    ],
                },
            ],
        },
    }
}

fn fill_studio_backdrop(buf: &mut LayerBuffer, style: &StyleDNA) {
    let accent = style.palette.accent_glow.to_rgb_f32();
    let w = buf.width as f32;
    let h = buf.height as f32;
    for y in 0..buf.height {
        let v = (y as f32 + 0.5) / h;
        for x in 0..buf.width {
            let u = (x as f32 + 0.5) / w;
            let gx = (x % 32 == 0) as u8 as f32;
            let gy = (y % 32 == 0) as u8 as f32;
            let grid = gx.max(gy) * 0.025;
            let glow = (-((u - 0.18).powi(2) + (v - 0.16).powi(2)) * 4.5).exp() * 0.06;
            let idx = (y * buf.width + x) as usize;
            buf.pixels[idx] = [
                (0.055 + grid + accent[0] * glow).clamp(0.0, 1.0),
                (0.066 + grid + accent[1] * glow).clamp(0.0, 1.0),
                (0.090 + grid + accent[2] * glow).clamp(0.0, 1.0),
                1.0,
            ];
        }
    }
}

fn draw_panel_box(buf: &mut LayerBuffer, rect: Rect, fill: Color, border: Color) {
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(buf.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(buf.height as i32) as u32;
    let f = fill.to_rgba_f32();
    let b = border.to_rgba_f32();
    for y in y0..y1 {
        for x in x0..x1 {
            let is_edge = x == x0 || x + 1 == x1 || y == y0 || y + 1 == y1;
            buf.blend_over_px(x, y, if is_edge { b } else { f });
        }
    }
}

fn draw_section_header(
    buf: &mut LayerBuffer,
    fonts: &FontEngine,
    title: &str,
    x: f32,
    y: f32,
    style: &StyleDNA,
) {
    let acc = style.palette.accent_glow.to_rgb_f32();
    // Accent bar indicator
    let bx0 = x as u32;
    let by0 = (y + 3.0) as u32;
    for py in by0..(by0 + 14).min(buf.height) {
        for px in bx0..(bx0 + 4).min(buf.width) {
            buf.blend_over_px(px, py, [acc[0], acc[1], acc[2], 0.95]);
        }
    }
    draw_sheet_text(
        buf,
        fonts,
        title,
        Rect::new(x + 12.0, y, 1280.0, 20.0),
        13.0,
        Color::rgb(218, 230, 246),
        TextAlign::Left,
    );
}

fn draw_sheet_text(
    buf: &mut LayerBuffer,
    fonts: &FontEngine,
    text: &str,
    rect: Rect,
    size: f32,
    color: Color,
    align: TextAlign,
) {
    fonts.draw_line_into(
        &mut buf.pixels,
        buf.width,
        buf.height,
        text,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        TextDrawParams {
            size,
            color,
            align,
            shadow_offset: [1.0, 1.2],
            shadow_color: Color::rgba(0, 0, 0, 180),
            outline_width: 0.4,
            outline_color: Color::rgba(0, 0, 0, 140),
        },
    );
}

fn blit_rgba_over(dst: &mut LayerBuffer, src: &RgbaImage, ox: u32, oy: u32) {
    let (sw, sh) = src.dimensions();
    for y in 0..sh {
        let dy = oy + y;
        if dy >= dst.height {
            continue;
        }
        for x in 0..sw {
            let dx = ox + x;
            if dx >= dst.width {
                continue;
            }
            let Rgba([r, g, b, a]) = *src.get_pixel(x, y);
            if a == 0 {
                continue;
            }
            let s = [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                f32::from(a) / 255.0,
            ];
            let idx = (dy * dst.width + dx) as usize;
            dst.pixels[idx] = blend_over(s, dst.pixels[idx]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_zoomed_crop(
    dst: &mut LayerBuffer,
    src: &RgbaImage,
    sx0: u32,
    sy0: u32,
    cw: u32,
    ch: u32,
    dx0: u32,
    dy0: u32,
    zoom: u32,
) {
    let (sw, sh) = src.dimensions();
    let z = zoom.max(1);
    // Subtle checkerboard backing behind zoomed transparent corners
    for py in 0..(ch * z) {
        let dy = dy0 + py;
        if dy >= dst.height {
            continue;
        }
        for px in 0..(cw * z) {
            let dx = dx0 + px;
            if dx >= dst.width {
                continue;
            }
            let chk = (((px / 6) + (py / 6)) % 2) == 0;
            let bg = if chk { 0.14 } else { 0.10 };
            dst.blend_over_px(dx, dy, [bg, bg, bg + 0.02, 1.0]);
        }
    }
    for y in 0..ch {
        let sy = (sy0 + y).min(sh.saturating_sub(1));
        for x in 0..cw {
            let sx = (sx0 + x).min(sw.saturating_sub(1));
            let Rgba([r, g, b, a]) = *src.get_pixel(sx, sy);
            if a == 0 {
                continue;
            }
            let s = [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                f32::from(a) / 255.0,
            ];
            for zy in 0..z {
                for zx in 0..z {
                    dst.blend_over_px(dx0 + x * z + zx, dy0 + y * z + zy, s);
                }
            }
        }
    }
}

fn draw_nine_slice_guides(
    dst: &mut LayerBuffer,
    ox: u32,
    oy: u32,
    w: u32,
    h: u32,
    border: NineSliceBorder,
) {
    let guide_col = [0.22, 0.94, 1.0, 0.92];
    let shadow_col = [0.0, 0.0, 0.0, 0.65];

    // Vertical cut lines: x = border.left and x = w - border.right
    for &gx in &[ox + border.left, ox + w.saturating_sub(border.right)] {
        for dy in 0..h {
            if (dy / 4) % 2 == 0 {
                dst.blend_over_px(gx.saturating_sub(1), oy + dy, shadow_col);
                dst.blend_over_px(gx, oy + dy, guide_col);
            }
        }
    }
    // Horizontal cut lines: y = border.top and y = h - border.bottom
    for &gy in &[oy + border.top, oy + h.saturating_sub(border.bottom)] {
        for dx in 0..w {
            if (dx / 4) % 2 == 0 {
                dst.blend_over_px(ox + dx, gy.saturating_sub(1), shadow_col);
                dst.blend_over_px(ox + dx, gy, guide_col);
            }
        }
    }
}
