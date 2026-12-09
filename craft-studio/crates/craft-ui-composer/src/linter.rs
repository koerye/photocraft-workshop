use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::baker::{LayerBuffer, RenderOutcome, blend_over, compile_ui};
use crate::color::Color;
use crate::color_intel::{ColorGuardrailReport, evaluate_color_guardrails};
use crate::craft_primitives::{DieCutTelemetry, ExtrusionRenderMode, SurfaceRole};
use crate::director::{
    LayoutCandidate, ScreenArchetype, UIBrief, canonical_brief, compose_candidates,
};
use crate::error::Result;
use crate::layout::{ContrastReport, LayoutNode, LayoutTree, Rect};
use crate::asset_kit::TraceProvenance;
use crate::node_skin::NodeSkin;
use crate::render_audit::{RenderAudit, RenderedTextCheck};
use crate::spec::{ButtonVariant, PanelStyle, TextAlign, UINode, UISpec};
use crate::style_dna::{StrokeGrammar, StyleDNA};
use crate::text::{FontEngine, TextDrawParams};
use crate::verify::{ExportManifest, export_layered_output};

/// Diagnostic severity for a deterministic aesthetic & visual-hierarchy lint check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintSeverity {
    Pass,
    Warn,
    Error,
}

/// Single quantitative aesthetic or hierarchy finding.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AestheticIssue {
    pub severity: LintSeverity,
    pub code: String,
    pub message: String,
}

/// Deterministic Aesthetic & Visual-Hierarchy Quality Report (Route C Linter).
///
/// Quantitatively guards against flat visual weight, competing CTAs, WCAG contrast regressions,
/// cramped/barren whitespace ratios, overlapping widgets, and missing focal anchors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AestheticLintReport {
    pub overall_score: u32,
    pub wcag_all_passed: bool,
    pub wcag_min_ratio: f32,
    pub sibling_overlaps: usize,
    pub primary_cta_count: usize,
    pub whitespace_ratio: f32,
    pub subpanel_weight_attenuated: bool,
    pub has_focal_point: bool,
    pub font_scale_spread: f32,
    /// Fraction of panels using heavy elevated borders vs calm/frameless/hairline containers (`0.0..=1.0`).
    #[serde(default)]
    pub border_density_ratio: f32,
    /// Ratio between largest primary element area and median secondary element area (detects uniform equal-weight boxes).
    #[serde(default)]
    pub visual_weight_spread: f32,
    /// Total number of `ConstrainedDieCut` contours solved during compilation.
    #[serde(default)]
    pub die_cut_total: usize,
    /// Number of `ConstrainedDieCut` contours that triggered deterministic fallback to `FixedRounded`.
    #[serde(default)]
    pub die_cut_fallbacks: usize,
    /// Detailed per-node `ConstrainedDieCut` geometric invariant telemetry records.
    #[serde(default)]
    pub die_cut_telemetry: Vec<DieCutTelemetry>,
    /// Perceptual OKLCH color guardrails audit (populated when `color_policy_version >= 2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_guardrails: Option<ColorGuardrailReport>,
    /// Pixel-level audit of the baked screen, folded in by [`apply_render_audit`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_audit: Option<RenderAudit>,
    pub issues: Vec<AestheticIssue>,
}

struct TreeMetrics {
    leaf_count: usize,
    primary_ctas: usize,
    total_panels: usize,
    elevated_panels: usize,
    nested_heavy_panels: usize,
    nested_calm_panels: usize,
    has_hero_stage: bool,
    has_hero_banner: bool,
    has_root_title: bool,
    has_timeline_track: bool,
    has_domain_focal: bool,
    is_anchor_overlay_root: bool,
    is_dock_split_root: bool,
}

fn inspect_spec_tree(node: &UINode, is_root_panel_level: bool, m: &mut TreeMetrics) {
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. } => {
            for ch in children {
                inspect_spec_tree(ch, is_root_panel_level, m);
            }
        }
        UINode::AnchorOverlay { items, .. } => {
            if is_root_panel_level {
                m.is_anchor_overlay_root = true;
            }
            for item in items {
                // Anchored top-level HUD widgets sit directly over the viewport rather than nested in a modal frame.
                inspect_spec_tree(&item.node, is_root_panel_level, m);
            }
        }
        UINode::DockSplit { panes, .. } => {
            if is_root_panel_level {
                m.is_dock_split_root = true;
            }
            for pane in panes {
                inspect_spec_tree(&pane.node, is_root_panel_level, m);
            }
        }
        UINode::Panel {
            title,
            panel_style,
            children,
            ..
        } => {
            m.total_panels += 1;
            if *panel_style == PanelStyle::Elevated {
                m.elevated_panels += 1;
            }
            if is_root_panel_level {
                if title.is_some() {
                    m.has_root_title = true;
                }
            } else {
                match panel_style {
                    PanelStyle::Elevated => m.nested_heavy_panels += 1,
                    PanelStyle::Recessed
                    | PanelStyle::SectionCard
                    | PanelStyle::Frameless
                    | PanelStyle::Hairline
                    | PanelStyle::FloatingPill
                    | PanelStyle::SpeechBubble
                    | PanelStyle::ToolbarStrip => m.nested_calm_panels += 1,
                    PanelStyle::HeroBanner => {
                        m.has_hero_banner = true;
                        m.nested_calm_panels += 1;
                    }
                }
            }
            for ch in children {
                inspect_spec_tree(ch, false, m);
            }
        }
        UINode::Button { variant, .. } => {
            m.leaf_count += 1;
            if *variant == ButtonVariant::Primary {
                m.primary_ctas += 1;
            }
        }
        UINode::HeroStage { .. } => {
            m.leaf_count += 1;
            m.has_hero_stage = true;
        }
        UINode::TimelineTrack { .. } => {
            m.leaf_count += 1;
            m.has_timeline_track = true;
        }
        UINode::MiniRadar { .. } | UINode::HeroStat { .. } | UINode::EqCurve { .. } => {
            m.leaf_count += 1;
            m.has_domain_focal = true;
        }
        UINode::ProgressBar { .. }
        | UINode::IconSlot { .. }
        | UINode::TabBar { .. }
        | UINode::Badge { .. }
        | UINode::Divider { .. }
        | UINode::Label { .. }
        | UINode::ToggleSwitch { .. }
        | UINode::Slider { .. }
        | UINode::ListItem { .. }
        | UINode::RichText { .. } => {
            m.leaf_count += 1;
        }
    }
}

/// Detect real collisions inside `AnchorOverlay` ONLY when two distinct anchored clusters
/// (different `AnchorPoint`s) overlap on screen, avoiding false positives on intentionally stacked layers.
fn count_anchor_overlay_collisions(node: &UINode, lnode: &LayoutNode) -> usize {
    let mut collisions = 0usize;
    match node {
        UINode::AnchorOverlay { items, .. } => {
            let n = items.len().min(lnode.children.len());
            for i in 0..n {
                for j in (i + 1)..n {
                    if items[i].anchor != items[j].anchor
                        && lnode.children[i].rect.overlaps(lnode.children[j].rect, 2.0)
                    {
                        collisions += 1;
                    }
                }
                collisions += count_anchor_overlay_collisions(&items[i].node, &lnode.children[i]);
            }
        }
        UINode::DockSplit { panes, .. } => {
            for (pane, cl) in panes.iter().zip(lnode.children.iter()) {
                collisions += count_anchor_overlay_collisions(&pane.node, cl);
            }
        }
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. }
        | UINode::Panel { children, .. } => {
            for (ch, cl) in children.iter().zip(lnode.children.iter()) {
                collisions += count_anchor_overlay_collisions(ch, cl);
            }
        }
        _ => {}
    }
    collisions
}

