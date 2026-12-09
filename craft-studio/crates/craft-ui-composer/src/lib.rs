//! `craft-ui-composer`: AI-Agent-First Game UI StyleDNA + Auto-Layout + Pseudo-3D
//! Heightfield Lighting Baker + 9-Slice Stress Verifier & PhotoCraft Layered PSD Recipe Compiler.
//!
//! Designed so AI Agents never hand-calculate pixel coordinates or output flat programmer-art UI:
//! 1. Author declarative `StyleDNA` JSON (or start from built-in commercial presets).
//! 2. Author declarative semantic `UISpec` trees (`Panel`, `Button`, `ProgressBar`, `IconSlot`,
//!    `TabBar`, `Badge`, `Divider`, `Label`, `Column`, `Row`, `Stack`, `Grid`).
//! 3. Compile via [`compile_ui`] to get deterministic Auto-Layout, WCAG contrast reports,
//!    7 artist-editable RGBA layers (`01_drop_shadow` .. `07_typography`), PhotoCraft PSD recipes,
//!    and exact Unity/Godot/Unreal 9-slice metadata.
//! 4. Visually inspect via [`render_component_stress_sheet`] and [`render_dialog_showcase`].

/// Re-export of the RGBA raster type used across the public API.
pub use image::RgbaImage as RgbaImageBuf;

pub mod asset_kit;
pub mod baker;
pub mod color;
pub mod color_intel;
pub mod craft_primitives;
pub mod crowns_widgets;
pub mod director;
pub mod error;
pub mod layout;
pub mod linter;
pub mod nineslice;
pub mod node_skin;
pub mod presets;
pub mod render_audit;
pub mod sdf;
pub mod spec;
pub mod style_dna;
pub mod surface;
pub mod svg_skin;
pub mod svg_trace;
pub mod text;
pub mod verify;