fn find_first_panel(node: &LayoutNode) -> Option<&LayoutNode> {
    if node.kind == "panel" {
        return Some(node);
    }
    for ch in &node.children {
        if let Some(p) = find_first_panel(ch) {
            return Some(p);
        }
    }
    None
}

fn sum_leaf_widget_area(node: &LayoutNode) -> f32 {
    if node.children.is_empty() {
        if matches!(
            node.kind.as_str(),
            "button"
                | "progress_bar"
                | "icon_slot"
                | "tab_bar"
                | "badge"
                | "label"
                | "rich_text"
                | "toggle_switch"
                | "slider"
                | "list_item"
                | "hero_stage"
                | "timeline_track"
                | "mini_radar"
                | "hero_stat"
                | "eq_curve"
                | "divider"
        ) {
            return node.rect.width.max(0.0) * node.rect.height.max(0.0);
        }
        return 0.0;
    }
    node.children.iter().map(sum_leaf_widget_area).sum()
}

fn collect_element_areas(node: &LayoutNode, is_root: bool, out: &mut Vec<f32>) {
    let area = node.rect.width.max(0.0) * node.rect.height.max(0.0);
    if !is_root
        && area >= 64.0
        && matches!(
            node.kind.as_str(),
            "panel"
                | "hero_stage"
                | "timeline_track"
                | "mini_radar"
                | "hero_stat"
                | "eq_curve"
                | "button"
                | "progress_bar"
                | "icon_slot"
                | "tab_bar"
                | "badge"
                | "label"
                | "rich_text"
                | "toggle_switch"
                | "slider"
                | "list_item"
        )
    {
        out.push(area);
    }
    for ch in &node.children {
        collect_element_areas(ch, false, out);
    }
}

fn compute_visual_weight_spread(root: &LayoutNode) -> f32 {
    let mut areas = Vec::new();
    collect_element_areas(root, true, &mut areas);
    if areas.len() < 2 {
        return 1.0;
    }
    areas.sort_by(|a, b| b.total_cmp(a));
    let largest = areas[0];
    let secondary = &areas[1..];
    let median = secondary[secondary.len() / 2];
    (largest / median.max(1.0)).clamp(1.0, 100.0)
}

/// Deterministically evaluate aesthetic quality, visual weight hierarchy, readability, and layout hygiene.
/// Runs in `< 0.2 ms` — safe to invoke live on every interactive frame!
pub fn evaluate_aesthetics(
    spec: &UISpec,
    style: &StyleDNA,
    layout: &LayoutTree,
    contrast: &ContrastReport,
) -> AestheticLintReport {
    evaluate_aesthetics_with_telemetry(spec, style, layout, contrast, &[])
}

/// Deterministically evaluate aesthetic quality together with per-slot [`DieCutTelemetry`] records
/// produced by [`compile_ui`]. Reports fallback counts cleanly without breaking legacy schemas.
pub fn evaluate_aesthetics_with_telemetry(
    spec: &UISpec,
    style: &StyleDNA,
    layout: &LayoutTree,
    contrast: &ContrastReport,
    die_cut_telemetry: &[DieCutTelemetry],
) -> AestheticLintReport {
    let mut metrics = TreeMetrics {
        leaf_count: 0,
        primary_ctas: 0,
        total_panels: 0,
        elevated_panels: 0,
        nested_heavy_panels: 0,
        nested_calm_panels: 0,
        has_hero_stage: false,
        has_hero_banner: false,
        has_root_title: false,
        has_timeline_track: false,
        has_domain_focal: false,
        is_anchor_overlay_root: false,
        is_dock_split_root: false,
    };
    inspect_spec_tree(&spec.root, true, &mut metrics);

    let anchor_collisions = count_anchor_overlay_collisions(&spec.root, &layout.root);
    let sibling_overlaps = layout.warnings.len() + anchor_collisions;
    let is_workspace_or_hud = metrics.is_anchor_overlay_root || metrics.is_dock_split_root;
    let root_panel = if is_workspace_or_hud {
        &layout.root
    } else {
        find_first_panel(&layout.root).unwrap_or(&layout.root)
    };
    let root_area = (root_panel.rect.width * root_panel.rect.height).max(1.0);
    let leaf_area = sum_leaf_widget_area(root_panel).min(root_area);
    let whitespace_ratio = (1.0 - leaf_area / root_area).clamp(0.0, 1.0);

    let font_scale_spread =
        style.typography.title_size / style.typography.label_size.max(1.0);

    let is_flat_grammar = matches!(
        style.geometry.stroke_grammar,
        StrokeGrammar::None | StrokeGrammar::Hairline
    );
    let border_density_ratio = if is_flat_grammar || metrics.total_panels == 0 {
        0.0
    } else {
        (metrics.elevated_panels as f32 / metrics.total_panels as f32).clamp(0.0, 1.0)
    };
    let visual_weight_spread = compute_visual_weight_spread(root_panel);

    let subpanel_weight_attenuated = is_flat_grammar
        || (style.hierarchy.subpanel_border_scale <= 0.55
            && !style.hierarchy.subpanel_shadow_enabled
            && metrics.nested_heavy_panels == 0);

    let has_focal_point = metrics.leaf_count > 0
        && (metrics.has_hero_stage
            || metrics.has_hero_banner
            || metrics.has_timeline_track
            || metrics.has_domain_focal
            || is_workspace_or_hud
            || (metrics.has_root_title && font_scale_spread >= 1.5));

    let mut score: i32 = 100;
    let mut issues = Vec::new();

    // 0. Empty Screen Gate (a screen with zero visible widgets must never score 100/100)
    if metrics.leaf_count == 0 {
        score -= 40;
        issues.push(AestheticIssue {
            severity: LintSeverity::Error,
            code: "EMPTY_SCREEN".to_owned(),
            message: "画面不包含任何可见控件（叶节点数为 0），无法通过可用性与视觉审美检查。".to_owned(),
        });
    }

    // 1. Sibling Overlaps (hard gate)
    if sibling_overlaps > 0 {
        score -= (sibling_overlaps as i32 * 18).min(36);
        issues.push(AestheticIssue {
            severity: LintSeverity::Error,
            code: "OVERLAP".to_owned(),
            message: format!("检测到 {sibling_overlaps} 处同级控件重叠，请增加容器间距或画布高度。"),
        });
    } else {
        issues.push(AestheticIssue {
            severity: LintSeverity::Pass,
            code: "OVERLAP_OK".to_owned(),
            message: "零控件重叠，Auto-Layout 对齐通过。".to_owned(),
        });
    }

    // 2. WCAG Contrast (hard gate)
    if !contrast.all_passed {
        score -= 22;
        issues.push(AestheticIssue {
            severity: LintSeverity::Error,
            code: "WCAG_FAIL".to_owned(),
            message: format!(
                "存在文本对比度不足（最低 {:.2}:1 < 4.5:1），请调整文字或底板色值。",
                contrast.min_ratio
            ),
        });
    } else {
        issues.push(AestheticIssue {
            severity: LintSeverity::Pass,
            code: "WCAG_OK".to_owned(),
            message: format!("WCAG 2.1 可读性全部达标（最低 {:.2}:1）。", contrast.min_ratio),
        });
    }

    // 3. Primary CTA discipline (<= 1 Primary button per screen)
    let max_ctas = style.hierarchy.max_primary_ctas.max(1);
    if metrics.primary_ctas > max_ctas {
        score -= 12;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "CTA_CONFLICT".to_owned(),
            message: format!(
                "主按钮数量过多（{} 个 > 上限 {} 个），会分散玩家注意力。",
                metrics.primary_ctas, max_ctas
            ),
        });
    } else {
        issues.push(AestheticIssue {
            severity: LintSeverity::Pass,
            code: "CTA_FOCUS".to_owned(),
            message: format!("主操作焦点清晰（主按钮 {} 个）。", metrics.primary_ctas),
        });
    }

    // 4. Visual Weight Attenuation (no flat competing borders!)
    if !subpanel_weight_attenuated {
        score -= 12;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "FLAT_WEIGHT".to_owned(),
            message: format!(
                "子面板视觉权重偏重（内嵌重框 {} 个 / 边框缩放 {:.2}），建议改用 SectionCard 并关闭子阴影。",
                metrics.nested_heavy_panels, style.hierarchy.subpanel_border_scale
            ),
        });
    } else {
        issues.push(AestheticIssue {
            severity: LintSeverity::Pass,
            code: "HIERARCHY_OK".to_owned(),
            message: format!(
                "视觉权重层级清晰（{} 个轻量内容卡，外框与内卡主次分明）。",
                metrics.nested_calm_panels
            ),
        });
    }

    // 5. Focal Center
    if !has_focal_point {
        score -= 8;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "NO_FOCAL".to_owned(),
            message: "缺少明确视觉中心，建议引入 HeroStage / HeroBanner 或拉大标题字号对比。".to_owned(),
        });
    } else {
        issues.push(AestheticIssue {
            severity: LintSeverity::Pass,
            code: "FOCAL_OK".to_owned(),
            message: if metrics.has_hero_stage {
                "具备独立主视觉展示台（HeroStage），画面焦点突出。".to_owned()
            } else if metrics.has_hero_banner {
                "具备顶部主视觉横幅（HeroBanner），浏览节奏清晰。".to_owned()
            } else if metrics.is_anchor_overlay_root {
                "HUD 锚点布局（AnchorOverlay）保留清晰主视野。".to_owned()
            } else if metrics.is_dock_split_root || metrics.has_timeline_track {
                "工作台分栏布局（DockSplit/Timeline）主工作区重心明确。".to_owned()
            } else {
                "标题冠饰与字号梯度确立了清晰的视觉重心。".to_owned()
            },
        });
    }

    // 6. Whitespace Breathing Room (AnchorOverlay HUD intentionally leaves gameplay viewport open)
    if whitespace_ratio < style.hierarchy.target_whitespace_min {
        score -= 8;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "CRAMPED".to_owned(),
            message: format!(
                "留白偏紧（{:.0}% < {:.0}%），建议放宽内边距或删减次要元素。",
                whitespace_ratio * 100.0,
                style.hierarchy.target_whitespace_min * 100.0
            ),
        });
    } else if whitespace_ratio > style.hierarchy.target_whitespace_max && !metrics.is_anchor_overlay_root {
        score -= 6;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "SPARSE".to_owned(),
            message: format!(
                "画面偏空（留白 {:.0}% > {:.0}%），可适当充实内容或收紧画布尺寸。",
                whitespace_ratio * 100.0,
                style.hierarchy.target_whitespace_max * 100.0
            ),
        });
    } else {
        issues.push(AestheticIssue {
            severity: LintSeverity::Pass,
            code: "WHITESPACE_OK".to_owned(),
            message: format!("呼吸留白比例舒适（{:.0}%）。", whitespace_ratio * 100.0),
        });
    }

    // 7. Font Scale Spread
    if font_scale_spread < 1.40 {
        score -= 6;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "TYPE_FLAT".to_owned(),
            message: format!(
                "字号梯度偏平（标题/辅字比 {:.2}x < 1.40x），建议拉大标题字号。",
                font_scale_spread
            ),
        });
    }

    // 8. ConstrainedDieCut telemetry & fallback audit (only active when die-cut contours are present)
    let die_cut_total = die_cut_telemetry.len();
    let die_cut_fallbacks = die_cut_telemetry
        .iter()
        .filter(|t| t.fallback_triggered)
        .count();
    if die_cut_total > 0 {
        if die_cut_fallbacks > 0 {
            score -= (die_cut_fallbacks as i32 * 4).min(12);
            let failed_ids: Vec<&str> = die_cut_telemetry
                .iter()
                .filter(|t| t.fallback_triggered)
                .map(|t| t.node_id.as_str())
                .collect();
            issues.push(AestheticIssue {
                severity: LintSeverity::Warn,
                code: "DIECUT_FALLBACK".to_owned(),
                message: format!(
                    "ConstrainedDieCut 触发 {die_cut_fallbacks}/{die_cut_total} 次安全回退（节点: {}），已自动降级为圆角矩形。",
                    failed_ids.join(", ")
                ),
            });
        } else {
            let worst_waist = die_cut_telemetry
                .iter()
                .map(|t| t.min_waist_ratio)
                .fold(f32::INFINITY, f32::min);
            let worst_perim = die_cut_telemetry
                .iter()
                .map(|t| t.perimeter_ratio)
                .fold(0.0_f32, f32::max);
            issues.push(AestheticIssue {
                severity: LintSeverity::Pass,
                code: "DIECUT_OK".to_owned(),
                message: format!(
                    "ConstrainedDieCut 全部通过（{die_cut_total}/{die_cut_total}，零回退，最小腰宽比 {:.2}，最大周长比 {:.2}）。",
                    worst_waist, worst_perim
                ),
            });
        }
    }

    // 9. Perceptual Color Guardrails (v2 only — zero impact on legacy color_policy_version == 0)
    let color_guardrails = if style.uses_color_policy_v2() {
        let cg = evaluate_color_guardrails(style, spec.backdrop_color);
        if cg.all_passed() {
            issues.push(AestheticIssue {
                severity: LintSeverity::Pass,
                code: "COLOR_GUARDRAILS_OK".to_owned(),
                message: format!(
                    "v2 OKLCH 配色护栏全部通过（阅读面明度差 ΔL={:.2}，主按钮焦距 ΔE={:.2}）。",
                    cg.stage_anchor_delta_l, cg.primary_cta_delta_e_vs_stage
                ),
            });
        } else {
            for w in &cg.warnings {
                score -= 4;
                issues.push(AestheticIssue {
                    severity: LintSeverity::Warn,
                    code: "COLOR_GUARDRAIL_WARN".to_owned(),
                    message: w.clone(),
                });
            }
        }
        Some(cg)
    } else {
        None
    };

    // 10. Semantic Role Depth & Surface-Only 16px Parallel Border-Density Audit
    let (role_misuses, border_clusters) = audit_role_depth_and_border_density(&spec.root, &layout.root, style);
    for msg in &role_misuses {
        score -= 6;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "ROLE_DEPTH_MISUSE".to_owned(),
            message: msg.clone(),
        });
    }
    for msg in &border_clusters {
        score -= 4;
        issues.push(AestheticIssue {
            severity: LintSeverity::Warn,
            code: "BORDER_DENSITY_WARN".to_owned(),
            message: msg.clone(),
        });
    }

    // 11. Player-facing copy hygiene (tool/workspace screens may legitimately show technical text)
    if !metrics.is_dock_split_root {
        let mut copy = Vec::new();
        collect_player_copy(&spec.root, &mut copy);
        let mut jargon_hits = 0;
        let mut version_hit: Option<(&str, &str)> = None;
        for &(node_id, text) in &copy {
            if let Some(word) = find_debug_jargon(text) {
                jargon_hits += 1;
                if jargon_hits <= 3 {
                    issues.push(AestheticIssue {
                        severity: LintSeverity::Warn,
                        code: "DEBUG_TEXT_LEAK".to_owned(),
                        message: format!(
                            "玩家可见文案含工程/调试词 `{word}`（`{node_id}`：「{text}」），请改为世界观内文案。"
                        ),
                    });
                }
            }
            if version_hit.is_none() && has_version_string(text) {
                version_hit = Some((node_id, text));
            }
        }
        score -= (jargon_hits * 6).min(18);
        if let Some((node_id, text)) = version_hit {
            score -= 3;
            issues.push(AestheticIssue {
                severity: LintSeverity::Warn,
                code: "VERSION_TEXT".to_owned(),
                message: format!(
                    "玩家可见文案含版本号（`{node_id}`：「{text}」），版本信息应放进「关于」子页而非主界面。"
                ),
            });
        }
    }

    // 12. Reference provenance: with reference images, ornaments and skins must be traced from them
    if !style.reference_images.is_empty() {
        let mut artworks: Vec<(String, Option<&TraceProvenance>)> = Vec::new();
        collect_style_artworks(style, &mut artworks);
        collect_spec_artworks(&spec.root, &mut artworks);
        let untraced: Vec<&str> =
            artworks.iter().filter(|(_, p)| p.is_none()).map(|(n, _)| n.as_str()).collect();
        let incomplete: Vec<&str> = artworks
            .iter()
            .filter(|(_, p)| p.is_some_and(|p| !p.is_complete()))
            .map(|(n, _)| n.as_str())
            .collect();
        if !untraced.is_empty() {
            score -= (untraced.len() as i32 * 4).min(16);
            issues.push(AestheticIssue {
                severity: LintSeverity::Error,
                code: "UNTRACED_ORNAMENT".to_owned(),
                message: format!(
                    "风格声明了参考图，但 {} 处装饰/皮肤没有来源记录（手绘替身）：{}。请用矢量工坊从参考图描出并补全。",
                    untraced.len(),
                    untraced.iter().take(6).copied().collect::<Vec<_>>().join("、")
                ),
            });
        }
        if !incomplete.is_empty() {
            score -= (incomplete.len() as i32 * 6).min(18);
            issues.push(AestheticIssue {
                severity: LintSeverity::Error,
                code: "TRACE_INCOMPLETE".to_owned(),
                message: format!(
                    "{} 处描图仍被裁框截断、未补全：{}。请去背景、镜像、延伸或合并后再用。",
                    incomplete.len(),
                    incomplete.iter().take(6).copied().collect::<Vec<_>>().join("、")
                ),
            });
        }
        if untraced.is_empty() && incomplete.is_empty() && !artworks.is_empty() {
            issues.push(AestheticIssue {
                severity: LintSeverity::Pass,
                code: "TRACE_PROVENANCE_OK".to_owned(),
                message: format!("{} 处装饰/皮肤均来自参考图描图且已补全。", artworks.len()),
            });
        }
    }

    // Small aesthetic bonus for rich focal stage or out-of-bounds hero crown
    if metrics.has_hero_stage && score <= 98 {
        score = (score + 2).min(100);
    }

    AestheticLintReport {
        overall_score: score.clamp(0, 100) as u32,
        wcag_all_passed: contrast.all_passed,
        wcag_min_ratio: contrast.min_ratio,
        sibling_overlaps,
        primary_cta_count: metrics.primary_ctas,
        whitespace_ratio,
        subpanel_weight_attenuated,
        has_focal_point,
        font_scale_spread,
        border_density_ratio,
        visual_weight_spread,
        die_cut_total,
        die_cut_fallbacks,
        die_cut_telemetry: die_cut_telemetry.to_vec(),
        color_guardrails,
        render_audit: None,
        issues,
    }
}