pub use asset_kit::{
    AssetAnchor, AssetKit, ProvenanceKind, SpriteStampSpec, TraceProvenance,
    composite_stamp_into_layer,
};
pub use baker::{
    FastUiPreview, LayerBuffer, PhotoCraftLayerEntry, PhotoCraftLayerRecipe, RenderOutcome,
    RenderedLayers, TextMark, bake_button_standalone, bake_panel_standalone, compile_ui, compile_ui_fast,
    compile_ui_scaled,
};
pub use color::{Color, contrast_ratio};
pub use color_intel::{
    APCA_VERSION, ChromaEnergy, ChromaticBezelSpec, ColorGuardrailReport, ColorIntentSpec,
    ControlStyleKind, ExtractedRoleColor, FunctionalEnergyBudget, FunctionalRole, GamutMapResult,
    GlyphLegibilityReport, HarmonyPreference, LuminanceKey, MaterialShadowProfile, Oklab, Oklch,
    PaletteSynthesisReport, PixelRect, ReferenceExtractionReport, ResolvedControlStyle,
    SemanticColorRole, SemanticRegionSpec, ShadingTrace, SynthesizedPaletteCandidate, apca_lc,
    chromatic_stroke_for_white_text, derive_chromatic_outline, detect_inner_screen_rect,
    evaluate_color_guardrails, extract_palette_from_image, extract_palette_from_path,
    gamut_map_srgb, inspect_glyph_legibility_from_paths, inspect_glyph_legibility_pixels,
    luma_srgb, oklab_delta_e, relative_luminance_y, resolve_button_style_v2,
    resolve_button_style_v2_scaled, resolve_control_style_v2, resolve_functional_energy,
    resolve_progress_fill_v2, rgb_to_oklch, shade_oklch, srgb_to_oklab,
    synthesize_palettes_from_intent, theme_chromatic_dark_ink,
};
pub use craft_primitives::{
    ContourPolicy, DEFAULT_DIECUT_CACHE_MAX_ENTRIES, DepthRolePolicy, DieCutCache,
    DieCutConstraints, DieCutTelemetry, EndAnchorSpec, ExtrusionRenderMode, InnerCreaseMode,
    InteractionModifiers, ResolvedContour, SandwichDockSkin, StretchRailSpec, SurfaceEdgeSpec,
    SurfaceRole, WidgetInteractionState, chaikin_closed, circle_svg_path, clear_global_diecut_cache, diecut_cache_stats, edt_1d_into, edt_2d, edt_sq_2d,
    local_points_to_svg_path, rdp_closed, render_craft_contour_surface,
    render_craft_contour_surface_scaled, render_interaction_state_veil,
    render_interaction_state_veil_scaled, render_sandwich_dock_back, render_sandwich_dock_front,
    rgba_to_alpha_mask, rounded_rect_svg_path, solve_constrained_die_cut_with_cache,
    solve_constrained_die_cut_with_cache_scaled, solve_contour_policy,
    solve_contour_policy_scaled, solve_contour_policy_with_cache,
    solve_contour_policy_with_cache_scaled, trace_outer_contour,
};
pub use director::{
    ActionBrief, ActionEmphasis, HeroBrief, ItemBrief, LayoutCandidate, QuestBrief,
    ScreenArchetype, SettingBrief, SettingControl, StatBrief, UIBrief, canonical_brief,
    compose_candidates, compose_screen,
};
pub use error::{ComposerError, Result, UiComposerError};
pub use layout::{
    ContrastCheck, ContrastReport, LayoutNode, LayoutTree, Rect, evaluate_contrast, solve_layout,
};
pub use linter::{
    AestheticIssue, AestheticLintReport, BenchmarkScreenEntry, CandidateComparisonOutcome,
    EvaluatedCandidate, FiveScreenBenchmarkOutcome, LintSeverity, apply_render_audit,
    evaluate_aesthetics, evaluate_aesthetics_with_telemetry, evaluate_rendered_aesthetics,
    render_candidate_comparison_sheet, render_five_screen_benchmark,
};
pub use render_audit::{RenderAudit, RenderedTextCheck};
pub use nineslice::{
    GodotPatchMargin, NineSliceBorder, NineSliceMetadata, compute_nine_slice_border,
    compute_nine_slice_metadata, compute_nine_slice_metadata_scaled, render_nine_slice,
};
pub use node_skin::{
    ImageFitMode, ImageSkinSpec, NodeSkin, composite_node_caps_only,
    composite_node_image_skin_scaled, composite_node_ornaments, composite_node_skin_caps,
    composite_node_svg_skin, composite_node_svg_skin_scaled,
};
pub use presets::{
    builtin_styles, chibi_cartoon_pop, dark_fantasy_gold, list_presets, sample_dialog_spec,
    scifi_mecha_neon, style_by_name, stylized_glass_rpg, vintage_emerald_rpg, wuxia_ink,
    xianxia_chibi, xianxia_chibi_dialog_spec,
};
pub use spec::{
    Align, AnchorItem, AnchorPoint, BubbleTail, ButtonVariant, DockPane, Edges, InteractionState,
    ItemRarity, Justify, LabelRole, LayoutProps, PanelStyle, ProgressStyle, SizeSpec, SlotEmblem,
    SlotFrameStyle, SplitDirection, TextAlign, TextSpan, TrackClip, TrackClipStyle, UINode, UISpec,
};
pub use style_dna::{
    BevelProfile, CornerStyle, GeometryGrammar, HeroCrownStyle, LightingRecipe, OrnamentKind,
    PaletteTokens, StrokeGrammar, StyleDNA, SurfaceKind, SurfaceMaterial, TypographyStyle,
    VisualBudget, VisualHierarchyRules,
};
pub use svg_skin::{
    DEFAULT_SVG_CACHE_MAX_BYTES, MAX_SVG_TEMPLATE_BYTES, SvgIssueSeverity, SvgLayerEntry,
    SvgRasterCache, SvgSplitManifest, SvgValidationIssue, SvgValidationReport,
    audit_svg_functional_semantics, eval_svg_template, fnv1a_64, palette_svg_tokens,
    parse_svg_natural_size, parse_svg_viewbox, render_svg_to_rgba, shared_fontdb,
    split_svg_layers, svg_raster_cache_stats, validate_svg_safe_subset,
    validate_svg_with_geometry_gate,
};
pub use svg_trace::{
    MAX_TRACED_SVG_ASSET_BYTES, SvgFidelityReport, SvgFidelityVerdict, SvgPurifyOptions,
    SvgPurifyReport, SvgTraceMode, TraceHttpResponse, UnlimitedSvgHealth,
    WorkshopEvaluationOutcome, WorkshopPreviewTiles, WorkshopRgbaFrame,
    compare_svg_against_source, compare_svg_file_against_source, detect_cut_edges, mirror_complete_svg,
    propose_reference_elements, strip_svg_groups, ElementProposal, compute_dominant_svg_oklch_hue,
    compute_theme_hue_shift, crop_rgba_frame, decode_image_bytes_to_rgba,
    decode_image_path_to_rgba, evaluate_workshop_svg_preview,
    evaluate_workshop_svg_preview_styled, extract_w3c_transparent_rgba,
    probe_unlimited_svg_health, purify_traced_svg, read_image_dimensions, recolor_svg_oklch,
    render_svg_workshop_preview_tiles, trace_image_via_http, trace_rgba_via_http,
};
pub use verify::{
    ExportManifest, StressSheetOutcome, UiBoundsManifest, UiComponentBound, export_layered_output,
    render_component_stress_sheet, render_dialog_showcase, verify_corners_pixel_exact,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::FontEngine;

    #[test]
    fn wcag_contrast_ratio_matches_spec_reference_values() {
        let bw = contrast_ratio(Color::WHITE, Color::BLACK);
        assert!((bw - 21.0).abs() < 0.02, "white/black should be 21:1, got {bw}");

        let same = contrast_ratio(Color::rgb(120, 120, 120), Color::rgb(120, 120, 120));
        assert!((same - 1.0).abs() < 0.001, "identical colors should be 1:1, got {same}");

        // Symmetry check
        let a = Color::rgb(245, 236, 215);
        let b = Color::rgb(22, 24, 31);
        assert!((contrast_ratio(a, b) - contrast_ratio(b, a)).abs() < 0.001);
        assert!(contrast_ratio(a, b) > 13.0, "dark fantasy primary text should have >13:1 contrast");
    }

    #[test]
    fn color_hex_roundtrip_and_serde() -> Result<()> {
        let c1 = Color::from_hex("#D4AF37")?;
        assert_eq!(c1, Color::rgb(0xD4, 0xAF, 0x37));
        assert_eq!(c1.to_hex(), "#D4AF37");

        let c2 = Color::from_hex("#1C2848DA")?;
        assert_eq!(c2, Color::rgba(0x1C, 0x28, 0x48, 0xDA));
        assert_eq!(c2.to_hex(), "#1C2848DA");

        let json = serde_json::to_string(&c2)?;
        let decoded: Color = serde_json::from_str(&json)?;
        assert_eq!(decoded, c2);

        let from_arr: Color = serde_json::from_str("[10, 20, 30, 200]")?;
        assert_eq!(from_arr, Color::rgba(10, 20, 30, 200));
        Ok(())
    }

    #[test]
    fn builtin_presets_validate_and_roundtrip_json() -> Result<()> {
        let styles = builtin_styles();
        assert_eq!(styles.len(), 7);
        assert_eq!(list_presets().len(), 7);
        for s in &styles {
            s.validate()?;
            let json = s.to_json_pretty()?;
            let parsed = StyleDNA::from_json_str(&json)?;
            assert_eq!(parsed.name, s.name);
            assert!(style_by_name(&s.name).is_some());
        }
        Ok(())
    }

    #[test]
    fn auto_layout_invariants_non_overlap_and_alignment() {
        let style = dark_fantasy_gold();
        let fonts = FontEngine::from_typography(&style.typography, &style.name);
        let spec = sample_dialog_spec(&style);
        let tree = solve_layout(&spec, &style, &fonts);

        assert!(
            tree.warnings.is_empty(),
            "sample dialog should have zero layout overlaps: {:?}",
            tree.warnings
        );
        assert!(!tree.has_sibling_overlaps(0.5));

        let inv = tree.find_by_id("inventory_vault");
        let stat = tree.find_by_id("status_panel");
        assert!(inv.is_some() && stat.is_some());
        if let (Some(inv), Some(stat)) = (inv, stat) {
            assert!(
                inv.rect.right() <= stat.rect.x + 0.5,
                "left vault must sit strictly left of right status panel"
            );
            assert!((inv.rect.y - stat.rect.y).abs() < 1.0);
        }

        let danger = tree.find_by_id("btn_danger");
        let confirm = tree.find_by_id("btn_confirm");
        assert!(danger.is_some() && confirm.is_some());
        if let (Some(d), Some(c)) = (danger, confirm) {
            assert!(d.rect.right() < c.rect.x);
            assert!((d.rect.height - c.rect.height).abs() < 1.0);
        }
    }

    #[test]
    fn nine_slice_preserves_all_four_corners_pixel_exact_under_2_5x_stretch() -> Result<()> {
        for style in builtin_styles() {
            let (src, _, _, meta) = bake_panel_standalone(&style, 180, 140, false, true)?;
            let wide = render_nine_slice(&src, meta.border, 450, 140)?;
            let tall = render_nine_slice(&src, meta.border, 180, 308)?;
            let modal = render_nine_slice(&src, meta.border, 324, 224)?;

            assert_eq!(wide.dimensions(), (450, 140));
            assert_eq!(tall.dimensions(), (180, 308));
            assert_eq!(modal.dimensions(), (324, 224));

            assert_eq!(
                verify_corners_pixel_exact(&src, &wide, meta.border),
                0,
                "style {} failed 2.5x wide corner pixel-exact check",
                style.name
            );
            assert_eq!(
                verify_corners_pixel_exact(&src, &tall, meta.border),
                0,
                "style {} failed 2.2x tall corner pixel-exact check",
                style.name
            );
            assert_eq!(
                verify_corners_pixel_exact(&src, &modal, meta.border),
                0,
                "style {} failed 1.8x1.6 modal corner pixel-exact check",
                style.name
            );

            // Check Unity / Godot / Unreal margin consistency
            assert_eq!(meta.unity_border, [meta.border.left, meta.border.bottom, meta.border.right, meta.border.top]);
            assert_eq!(meta.godot_patch_margin.left, meta.border.left);
            assert_eq!(meta.godot_patch_margin.top, meta.border.top);
            assert_eq!(meta.unreal_slate_margin, [meta.border.left, meta.border.top, meta.border.right, meta.border.bottom]);
        }
        Ok(())
    }

    #[test]
    fn deterministic_rendering_and_separated_layers_non_empty() -> Result<()> {
        let style = scifi_mecha_neon();
        let out1 = render_dialog_showcase(&style)?;
        let out2 = render_dialog_showcase(&style)?;

        assert_eq!(out1.composite.as_raw(), out2.composite.as_raw(), "rendering must be bit-deterministic");
        assert!(out1.contrast.all_passed, "WCAG warnings: {:?}", out1.contrast.warnings);
        assert!(out1.layout.warnings.is_empty(), "Layout warnings: {:?}", out1.layout.warnings);

        // Verify all 7 separated PSD layers contain real image content
        for (name, img) in out1.layers.named_layers() {
            let non_zero = img.pixels().filter(|p| p.0[3] > 0).count();
            assert!(
                non_zero > 50,
                "separated layer `{name}` should contain visible pixels (found {non_zero})"
            );
        }
        assert_eq!(out1.recipe.layers.len(), 7);
        Ok(())
    }

    #[test]
    fn all_three_styles_pass_wcag_and_render_stress_sheets() -> Result<()> {
        for style in builtin_styles() {
            let dialog = render_dialog_showcase(&style)?;
            assert!(
                dialog.contrast.all_passed,
                "dialog WCAG failed for {}: {:?}",
                style.name,
                dialog.contrast.warnings
            );
            assert!(dialog.layout.warnings.is_empty());

            let sheet = render_component_stress_sheet(&style)?;
            assert_eq!(sheet.max_corner_channel_diff, 0);
            assert!(
                sheet.widget_contrast.all_passed,
                "stress sheet WCAG failed for {}: {:?}",
                style.name,
                sheet.widget_contrast.warnings
            );
        }
        Ok(())
    }

    #[test]
    fn all_six_corner_styles_and_eight_surfaces_render_cleanly() -> Result<()> {
        let corners = [
            CornerStyle::Rounded,
            CornerStyle::Chamfer,
            CornerStyle::Notched,
            CornerStyle::ShieldHex,
            CornerStyle::Pill,
            CornerStyle::GothicArch,
        ];
        let surfaces = [
            SurfaceKind::Smooth,
            SurfaceKind::BrushedMetal,
            SurfaceKind::HammeredMetal,
            SurfaceKind::CarvedStone,
            SurfaceKind::Parchment,
            SurfaceKind::FrostedGlass,
            SurfaceKind::CarbonWeave,
            SurfaceKind::Leather,
            SurfaceKind::RicePaper,
        ];
        let ornaments = [
            OrnamentKind::None,
            OrnamentKind::CornerBrackets,
            OrnamentKind::Rivets,
            OrnamentKind::FiligreeDiamond,
            OrnamentKind::TechNotches,
            OrnamentKind::GlowBars,
            OrnamentKind::RuyiClouds,
            OrnamentKind::InkCrossCorners,
            OrnamentKind::EmeraldFiligree,
        ];
        let mut base = dark_fantasy_gold();
        for (i, &c) in corners.iter().enumerate() {
            base.geometry.corner_style = c;
            base.surface.kind = surfaces[i % surfaces.len()];
            base.geometry.ornament = ornaments[i % ornaments.len()];
            let (img, _, _, meta) = bake_panel_standalone(&base, 160, 120, false, true)?;
            assert_eq!(img.dimensions(), (160, 120));
            let stretched = render_nine_slice(&img, meta.border, 320, 180)?;
            assert_eq!(verify_corners_pixel_exact(&img, &stretched, meta.border), 0);
        }
        // Cover remaining surface kinds
        for &surf in &surfaces[corners.len()..] {
            base.surface.kind = surf;
            let (img, _, _, _) = bake_panel_standalone(&base, 120, 96, false, true)?;
            assert_eq!(img.dimensions(), (120, 96));
        }
        Ok(())
    }

    #[test]
    fn button_states_produce_distinct_visual_outputs() -> Result<()> {
        let style = stylized_glass_rpg();
        let (norm, _, _) =
            bake_button_standalone(&style, "CAST SPELL", ButtonVariant::Primary, InteractionState::Normal, 200, 60)?;
        let (hov, _, _) =
            bake_button_standalone(&style, "CAST SPELL", ButtonVariant::Primary, InteractionState::Hover, 200, 60)?;
        let (prs, _, _) =
            bake_button_standalone(&style, "CAST SPELL", ButtonVariant::Primary, InteractionState::Pressed, 200, 60)?;
        let (dis, _, _) =
            bake_button_standalone(&style, "CAST SPELL", ButtonVariant::Primary, InteractionState::Disabled, 200, 60)?;

        assert_ne!(norm.as_raw(), hov.as_raw());
        assert_ne!(norm.as_raw(), prs.as_raw());
        assert_ne!(norm.as_raw(), dis.as_raw());
        assert_ne!(hov.as_raw(), prs.as_raw());
        Ok(())
    }

    #[test]
    fn mixed_cjk_and_latin_truetype_renders_non_empty() -> Result<()> {
        let style = dark_fantasy_gold();
        let (img, layers, _) = bake_button_standalone(
            &style,
            "灵魂熔炉 · FORGE",
            ButtonVariant::Primary,
            InteractionState::Normal,
            260,
            64,
        )?;
        assert_eq!(img.dimensions(), (260, 64));
        let text_pixels = layers.typography.pixels().filter(|p| p.0[3] > 32).count();
        assert!(
            text_pixels > 180,
            "expected crisp CJK+Latin glyphs to cover >180 pixels, got {text_pixels}"
        );
        Ok(())
    }

    #[test]
    fn xianxia_chibi_chinese_glyphs_wcag_nineslice_and_seven_layers() -> Result<()> {
        let style = xianxia_chibi();
        assert!(style.is_light_theme());
        assert!(style.has_ink_outline());
        assert!(style_by_name("xianxia_chibi").is_some());

        let fonts = FontEngine::from_typography(&style.typography, &style.name);
        let probe = "仙盟灵殿纵横四海大厅炼丹房灵脉秘境宗门宝库灵气充盈筑基圆满聚灵丹青莲剑御风符九转金丹前往修炼一键捐献关闭";
        assert!(
            fonts.all_glyphs_present(probe, false),
            "body Chinese font must cover every Xianxia UI glyph without tofu boxes"
        );
        assert!(
            fonts.all_glyphs_present("仙盟灵殿 · 纵横四海", true),
            "title Chinese calligraphy font must cover every title glyph"
        );

        let dialog = render_dialog_showcase(&style)?;
        assert!(
            dialog.contrast.all_passed,
            "xianxia_chibi dialog WCAG warnings: {:?}",
            dialog.contrast.warnings
        );
        assert!(
            dialog.layout.warnings.is_empty(),
            "xianxia_chibi layout warnings: {:?}",
            dialog.layout.warnings
        );
        for (name, img) in dialog.layers.named_layers() {
            let non_zero = img.pixels().filter(|p| p.0[3] > 0).count();
            assert!(
                non_zero > 50,
                "xianxia_chibi layer `{name}` should be non-empty (got {non_zero})"
            );
        }

        let stress = render_component_stress_sheet(&style)?;
        assert_eq!(
            stress.max_corner_channel_diff, 0,
            "xianxia_chibi RuyiClouds 9-slice must stay 1:1 pixel exact"
        );
        assert!(
            stress.widget_contrast.all_passed,
            "xianxia_chibi stress sheet WCAG warnings: {:?}",
            stress.widget_contrast.warnings
        );
        Ok(())
    }

    #[test]
    fn five_screen_archetypes_three_candidates_and_aesthetic_linter_pass() -> Result<()> {
        let styles = [xianxia_chibi(), wuxia_ink(), vintage_emerald_rpg(), chibi_cartoon_pop()];
        for style in &styles {
            for arch in ScreenArchetype::ALL {
                let brief = canonical_brief(arch);
                let candidates = compose_candidates(&brief, style);
                assert_eq!(candidates.len(), 3, "each brief must produce 3 distinct layout candidates");

                // Ensure all 3 candidates have distinct strategy IDs
                assert_ne!(candidates[0].strategy_id, candidates[1].strategy_id);
                assert_ne!(candidates[1].strategy_id, candidates[2].strategy_id);

                // Compile and aesthetically lint primary candidate
                let c0 = &candidates[0];
                let outcome = compile_ui(&c0.spec, style)?;
                let lint = evaluate_aesthetics(&c0.spec, style, &outcome.layout, &outcome.contrast);
                assert_eq!(
                    lint.sibling_overlaps, 0,
                    "overlap on {}/{:?}: {:?}",
                    style.name, arch, outcome.layout.warnings
                );
                assert!(
                    lint.wcag_all_passed,
                    "WCAG failed on {}/{:?}: {:?}",
                    style.name, arch, outcome.contrast.warnings
                );
                assert!(
                    lint.primary_cta_count <= 1,
                    "too many primary CTAs on {}/{:?}",
                    style.name, arch
                );
                assert!(
                    lint.subpanel_weight_attenuated,
                    "subpanel weight not attenuated on {}/{:?}",
                    style.name, arch
                );
                assert!(
                    lint.overall_score >= 88,
                    "low aesthetic score {} on {}/{:?}: {:?}",
                    lint.overall_score,
                    style.name,
                    arch,
                    lint.issues
                );
            }
        }
        Ok(())
    }

    #[test]
    fn asset_kit_inline_stamp_composites_cleanly_onto_hero_crown_and_icon_slot() -> Result<()> {
        use std::sync::Arc;
        let mut style = xianxia_chibi();
        // Create a bright magenta-gold 32x32 test stamp in memory (simulating PS live bridge)
        let stamp_img = Arc::new(image::RgbaImage::from_pixel(32, 32, image::Rgba([255, 210, 64, 255])));
        style.asset_kit.corner_tr = Some(SpriteStampSpec::from_rgba(
            Arc::clone(&stamp_img),
            AssetAnchor::TopRightOutset,
        ));
        style.asset_kit.icon_stamps.insert(
            "item_slot_0".to_owned(),
            SpriteStampSpec::from_rgba(stamp_img, AssetAnchor::CenterFill),
        );
        assert_eq!(style.asset_kit.configured_stamp_count(), 2);

        let spec = compose_screen(ScreenArchetype::Guild, &style, 0);
        let outcome = compile_ui(&spec, &style)?;
        assert!(outcome.contrast.all_passed);
        assert!(outcome.layout.warnings.is_empty());
        Ok(())
    }

    #[test]
    fn style_dna_v3_stroke_grammar_and_visual_budget_serde_and_render() -> Result<()> {
        // 1. Legacy JSON without `stroke_grammar` or `visual_budget` deserializes to exact defaults
        let base = dark_fantasy_gold();
        let mut val: serde_json::Value = serde_json::to_value(&base)?;
        if let Some(geom) = val.get_mut("geometry").and_then(|v| v.as_object_mut()) {
            geom.remove("stroke_grammar");
        }
        if let Some(hier) = val.get_mut("hierarchy").and_then(|v| v.as_object_mut()) {
            hier.remove("visual_budget");
        }
        let decoded: StyleDNA = serde_json::from_value(val)?;
        assert_eq!(decoded.geometry.stroke_grammar, StrokeGrammar::Default);
        assert!((decoded.hierarchy.visual_budget.emphasis - 0.6).abs() < 1e-5);
        assert!((decoded.hierarchy.visual_budget.ornament - 0.5).abs() < 1e-5);
        assert!((decoded.hierarchy.visual_budget.boundary - 0.5).abs() < 1e-5);
        assert!((decoded.hierarchy.visual_budget.density - 0.5).abs() < 1e-5);
        assert!(!decoded.hierarchy.visual_budget.allow_borderless_subpanels);
        assert!(decoded.hierarchy.visual_budget.outer_halo_color.is_none());

        // 2. Partial visual_budget deserializes missing fields cleanly
        let partial_vb: VisualBudget =
            serde_json::from_str(r##"{"ornament": 0.0, "outer_halo_color": "#FFFFFF"}"##)?;
        assert!((partial_vb.ornament - 0.0).abs() < 1e-5);
        assert!((partial_vb.emphasis - 0.6).abs() < 1e-5);
        assert_eq!(partial_vb.outer_halo_color, Some(Color::WHITE));

        // 3. All 7 StrokeGrammar modes compile cleanly; None vs DoubleInkHalo produce distinct outputs
        let grammars = [
            StrokeGrammar::Default,
            StrokeGrammar::None,
            StrokeGrammar::Hairline,
            StrokeGrammar::ComicWobble,
            StrokeGrammar::DoubleInkHalo,
            StrokeGrammar::InkBrush,
            StrokeGrammar::Neon,
        ];
        let mut flat_img = None;
        let mut halo_img = None;
        for g in grammars {
            let mut st = chibi_cartoon_pop();
            st.geometry.stroke_grammar = g;
            if g == StrokeGrammar::DoubleInkHalo {
                st.hierarchy.visual_budget.outer_halo_color = Some(Color::WHITE);
            }
            let (img, _, _, _) = bake_panel_standalone(&st, 180, 120, false, false)?;
            assert_eq!(img.dimensions(), (180, 120));
            if g == StrokeGrammar::None {
                flat_img = Some(img);
            } else if g == StrokeGrammar::DoubleInkHalo {
                halo_img = Some(img);
            }
        }
        assert_ne!(
            flat_img.as_ref().map(image::RgbaImage::as_raw),
            halo_img.as_ref().map(image::RgbaImage::as_raw),
            "StrokeGrammar::None and StrokeGrammar::DoubleInkHalo must produce visibly distinct bakes"
        );

        // 4. VisualBudget ornament <= 0.05 suppresses decorative ornaments on 05_ornaments
        let mut no_orn = dark_fantasy_gold();
        no_orn.hierarchy.visual_budget.ornament = 0.0;
        let (_, layers_no_orn, _, _) = bake_panel_standalone(&no_orn, 180, 120, false, true)?;
        let orn_px = layers_no_orn.ornaments.pixels().filter(|p| p.0[3] > 0).count();
        assert_eq!(orn_px, 0, "visual_budget.ornament <= 0.05 must suppress panel corner ornaments");
        Ok(())
    }

    #[test]
    fn new_panel_styles_and_node_skin_endcaps_and_ornaments() -> Result<()> {
        use std::sync::Arc;
        let mut style = chibi_cartoon_pop();
        style.geometry.stroke_grammar = StrokeGrammar::DoubleInkHalo;
        style.hierarchy.visual_budget.outer_halo_color = Some(Color::WHITE);

        let left_cap = Arc::new(image::RgbaImage::from_pixel(16, 32, image::Rgba([255, 80, 40, 255])));
        let center_tile = Arc::new(image::RgbaImage::from_pixel(16, 32, image::Rgba([250, 200, 60, 255])));
        let right_cap = Arc::new(image::RgbaImage::from_pixel(16, 32, image::Rgba([40, 180, 255, 255])));
        let badge_orn = Arc::new(image::RgbaImage::from_pixel(20, 20, image::Rgba([255, 220, 40, 255])));

        let skin = NodeSkin {
            left_cap: Some(SpriteStampSpec::from_rgba(left_cap, AssetAnchor::CenterFill)),
            center_tile: Some(SpriteStampSpec::from_rgba(center_tile, AssetAnchor::CenterFill)),
            right_cap: Some(SpriteStampSpec::from_rgba(right_cap, AssetAnchor::CenterFill)),
            nine_slice_bg: None,
            ornaments: vec![SpriteStampSpec::from_rgba(badge_orn, AssetAnchor::TopRightOutset)],
            bg_override: None,
            border_override: None,
            svg_template: None,
            svg_template_path: None,
            ..NodeSkin::default()
        };

        let spec = UISpec {
            canvas_width: 640,
            canvas_height: 440,
            backdrop_color: Some(Color::rgb(24, 28, 38)),
            backdrop_vignette: false,
            root: UINode::Column {
                id: "panel_gallery".to_owned(),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(20.0),
                    gap: 16.0,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Panel {
                        id: "tb_strip".to_owned(),
                        title: None,
                        panel_style: PanelStyle::ToolbarStrip,
                        nine_slice: false,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(40.0),
                            padding: Edges::symmetric(4.0, 12.0),
                            ..LayoutProps::default()
                        },
                        children: vec![UINode::Label {
                            id: "tb_lbl".to_owned(),
                            text: "WORKSPACE TOOLBAR".to_owned(),
                            role: LabelRole::Caption,
                            align: TextAlign::Left,
                            color_override: None,
                            layout: LayoutProps::default(),
                        }],
                    },
                    UINode::Panel {
                        id: "frameless_group".to_owned(),
                        title: None,
                        panel_style: PanelStyle::Frameless,
                        nine_slice: false,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(32.0),
                            ..LayoutProps::default()
                        },
                        children: vec![],
                    },
                    UINode::Panel {
                        id: "hairline_card".to_owned(),
                        title: None,
                        panel_style: PanelStyle::Hairline,
                        nine_slice: false,
                        close_button: Some(false),
                        skin: Some(skin),
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(48.0),
                            padding: Edges::symmetric(6.0, 12.0),
                            ..LayoutProps::default()
                        },
                        children: vec![],
                    },
                    UINode::Panel {
                        id: "pill_badge".to_owned(),
                        title: None,
                        panel_style: PanelStyle::FloatingPill,
                        nine_slice: false,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(240.0),
                            height: SizeSpec::Fixed(44.0),
                            padding: Edges::symmetric(6.0, 16.0),
                            ..LayoutProps::default()
                        },
                        children: vec![UINode::Label {
                            id: "pill_txt".to_owned(),
                            text: "COMBO x12".to_owned(),
                            role: LabelRole::Body,
                            align: TextAlign::Center,
                            color_override: None,
                            layout: LayoutProps::default(),
                        }],
                    },
                    UINode::Panel {
                        id: "comic_bubble".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SpeechBubble,
                        nine_slice: false,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::BottomLeft,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(340.0),
                            height: SizeSpec::Fixed(72.0),
                            padding: Edges::symmetric(10.0, 16.0),
                            ..LayoutProps::default()
                        },
                        children: vec![UINode::Label {
                            id: "bubble_txt".to_owned(),
                            text: "Watch out for the ambush!".to_owned(),
                            role: LabelRole::Body,
                            align: TextAlign::Left,
                            color_override: None,
                            layout: LayoutProps::default(),
                        }],
                    },
                ],
            },
        };

        // Roundtrip JSON serialization (excluding inline_rgba which is #[serde(skip)])
        let json = spec.to_json_pretty()?;
        let _roundtrip = UISpec::from_json_str(&json)?;

        let outcome = compile_ui(&spec, &style)?;
        assert!(outcome.layout.warnings.is_empty(), "{:?}", outcome.layout.warnings);
        assert!(outcome.contrast.all_passed, "{:?}", outcome.contrast.warnings);

        // Verify Frameless has zero border inset
        if let Some(fg) = outcome.layout.find_by_id("frameless_group") {
            assert_eq!(fg.rect, fg.content_rect, "Frameless panel must not add frame inset");
        }
        // Verify NodeSkin ornaments landed cleanly on 05_ornaments
        let orn_pixels = outcome.layers.ornaments.pixels().filter(|p| p.0[3] > 0).count();
        assert!(orn_pixels > 50, "NodeSkin ornaments must composite onto 05_ornaments");
        // Verify SpeechBubble tail emitted pixels below bubble bottom edge
        if let Some(bubble) = outcome.layout.find_by_id("comic_bubble") {
            let tail_y = (bubble.rect.bottom() + 6.0) as u32;
            let mut tail_hits = 0usize;
            for x in (bubble.rect.x as u32)..(bubble.rect.x as u32 + 64) {
                if x < outcome.layers.components_overlay.width()
                    && tail_y < outcome.layers.components_overlay.height()
                    && outcome.layers.components_overlay.get_pixel(x, tail_y).0[3] > 32
                {
                    tail_hits += 1;
                }
            }
            assert!(tail_hits > 3, "SpeechBubble BottomLeft tail should render pixels below bubble edge");
        }
        Ok(())
    }

    #[test]
    fn anchor_overlay_dock_split_richtext_and_timeline_track_full_pipeline() -> Result<()> {
        // --- Part A: T4 Comic HUD using AnchorOverlay + FloatingPill + SpeechBubble + RichText ---
        let mut comic = chibi_cartoon_pop();
        comic.geometry.stroke_grammar = StrokeGrammar::DoubleInkHalo;
        comic.hierarchy.visual_budget.outer_halo_color = Some(Color::WHITE);

        let hud_spec = UISpec {
            canvas_width: 1280,
            canvas_height: 720,
            backdrop_color: None,
            backdrop_vignette: false,
            root: UINode::AnchorOverlay {
                id: "hud_root".to_owned(),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(20.0),
                    semantic_id: Some("hud.overlay".to_owned()),
                    ..LayoutProps::default()
                },
                items: vec![
                    AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: AnchorPoint::TopLeft,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: SizeSpec::Fixed(280.0),
                        height: SizeSpec::Fixed(64.0),
                        node: Box::new(UINode::Panel {
                            id: "hp_pill".to_owned(),
                            title: None,
                            panel_style: PanelStyle::FloatingPill,
                            nine_slice: false,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                padding: Edges::symmetric(8.0, 16.0),
                                semantic_id: Some("hud.vitals".to_owned()),
                                data_binding: Some("player.vitals".to_owned()),
                                ..LayoutProps::default()
                            },
                            children: vec![UINode::ProgressBar {
                                id: "hp_bar".to_owned(),
                                value: 0.78,
                                label: Some("HP 780 / 1000".to_owned()),
                                fill_style: ProgressStyle::Health,
                                segments: Some(8),
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(26.0),
                                    data_binding: Some("player.hp".to_owned()),
                                    ..LayoutProps::default()
                                },
                            }],
                        }),
                    },
                    AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: AnchorPoint::BottomCenter,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: SizeSpec::Fixed(340.0),
                        height: SizeSpec::Fixed(48.0),
                        node: Box::new(UINode::Panel {
                            id: "prompt_pill".to_owned(),
                            title: None,
                            panel_style: PanelStyle::FloatingPill,
                            nine_slice: false,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                padding: Edges::symmetric(6.0, 14.0),
                                ..LayoutProps::default()
                            },
                            children: vec![UINode::RichText {
                                id: "key_prompt".to_owned(),
                                spans: vec![
                                    TextSpan {
                                        text: "Press ".to_owned(),
                                        color: None,
                                        keycap_bg: None,
                                    },
                                    TextSpan {
                                        text: "E".to_owned(),
                                        color: None,
                                        keycap_bg: Some(Color::rgb(36, 42, 66)),
                                    },
                                    TextSpan {
                                        text: " to Open Chest".to_owned(),
                                        color: None,
                                        keycap_bg: None,
                                    },
                                ],
                                role: LabelRole::Body,
                                align: TextAlign::Center,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fill,
                                    semantic_id: Some("hud.interact_prompt".to_owned()),
                                    ..LayoutProps::default()
                                },
                            }],
                        }),
                    },
                ],
            },
        };

        let hud_out = compile_ui(&hud_spec, &comic)?;
        let hud_lint = evaluate_aesthetics(&hud_spec, &comic, &hud_out.layout, &hud_out.contrast);
        assert!(hud_out.layout.warnings.is_empty());
        assert!(hud_out.contrast.all_passed, "{:?}", hud_out.contrast.warnings);
        assert_eq!(hud_lint.sibling_overlaps, 0);
        assert!(hud_lint.has_focal_point);
        assert!(
            hud_lint.overall_score >= 90,
            "HUD AnchorOverlay lint score {} too low: {:?}",
            hud_lint.overall_score,
            hud_lint.issues
        );
        // Verify semantic_id and data_binding preserved in LayoutTree
        let vitals = hud_out.layout.find_by_id("hp_pill");
        assert_eq!(
            vitals.and_then(|n| n.semantic_id.as_deref()),
            Some("hud.vitals")
        );
        assert_eq!(
            vitals.and_then(|n| n.data_binding.as_deref()),
            Some("player.vitals")
        );

        // --- Part B: T5 Pro Dark DAW using DockSplit + ToolbarStrip + Hairline + TimelineTrack ---
        let mut daw = scifi_mecha_neon();
        daw.geometry.stroke_grammar = StrokeGrammar::Hairline;
        daw.geometry.outer_border_width = 1.0;
        daw.hierarchy.visual_budget.ornament = 0.0;
        daw.hierarchy.visual_budget.boundary = 0.15;

        let daw_spec = UISpec {
            canvas_width: 1280,
            canvas_height: 720,
            backdrop_color: Some(Color::rgb(18, 20, 26)),
            backdrop_vignette: false,
            root: UINode::DockSplit {
                id: "daw_root".to_owned(),
                direction: SplitDirection::Vertical,
                divider_width: 2.0,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    ..LayoutProps::default()
                },
                panes: vec![
                    DockPane {
                        ratio: 0.08,
                        min_size: 44.0,
                        node: Box::new(UINode::Panel {
                            id: "transport_bar".to_owned(),
                            title: None,
                            panel_style: PanelStyle::ToolbarStrip,
                            nine_slice: false,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                padding: Edges::symmetric(6.0, 14.0),
                                ..LayoutProps::default()
                            },
                            children: vec![UINode::RichText {
                                id: "transport_keys".to_owned(),
                                spans: vec![
                                    TextSpan {
                                        text: "SPACE".to_owned(),
                                        color: None,
                                        keycap_bg: Some(Color::rgb(44, 52, 68)),
                                    },
                                    TextSpan {
                                        text: " Play   124.0 BPM   4/4".to_owned(),
                                        color: None,
                                        keycap_bg: None,
                                    },
                                ],
                                role: LabelRole::Body,
                                align: TextAlign::Left,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fill,
                                    ..LayoutProps::default()
                                },
                            }],
                        }),
                    },
                    DockPane {
                        ratio: 0.92,
                        min_size: 200.0,
                        node: Box::new(UINode::DockSplit {
                            id: "workspace_split".to_owned(),
                            direction: SplitDirection::Horizontal,
                            divider_width: 2.0,
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fill,
                                ..LayoutProps::default()
                            },
                            panes: vec![
                                DockPane {
                                    ratio: 0.22,
                                    min_size: 220.0,
                                    node: Box::new(UINode::Panel {
                                        id: "browser_pane".to_owned(),
                                        title: None,
                                        panel_style: PanelStyle::Hairline,
                                        nine_slice: false,
                                        close_button: Some(false),
                                        skin: None,
                                        bubble_tail: BubbleTail::None,
                                        layout: LayoutProps {
                                            padding: Edges::all(12.0),
                                            gap: 8.0,
                                            ..LayoutProps::default()
                                        },
                                        children: vec![
                                            UINode::Label {
                                                id: "browser_hdr".to_owned(),
                                                text: "INSTRUMENTS".to_owned(),
                                                role: LabelRole::Caption,
                                                align: TextAlign::Left,
                                                color_override: None,
                                                layout: LayoutProps::default(),
                                            },
                                            UINode::Button { skin: None, visible_label: None,
                                                id: "btn_add_track".to_owned(),
                                                label: "+ Add Track".to_owned(),
                                                variant: ButtonVariant::Primary,
                                                state: InteractionState::Normal,
                                                widget_state: None,
                                                contour: None,
                                                surface_edge: None,
                                                text_align: None,
                                                layout: LayoutProps {
                                                    width: SizeSpec::Fill,
                                                    height: SizeSpec::Fixed(34.0),
                                                    ..LayoutProps::default()
                                                },
                                            },
                                        ],
                                    }),
                                },
                                DockPane {
                                    ratio: 0.78,
                                    min_size: 400.0,
                                    node: Box::new(UINode::Panel {
                                        id: "arranger_pane".to_owned(),
                                        title: None,
                                        panel_style: PanelStyle::Frameless,
                                        nine_slice: false,
                                        close_button: Some(false),
                                        skin: None,
                                        bubble_tail: BubbleTail::None,
                                        layout: LayoutProps {
                                            padding: Edges::all(8.0),
                                            gap: 6.0,
                                            ..LayoutProps::default()
                                        },
                                        children: vec![
                                            UINode::TimelineTrack {
                                                id: "trk_drums".to_owned(),
                                                name: "01 Analog Kit".to_owned(),
                                                muted: false,
                                                solo: true,
                                                accent: Some(Color::rgb(52, 168, 224)),
                                                beat_divisions: 16,
                                                clips: vec![
                                                    TrackClip {
                                                        start: 0.0,
                                                        duration: 0.45,
                                                        label: "Intro Beat".to_owned(),
                                                        color: None,
                                                    },
                                                    TrackClip {
                                                        start: 0.50,
                                                        duration: 0.48,
                                                        label: "Chorus Groove".to_owned(),
                                                        color: Some(Color::rgb(64, 186, 138)),
                                                    },
                                                ],
                                                show_ruler: false,
                                                playhead: None,
                                                clip_style: TrackClipStyle::Waveform,
                                                layout: LayoutProps {
                                                    width: SizeSpec::Fill,
                                                    height: SizeSpec::Fixed(64.0),
                                                    semantic_id: Some("daw.track.0".to_owned()),
                                                    data_binding: Some("tracks[0]".to_owned()),
                                                    ..LayoutProps::default()
                                                },
                                            },
                                            UINode::TimelineTrack {
                                                id: "trk_bass".to_owned(),
                                                name: "02 Sub Bass".to_owned(),
                                                muted: true,
                                                solo: false,
                                                accent: Some(Color::rgb(218, 126, 48)),
                                                beat_divisions: 16,
                                                clips: vec![TrackClip {
                                                    start: 0.25,
                                                    duration: 0.50,
                                                    label: "Bassline A".to_owned(),
                                                    color: None,
                                                }],
                                                show_ruler: false,
                                                playhead: None,
                                                clip_style: TrackClipStyle::Waveform,
                                                layout: LayoutProps {
                                                    width: SizeSpec::Fill,
                                                    height: SizeSpec::Fixed(64.0),
                                                    ..LayoutProps::default()
                                                },
                                            },
                                        ],
                                    }),
                                },
                            ],
                        }),
                    },
                ],
            },
        };

        let daw_out = compile_ui(&daw_spec, &daw)?;
        let daw_lint = evaluate_aesthetics(&daw_spec, &daw, &daw_out.layout, &daw_out.contrast);
        assert!(daw_out.layout.warnings.is_empty(), "{:?}", daw_out.layout.warnings);
        assert!(daw_out.contrast.all_passed, "{:?}", daw_out.contrast.warnings);
        assert_eq!(daw_lint.sibling_overlaps, 0);
        assert!((daw_lint.border_density_ratio - 0.0).abs() < 1e-4);
        assert!(daw_lint.visual_weight_spread > 1.5);
        assert!(daw_lint.has_focal_point);
        assert!(
            daw_lint.overall_score >= 90,
            "DAW DockSplit lint score {} too low: {:?}",
            daw_lint.overall_score,
            daw_lint.issues
        );

        // Verify DockSplit honored min_size & divider_width strictly
        if let (Some(left), Some(right)) = (
            daw_out.layout.find_by_id("browser_pane"),
            daw_out.layout.find_by_id("arranger_pane"),
        ) {
            assert!(left.rect.width >= 220.0 - 0.5);
            assert!((right.rect.x - left.rect.right() - 2.0).abs() <= 1.0);
        }

        // Verify exported ui_bounds.json contains semantic_id and data_binding
        let tmp_dir = std::env::temp_dir().join("craft_ui_v2_bounds_check");
        let manifest = export_layered_output(&daw_out, &tmp_dir, "daw_test")?;
        let bounds_raw = std::fs::read_to_string(&manifest.ui_bounds_json)?;
        assert!(bounds_raw.contains("\"semantic_id\": \"daw.track.0\""));
        assert!(bounds_raw.contains("\"data_binding\": \"tracks[0]\""));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        Ok(())
    }

    #[test]
    fn linter_anti_office_form_telemetry_and_anchor_collision_detection() -> Result<()> {
        let style = dark_fantasy_gold();
        // Equal-weight heavy-border form vs calm hierarchical screen
        let equal_form = UISpec {
            canvas_width: 640,
            canvas_height: 400,
            backdrop_color: Some(Color::rgb(16, 18, 24)),
            backdrop_vignette: false,
            root: UINode::Grid {
                id: "form_grid".to_owned(),
                columns: 2,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(16.0),
                    gap: 12.0,
                    ..LayoutProps::default()
                },
                children: (0..4)
                    .map(|i| UINode::Panel {
                        id: format!("box_{i}"),
                        title: None,
                        panel_style: PanelStyle::Elevated,
                        nine_slice: false,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            ..LayoutProps::default()
                        },
                        children: vec![],
                    })
                    .collect(),
            },
        };
        let form_out = compile_ui(&equal_form, &style)?;
        let form_lint = evaluate_aesthetics(&equal_form, &style, &form_out.layout, &form_out.contrast);
        assert!((form_lint.border_density_ratio - 1.0).abs() < 1e-4);
        assert!((form_lint.visual_weight_spread - 1.0).abs() < 0.05);

        let guild_spec = compose_screen(ScreenArchetype::Guild, &style, 0);
        let guild_out = compile_ui(&guild_spec, &style)?;
        let guild_lint = evaluate_aesthetics(&guild_spec, &style, &guild_out.layout, &guild_out.contrast);
        assert!(guild_lint.border_density_ratio <= 0.5);
        assert!(guild_lint.border_density_ratio < form_lint.border_density_ratio);
        assert!(guild_lint.visual_weight_spread > 2.0);

        // Distinct AnchorOverlay clusters that collide must be detected, while shared-anchor stacks must not!
        let colliding_hud = UISpec {
            canvas_width: 300,
            canvas_height: 200,
            backdrop_color: None,
            backdrop_vignette: false,
            root: UINode::AnchorOverlay {
                id: "collide_hud".to_owned(),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    ..LayoutProps::default()
                },
                items: vec![
                    AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: AnchorPoint::TopLeft,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: SizeSpec::Fixed(200.0),
                        height: SizeSpec::Fixed(60.0),
                        node: Box::new(UINode::Badge {
                            id: "tl_wide".to_owned(),
                            text: "A".to_owned(),
                            accent: None,
                            layout: LayoutProps::default(),
                        }),
                    },
                    AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: AnchorPoint::TopRight,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: SizeSpec::Fixed(200.0),
                        height: SizeSpec::Fixed(60.0),
                        node: Box::new(UINode::Badge {
                            id: "tr_wide".to_owned(),
                            text: "B".to_owned(),
                            accent: None,
                            layout: LayoutProps::default(),
                        }),
                    },
                ],
            },
        };
        let col_out = compile_ui(&colliding_hud, &style)?;
        let col_lint = evaluate_aesthetics(&colliding_hud, &style, &col_out.layout, &col_out.contrast);
        assert_eq!(col_lint.sibling_overlaps, 1, "distinct colliding anchor clusters must report 1 overlap");

        Ok(())
    }

    #[test]
    fn generate_visual_verification_artifacts_for_inspection() -> Result<()> {
        let Some(out_dir_str) = std::env::var_os("CRAFT_M3_VERIFY_DIR") else {
            return Ok(());
        };
        let out_dir = std::path::PathBuf::from(out_dir_str);
        std::fs::create_dir_all(&out_dir)?;

        for style in builtin_styles() {
            let stress = render_component_stress_sheet(&style)?;
            stress
                .sheet
                .save(out_dir.join(format!("{}_stress_sheet.png", style.name)))?;

            let dialog = render_dialog_showcase(&style)?;
            dialog
                .composite
                .save(out_dir.join(format!("{}_dialog_showcase.png", style.name)))?;

            // Also export a full 7-layer + recipe + 9-slice bundle for dark_fantasy_gold to prove export pipeline.
            if style.name == "dark_fantasy_gold" {
                let bundle_dir = out_dir.join("dark_fantasy_gold_layered");
                let manifest = export_layered_output(&dialog, &bundle_dir, "soulforge_dialog")?;
                assert!(manifest.composite_png.exists());
                assert_eq!(manifest.layer_pngs.len(), 7);
                assert!(manifest.photocraft_recipe_json.exists());
                assert!(manifest.nine_slice_json.exists());
                assert!(manifest.report_json.exists());
            }
        }
        Ok(())
    }

    #[test]
    fn nine_new_slot_emblems_render_distinct_silhouettes_and_serde_roundtrip() -> Result<()> {
        let new_emblems = [
            (SlotEmblem::Boot, "boot", "Winged Boot", ItemRarity::Rare),
            (SlotEmblem::Staff, "staff", "Arcane Staff", ItemRarity::Epic),
            (SlotEmblem::Armor, "armor", "Plate Cuirass", ItemRarity::Common),
            (SlotEmblem::Ring, "ring", "Ruby Signet", ItemRarity::Legendary),
            (SlotEmblem::Scroll, "scroll", "Warp Scroll", ItemRarity::Rare),
            (SlotEmblem::Ore, "ore", "Aether Ore", ItemRarity::Epic),
            (SlotEmblem::Bolt, "bolt", "Flash Bolt", ItemRarity::Common),
            (SlotEmblem::Crosshair, "crosshair", "Overdrive", ItemRarity::Legendary),
            (SlotEmblem::DashArrow, "dash_arrow", "Tactical Dash", ItemRarity::Rare),
        ];

        // 1. Verify exact snake_case serde roundtrip for all 9 variants
        for &(emblem, expected_json, _, _) in &new_emblems {
            let enc = serde_json::to_string(&emblem)?;
            assert_eq!(enc, format!("\"{expected_json}\""));
            let dec: SlotEmblem = serde_json::from_str(&enc)?;
            assert_eq!(dec, emblem);
        }

        // 2. Verify each emblem has non-trivial silhouette + accent coverage and is distinct from every other
        let mut signatures: Vec<Vec<u8>> = Vec::with_capacity(new_emblems.len());
        for &(emblem, name, _, _) in &new_emblems {
            let mut body_hits = 0usize;
            let mut accent_hits = 0usize;
            let mut sig = Vec::with_capacity(32 * 32);
            for iy in 0..32 {
                let ny = (iy as f32 + 0.5) / 16.0 - 1.0;
                for ix in 0..32 {
                    let nx = (ix as f32 + 0.5) / 16.0 - 1.0;
                    let (m, a) = crate::sdf::eval_slot_emblem(nx, ny, emblem);
                    if m > 0.5 {
                        body_hits += 1;
                    }
                    if m > 0.5 && a > 0.5 {
                        accent_hits += 1;
                    }
                    sig.push(if m > 0.5 { 1 } else { 0 });
                }
            }
            assert!(body_hits > 60, "emblem `{name}` silhouette too sparse ({body_hits} hits)");
            assert!(accent_hits > 8, "emblem `{name}` should have distinct two-tone accent ({accent_hits} hits)");
            for (prev_idx, prev) in signatures.iter().enumerate() {
                let diff = sig.iter().zip(prev.iter()).filter(|(a, b)| a != b).count();
                assert!(
                    diff > 40,
                    "emblem `{name}` too similar to `{}` (diff={diff})",
                    new_emblems[prev_idx].1
                );
            }
            signatures.push(sig);
        }

        // 3. Render a clean 3x3 showcase grid of all 9 new emblems
        let style = dark_fantasy_gold();
        let spec = UISpec {
            canvas_width: 460,
            canvas_height: 460,
            backdrop_color: Some(Color::rgb(16, 18, 26)),
            backdrop_vignette: false,
            root: UINode::Grid {
                id: "emblem_grid".to_owned(),
                columns: 3,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(20.0),
                    gap: 16.0,
                    ..LayoutProps::default()
                },
                children: new_emblems
                    .iter()
                    .map(|&(emblem, slug, label, rarity)| UINode::IconSlot { skin: None,
                        id: format!("slot_{slug}"),
                        rarity,
                        badge: Some(slug.to_uppercase()),
                        emblem,
                        label: Some(label.to_owned()),
                        stamp_key: None,
                        frame_style: SlotFrameStyle::default(),
                        alert_dot: false,
                        contour: None,
                        surface_edge: None,
                        interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            ..LayoutProps::default()
                        },
                    })
                    .collect(),
            },
        };
        let out = compile_ui(&spec, &style)?;
        assert!(out.layout.warnings.is_empty(), "{:?}", out.layout.warnings);
        assert!(out.contrast.all_passed, "{:?}", out.contrast.warnings);

        if let Some(smoke_dir) = std::env::var_os("CRAFT_MICRO_WIDGET_SMOKE_DIR") {
            let dir = std::path::PathBuf::from(smoke_dir);
            std::fs::create_dir_all(&dir)?;
            out.composite.save(dir.join("smoke_01_nine_emblems.png"))?;
        }
        Ok(())
    }

    #[test]
    fn mini_radar_hero_stat_eq_curve_timeline_upgrades_and_flat_controls() -> Result<()> {
        // --- 1. Backward compatibility: legacy JSON omitting new fields deserializes cleanly ---
        let legacy_json = r##"{
            "canvas_width": 640,
            "canvas_height": 220,
            "root": {
                "type": "column",
                "id": "legacy_col",
                "children": [
                    { "type": "button", "id": "legacy_btn", "label": "Confirm" },
                    { "type": "timeline_track", "id": "legacy_trk", "name": "Vox", "clips": [] }
                ]
            }
        }"##;
        let legacy_spec = UISpec::from_json_str(legacy_json)?;
        let legacy_out = compile_ui(&legacy_spec, &dark_fantasy_gold())?;
        assert!(legacy_out.layout.warnings.is_empty());

        // --- 2. T4 Esports HUD: MiniRadar + HeroStat + segmented ProgressBar + tactical emblems ---
        let mut hud_style = scifi_mecha_neon();
        hud_style.geometry.stroke_grammar = StrokeGrammar::None;
        hud_style.hierarchy.visual_budget.ornament = 0.0;

        let hud_spec = UISpec {
            canvas_width: 960,
            canvas_height: 360,
            backdrop_color: Some(Color::rgb(13, 18, 28)),
            backdrop_vignette: false,
            root: UINode::AnchorOverlay {
                id: "esports_hud".to_owned(),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(20.0),
                    ..LayoutProps::default()
                },
                items: vec![
                    AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: AnchorPoint::TopLeft,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: SizeSpec::Fixed(216.0),
                        height: SizeSpec::Fixed(216.0),
                        node: Box::new(UINode::MiniRadar {
                            id: "tactical_radar".to_owned(),
                            zone_label: "SITE A · MID".to_owned(),
                            ping_text: Some("18ms".to_owned()),
                            accent: Some(Color::rgb(48, 224, 255)),
                            enemies: vec![[0.24, 0.28], [0.76, 0.34], [0.68, 0.72]],
                            allies: vec![[0.34, 0.66], [0.58, 0.54]],
                            layout: LayoutProps {
                                semantic_id: Some("hud.radar".to_owned()),
                                ..LayoutProps::default()
                            },
                        }),
                    },
                    AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: AnchorPoint::BottomLeft,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: SizeSpec::Fixed(340.0),
                        height: SizeSpec::Fixed(96.0),
                        node: Box::new(UINode::Panel {
                            id: "vitals_card".to_owned(),
                            title: None,
                            panel_style: PanelStyle::Hairline,
                            nine_slice: false,
                            close_button: Some(false),
                            skin: None,
                            bubble_tail: BubbleTail::None,
                            layout: LayoutProps {
                                padding: Edges::symmetric(8.0, 12.0),
                                gap: 6.0,
                                ..LayoutProps::default()
                            },
                            children: vec![
                                UINode::Row {
                                    id: "vitals_nums".to_owned(),
                                    skin: None,
                                    layout: LayoutProps {
                                        width: SizeSpec::Fill,
                                        height: SizeSpec::Fixed(52.0),
                                        gap: 14.0,
                                        ..LayoutProps::default()
                                    },
                                    children: vec![
                                        UINode::HeroStat {
                                            id: "stat_hp".to_owned(),
                                            value_text: "100".to_owned(),
                                            unit_text: Some("/ 100".to_owned()),
                                            caption: Some("HEALTH".to_owned()),
                                            accent: Some(Color::rgb(64, 226, 152)),
                                            align: TextAlign::Left,
                                            layout: LayoutProps {
                                                width: SizeSpec::Fill,
                                                height: SizeSpec::Fill,
                                                ..LayoutProps::default()
                                            },
                                        },
                                        UINode::HeroStat {
                                            id: "stat_shd".to_owned(),
                                            value_text: "50".to_owned(),
                                            unit_text: Some("SHD".to_owned()),
                                            caption: Some("ARMOR".to_owned()),
                                            accent: Some(Color::rgb(48, 224, 255)),
                                            align: TextAlign::Left,
                                            layout: LayoutProps {
                                                width: SizeSpec::Fill,
                                                height: SizeSpec::Fill,
                                                ..LayoutProps::default()
                                            },
                                        },
                                    ],
                                },
                                UINode::ProgressBar {
                                    id: "hp_segmented".to_owned(),
                                    value: 0.82,
                                    label: None,
                                    fill_style: ProgressStyle::Energy,
                                    segments: Some(10),
                                    layout: LayoutProps {
                                        width: SizeSpec::Fill,
                                        height: SizeSpec::Fixed(18.0),
                                        ..LayoutProps::default()
                                    },
                                },
                            ],
                        }),
                    },
                    AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: AnchorPoint::BottomRight,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        width: SizeSpec::Fixed(240.0),
                        height: SizeSpec::Fixed(156.0),
                        node: Box::new(UINode::Column {
                            id: "ammo_and_skills".to_owned(),
                            layout: LayoutProps {
                                width: SizeSpec::Fill,
                                height: SizeSpec::Fill,
                                gap: 8.0,
                                ..LayoutProps::default()
                            },
                            children: vec![
                                UINode::HeroStat {
                                    id: "stat_ammo".to_owned(),
                                    value_text: "24".to_owned(),
                                    unit_text: Some("/ 90".to_owned()),
                                    caption: Some("VANDAL · PRIME".to_owned()),
                                    accent: Some(Color::rgb(255, 76, 94)),
                                    align: TextAlign::Right,
                                    layout: LayoutProps {
                                        width: SizeSpec::Fill,
                                        height: SizeSpec::Fixed(64.0),
                                        ..LayoutProps::default()
                                    },
                                },
                                UINode::Row {
                                    id: "skill_icons".to_owned(),
                                    skin: None,
                                    layout: LayoutProps {
                                        width: SizeSpec::Fill,
                                        height: SizeSpec::Fixed(76.0),
                                        gap: 8.0,
                                        ..LayoutProps::default()
                                    },
                                    children: vec![
                                        UINode::IconSlot { skin: None,
                                            id: "sk_q".to_owned(),
                                            rarity: ItemRarity::Common,
                                            badge: Some("Q".to_owned()),
                                            emblem: SlotEmblem::Bolt,
                                            label: None,
                                            stamp_key: None,
                                            frame_style: SlotFrameStyle::default(),
                                            alert_dot: false,
                                            contour: None,
                                            surface_edge: None,
                                            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                                            layout: LayoutProps {
                                                width: SizeSpec::Fill,
                                                height: SizeSpec::Fill,
                                                ..LayoutProps::default()
                                            },
                                        },
                                        UINode::IconSlot { skin: None,
                                            id: "sk_e".to_owned(),
                                            rarity: ItemRarity::Rare,
                                            badge: Some("E".to_owned()),
                                            emblem: SlotEmblem::DashArrow,
                                            label: None,
                                            stamp_key: None,
                                            frame_style: SlotFrameStyle::default(),
                                            alert_dot: false,
                                            contour: None,
                                            surface_edge: None,
                                            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                                            layout: LayoutProps {
                                                width: SizeSpec::Fill,
                                                height: SizeSpec::Fill,
                                                ..LayoutProps::default()
                                            },
                                        },
                                        UINode::IconSlot { skin: None,
                                            id: "sk_x".to_owned(),
                                            rarity: ItemRarity::Legendary,
                                            badge: Some("X".to_owned()),
                                            emblem: SlotEmblem::Crosshair,
                                            label: None,
                                            stamp_key: None,
                                            frame_style: SlotFrameStyle::default(),
                                            alert_dot: false,
                                            contour: None,
                                            surface_edge: None,
                                            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                                            layout: LayoutProps {
                                                width: SizeSpec::Fill,
                                                height: SizeSpec::Fill,
                                                ..LayoutProps::default()
                                            },
                                        },
                                    ],
                                },
                            ],
                        }),
                    },
                ],
            },
        };
        let hud_out = compile_ui(&hud_spec, &hud_style)?;
        let hud_lint = evaluate_aesthetics(&hud_spec, &hud_style, &hud_out.layout, &hud_out.contrast);
        assert!(hud_out.layout.warnings.is_empty(), "{:?}", hud_out.layout.warnings);
        assert!(hud_out.contrast.all_passed, "{:?}", hud_out.contrast.warnings);
        assert_eq!(hud_lint.sibling_overlaps, 0);
        assert!(hud_lint.has_focal_point);
        assert!(hud_lint.overall_score >= 90, "HUD lint too low: {:?}", hud_lint.issues);

        // --- 3. T5 DAW: TimelineTrack (Ruler + Playhead + Waveform/MidiNotes/Percussion) + EqCurve ---
        let mut daw_style = scifi_mecha_neon();
        daw_style.geometry.stroke_grammar = StrokeGrammar::Hairline;
        daw_style.hierarchy.visual_budget.ornament = 0.0;

        let daw_spec = UISpec {
            canvas_width: 1020,
            canvas_height: 430,
            backdrop_color: Some(Color::rgb(16, 19, 26)),
            backdrop_vignette: false,
            root: UINode::Column {
                id: "daw_smoke".to_owned(),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(14.0),
                    gap: 8.0,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::TimelineTrack {
                        id: "trk_midi".to_owned(),
                        name: "01 Lead Synth".to_owned(),
                        muted: false,
                        solo: false,
                        accent: Some(Color::rgb(56, 196, 248)),
                        beat_divisions: 16,
                        clips: vec![
                            TrackClip {
                                start: 0.0,
                                duration: 0.44,
                                label: "Arp Lead A".to_owned(),
                                color: None,
                            },
                            TrackClip {
                                start: 0.48,
                                duration: 0.48,
                                label: "Chorus Chords".to_owned(),
                                color: Some(Color::rgb(138, 108, 246)),
                            },
                        ],
                        show_ruler: true,
                        playhead: Some(0.36),
                        clip_style: TrackClipStyle::MidiNotes,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(84.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::TimelineTrack {
                        id: "trk_perc".to_owned(),
                        name: "02 Drum Bus".to_owned(),
                        muted: false,
                        solo: true,
                        accent: Some(Color::rgb(236, 146, 52)),
                        beat_divisions: 16,
                        clips: vec![TrackClip {
                            start: 0.0,
                            duration: 0.96,
                            label: "Breakbeat 128".to_owned(),
                            color: None,
                        }],
                        show_ruler: false,
                        playhead: Some(0.36),
                        clip_style: TrackClipStyle::Percussion,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(66.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::TimelineTrack {
                        id: "trk_wave".to_owned(),
                        name: "03 Vocal Stem".to_owned(),
                        muted: false,
                        solo: false,
                        accent: Some(Color::rgb(64, 206, 148)),
                        beat_divisions: 16,
                        clips: vec![TrackClip {
                            start: 0.16,
                            duration: 0.72,
                            label: "Vox Hook".to_owned(),
                            color: None,
                        }],
                        show_ruler: false,
                        playhead: Some(0.36),
                        clip_style: TrackClipStyle::Waveform,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(66.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::EqCurve {
                        id: "master_eq".to_owned(),
                        title: Some("PARAMETRIC EQ · MASTER BUS".to_owned()),
                        accent: Some(Color::rgb(56, 214, 255)),
                        points: vec![
                            [0.08, 0.28],
                            [0.24, 0.68],
                            [0.48, 0.38],
                            [0.74, 0.74],
                            [0.92, 0.62],
                        ],
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            ..LayoutProps::default()
                        },
                    },
                ],
            },
        };
        let daw_out = compile_ui(&daw_spec, &daw_style)?;
        let daw_lint = evaluate_aesthetics(&daw_spec, &daw_style, &daw_out.layout, &daw_out.contrast);
        assert!(daw_out.layout.warnings.is_empty(), "{:?}", daw_out.layout.warnings);
        assert!(daw_out.contrast.all_passed, "{:?}", daw_out.contrast.warnings);
        assert_eq!(daw_lint.sibling_overlaps, 0);
        assert!(daw_lint.has_focal_point);

        // Verify MidiNotes vs Percussion vs Waveform clip styles produce distinct pixels
        let mut style_imgs = Vec::new();
        for cs in [TrackClipStyle::Waveform, TrackClipStyle::MidiNotes, TrackClipStyle::Percussion] {
            let s = UISpec {
                canvas_width: 480,
                canvas_height: 76,
                backdrop_color: Some(Color::rgb(16, 19, 26)),
                backdrop_vignette: false,
                root: UINode::TimelineTrack {
                    id: "trk_cmp".to_owned(),
                    name: "Track".to_owned(),
                    muted: false,
                    solo: false,
                    accent: Some(Color::rgb(56, 196, 248)),
                    beat_divisions: 16,
                    clips: vec![TrackClip {
                        start: 0.05,
                        duration: 0.85,
                        label: "Clip".to_owned(),
                        color: None,
                    }],
                    show_ruler: false,
                    playhead: None,
                    clip_style: cs,
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        ..LayoutProps::default()
                    },
                },
            };
            style_imgs.push(compile_ui(&s, &daw_style)?.composite);
        }
        assert_ne!(style_imgs[0].as_raw(), style_imgs[1].as_raw(), "Waveform vs MidiNotes must differ");
        assert_ne!(style_imgs[1].as_raw(), style_imgs[2].as_raw(), "MidiNotes vs Percussion must differ");
        assert_ne!(style_imgs[0].as_raw(), style_imgs[2].as_raw(), "Waveform vs Percussion must differ");

        // --- 4. Minimalist Flat (`StrokeGrammar::None`): left-aligned sidebar buttons + flat toggle & slider ---
        let mut flat_light = xianxia_chibi();
        flat_light.geometry.stroke_grammar = StrokeGrammar::None;
        flat_light.geometry.ink_outline_width = 0.0;
        flat_light.hierarchy.visual_budget.ornament = 0.0;
        flat_light.palette.bg_primary = Color::rgb(255, 255, 255);
        flat_light.palette.bg_secondary = Color::rgb(248, 250, 252);
        flat_light.palette.surface_elevated = Color::rgb(241, 245, 249);
        flat_light.palette.accent_primary = Color::rgb(37, 99, 235);
        flat_light.palette.success = Color::rgb(16, 185, 129);
        flat_light.palette.text_primary = Color::rgb(15, 23, 42);
        flat_light.palette.text_secondary = Color::rgb(71, 85, 105);

        let flat_spec = UISpec {
            canvas_width: 640,
            canvas_height: 300,
            backdrop_color: Some(Color::rgb(248, 250, 252)),
            backdrop_vignette: false,
            root: UINode::Row {
                id: "flat_settings".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(16.0),
                    gap: 16.0,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Column {
                        id: "sidebar_nav".to_owned(),
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(180.0),
                            height: SizeSpec::Fill,
                            gap: 8.0,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Button { skin: None, visible_label: None,
                                id: "nav_general".to_owned(),
                                label: "General".to_owned(),
                                variant: ButtonVariant::Secondary,
                                state: InteractionState::Normal,
                                widget_state: None,
                                contour: None,
                                surface_edge: None,
                                text_align: Some(TextAlign::Left),
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(38.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::Button { skin: None, visible_label: None,
                                id: "nav_audio".to_owned(),
                                label: "Audio".to_owned(),
                                variant: ButtonVariant::Ghost,
                                state: InteractionState::Hover,
                                widget_state: None,
                                contour: None,
                                surface_edge: None,
                                text_align: Some(TextAlign::Left),
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(38.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::Button { skin: None, visible_label: None,
                                id: "nav_centered".to_owned(),
                                label: "Apply".to_owned(),
                                variant: ButtonVariant::Primary,
                                state: InteractionState::Normal,
                                widget_state: None,
                                contour: None,
                                surface_edge: None,
                                text_align: None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(38.0),
                                    ..LayoutProps::default()
                                },
                            },
                        ],
                    },
                    UINode::Column {
                        id: "controls_col".to_owned(),
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            gap: 12.0,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::ToggleSwitch {
                                id: "tog_off".to_owned(),
                                label: "Hardware Acceleration".to_owned(),
                                description: Some("Disable for legacy GPUs".to_owned()),
                                checked: false,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(52.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::ToggleSwitch {
                                id: "tog_on".to_owned(),
                                label: "Low-Latency Mode".to_owned(),
                                description: Some("Reduces input lag".to_owned()),
                                checked: true,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(52.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::Slider {
                                id: "sld_vol".to_owned(),
                                label: "Master Output".to_owned(),
                                value: 0.72,
                                value_text: Some("72%".to_owned()),
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fixed(54.0),
                                    ..LayoutProps::default()
                                },
                            },
                        ],
                    },
                ],
            },
        };
        let flat_out = compile_ui(&flat_spec, &flat_light)?;
        assert!(flat_out.layout.warnings.is_empty(), "{:?}", flat_out.layout.warnings);
        assert!(flat_out.contrast.all_passed, "{:?}", flat_out.contrast.warnings);

        // Verify left accent bar pixels in `nav_general` carry `accent_primary` (#2563EB)
        if let Some(nav_btn) = flat_out.layout.find_by_id("nav_general") {
            let px = flat_out.composite.get_pixel(
                (nav_btn.rect.x + 4.0).round() as u32,
                nav_btn.rect.center_y().round() as u32,
            );
            assert!(
                px.0[2] > 200 && px.0[0] < 80,
                "left accent bar on flat left-aligned Secondary button should be accent blue, got {:?}",
                px.0
            );
        }

        // Verify unchecked flat ToggleSwitch track uses cool slate #CBD5E1 (203, 213, 225) with zero warm beige!
        if let Some(tog_off) = flat_out.layout.find_by_id("tog_off") {
            let track_px = flat_out.composite.get_pixel(
                (tog_off.rect.right() - 16.0).round() as u32,
                tog_off.rect.center_y().round() as u32,
            );
            assert!(
                track_px.0[2] >= track_px.0[0],
                "unchecked flat toggle track must be cool slate (#CBD5E1), not warm beige, got {:?}",
                track_px.0
            );
        }

        if let Some(smoke_dir) = std::env::var_os("CRAFT_MICRO_WIDGET_SMOKE_DIR") {
            let dir = std::path::PathBuf::from(smoke_dir);
            std::fs::create_dir_all(&dir)?;
            hud_out.composite.save(dir.join("smoke_02_hud_radar_herostat.png"))?;
            daw_out.composite.save(dir.join("smoke_03_daw_timeline_eq.png"))?;
            flat_out.composite.save(dir.join("smoke_04_flat_sidebar_controls.png"))?;
        }
        Ok(())
    }

    #[test]
    fn svg_safe_subset_validator_checks_forbidden_constructs_and_extracts_groups() {
        // 1. Valid SVG with standard W3C xmlns, defs, style, and two top-level <g id="..."> groups
        let valid_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 240 120" width="240" height="120">
  <defs><linearGradient id="g"><stop offset="0%" stop-color="#fff"/><stop offset="100%" stop-color="#eee"/></linearGradient></defs>
  <g id="layer-bg"><rect x="4" y="4" width="232" height="112" rx="16" fill="url(#g)"/></g>
  <g id="layer-fg"><circle cx="120" cy="60" r="24" fill="#ff7043"/></g>
</svg>"##;
        let rep = validate_svg_safe_subset(valid_svg);
        assert!(rep.valid, "valid SVG must pass: {:?}", rep.issues);
        assert_eq!(rep.view_box, [0.0, 0.0, 240.0, 120.0]);
        assert!((rep.width - 240.0).abs() < 0.01);
        assert!((rep.height - 120.0).abs() < 0.01);
        assert_eq!(rep.top_level_groups, vec!["layer-bg".to_owned(), "layer-fg".to_owned()]);
        assert!(rep.warnings.is_empty());

        // 2. Hard-reject <foreignObject>, <script>, calc(), external http:// / https://
        let bad_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\">\n\
  <foreignObject width=\"50\" height=\"50\"/>\n\
  <script>alert(1)</script>\n\
  <rect width=\"calc(100% - 10px)\" height=\"20\"/>\n\
  <image href=\"https://evil.example/x.png\" width=\"10\" height=\"10\"/>\n\
  <image xlink:href=\"http://insecure.example/y.png\" width=\"10\" height=\"10\"/>\n\
</svg>";
        let bad_rep = validate_svg_safe_subset(bad_svg);
        assert!(!bad_rep.valid);
        assert!(bad_rep.issues.iter().any(|i| i.code == "FORBIDDEN_FOREIGN_OBJECT" && i.line == 2));
        assert!(bad_rep.issues.iter().any(|i| i.code == "FORBIDDEN_SCRIPT" && i.line == 3));
        assert!(bad_rep.issues.iter().any(|i| i.code == "FORBIDDEN_CSS_CALC" && i.line == 4));
        assert!(bad_rep.issues.iter().any(|i| i.code == "FORBIDDEN_EXTERNAL_URL" && i.line == 5));
        assert!(bad_rep.issues.iter().any(|i| i.code == "FORBIDDEN_EXTERNAL_URL" && i.line == 6));

        // 3. `data:image` produces a Warning only (does not hard-reject)
        let warn_svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\" width=\"32\" height=\"32\">\n\
  <image href=\"data:image/png;base64,iVBORw0KGgo=\" width=\"16\" height=\"16\"/>\n\
</svg>";
        let warn_rep = validate_svg_safe_subset(warn_svg);
        assert!(warn_rep.valid, "data:image should warn, not hard-reject: {:?}", warn_rep.issues);
        assert_eq!(warn_rep.warnings.len(), 1);
        assert!(warn_rep.issues.iter().any(|i| i.code == "EMBEDDED_DATA_IMAGE" && i.line == 2));
    }

    #[test]
    fn parametric_svg_template_evaluator_arithmetic_palette_and_size_cap() -> Result<()> {
        let style = chibi_cartoon_pop();
        let tokens = palette_svg_tokens(&style);
        let tpl = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="3" y="3" width="{{w-6}}" height="{{h-6}}" rx="{{r}}" fill="{{bg}}" stroke="{{ink}}" stroke-width="2.5"/>
  <line x1="{{w/2}}" y1="4" x2="{{w*0.5}}" y2="{{h-3.5}}" stroke="{{accent}}" />
  <circle cx="{{w+4}}" cy="{{h/2}}" r="2" fill="{{highlight}}" />
</svg>"##;
        let resolved = eval_svg_template(tpl, 200.0, 50.0, &tokens)?;
        assert!(resolved.contains("viewBox=\"0 0 200 50\""));
        assert!(resolved.contains("width=\"194\" height=\"44\" rx=\"25\""));
        assert!(resolved.contains("x1=\"100\" y1=\"4\" x2=\"100\" y2=\"46.5\""));
        assert!(resolved.contains("cx=\"204\" cy=\"25\""));
        assert!(resolved.contains(&style.palette.bg_primary.to_hex()));
        assert!(resolved.contains(&style.effective_ink_outline_color().to_hex()));
        assert!(resolved.contains(&style.palette.accent_primary.to_hex()));
        assert!(resolved.contains(&style.palette.frame_highlight.to_hex()));

        // Hard 16 KiB size cap enforcement
        let oversized = "a".repeat(MAX_SVG_TEMPLATE_BYTES + 1);
        assert!(eval_svg_template(&oversized, 100.0, 40.0, &tokens).is_err());

        // Reject division by zero & unknown placeholder
        assert!(eval_svg_template("<svg width=\"{{w/0}}\"/>", 100.0, 40.0, &tokens).is_err());
        assert!(eval_svg_template("<svg fill=\"{{nope}}\"/>", 100.0, 40.0, &tokens).is_err());
        Ok(())
    }

    #[test]
    fn svg_raster_lru_cache_eviction_cjk_text_and_layer_split() -> Result<()> {
        use std::sync::Arc;

        // 1. Deterministic LRU eviction test with tight 2-image budget (each 16x16 RGBA = 1024 bytes)
        let mut cache = SvgRasterCache::new(2048);
        let img1 = Arc::new(image::RgbaImage::new(16, 16));
        let img2 = Arc::new(image::RgbaImage::new(16, 16));
        let img3 = Arc::new(image::RgbaImage::new(16, 16));
        cache.insert((1, 16, 16), Arc::clone(&img1));
        cache.insert((2, 16, 16), Arc::clone(&img2));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.current_bytes(), 2048);
        // Touch key 1 so key 2 becomes LRU
        assert!(cache.get((1, 16, 16)).is_some());
        cache.insert((3, 16, 16), Arc::clone(&img3));
        assert_eq!(cache.len(), 2);
        assert!(cache.get((1, 16, 16)).is_some(), "recently touched key 1 should remain");
        assert!(cache.get((2, 16, 16)).is_none(), "least recently used key 2 should be evicted");
        assert!(cache.get((3, 16, 16)).is_some());

        // 2. Live render_svg_to_rgba with CJK text + <feDropShadow> + global cache hit check
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 80" width="240" height="80">
  <defs>
    <filter id="sh" x="-10%" y="-10%" width="120%" height="130%">
      <feDropShadow dx="0" dy="2" stdDeviation="2" flood-color="#4e2b11" flood-opacity="0.25"/>
    </filter>
  </defs>
  <g id="pill_bg" filter="url(#sh)">
    <rect x="10" y="10" width="220" height="56" rx="28" fill="#fff5e0" stroke="#5a3115" stroke-width="3"/>
  </g>
  <g id="pill_label">
    <text x="120" y="45" text-anchor="middle" font-family="Microsoft YaHei, sans-serif" font-size="22" font-weight="700" fill="#4a2511">晴天 14:35</text>
  </g>
</svg>"##;
        let first = render_svg_to_rgba(svg, 240, 80)?;
        let second = render_svg_to_rgba(svg, 240, 80)?;
        assert!(Arc::ptr_eq(&first, &second), "second identical render should hit global LRU cache");
        assert_eq!(first.dimensions(), (240, 80));

        // 3. Layer split verification into unique temp dir
        let split_dir = std::env::temp_dir().join(format!(
            "craft_svg_split_test_{}",
            std::process::id()
        ));
        let manifest = split_svg_layers(svg, &split_dir)?;
        assert_eq!(manifest.canvas_width, 240);
        assert_eq!(manifest.canvas_height, 80);
        assert_eq!(manifest.layers.len(), 2);
        assert!(manifest.composite_png.exists());
        assert!(manifest.ui_bounds_json.exists());
        assert!(manifest.photocraft_recipe_json.exists());
        for layer in &manifest.layers {
            assert!(layer.layer_png.exists());
            assert!(layer.part_svg.exists());
            assert!(layer.bbox[2] > 20 && layer.bbox[3] > 10, "layer {} bbox should be non-empty: {:?}", layer.id, layer.bbox);
        }
        let _ = std::fs::remove_dir_all(&split_dir);
        Ok(())
    }

    #[test]
    fn node_skin_svg_template_and_svg_sprite_stamps_composite_cleanly() -> Result<()> {
        let mut style = chibi_cartoon_pop();
        let sakura_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48">
  <circle cx="24" cy="24" r="18" fill="#ff71a7" stroke="#8c1e4a" stroke-width="3"/>
  <circle cx="24" cy="24" r="6" fill="#ffd942"/>
</svg>"##;
        let badge_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32">
  <polygon points="16,2 20,12 30,12 22,19 25,29 16,23 7,29 10,19 2,12 12,12" fill="#ffcb05" stroke="#5a3115" stroke-width="2"/>
</svg>"##;
        let panel_tpl = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cream" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#fffbf2"/>
      <stop offset="100%" stop-color="#e8c79a"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="{{r}}" fill="url(#cream)" stroke="{{ink}}" stroke-width="3"/>
</svg>"##;

        let cap_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 48" width="24" height="48">
  <path d="M 2,24 C 2,8 14,4 22,6 L 22,42 C 14,44 2,40 2,24 Z" fill="#1cb7ce" stroke="#0b5c6d" stroke-width="2"/>
</svg>"##;

        style.asset_kit.icon_stamps.insert(
            "sakura_icon".to_owned(),
            SpriteStampSpec::from_svg_inline(sakura_svg, AssetAnchor::CenterFill),
        );

        let skin = NodeSkin {
            svg_template: Some(panel_tpl.to_owned()),
            left_cap: Some(SpriteStampSpec::from_svg_inline(cap_svg, AssetAnchor::CenterFill)),
            ornaments: vec![SpriteStampSpec::from_svg_inline(
                badge_svg,
                AssetAnchor::TopRightOutset,
            )],
            ..NodeSkin::default()
        };
        assert!(skin.has_svg_skin());

        let spec = UISpec {
            canvas_width: 480,
            canvas_height: 160,
            backdrop_color: Some(Color::rgb(245, 248, 250)),
            backdrop_vignette: false,
            root: UINode::Panel {
                id: "svg_skinned_panel".to_owned(),
                title: None,
                panel_style: PanelStyle::Elevated,
                nine_slice: false,
                close_button: Some(false),
                skin: Some(skin),
                bubble_tail: BubbleTail::None,
                layout: LayoutProps {
                    width: SizeSpec::Fixed(420.0),
                    height: SizeSpec::Fixed(100.0),
                    padding: Edges::symmetric(14.0, 24.0),
                    ..LayoutProps::default()
                },
                children: vec![UINode::IconSlot { skin: None,
                    id: "svg_slot".to_owned(),
                    rarity: ItemRarity::Common,
                    badge: None,
                    emblem: SlotEmblem::None,
                    label: None,
                    stamp_key: Some("sakura_icon".to_owned()),
                    frame_style: SlotFrameStyle::Borderless,
                    alert_dot: false,
                    contour: None,
                    surface_edge: None,
                    interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                    layout: LayoutProps {
                        width: SizeSpec::Fixed(56.0),
                        height: SizeSpec::Fixed(56.0),
                        ..LayoutProps::default()
                    },
                }],
            },
        };

        let out = compile_ui(&spec, &style)?;
        assert!(out.layout.warnings.is_empty(), "{:?}", out.layout.warnings);

        // Parametric SVG skin MUST render onto 02_base_surface
        let base_px = out.layers.base_surface.pixels().filter(|p| p.0[3] > 200).count();
        assert!(base_px > 20_000, "SVG template panel skin must render onto 02_base_surface (got {base_px})");

        // Caps and ornaments MUST still render onto 05_ornaments
        let orn_px = out.layers.ornaments.pixels().filter(|p| p.0[3] > 100).count();
        assert!(orn_px > 200, "caps + SVG ornaments must render onto 05_ornaments (got {orn_px})");

        // Inline SVG icon stamp MUST render onto 06_components_overlay
        let comp_px = out.layers.components_overlay.pixels().filter(|p| p.0[3] > 100).count();
        assert!(comp_px > 300, "SVG sprite stamp must render onto 06_components_overlay (got {comp_px})");
        Ok(())
    }

    #[test]
    fn v4_widget_upgrades_slot_styles_alert_dot_list_pill_and_bottom_center_tail() -> Result<()> {
        // 1. Legacy JSON omitting all v4 fields deserializes to exact backward-compatible defaults
        let legacy_json = r##"{
            "canvas_width": 400,
            "canvas_height": 200,
            "root": {
                "type": "column",
                "id": "legacy_v4",
                "children": [
                    { "type": "icon_slot", "id": "old_slot" },
                    { "type": "list_item", "id": "old_item", "title": "Quest" }
                ]
            }
        }"##;
        let legacy_spec = UISpec::from_json_str(legacy_json)?;
        if let UINode::Column { children, .. } = &legacy_spec.root {
            if let Some(UINode::IconSlot { frame_style, alert_dot, .. }) = children.first() {
                assert_eq!(*frame_style, SlotFrameStyle::RpgRarity);
                assert!(!*alert_dot);
            }
            if let Some(UINode::ListItem { stamp_key, pill_style, .. }) = children.get(1) {
                assert!(stamp_key.is_none());
                assert!(!*pill_style);
            }
        }

        // 2. Render all 4 SlotFrameStyle modes + alert_dot + ListItem(pill_style + SVG stamp_key) + BubbleTail::BottomCenter
        let mut style = chibi_cartoon_pop();
        let heart_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40">
  <path d="M 20,33 C 16,30 5,21 5,13 C 5,7 9.5,4 14,4 C 17,4 19,6 20,8 C 21,6 23,4 26,4 C 30.5,4 35,7 35,13 C 35,21 24,30 20,33 Z"
        fill="#ff629f" stroke="#8c1e4a" stroke-width="2.2" stroke-linejoin="round"/>
</svg>"##;
        style.asset_kit.icon_stamps.insert(
            "pink_heart".to_owned(),
            SpriteStampSpec::from_svg_inline(heart_svg, AssetAnchor::CenterFill),
        );

        let spec = UISpec {
            canvas_width: 780,
            canvas_height: 360,
            backdrop_color: Some(Color::rgb(245, 240, 232)),
            backdrop_vignette: false,
            root: UINode::Column {
                id: "v4_showcase".to_owned(),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(20.0),
                    gap: 16.0,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Row {
                        id: "slot_row".to_owned(),
                        skin: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(104.0),
                            gap: 16.0,
                            align: Align::Center,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::IconSlot { skin: None,
                                id: "slot_clean_normal".to_owned(),
                                rarity: ItemRarity::Common,
                                badge: None,
                                emblem: SlotEmblem::Ore,
                                label: None,
                                stamp_key: None,
                                frame_style: SlotFrameStyle::CleanCozy,
                                alert_dot: false,
                                contour: None,
                                surface_edge: None,
                                interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(72.0),
                                    height: SizeSpec::Fixed(72.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::IconSlot { skin: None,
                                id: "slot_clean_legend".to_owned(),
                                rarity: ItemRarity::Legendary,
                                badge: None,
                                emblem: SlotEmblem::None,
                                label: None,
                                stamp_key: Some("pink_heart".to_owned()),
                                frame_style: SlotFrameStyle::CleanCozy,
                                alert_dot: false,
                                contour: None,
                                surface_edge: None,
                                interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(72.0),
                                    height: SizeSpec::Fixed(72.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::IconSlot { skin: None,
                                id: "slot_borderless".to_owned(),
                                rarity: ItemRarity::Common,
                                badge: None,
                                emblem: SlotEmblem::None,
                                label: None,
                                stamp_key: Some("pink_heart".to_owned()),
                                frame_style: SlotFrameStyle::Borderless,
                                alert_dot: false,
                                contour: None,
                                surface_edge: None,
                                interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(72.0),
                                    height: SizeSpec::Fixed(72.0),
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::IconSlot { skin: None,
                                id: "slot_arch_alert".to_owned(),
                                rarity: ItemRarity::Common,
                                badge: None,
                                emblem: SlotEmblem::None,
                                label: Some("家园".to_owned()),
                                stamp_key: Some("pink_heart".to_owned()),
                                frame_style: SlotFrameStyle::ArchTab,
                                alert_dot: true,
                                contour: None,
                                surface_edge: None,
                                interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(84.0),
                                    height: SizeSpec::Fixed(96.0),
                                    ..LayoutProps::default()
                                },
                            },
                        ],
                    },
                    UINode::ListItem {
                        id: "quest_pill".to_owned(),
                        title: "小蝴蝶要一个抱抱 (0/3)".to_owned(),
                        subtitle: None,
                        badge_text: None,
                        action_label: None,
                        selected: true,
                        accent: None,
                        emblem: SlotEmblem::None,
                        stamp_key: Some("pink_heart".to_owned()),
                        pill_style: true,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(360.0),
                            height: SizeSpec::Fixed(48.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Panel {
                        id: "center_bubble".to_owned(),
                        title: None,
                        panel_style: PanelStyle::SpeechBubble,
                        nine_slice: false,
                        close_button: Some(false),
                        skin: None,
                        bubble_tail: BubbleTail::BottomCenter,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(380.0),
                            height: SizeSpec::Fixed(56.0),
                            padding: Edges::symmetric(8.0, 18.0),
                            ..LayoutProps::default()
                        },
                        children: vec![UINode::Label {
                            id: "bubble_lbl".to_owned(),
                            text: "【F】使用热腾腾的料理（G切换）".to_owned(),
                            role: LabelRole::Body,
                            align: TextAlign::Center,
                            color_override: None,
                            layout: LayoutProps::default(),
                        }],
                    },
                ],
            },
        };

        // Roundtrip JSON including `bottom_center`, `arch_tab`, `clean_cozy`, `borderless`, `alert_dot`, `pill_style`, `stamp_key`
        let json = spec.to_json_pretty()?;
        assert!(json.contains("\"bottom_center\""));
        assert!(json.contains("\"arch_tab\""));
        assert!(json.contains("\"clean_cozy\""));
        assert!(json.contains("\"borderless\""));
        let _rt = UISpec::from_json_str(&json)?;

        let out = compile_ui(&spec, &style)?;
        assert!(out.layout.warnings.is_empty(), "{:?}", out.layout.warnings);
        assert!(out.contrast.all_passed, "{:?}", out.contrast.warnings);

        // Verify CleanCozy Legendary has bright golden border pixel at top edge while normal CleanCozy does not
        if let Some(leg) = out.layout.find_by_id("slot_clean_legend") {
            let border_px = out.layers.components_overlay.get_pixel(
                leg.rect.center_x().round() as u32,
                (leg.rect.y + 1.5).round() as u32,
            );
            assert!(
                border_px.0[0] > 220 && border_px.0[1] > 180 && border_px.0[2] < 80,
                "CleanCozy Legendary top border should be golden #FFCB05, got {:?}",
                border_px.0
            );
        }

        // Verify Borderless has transparent corner pixel (zero tile box/border!)
        if let Some(bl) = out.layout.find_by_id("slot_borderless") {
            let corner_px = out.layers.components_overlay.get_pixel(
                (bl.rect.x + 1.0).round() as u32,
                (bl.rect.y + 1.0).round() as u32,
            );
            assert_eq!(corner_px.0[3], 0, "Borderless slot must draw zero box/border at corner");
        }

        // Verify ArchTab alert_dot draws vibrant red (#E5322E) badge near top-right corner
        if let Some(arch) = out.layout.find_by_id("slot_arch_alert") {
            let dot_x = (arch.rect.right() - 4.0).round() as u32;
            let dot_y = (arch.rect.y + 4.0).round() as u32;
            let mut red_hits = 0usize;
            for dy in 0..14u32 {
                for dx in 0..14u32 {
                    let px = out.layers.components_overlay.get_pixel(
                        dot_x.saturating_sub(7) + dx,
                        dot_y.saturating_sub(7) + dy,
                    );
                    if px.0[0] > 190 && px.0[1] < 90 && px.0[2] < 90 && px.0[3] > 200 {
                        red_hits += 1;
                    }
                }
            }
            assert!(red_hits > 20, "ArchTab alert_dot must render vibrant red circle at top-right (got {red_hits} red pixels)");
        }

        // Verify BubbleTail::BottomCenter renders pixels centered strictly below bubble bottom edge
        if let Some(bubble) = out.layout.find_by_id("center_bubble") {
            let tail_y = (bubble.rect.bottom() + 6.0) as u32;
            let cx = bubble.rect.center_x() as u32;
            let mut center_hits = 0usize;
            for x in cx.saturating_sub(10)..=(cx + 10) {
                if x < out.layers.components_overlay.width()
                    && tail_y < out.layers.components_overlay.height()
                    && out.layers.components_overlay.get_pixel(x, tail_y).0[3] > 128
                {
                    center_hits += 1;
                }
            }
            assert!(
                center_hits >= 4,
                "BubbleTail::BottomCenter should render centered tail pixels below bubble edge (got {center_hits})"
            );
        }

        if let Some(smoke_dir) = std::env::var_os("CRAFT_V4_SMOKE_DIR") {
            let dir = std::path::PathBuf::from(smoke_dir);
            std::fs::create_dir_all(&dir)?;
            out.composite.save(dir.join("v4_widgets_smoke.png"))?;
        }
        Ok(())
    }

    #[test]
    fn retina_2x_preserves_grain_scale_zero_borders_v2_color_policy_and_export_metadata() -> Result<()> {
        let mut style = xianxia_chibi();
        style.hierarchy.color_policy_version = 2;
        style.hierarchy.luminance_key = Some(LuminanceKey::HighKeySunlit);
        // Set body_size = 14.0 (< 18.0 threshold at 1x, becomes 28.0 >= 18.0 when scaled 2x!)
        style.typography.body_size = 14.0;
        style.surface.grain_scale = 1.25;

        // 1) scale_style_for_preview: grain_scale multiplies by s (not divides), and 0.0 borders stay 0.0
        let scaled_2x = crate::baker::scale_style_for_preview(&style, 2.0);
        assert!(
            (scaled_2x.surface.grain_scale - 2.5).abs() < 1e-4,
            "grain_scale must multiply by scale (expected 2.5, got {})",
            scaled_2x.surface.grain_scale
        );
        let mut zero_border_style = style.clone();
        zero_border_style.geometry.outer_border_width = 0.0;
        zero_border_style.lighting.bevel_width = 0.0;
        let scaled_zero = crate::baker::scale_style_for_preview(&zero_border_style, 2.0);
        assert_eq!(scaled_zero.geometry.outer_border_width, 0.0);
        assert_eq!(scaled_zero.lighting.bevel_width, 0.0);

        // 2) color_policy_version = 2 resolution must be identical at 1x and 2x!
        let bg = style.palette.bg_primary;
        let btn_1x = resolve_button_style_v2(
            ButtonVariant::Primary,
            InteractionState::Normal,
            bg,
            &style,
        );
        let btn_2x = resolve_button_style_v2_scaled(
            ButtonVariant::Primary,
            InteractionState::Normal,
            bg,
            &scaled_2x,
            2.0,
        );
        assert_eq!(btn_1x.fill_mid, btn_2x.fill_mid);
        assert_eq!(btn_1x.text_fg, btn_2x.text_fg);
        assert_eq!(btn_1x.text_stroke, btn_2x.text_stroke);
        assert_eq!(btn_1x.text_stroke_px, btn_2x.text_stroke_px);

        let tab_1x = crate::layout::effective_tab_style_v2(true, bg, &style);
        let tab_2x = crate::layout::effective_tab_style_v2_scaled(true, bg, &scaled_2x, 2.0);
        assert_eq!(tab_1x.text_fg, tab_2x.text_fg);
        assert_eq!(tab_1x.text_stroke, tab_2x.text_stroke);

        // Dark theme v2 title banner compiles cleanly at both 1x and 2x
        let mut dark_v2 = dark_fantasy_gold();
        dark_v2.hierarchy.color_policy_version = 2;
        dark_v2.hierarchy.luminance_key = Some(LuminanceKey::LowKeyLuminous);
        let dark_spec = sample_dialog_spec(&dark_v2);
        let dark_out_2x = compile_ui_scaled(&dark_spec, &dark_v2, 2.0)?;
        assert_eq!(dark_out_2x.composite.width(), dark_spec.canvas_width * 2);
        assert_eq!(dark_out_2x.composite.height(), dark_spec.canvas_height * 2);

        // 3) compile_ui_scaled(..., 2.0) + export_layered_output metadata
        let spec = xianxia_chibi_dialog_spec(&style);
        let out_1x = compile_ui_scaled(&spec, &style, 1.0)?;
        let out_2x = compile_ui_scaled(&spec, &style, 2.0)?;
        assert_eq!(out_1x.nine_slice.scale, 1.0);
        assert_eq!(out_2x.nine_slice.scale, 2.0);
        assert_eq!(
            out_2x.nine_slice.unity_border, out_1x.nine_slice.unity_border,
            "1x logical unity_border must stay backward-compatible"
        );
        let scaled_unity = out_2x.nine_slice.scaled_unity_border;
        assert_eq!(
            scaled_unity,
            Some([
                out_1x.nine_slice.unity_border[0] * 2,
                out_1x.nine_slice.unity_border[1] * 2,
                out_1x.nine_slice.unity_border[2] * 2,
                out_1x.nine_slice.unity_border[3] * 2,
            ])
        );
        assert!(out_2x.nine_slice.scaled_godot_patch_margin.is_some());
        assert!(out_2x.nine_slice.scaled_unreal_slate_margin.is_some());

        // Verify ui_bounds.json carries scale + physical pixel dimensions
        let tmp_dir = std::env::temp_dir().join(format!(
            "craft_ui_retina_2x_{}",
            std::process::id()
        ));
        let manifest = export_layered_output(&out_2x, &tmp_dir, "retina_test")?;
        let bounds_raw = std::fs::read_to_string(&manifest.ui_bounds_json)?;
        let bounds: UiBoundsManifest = serde_json::from_str(&bounds_raw)?;
        assert_eq!(bounds.scale, 2.0);
        assert_eq!(bounds.canvas_width, spec.canvas_width);
        assert_eq!(bounds.canvas_height, spec.canvas_height);
        assert_eq!(bounds.pixel_width, spec.canvas_width * 2);
        assert_eq!(bounds.pixel_height, spec.canvas_height * 2);
        let _ = std::fs::remove_dir_all(&tmp_dir);

        // 4) Unified 3x scale clamp works (not clamped at 2.0)
        let small_spec = UISpec {
            canvas_width: 120,
            canvas_height: 80,
            backdrop_color: Some(Color::rgb(240, 235, 224)),
            backdrop_vignette: false,
            root: UINode::Button { skin: None, visible_label: None,
                id: "b3".to_owned(),
                label: "OK".to_owned(),
                variant: ButtonVariant::Primary,
                state: InteractionState::Normal,
                widget_state: None,
                contour: None,
                surface_edge: None,
                text_align: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    ..LayoutProps::default()
                },
            },
        };
        let out_3x = compile_ui_scaled(&small_spec, &style, 3.0)?;
        assert_eq!(out_3x.composite.width(), 360);
        assert_eq!(out_3x.composite.height(), 240);
        assert_eq!(out_3x.nine_slice.scale, 3.0);
        Ok(())
    }

    #[test]
    fn svg_safe_subset_hardening_blocks_bypass_vectors_and_escapes_tokens() {
        let vectors = [
            (
                "namespaced_script",
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:svg="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><svg:script>alert(1)</svg:script></svg>"#,
                "FORBIDDEN_SCRIPT",
            ),
            (
                "namespaced_foreign_object",
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:x="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><x:foreignObject width="10" height="10"/></svg>"#,
                "FORBIDDEN_FOREIGN_OBJECT",
            ),
            (
                "doctype_dtd",
                r#"<!DOCTYPE svg [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="10" height="10"/></svg>"#,
                "XML_PARSE_ERROR",
            ),
            (
                "event_handler_onclick",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="10" height="10" onclick="alert(1)"/></svg>"#,
                "FORBIDDEN_EVENT_HANDLER",
            ),
            (
                "file_uri",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><a href="file:///etc/passwd"><rect width="10" height="10"/></a></svg>"#,
                "FORBIDDEN_EXTERNAL_URL",
            ),
            (
                "ftp_uri",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><a href="ftp://evil.example/a"><rect width="10" height="10"/></a></svg>"#,
                "FORBIDDEN_EXTERNAL_URL",
            ),
            (
                "protocol_relative_uri",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><a href="//evil.example/payload"><rect width="10" height="10"/></a></svg>"#,
                "FORBIDDEN_EXTERNAL_URL",
            ),
            (
                "javascript_uri",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><a href="&#x6a;avascript:alert(1)"><rect width="10" height="10"/></a></svg>"#,
                "FORBIDDEN_JAVASCRIPT_URI",
            ),
            (
                "image_local_file_href",
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><image href="secret.png" width="16" height="16"/></svg>"#,
                "FORBIDDEN_IMAGE_HREF",
            ),
        ];

        for (label, svg, expected_code) in vectors {
            let report = validate_svg_safe_subset(svg);
            assert!(!report.valid, "{label} MUST fail safe subset validation");
            assert!(
                report.issues.iter().any(|i| i.code == expected_code),
                "{label} expected issue code `{expected_code}`, got {:?}",
                report.issues
            );
        }

        // data:image/ inside <image> stays a warning (not an error)
        let data_img_svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><image href="data:image/png;base64,AAAA" width="16" height="16"/></svg>"#;
        let data_rep = validate_svg_safe_subset(data_img_svg);
        assert!(data_rep.valid, "data:image/ should be warning-only: {:?}", data_rep.issues);
        assert!(data_rep.issues.iter().any(|i| i.code == "EMBEDDED_DATA_IMAGE"));

        // Template token XML attribute escaping eliminates injection
        let mut tokens = std::collections::BTreeMap::new();
        tokens.insert(
            "label".to_owned(),
            r#"" onclick="alert(1)" <script>&'"#.to_owned(),
        );
        let tpl = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 32"><rect width="64" height="32" id="{{label}}"/></svg>"#;
        let evaluated = eval_svg_template(tpl, 64.0, 32.0, &tokens);
        assert!(evaluated.is_ok());
        if let Ok(svg_out) = evaluated {
            assert!(svg_out.contains("&quot;"));
            assert!(svg_out.contains("&apos;"));
            assert!(svg_out.contains("&lt;script&gt;"));
            let rep = validate_svg_safe_subset(&svg_out);
            assert!(rep.valid, "escaped template output must remain valid safe SVG: {:?}", rep.issues);
        }

        // Max dim cap 4096 enforced in render_svg_to_rgba
        let tiny_ok = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" fill="#fff"/></svg>"##;
        assert!(render_svg_to_rgba(tiny_ok, 4097, 16).is_err());

        // Unsafe InlineSvg stamp & NodeSkin SVG template are rejected cleanly before rasterization
        let unsafe_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:svg="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><svg:script>alert(1)</svg:script><rect width="32" height="32" fill="#f00"/></svg>"##;
        let stamp = SpriteStampSpec::from_svg_inline(unsafe_svg, AssetAnchor::CenterFill);
        assert!(stamp.resolve_image().is_none(), "unsafe SVG stamp must be rejected");

        let layer_res = LayerBuffer::new(64, 64);
        assert!(layer_res.is_ok());
        if let Ok(mut layer) = layer_res {
            let skin = NodeSkin {
                svg_template: Some(unsafe_svg.to_owned()),
                ..NodeSkin::default()
            };
            let style = chibi_cartoon_pop();
            assert!(
                !composite_node_svg_skin(&mut layer, Rect::new(0.0, 0.0, 64.0, 64.0), &skin, &style),
                "unsafe NodeSkin SVG template must be rejected"
            );
        }
    }

    #[test]
    fn style_dna_validate_rejects_non_finite_numeric_fields() {
        let base = xianxia_chibi();
        assert!(base.validate().is_ok());

        let mut nan_title = base.clone();
        nan_title.typography.title_size = f32::NAN;
        assert!(nan_title.validate().is_err());

        let mut inf_body = base.clone();
        inf_body.typography.body_size = f32::INFINITY;
        assert!(inf_body.validate().is_err());

        let mut nan_grain = base.clone();
        nan_grain.surface.grain_scale = f32::NAN;
        assert!(nan_grain.validate().is_err());

        let mut neg_inf_rad = base;
        neg_inf_rad.geometry.corner_radius = f32::NEG_INFINITY;
        assert!(neg_inf_rad.validate().is_err());
    }

    #[test]
    fn layout_memoizes_deep_tree_and_handles_overflow_with_fill_sibling() -> Result<()> {
        let style = chibi_cartoon_pop();

        // 1) Deep 26-level alternating Column/Row tree would take O(2^26) without memoization!
        let mut node = UINode::Label {
            id: "leaf".to_owned(),
            text: "Deep".to_owned(),
            role: LabelRole::Title,
            align: TextAlign::Center,
            color_override: None,
            layout: LayoutProps::default(),
        };
        for depth in 0..26 {
            node = if depth % 2 == 0 {
                UINode::Column {
                    id: format!("c_{depth}"),
                    layout: LayoutProps::default(),
                    children: vec![node],
                }
            } else {
                UINode::Row {
                    id: format!("r_{depth}"),
                    skin: None,
                    layout: LayoutProps::default(),
                    children: vec![node],
                }
            };
        }
        let deep_spec = UISpec {
            canvas_width: 400,
            canvas_height: 200,
            backdrop_color: None,
            backdrop_vignette: false,
            root: node,
        };
        let fonts = FontEngine::from_typography(&style.typography, &style.name);
        let t0 = std::time::Instant::now();
        let deep_layout = solve_layout(&deep_spec, &style, &fonts);
        assert!(
            t0.elapsed().as_millis() < 500,
            "memoized deep layout should complete rapidly, took {:?}",
            t0.elapsed()
        );
        assert!(deep_layout.find_by_id("leaf").is_some());

        // 2) Overflow in Row that also contains a Fill sibling: non-fill siblings shrink cleanly!
        let overflow_spec = UISpec {
            canvas_width: 200,
            canvas_height: 60,
            backdrop_color: None,
            backdrop_vignette: false,
            root: UINode::Row {
                id: "row".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    gap: 0.0,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Button { skin: None, visible_label: None,
                        id: "fixed_a".to_owned(),
                        label: "A".to_owned(),
                        variant: ButtonVariant::Primary,
                        state: InteractionState::Normal,
                        widget_state: None,
                        contour: None,
                        surface_edge: None,
                        text_align: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(120.0),
                            height: SizeSpec::Fixed(40.0),
                            min_width: 60.0,
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Button { skin: None, visible_label: None,
                        id: "fixed_b".to_owned(),
                        label: "B".to_owned(),
                        variant: ButtonVariant::Secondary,
                        state: InteractionState::Normal,
                        widget_state: None,
                        contour: None,
                        surface_edge: None,
                        text_align: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(120.0),
                            height: SizeSpec::Fixed(40.0),
                            min_width: 60.0,
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Button { skin: None, visible_label: None,
                        id: "fill_c".to_owned(),
                        label: "C".to_owned(),
                        variant: ButtonVariant::Ghost,
                        state: InteractionState::Normal,
                        widget_state: None,
                        contour: None,
                        surface_edge: None,
                        text_align: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(40.0),
                            min_width: 20.0,
                            ..LayoutProps::default()
                        },
                    },
                ],
            },
        };
        let ov_layout = solve_layout(&overflow_spec, &style, &fonts);
        assert!(ov_layout.warnings.is_empty(), "shrunk overflow must not overlap: {:?}", ov_layout.warnings);
        let a = ov_layout.find_by_id("fixed_a").map(|n| n.rect);
        let b = ov_layout.find_by_id("fixed_b").map(|n| n.rect);
        let c = ov_layout.find_by_id("fill_c").map(|n| n.rect);
        if let (Some(ra), Some(rb), Some(rc)) = (a, b, c) {
            assert!(ra.width >= 59.9 && rb.width >= 59.9 && rc.width >= 19.9);
            assert!(
                (ra.width + rb.width + rc.width - 200.0).abs() < 1.5,
                "row children should fit cleanly within 200px, got {:.1}+{:.1}+{:.1}",
                ra.width,
                rb.width,
                rc.width
            );
        } else {
            return Err(ComposerError::InvalidSpec {
                node_id: "row".to_owned(),
                reason: "missing row children".to_owned(),
            });
        }
        Ok(())
    }

    #[test]
    fn stamp_png_cache_invalidates_on_disk_edit_and_premultiplied_bilinear_avoids_dark_fringe() -> Result<()> {
        let tmp_path = std::env::temp_dir().join(format!(
            "craft_stamp_cache_test_{}.png",
            std::process::id()
        ));
        let red_img = image::RgbaImage::from_pixel(8, 8, image::Rgba([240, 20, 20, 255]));
        red_img.save(&tmp_path)?;

        let stamp = SpriteStampSpec::from_path(tmp_path.display().to_string(), AssetAnchor::CenterFill);
        let first = stamp.resolve_image();
        assert!(first.is_some());
        if let Some(img1) = first {
            assert!(img1.get_pixel(4, 4).0[0] > 200);
        }

        // Overwrite the exact same file path with different dimensions/bytes (green 12x12)
        let green_img = image::RgbaImage::from_pixel(12, 12, image::Rgba([20, 230, 40, 255]));
        green_img.save(&tmp_path)?;
        let second = stamp.resolve_image();
        let _ = std::fs::remove_file(&tmp_path);
        assert!(second.is_some());
        if let Some(img2) = second {
            assert_eq!(img2.width(), 12);
            assert!(
                img2.get_pixel(6, 6).0[1] > 200 && img2.get_pixel(6, 6).0[0] < 60,
                "disk overwrite must invalidate PNG cache, got {:?}",
                img2.get_pixel(6, 6).0
            );
        }

        // Premultiplied bilinear sampling check: white interior bordered by transparent black (0,0,0,0)
        // composited onto white background must NOT produce dark fringe!
        let mut sprite = image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 0, 0]));
        for y in 2..6 {
            for x in 2..6 {
                sprite.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            }
        }
        let inline = SpriteStampSpec::from_rgba(std::sync::Arc::new(sprite), AssetAnchor::CenterFill);
        let mut dst = LayerBuffer::new(24, 24)?;
        dst.pixels.fill([1.0, 1.0, 1.0, 1.0]);
        let ok = composite_stamp_into_layer(&mut dst, Rect::new(0.0, 0.0, 24.0, 24.0), &inline, 1.0);
        assert!(ok);
        let min_luma = dst
            .pixels
            .iter()
            .map(|p| p[0].min(p[1]).min(p[2]))
            .fold(1.0_f32, f32::min);
        assert!(
            min_luma > 0.98,
            "premultiplied bilinear sampling of white sprite over white must not create dark fringe (min_luma={min_luma:.4})"
        );
        Ok(())
    }

    #[test]
    fn linter_penalizes_empty_anchor_overlay_screen() -> Result<()> {
        let style = chibi_cartoon_pop();
        let empty_spec = UISpec {
            canvas_width: 800,
            canvas_height: 450,
            backdrop_color: Some(Color::rgb(240, 235, 224)),
            backdrop_vignette: false,
            root: UINode::AnchorOverlay {
                id: "empty_root".to_owned(),
                layout: LayoutProps::default(),
                items: vec![],
            },
        };
        let fonts = FontEngine::from_typography(&style.typography, &style.name);
        let layout = solve_layout(&empty_spec, &style, &fonts);
        let contrast = evaluate_contrast(&empty_spec, &style);
        let report = evaluate_aesthetics(&empty_spec, &style, &layout, &contrast);
        assert!(!report.has_focal_point, "empty screen must not claim has_focal_point");
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.code == "EMPTY_SCREEN" && i.severity == LintSeverity::Error),
            "empty AnchorOverlay must emit EMPTY_SCREEN error, got {:?}",
            report.issues
        );
        assert!(
            report.overall_score <= 60,
            "empty screen must be heavily penalized, got score {}",
            report.overall_score
        );
        Ok(())
    }
}