/// Barren-expanse share above which the main modal reads as an empty form. Calibrated on the
/// archived cases: dense screens stay below `0.07`, visibly empty cream journals reach `0.2+`.
const BARREN_AREA_WARN: f32 = 0.12;
/// Barren-expanse share above which the main modal reads as a white wasteland.
const BARREN_AREA_SEVERE: f32 = 0.20;

/// Fold a pixel-level [`RenderAudit`] into a structural lint report.
///
/// - Rendered WCAG failures that the nominal check reported as passing ("hidden" failures: skins,
///   stamps or textures under the text) trigger the same `-22` hard gate as a nominal failure.
/// - Text drawn over other text loses `-12` per collision (at most `-24`).
/// - A main modal with large barren light expanses loses `-6` / `-12`.
pub fn apply_render_audit(report: &mut AestheticLintReport, audit: &RenderAudit) {
    let mut score = report.overall_score as i32;
    let failing: Vec<&RenderedTextCheck> = audit.failing_checks().collect();
    if !failing.is_empty() {
        let details = failing
            .iter()
            .take(5)
            .map(|c| {
                format!(
                    "`{}`「{}」{:.2}:1 < {:.1}:1（名义 {:.2}:1，实际底色 {}）",
                    c.node_id,
                    c.text,
                    c.rendered_ratio,
                    c.required_ratio,
                    c.nominal_ratio,
                    c.rendered_bg.to_hex()
                )
            })
            .collect::<Vec<_>>()
            .join("；");
        let hidden = audit.hidden_wcag_failures > 0;
        if hidden && report.wcag_all_passed {
            score -= 22;
            report.issues.retain(|i| i.code != "WCAG_OK");
        }
        report.wcag_all_passed = false;
        report.wcag_min_ratio = report.wcag_min_ratio.min(audit.rendered_wcag_min_ratio);
        report.issues.push(AestheticIssue {
            severity: if hidden { LintSeverity::Error } else { LintSeverity::Warn },
            code: "RENDER_WCAG_FAIL".to_owned(),
            message: format!(
                "按实际渲染像素测得 {} 处文字对比度不足（其中 {} 处名义检查漏判，皮肤/贴图/纹理压暗或提亮了字底）：{}",
                failing.len(),
                audit.hidden_wcag_failures,
                details
            ),
        });
    } else if audit.measured_texts > 0 {
        report.issues.push(AestheticIssue {
            severity: LintSeverity::Pass,
            code: "RENDER_WCAG_OK".to_owned(),
            message: format!(
                "实际渲染像素对比度全部达标（实测 {} 处文字，最低 {:.2}:1）。",
                audit.measured_texts, audit.rendered_wcag_min_ratio
            ),
        });
    }

    if !audit.text_collisions.is_empty() {
        score -= (audit.text_collisions.len() as i32 * 12).min(24);
        let pairs = audit
            .text_collisions
            .iter()
            .take(4)
            .map(|c| format!("「{}」×「{}」", c.first, c.second))
            .collect::<Vec<_>>()
            .join("；");
        report.issues.push(AestheticIssue {
            severity: LintSeverity::Error,
            code: "TEXT_COLLISION".to_owned(),
            message: format!(
                "检测到 {} 处文字互相压叠或贴死（控件高度装不下字号，或说明文字挤进下一行）：{pairs}",
                audit.text_collisions.len()
            ),
        });
    }

    if audit.barren_area_applicable {
        let pct = audit.barren_area_ratio * 100.0;
        if audit.barren_area_ratio > BARREN_AREA_WARN {
            score -= if audit.barren_area_ratio > BARREN_AREA_SEVERE { 12 } else { 6 };
            report.issues.push(AestheticIssue {
                severity: LintSeverity::Warn,
                code: "RENDER_BARREN_EXPANSE".to_owned(),
                message: format!(
                    "主面板 {pct:.0}% 面积是成片的空白浅色平涂（周边约 30px 内没有任何内容，> {:.0}%），读起来像空白表单；请用主视觉、分区卡片、材质纹理或收紧画布填满它。",
                    BARREN_AREA_WARN * 100.0
                ),
            });
        } else {
            report.issues.push(AestheticIssue {
                severity: LintSeverity::Pass,
                code: "RENDER_SURFACE_OK".to_owned(),
                message: format!("主面板空白浅色平涂仅占 {pct:.0}%，内容与层次充足。"),
            });
        }
    }

    report.overall_score = score.clamp(0, 100) as u32;
    report.render_audit = Some(audit.clone());
}

/// Structural lint plus the pixel-level audit carried by `outcome` (when present).
pub fn evaluate_rendered_aesthetics(
    spec: &UISpec,
    style: &StyleDNA,
    outcome: &RenderOutcome,
) -> AestheticLintReport {
    let mut report = evaluate_aesthetics_with_telemetry(
        spec,
        style,
        &outcome.layout,
        &outcome.contrast,
        &outcome.die_cut_telemetry,
    );
    if let Some(audit) = &outcome.render_audit {
        apply_render_audit(&mut report, audit);
    }
    report
}

fn collect_style_artworks<'a>(style: &'a StyleDNA, out: &mut Vec<(String, Option<&'a TraceProvenance>)>) {
    let kit = &style.asset_kit;
    let slots = [
        ("hero_crown", &kit.hero_crown),
        ("corner_tl", &kit.corner_tl),
        ("corner_tr", &kit.corner_tr),
        ("corner_bl", &kit.corner_bl),
        ("corner_br", &kit.corner_br),
        ("close_badge", &kit.close_badge),
        ("footer_crest", &kit.footer_crest),
    ];
    for (name, stamp) in slots {
        if let Some(s) = stamp.as_ref().filter(|s| s.is_configured()) {
            out.push((format!("asset_kit.{name}"), s.provenance.as_ref()));
        }
    }
    for (key, s) in &kit.icon_stamps {
        if s.is_configured() {
            out.push((format!("icon_stamps.{key}"), s.provenance.as_ref()));
        }
    }
}

fn collect_spec_artworks<'a>(node: &'a UINode, out: &mut Vec<(String, Option<&'a TraceProvenance>)>) {
    let mut push_skin = |id: &str, skin: &'a Option<NodeSkin>| {
        if let Some(sk) = skin {
            if sk.has_custom_skin() {
                out.push((format!("{id}.skin"), sk.provenance.as_ref()));
            }
            for (i, o) in sk.ornaments.iter().enumerate() {
                out.push((format!("{id}.ornaments[{i}]"), o.provenance.as_ref()));
            }
        }
    };
    match node {
        UINode::Panel { id, skin, children, .. } | UINode::Row { id, skin, children, .. } => {
            push_skin(id, skin);
            children.iter().for_each(|c| collect_spec_artworks(c, out));
        }
        UINode::Button { id, skin, .. } | UINode::IconSlot { id, skin, .. } => push_skin(id, skin),
        UINode::Column { children, .. } | UINode::Stack { children, .. } | UINode::Grid { children, .. } => {
            children.iter().for_each(|c| collect_spec_artworks(c, out));
        }
        UINode::AnchorOverlay { items, .. } => items.iter().for_each(|it| collect_spec_artworks(&it.node, out)),
        UINode::DockSplit { panes, .. } => panes.iter().for_each(|p| collect_spec_artworks(&p.node, out)),
        _ => {}
    }
}

/// `(node_id, text)` for every player-facing string in the tree.
fn collect_player_copy<'a>(node: &'a UINode, out: &mut Vec<(&'a str, &'a str)>) {
    let mut push = |id: &'a str, text: Option<&'a String>| {
        if let Some(t) = text {
            out.push((id, t.as_str()));
        }
    };
    match node {
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. } => {
            children.iter().for_each(|c| collect_player_copy(c, out));
        }
        UINode::Panel { id, title, children, .. } => {
            push(id, title.as_ref());
            children.iter().for_each(|c| collect_player_copy(c, out));
        }
        UINode::AnchorOverlay { items, .. } => {
            items.iter().for_each(|it| collect_player_copy(&it.node, out));
        }
        UINode::DockSplit { panes, .. } => {
            panes.iter().for_each(|p| collect_player_copy(&p.node, out));
        }
        UINode::Button { id, label, .. } => push(id, Some(label)),
        UINode::Label { id, text, .. } | UINode::Badge { id, text, .. } => push(id, Some(text)),
        UINode::ProgressBar { id, label, .. } => push(id, label.as_ref()),
        UINode::IconSlot { id, badge, label, .. } => {
            push(id, badge.as_ref());
            push(id, label.as_ref());
        }
        UINode::TabBar { id, tabs, .. } => tabs.iter().for_each(|t| push(id, Some(t))),
        UINode::Divider { id, title, .. } => push(id, title.as_ref()),
        UINode::ToggleSwitch { id, label, description, .. } => {
            push(id, Some(label));
            push(id, description.as_ref());
        }
        UINode::Slider { id, label, value_text, .. } => {
            push(id, Some(label));
            push(id, value_text.as_ref());
        }
        UINode::ListItem { id, title, subtitle, badge_text, action_label, .. } => {
            push(id, Some(title));
            push(id, subtitle.as_ref());
            push(id, badge_text.as_ref());
            push(id, action_label.as_ref());
        }
        UINode::HeroStage { id, title, subtitle, level_badge, power_text, .. } => {
            push(id, Some(title));
            push(id, subtitle.as_ref());
            push(id, level_badge.as_ref());
            push(id, power_text.as_ref());
        }
        UINode::RichText { id, spans, .. } => spans.iter().for_each(|s| push(id, Some(&s.text))),
        UINode::TimelineTrack { .. }
        | UINode::MiniRadar { .. }
        | UINode::HeroStat { .. }
        | UINode::EqCurve { .. } => {}
    }
}

/// Engineering / AI-tooling words that never belong in diegetic game copy.
const DEBUG_JARGON: &[&str] = &[
    "api", "json", "debug", "todo", "fixme", "lorem", "ipsum", "placeholder", "null",
    "undefined", "nan", "deepseek", "openai", "chatgpt", "gpt", "llm",
];

fn find_debug_jargon(text: &str) -> Option<&'static str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .find_map(|w| {
            DEBUG_JARGON
                .iter()
                .copied()
                .find(|&j| w == j || (j == "gpt" && w.starts_with("gpt")))
        })
}

/// `v1.2`, `V2.7.0`: a `v` that starts a word, digits, a dot, digits.
fn has_version_string(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().any(|(i, &c)| {
        if !matches!(c, 'v' | 'V') || (i > 0 && chars[i - 1].is_ascii_alphanumeric()) {
            return false;
        }
        let rest = &chars[i + 1..];
        let major = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        major > 0
            && rest.get(major) == Some(&'.')
            && rest.get(major + 1).is_some_and(char::is_ascii_digit)
    })
}

#[derive(Debug, Clone)]
struct BorderSegment {
    node_id: String,
    pos: f32,
    span_start: f32,
    span_end: f32,
}

fn collect_role_and_surface_borders(
    node: &UINode,
    lnode: &LayoutNode,
    style: &StyleDNA,
    role_misuses: &mut Vec<String>,
    horiz_segs: &mut Vec<BorderSegment>,
    vert_segs: &mut Vec<BorderSegment>,
) {
    let r = lnode.rect;
    let push_rect_edges = |nid: &str,
                           rect: Rect,
                           hs: &mut Vec<BorderSegment>,
                           vs: &mut Vec<BorderSegment>| {
        if rect.width >= 24.0 && rect.height >= 24.0 {
            hs.push(BorderSegment {
                node_id: nid.to_owned(),
                pos: rect.y,
                span_start: rect.x,
                span_end: rect.x + rect.width,
            });
            hs.push(BorderSegment {
                node_id: nid.to_owned(),
                pos: rect.y + rect.height,
                span_start: rect.x,
                span_end: rect.x + rect.width,
            });
            vs.push(BorderSegment {
                node_id: nid.to_owned(),
                pos: rect.x,
                span_start: rect.y,
                span_end: rect.y + rect.height,
            });
            vs.push(BorderSegment {
                node_id: nid.to_owned(),
                pos: rect.x + rect.width,
                span_start: rect.y,
                span_end: rect.y + rect.height,
            });
        }
    };

    match node {
        UINode::Panel {
            id,
            panel_style,
            skin,
            children,
            ..
        } => {
            let role = skin.as_ref().and_then(|s| s.surface_role);
            let edge = skin.as_ref().and_then(|s| s.surface_edge.as_ref());
            let effective_role = role.or(match panel_style {
                PanelStyle::Recessed => Some(SurfaceRole::RecessedWell),
                PanelStyle::Elevated | PanelStyle::SectionCard => Some(SurfaceRole::StaticContainer),
                _ => None,
            });
            if let (Some(er), Some(ed)) = (effective_role, edge) {
                let mode = ed
                    .render_mode
                    .unwrap_or_else(|| style.effective_extrusion_mode());
                if matches!(
                    er,
                    SurfaceRole::StaticContainer | SurfaceRole::FlatBadge | SurfaceRole::RecessedWell
                ) && ed.thick_edge_px > 0.5
                    && !matches!(mode, ExtrusionRenderMode::RecessedWell)
                {
                    role_misuses.push(format!(
                        "节点 `{id}` 角色为 {er:?}，不应配置 thick_edge_px={:.1}px 底部厚壁（仅主/次按钮与装饰木牌应具厚壁）。",
                        ed.thick_edge_px
                    ));
                }
                if matches!(er, SurfaceRole::RecessedWell)
                    && ed.contact_ao_px > 0.5
                    && ed.contact_ao_opacity > 0.05
                    && !matches!(mode, ExtrusionRenderMode::RecessedWell)
                {
                    role_misuses.push(format!(
                        "凹槽节点 `{id}` (RecessedWell) 不应启用外投影 contact_ao（应改用内阴影下陷）。"
                    ));
                }
            }

            // Record ONLY high-contrast bordered UI surfaces (exclude Frameless image/icon/decoration
            // stamps and exclude low-contrast RecessedWell slots).
            let is_high_contrast_surface = match role {
                Some(
                    SurfaceRole::StaticContainer
                    | SurfaceRole::FloatingPlaque
                    | SurfaceRole::SecondaryButton
                    | SurfaceRole::PrimaryCta,
                ) => true,
                Some(SurfaceRole::RecessedWell | SurfaceRole::FlatBadge | SurfaceRole::InteractiveEntry) => {
                    false
                }
                None => matches!(panel_style, PanelStyle::Elevated | PanelStyle::SectionCard),
            };
            if is_high_contrast_surface {
                push_rect_edges(id, r, horiz_segs, vert_segs);
            }

            for (ch, cl) in children.iter().zip(lnode.children.iter()) {
                collect_role_and_surface_borders(
                    ch,
                    cl,
                    style,
                    role_misuses,
                    horiz_segs,
                    vert_segs,
                );
            }
        }
        UINode::Button {
            id,
            surface_edge,
            ..
        } => {
            if let Some(ed) = surface_edge
                && r.height < style.hierarchy.depth_roles.min_bevel_height_px
                && ed.thick_edge_px > 0.5
            {
                role_misuses.push(format!(
                    "按钮 `{id}` 高度 {:.0}px < {:.0}px，应使用平面色面而非底部厚壁（thick_edge_px={:.1}px）。",
                    r.height, style.hierarchy.depth_roles.min_bevel_height_px, ed.thick_edge_px
                ));
            }
            push_rect_edges(id, r, horiz_segs, vert_segs);
        }
        UINode::Badge { id, .. } => {
            // Badges are compact read-only pills (excluded from heavy border clusters).
            let _ = id;
        }
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. } => {
            for (ch, cl) in children.iter().zip(lnode.children.iter()) {
                collect_role_and_surface_borders(
                    ch,
                    cl,
                    style,
                    role_misuses,
                    horiz_segs,
                    vert_segs,
                );
            }
        }
        UINode::AnchorOverlay { items, .. } => {
            for (it, cl) in items.iter().zip(lnode.children.iter()) {
                collect_role_and_surface_borders(
                    &it.node,
                    cl,
                    style,
                    role_misuses,
                    horiz_segs,
                    vert_segs,
                );
            }
        }
        UINode::DockSplit { panes, .. } => {
            for (pane, cl) in panes.iter().zip(lnode.children.iter()) {
                collect_role_and_surface_borders(
                    &pane.node,
                    cl,
                    style,
                    role_misuses,
                    horiz_segs,
                    vert_segs,
                );
            }
        }
        _ => {}
    }
}

fn find_dense_parallel_clusters(
    segs: &[BorderSegment],
    axis_label: &str,
    out: &mut Vec<String>,
) {
    const WINDOW_PX: f32 = 16.0;
    const MIN_OVERLAP_PX: f32 = 24.0;
    let mut sorted: Vec<&BorderSegment> = segs.iter().collect();
    sorted.sort_by(|a, b| a.pos.total_cmp(&b.pos));

    let mut reported_buckets: Vec<i32> = Vec::new();
    for i in 0..sorted.len() {
        let base = sorted[i];
        let mut cluster_nodes: Vec<&str> = vec![base.node_id.as_str()];
        let mut max_pos = base.pos;
        for cand in sorted.iter().skip(i + 1) {
            if cand.pos - base.pos > WINDOW_PX {
                break;
            }
            let ov = (base.span_end.min(cand.span_end) - base.span_start.max(cand.span_start)).max(0.0);
            if ov >= MIN_OVERLAP_PX && !cluster_nodes.contains(&cand.node_id.as_str()) {
                cluster_nodes.push(cand.node_id.as_str());
                max_pos = max_pos.max(cand.pos);
            }
        }
        if cluster_nodes.len() > 2 {
            let bucket = (base.pos / WINDOW_PX).round() as i32;
            if !reported_buckets.contains(&bucket) {
                reported_buckets.push(bucket);
                out.push(format!(
                    "边框过密告警（{axis_label} {:.0}–{:.0}px 区间内检测到 {} 条持续近似平行的高反差表面轮廓 > 2，涉及节点: {}）。",
                    base.pos,
                    max_pos,
                    cluster_nodes.len(),
                    cluster_nodes.join(", ")
                ));
            }
        }
    }
}

fn audit_role_depth_and_border_density(
    root_node: &UINode,
    root_layout: &LayoutNode,
    style: &StyleDNA,
) -> (Vec<String>, Vec<String>) {
    let mut role_misuses = Vec::new();
    let mut horiz = Vec::new();
    let mut vert = Vec::new();
    collect_role_and_surface_borders(
        root_node,
        root_layout,
        style,
        &mut role_misuses,
        &mut horiz,
        &mut vert,
    );
    let mut border_clusters = Vec::new();
    if style.uses_color_policy_v2() {
        find_dense_parallel_clusters(&horiz, "水平 y=", &mut border_clusters);
        find_dense_parallel_clusters(&vert, "垂直 x=", &mut border_clusters);
    }
    (role_misuses, border_clusters)
}

/// Single evaluated candidate result returned by `render_candidate_comparison_sheet`.
#[derive(Debug, Clone)]
pub struct EvaluatedCandidate {
    pub candidate: LayoutCandidate,
    pub outcome: RenderOutcome,
    pub lint: AestheticLintReport,
}

/// Output of compiling and visually comparing 3 distinct layout candidates for a `UIBrief`.
#[derive(Debug, Clone)]
pub struct CandidateComparisonOutcome {
    pub sheet: RgbaImage,
    pub recommended_index: usize,
    pub candidates: Vec<EvaluatedCandidate>,
}

/// Compile all 3 layout candidates for `brief` under `style`, lint each deterministically,
/// select the top-ranked candidate, and render a studio 3-up side-by-side comparison board.
pub fn render_candidate_comparison_sheet(
    brief: &UIBrief,
    style: &StyleDNA,
) -> Result<CandidateComparisonOutcome> {
    let plans = compose_candidates(brief, style);
    let mut evaluated = Vec::with_capacity(plans.len());
    for plan in plans {
        let outcome = compile_ui(&plan.spec, style)?;
        let lint = evaluate_rendered_aesthetics(&plan.spec, style, &outcome);
        evaluated.push(EvaluatedCandidate {
            candidate: plan,
            outcome,
            lint,
        });
    }

    // Pick highest overall_score (tie-break: HeroStage preference, then earliest index)
    let mut best_idx = 0usize;
    let mut best_key = (0u32, false, 0usize);
    for (idx, ev) in evaluated.iter().enumerate() {
        let key = (
            ev.lint.overall_score,
            ev.lint.has_focal_point,
            usize::MAX - idx,
        );
        if key > best_key {
            best_key = key;
            best_idx = idx;
        }
    }

    // Compose crisp 3-up comparison studio sheet (1740 x 620)
    let sheet_w = 1740_u32;
    let sheet_h = 620_u32;
    let mut canvas = LayerBuffer::new(sheet_w, sheet_h)?;
    canvas.fill(Color::rgb(18, 21, 28));
    let fonts = FontEngine::from_typography(&style.typography, &style.name);

    // Header bar
    fill_rect_box(
        &mut canvas,
        Rect::new(24.0, 16.0, sheet_w as f32 - 48.0, 50.0),
        Color::rgb(26, 31, 42),
        style.palette.accent_primary.with_alpha(180),
    );
    draw_board_text(
        &mut canvas,
        &fonts,
        &format!(
            "UI DESIGN DIRECTOR · 3-CANDIDATE LAYOUT COMPARISON  |  {}  ·  STYLE: {}",
            brief.title,
            style.name.to_uppercase()
        ),
        Rect::new(40.0, 22.0, sheet_w as f32 - 80.0, 38.0),
        17.5,
        Color::rgb(246, 248, 255),
        TextAlign::Left,
    );

    let card_w = 548_u32;
    let card_h = 524_u32;
    let gap = 24_u32;
    let start_x = 24_u32;
    let start_y = 80_u32;

    for (i, ev) in evaluated.iter().enumerate() {
        let cx = start_x + i as u32 * (card_w + gap);
        let is_best = i == best_idx;
        let border_col = if is_best {
            Color::rgb(64, 206, 134)
        } else {
            Color::rgb(68, 76, 94)
        };
        fill_rect_box(
            &mut canvas,
            Rect::new(cx as f32, start_y as f32, card_w as f32, card_h as f32),
            Color::rgb(24, 28, 38),
            border_col,
        );

        // Card top title + score badge
        let hdr = format!(
            "方案 {} · {}",
            i + 1,
            ev.candidate.strategy_name_zh
        );
        draw_board_text(
            &mut canvas,
            &fonts,
            &hdr,
            Rect::new(cx as f32 + 14.0, start_y as f32 + 10.0, 340.0, 26.0),
            15.0,
            Color::rgb(244, 246, 252),
            TextAlign::Left,
        );
        let badge_txt = if is_best {
            format!("★ 推荐  {}/100", ev.lint.overall_score)
        } else {
            format!("评分 {}/100", ev.lint.overall_score)
        };
        let badge_bg = if is_best {
            Color::rgb(38, 148, 94)
        } else {
            Color::rgb(58, 66, 86)
        };
        fill_rect_box(
            &mut canvas,
            Rect::new((cx + card_w - 152) as f32, start_y as f32 + 10.0, 138.0, 26.0),
            badge_bg,
            Color::rgba(255, 255, 255, 90),
        );
        draw_board_text(
            &mut canvas,
            &fonts,
            &badge_txt,
            Rect::new((cx + card_w - 150) as f32, start_y as f32 + 11.0, 134.0, 24.0),
            12.5,
            Color::WHITE,
            TextAlign::Center,
        );

        // Downsampled preview thumbnail
        let thumb_w = card_w - 24;
        let thumb_h = 376_u32;
        blit_scaled_fit(
            &mut canvas,
            &ev.outcome.composite,
            cx + 12,
            start_y + 46,
            thumb_w,
            thumb_h,
        );

        // Quantitative lint metrics footer
        let metrics_line = format!(
            "WCAG {:.2}:1  |  重叠 {}  |  主CTA {}  |  留白 {:.0}%  |  层级降权: {}",
            ev.lint.wcag_min_ratio,
            ev.lint.sibling_overlaps,
            ev.lint.primary_cta_count,
            ev.lint.whitespace_ratio * 100.0,
            if ev.lint.subpanel_weight_attenuated {
                "PASS"
            } else {
                "WARN"
            }
        );
        draw_board_text(
            &mut canvas,
            &fonts,
            &metrics_line,
            Rect::new(cx as f32 + 14.0, (start_y + 434) as f32, (card_w - 28) as f32, 24.0),
            12.0,
            Color::rgb(174, 212, 198),
            TextAlign::Left,
        );
        draw_board_text(
            &mut canvas,
            &fonts,
            &ev.candidate.rationale,
            Rect::new(cx as f32 + 14.0, (start_y + 462) as f32, (card_w - 28) as f32, 48.0),
            11.5,
            Color::rgb(186, 196, 214),
            TextAlign::Left,
        );
    }

    Ok(CandidateComparisonOutcome {
        sheet: canvas.to_rgba_image(),
        recommended_index: best_idx,
        candidates: evaluated,
    })
}

/// Summary entry for one archetype inside the 5-Screen Acceptance Benchmark.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkScreenEntry {
    pub archetype: ScreenArchetype,
    pub display_name: String,
    pub strategy_id: String,
    pub lint: AestheticLintReport,
    pub manifest: ExportManifest,
}

/// Complete output of the 5-Screen Acceptance Benchmark (`Guild`, `Inventory`, `Character`, `QuestLog`, `Settings`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiveScreenBenchmarkOutcome {
    pub style_name: String,
    pub showcase_board_png: PathBuf,
    pub summary_json: PathBuf,
    pub average_score: f32,
    pub all_wcag_passed: bool,
    pub total_overlaps: usize,
    pub screens: Vec<BenchmarkScreenEntry>,
}

/// Compile, lint, and export ALL 5 canonical game UI screens under `style` into `out_dir`,
/// plus a unified 5-Screen Showcase Board PNG (`five_screen_benchmark.png`).
pub fn render_five_screen_benchmark(
    style: &StyleDNA,
    out_dir: &Path,
) -> Result<FiveScreenBenchmarkOutcome> {
    std::fs::create_dir_all(out_dir)?;
    let mut entries = Vec::with_capacity(ScreenArchetype::ALL.len());
    let mut rendered_images: Vec<(ScreenArchetype, String, u32, RgbaImage)> = Vec::new();

    for arch in ScreenArchetype::ALL {
        let brief = canonical_brief(arch);
        let plans = compose_candidates(&brief, style);
        // Use primary tailored layout (variant 0) for each canonical archetype
        let chosen = plans
            .into_iter()
            .next()
            .ok_or_else(|| crate::error::UiComposerError::InvalidStyle {
                field: "director",
                reason: "expected at least one layout candidate".to_owned(),
            })?;
        let outcome = compile_ui(&chosen.spec, style)?;
        let lint = evaluate_rendered_aesthetics(&chosen.spec, style, &outcome);

        let sub_dir = out_dir.join(arch.slug());
        let stem = format!("{}_{}", style.name, arch.slug());
        let manifest = export_layered_output(&outcome, &sub_dir, &stem)?;

        let lint_path = sub_dir.join(format!("{stem}_lint.json"));
        std::fs::write(&lint_path, serde_json::to_string_pretty(&lint)?)?;

        rendered_images.push((
            arch,
            chosen.strategy_name_zh.to_owned(),
            lint.overall_score,
            outcome.composite,
        ));

        entries.push(BenchmarkScreenEntry {
            archetype: arch,
            display_name: arch.display_name_zh().to_owned(),
            strategy_id: chosen.strategy_id.to_owned(),
            lint,
            manifest,
        });
    }

    // Render 5-Screen Showcase Contact Board (3 top + 2 centered bottom, 1740 x 980)
    let board_w = 1740_u32;
    let board_h = 980_u32;
    let mut canvas = LayerBuffer::new(board_w, board_h)?;
    canvas.fill(Color::rgb(17, 20, 27));
    let fonts = FontEngine::from_typography(&style.typography, &style.name);

    let avg_score: f32 =
        entries.iter().map(|e| e.lint.overall_score as f32).sum::<f32>() / entries.len().max(1) as f32;
    let all_wcag = entries.iter().all(|e| e.lint.wcag_all_passed);
    let total_overlaps: usize = entries.iter().map(|e| e.lint.sibling_overlaps).sum();

    fill_rect_box(
        &mut canvas,
        Rect::new(24.0, 16.0, board_w as f32 - 48.0, 52.0),
        Color::rgb(26, 32, 44),
        style.palette.accent_primary.with_alpha(190),
    );
    draw_board_text(
        &mut canvas,
        &fonts,
        &format!(
            "5-SCREEN GAME UI BENCHMARK  ·  STYLE: {}  |  AVG SCORE: {:.1}/100  |  WCAG: {}  |  OVERLAPS: {}",
            style.name.to_uppercase(),
            avg_score,
            if all_wcag { "ALL PASS" } else { "WARN" },
            total_overlaps
        ),
        Rect::new(42.0, 22.0, board_w as f32 - 84.0, 40.0),
        17.5,
        Color::rgb(246, 249, 255),
        TextAlign::Left,
    );

    let card_w = 548_u32;
    let card_h = 428_u32;
    let gap_x = 24_u32;
    let gap_y = 20_u32;

    for (idx, (arch, strat_zh, score, img)) in rendered_images.iter().enumerate() {
        let (cx, cy) = if idx < 3 {
            (24 + idx as u32 * (card_w + gap_x), 84)
        } else {
            let bottom_start = (board_w - (card_w * 2 + gap_x)) / 2;
            (bottom_start + (idx as u32 - 3) * (card_w + gap_x), 84 + card_h + gap_y)
        };
        fill_rect_box(
            &mut canvas,
            Rect::new(cx as f32, cy as f32, card_w as f32, card_h as f32),
            Color::rgb(24, 29, 39),
            style.palette.frame_inner.with_alpha(170),
        );
        draw_board_text(
            &mut canvas,
            &fonts,
            &format!("0{} · {}  ({})", idx + 1, arch.display_name_zh(), strat_zh),
            Rect::new(cx as f32 + 14.0, cy as f32 + 8.0, 410.0, 24.0),
            14.5,
            Color::rgb(244, 248, 255),
            TextAlign::Left,
        );
        fill_rect_box(
            &mut canvas,
            Rect::new((cx + card_w - 108) as f32, cy as f32 + 8.0, 96.0, 24.0),
            Color::rgb(38, 144, 92),
            Color::rgba(255, 255, 255, 80),
        );
        draw_board_text(
            &mut canvas,
            &fonts,
            &format!("{score}/100"),
            Rect::new((cx + card_w - 106) as f32, cy as f32 + 9.0, 92.0, 22.0),
            12.5,
            Color::WHITE,
            TextAlign::Center,
        );
        blit_scaled_fit(&mut canvas, img, cx + 10, cy + 38, card_w - 20, card_h - 48);
    }

    let showcase_board_png = out_dir.join(format!("{}_five_screen_benchmark.png", style.name));
    canvas.to_rgba_image().save(&showcase_board_png)?;

    let summary_json = out_dir.join(format!("{}_benchmark_summary.json", style.name));
    let summary = FiveScreenBenchmarkOutcome {
        style_name: style.name.clone(),
        showcase_board_png,
        summary_json: summary_json.clone(),
        average_score: avg_score,
        all_wcag_passed: all_wcag,
        total_overlaps,
        screens: entries,
    };
    std::fs::write(&summary_json, serde_json::to_string_pretty(&summary)?)?;
    Ok(summary)
}

fn fill_rect_box(dst: &mut LayerBuffer, rect: Rect, fill: Color, border: Color) {
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(dst.height as i32) as u32;
    let f = fill.to_rgba_f32();
    let b = border.to_rgba_f32();
    for y in y0..y1 {
        let on_y = y <= y0 + 1 || y + 2 >= y1;
        for x in x0..x1 {
            let on_x = x <= x0 + 1 || x + 2 >= x1;
            dst.blend_over_px(x, y, if on_x || on_y { b } else { f });
        }
    }
}

fn draw_board_text(
    dst: &mut LayerBuffer,
    fonts: &FontEngine,
    text: &str,
    rect: Rect,
    size: f32,
    color: Color,
    align: TextAlign,
) {
    fonts.draw_line_into(
        &mut dst.pixels,
        dst.width,
        dst.height,
        text,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        TextDrawParams {
            size,
            color,
            align,
            shadow_offset: [1.0, 1.0],
            shadow_color: Color::rgba(0, 0, 0, 175),
            outline_width: 0.0,
            outline_color: Color::TRANSPARENT,
        },
    );
}

fn blit_scaled_fit(
    dst: &mut LayerBuffer,
    src: &RgbaImage,
    bx: u32,
    by: u32,
    bw: u32,
    bh: u32,
) {
    let (sw, sh) = src.dimensions();
    if sw == 0 || sh == 0 || bw == 0 || bh == 0 {
        return;
    }
    let aspect = sw as f32 / sh as f32;
    let box_aspect = bw as f32 / bh as f32;
    let (dw, dh) = if box_aspect > aspect {
        ((bh as f32 * aspect).round() as u32, bh)
    } else {
        (bw, (bw as f32 / aspect).round() as u32)
    };
    let ox = bx + (bw.saturating_sub(dw)) / 2;
    let oy = by + (bh.saturating_sub(dh)) / 2;

    for y in 0..dh {
        let dy = oy + y;
        if dy >= dst.height {
            continue;
        }
        let sy = ((y as f32 + 0.5) / dh.max(1) as f32) * (sh.saturating_sub(1)) as f32;
        let iy0 = (sy.floor() as u32).min(sh - 1);
        let iy1 = (iy0 + 1).min(sh - 1);
        let fy = sy - iy0 as f32;
        let d_row = (dy * dst.width) as usize;
        for x in 0..dw {
            let dx = ox + x;
            if dx >= dst.width {
                continue;
            }
            let sx = ((x as f32 + 0.5) / dw.max(1) as f32) * (sw.saturating_sub(1)) as f32;
            let ix0 = (sx.floor() as u32).min(sw - 1);
            let ix1 = (ix0 + 1).min(sw - 1);
            let fx = sx - ix0 as f32;

            let Rgba(p00) = *src.get_pixel(ix0, iy0);
            let Rgba(p10) = *src.get_pixel(ix1, iy0);
            let Rgba(p01) = *src.get_pixel(ix0, iy1);
            let Rgba(p11) = *src.get_pixel(ix1, iy1);
            let mut s = [0.0_f32; 4];
            for c in 0..4 {
                let top = f32::from(p00[c]) * (1.0 - fx) + f32::from(p10[c]) * fx;
                let bot = f32::from(p01[c]) * (1.0 - fx) + f32::from(p11[c]) * fx;
                s[c] = (top * (1.0 - fy) + bot * fy) / 255.0;
            }
            let di = d_row + dx as usize;
            dst.pixels[di] = blend_over(s, dst.pixels[di]);
        }
    }
}
