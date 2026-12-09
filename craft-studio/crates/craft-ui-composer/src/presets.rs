use crate::asset_kit::AssetKit;
use crate::color::Color;
use crate::spec::{
    Align, BubbleTail, ButtonVariant, Edges, InteractionState, ItemRarity, Justify, LabelRole,
    LayoutProps, PanelStyle, ProgressStyle, SizeSpec, SlotEmblem, TextAlign, UINode, UISpec,
};
use crate::style_dna::{
    BevelProfile, CornerStyle, GeometryGrammar, HeroCrownStyle, LightingRecipe, OrnamentKind,
    PaletteTokens, StrokeGrammar, StyleDNA, SurfaceKind, SurfaceMaterial, TypographyStyle,
    VisualBudget, VisualHierarchyRules,
};

/// Return all 7 commercial-grade built-in `StyleDNA` presets (including 4 calibrated from the user's 10 UI references).
pub fn builtin_styles() -> Vec<StyleDNA> {
    vec![
        dark_fantasy_gold(),
        scifi_mecha_neon(),
        stylized_glass_rpg(),
        xianxia_chibi(),
        wuxia_ink(),
        vintage_emerald_rpg(),
        chibi_cartoon_pop(),
    ]
}

/// Return the canonical names of all built-in `StyleDNA` presets.
pub fn list_presets() -> Vec<&'static str> {
    vec![
        "dark_fantasy_gold",
        "scifi_mecha_neon",
        "stylized_glass_rpg",
        "xianxia_chibi",
        "wuxia_ink",
        "vintage_emerald_rpg",
        "chibi_cartoon_pop",
    ]
}

/// Look up a built-in `StyleDNA` preset by name (case-insensitive).
pub fn style_by_name(name: &str) -> Option<StyleDNA> {
    let key = name.trim().to_ascii_lowercase();
    builtin_styles()
        .into_iter()
        .find(|s| s.name.to_ascii_lowercase() == key)
}

/// Preset 1: `dark_fantasy_gold`
/// Dark RPG carved slate + antique brushed gold chisel double-bevel frame + filigree diamond ornaments
/// + warm rim catch-lights + deep inner cavity AO.
pub fn dark_fantasy_gold() -> StyleDNA {
    StyleDNA { reference_images: Vec::new(),
        name: "dark_fantasy_gold".to_owned(),
        description: "Dark RPG carved slate with antique burnished gold chisel frame, filigree diamond crests, warm rim highlights, and deep inner AO.".to_owned(),
        palette: PaletteTokens {
            bg_primary: Color::rgb(22, 24, 31),
            bg_secondary: Color::rgb(14, 16, 22),
            surface_elevated: Color::rgb(37, 34, 40),
            frame_outer: Color::rgb(186, 141, 58),
            frame_inner: Color::rgb(104, 76, 30),
            frame_highlight: Color::rgb(250, 224, 152),
            accent_primary: Color::rgb(204, 142, 44),
            accent_secondary: Color::rgb(148, 44, 52),
            accent_glow: Color::rgb(255, 196, 78),
            text_primary: Color::rgb(245, 236, 215),
            text_secondary: Color::rgb(198, 183, 154),
            text_disabled: Color::rgb(116, 108, 94),
            shadow_color: Color::rgb(5, 4, 6),
            danger: Color::rgb(198, 48, 58),
            success: Color::rgb(66, 168, 102),
        },
        geometry: GeometryGrammar {
            corner_style: CornerStyle::GothicArch,
            corner_radius: 11.0,
            outer_border_width: 5.5,
            inner_border_width: 1.5,
            inner_inset: 3.0,
            ornament: OrnamentKind::FiligreeDiamond,
            ornament_size: 10.5,
            ink_outline_width: 0.0,
            ink_outline_color: None,
            stroke_grammar: StrokeGrammar::Default,
        },
        surface: SurfaceMaterial {
            kind: SurfaceKind::CarvedStone,
            grain_strength: 0.72,
            grain_scale: 1.05,
            gradient_top_boost: 0.14,
            gradient_bottom_shade: 0.22,
            seed: 4201,
        },
        lighting: LightingRecipe {
            light_azimuth_deg: -135.0,
            light_elevation_deg: 48.0,
            bevel_width: 8.5,
            bevel_height: 3.4,
            bevel_profile: BevelProfile::Chisel,
            metallic: 0.88,
            roughness: 0.25,
            specular_strength: 1.18,
            rim_light_strength: 0.96,
            inner_ao_strength: 0.80,
            outer_glow_radius: 7.0,
            outer_glow_strength: 0.24,
            drop_shadow_offset: [0.0, 6.0],
            drop_shadow_blur: 11.0,
            drop_shadow_opacity: 0.78,
        },
        typography: TypographyStyle {
            font_path: None,
            title_font_path: None,
            title_size: 22.0,
            body_size: 14.5,
            label_size: 12.5,
            text_shadow_offset: [1.4, 1.8],
            text_outline_width: 0.85,
        },
        hierarchy: VisualHierarchyRules {
            hero_crown: HeroCrownStyle::ScrollRibbon,
            close_button_straddle: true,
            subpanel_border_scale: 0.30,
            subpanel_ink_scale: 0.0,
            subpanel_shadow_enabled: false,
            ..VisualHierarchyRules::default()
        },
        asset_kit: AssetKit::default(),
    }
}

/// Preset 2: `scifi_mecha_neon`
/// Chamfered carbon-weave armored hull + stepped brushed titanium bevel + cyan/amber neon tech notches
/// + sharp directional specular glint + plasma energy glow.
pub fn scifi_mecha_neon() -> StyleDNA {
    StyleDNA { reference_images: Vec::new(),
        name: "scifi_mecha_neon".to_owned(),
        description: "Chamfered carbon-weave armored mecha hull with brushed titanium stepped bevels, cyan neon tech notches, and crisp telemetry accents.".to_owned(),
        palette: PaletteTokens {
            bg_primary: Color::rgb(14, 22, 34),
            bg_secondary: Color::rgb(9, 15, 24),
            surface_elevated: Color::rgb(23, 37, 54),
            frame_outer: Color::rgb(94, 120, 146),
            frame_inner: Color::rgb(42, 63, 84),
            frame_highlight: Color::rgb(186, 232, 255),
            accent_primary: Color::rgb(0, 200, 232),
            accent_secondary: Color::rgb(255, 160, 32),
            accent_glow: Color::rgb(44, 242, 255),
            text_primary: Color::rgb(236, 248, 255),
            text_secondary: Color::rgb(154, 188, 212),
            text_disabled: Color::rgb(90, 110, 128),
            shadow_color: Color::rgb(2, 6, 12),
            danger: Color::rgb(228, 56, 68),
            success: Color::rgb(46, 212, 138),
        },
        geometry: GeometryGrammar {
            corner_style: CornerStyle::Chamfer,
            corner_radius: 14.0,
            outer_border_width: 4.5,
            inner_border_width: 1.4,
            inner_inset: 2.5,
            ornament: OrnamentKind::TechNotches,
            ornament_size: 9.5,
            ink_outline_width: 0.0,
            ink_outline_color: None,
            stroke_grammar: StrokeGrammar::Default,
        },
        surface: SurfaceMaterial {
            kind: SurfaceKind::CarbonWeave,
            grain_strength: 0.42,
            grain_scale: 1.0,
            gradient_top_boost: 0.13,
            gradient_bottom_shade: 0.16,
            seed: 7702,
        },
        lighting: LightingRecipe {
            light_azimuth_deg: -128.0,
            light_elevation_deg: 54.0,
            bevel_width: 7.0,
            bevel_height: 2.8,
            bevel_profile: BevelProfile::Stepped,
            metallic: 0.84,
            roughness: 0.21,
            specular_strength: 1.25,
            rim_light_strength: 0.94,
            inner_ao_strength: 0.66,
            outer_glow_radius: 10.0,
            outer_glow_strength: 0.42,
            drop_shadow_offset: [0.0, 5.0],
            drop_shadow_blur: 10.0,
            drop_shadow_opacity: 0.72,
        },
        typography: TypographyStyle {
            font_path: None,
            title_font_path: None,
            title_size: 22.0,
            body_size: 14.5,
            label_size: 12.5,
            text_shadow_offset: [1.0, 1.5],
            text_outline_width: 0.70,
        },
        hierarchy: VisualHierarchyRules {
            hero_crown: HeroCrownStyle::None,
            close_button_straddle: false,
            subpanel_border_scale: 0.32,
            subpanel_ink_scale: 0.0,
            subpanel_shadow_enabled: false,
            ..VisualHierarchyRules::default()
        },
        asset_kit: AssetKit::default(),
    }
}

/// Preset 3: `stylized_glass_rpg`
/// Translucent frosted sapphire glass + pearlescent luminous inner border + soft diagonal sheen
/// + radiant glow bars + vibrant RPG accents.
pub fn stylized_glass_rpg() -> StyleDNA {
    StyleDNA { reference_images: Vec::new(),
        name: "stylized_glass_rpg".to_owned(),
        description: "Translucent frosted glass RPG interface with pearlescent rounded rims, diagonal crystal sheen, luminous glow bars, and vibrant accents.".to_owned(),
        palette: PaletteTokens {
            bg_primary: Color::rgba(28, 40, 72, 218),
            bg_secondary: Color::rgba(17, 26, 52, 224),
            surface_elevated: Color::rgba(42, 60, 104, 228),
            frame_outer: Color::rgb(178, 210, 255),
            frame_inner: Color::rgb(104, 144, 206),
            frame_highlight: Color::rgb(255, 255, 255),
            accent_primary: Color::rgb(78, 138, 255),
            accent_secondary: Color::rgb(245, 184, 65),
            accent_glow: Color::rgb(122, 204, 255),
            text_primary: Color::rgb(248, 252, 255),
            text_secondary: Color::rgb(192, 212, 242),
            text_disabled: Color::rgb(124, 142, 174),
            shadow_color: Color::rgb(6, 11, 28),
            danger: Color::rgb(218, 66, 98),
            success: Color::rgb(58, 198, 138),
        },
        geometry: GeometryGrammar {
            corner_style: CornerStyle::Rounded,
            corner_radius: 16.0,
            outer_border_width: 3.2,
            inner_border_width: 1.4,
            inner_inset: 2.5,
            ornament: OrnamentKind::GlowBars,
            ornament_size: 10.0,
            ink_outline_width: 0.0,
            ink_outline_color: None,
            stroke_grammar: StrokeGrammar::Default,
        },
        surface: SurfaceMaterial {
            kind: SurfaceKind::FrostedGlass,
            grain_strength: 0.56,
            grain_scale: 1.0,
            gradient_top_boost: 0.20,
            gradient_bottom_shade: 0.14,
            seed: 9103,
        },
        lighting: LightingRecipe {
            light_azimuth_deg: -130.0,
            light_elevation_deg: 58.0,
            bevel_width: 6.5,
            bevel_height: 2.2,
            bevel_profile: BevelProfile::Round,
            metallic: 0.36,
            roughness: 0.14,
            specular_strength: 1.32,
            rim_light_strength: 1.06,
            inner_ao_strength: 0.44,
            outer_glow_radius: 11.0,
            outer_glow_strength: 0.48,
            drop_shadow_offset: [0.0, 6.0],
            drop_shadow_blur: 12.0,
            drop_shadow_opacity: 0.56,
        },
        typography: TypographyStyle {
            font_path: None,
            title_font_path: None,
            title_size: 22.0,
            body_size: 14.5,
            label_size: 12.5,
            text_shadow_offset: [0.8, 1.4],
            text_outline_width: 0.60,
        },
        hierarchy: VisualHierarchyRules {
            hero_crown: HeroCrownStyle::None,
            close_button_straddle: true,
            subpanel_border_scale: 0.28,
            subpanel_ink_scale: 0.0,
            subpanel_shadow_enabled: false,
            ..VisualHierarchyRules::default()
        },
        asset_kit: AssetKit::default(),
    }
}

/// Preset 4: `xianxia_chibi` (StyleDNA v2 — calibrated from user's Q-version Xianxia references)
/// Warm honey rice-paper parchment + sculpted curved cedar-wood & jade eave crown (`飞檐木框`)
/// + peach-blossom corner sprigs + straddling coral `×` close badge + warm chestnut ink (`#5C3E2A`)
/// + de-weighted cream inner SectionCards + warm caramel progress troughs + imperial gold primary CTA.
pub fn xianxia_chibi() -> StyleDNA {
    StyleDNA { reference_images: Vec::new(),
        name: "xianxia_chibi".to_owned(),
        description: "Calibrated Chinese Q-version Xianxia UI with sculpted wooden roof eave crown, peach-blossom sprigs, warm honey rice paper, chestnut ink contours, de-weighted cream subcards, and bamboo-jade plaques.".to_owned(),
        palette: PaletteTokens {
            bg_primary: Color::rgb(250, 244, 230),       // #FAF4E6 Warm honey rice paper
            bg_secondary: Color::rgb(239, 229, 206),     // #EFE5CE Soft aged scroll well
            surface_elevated: Color::rgb(63, 111, 91),   // #3F6F5B Rich bamboo-jade plaque
            frame_outer: Color::rgb(162, 112, 68),       // #A27044 Warm sculpted cedar-wood frame
            frame_inner: Color::rgb(214, 160, 72),       // #D6A048 Antique imperial gold inner trim
            frame_highlight: Color::rgb(255, 250, 234),  // #FFFAEA Warm ivory silk highlight
            accent_primary: Color::rgb(240, 185, 68),    // #F0B944 Imperial dragon gold CTA
            accent_secondary: Color::rgb(66, 118, 96),   // #427660 Bamboo celadon accent
            accent_glow: Color::rgb(252, 218, 126),      // #FCDA7E Warm sunlit honey halo
            text_primary: Color::rgb(64, 44, 30),        // #402C1E Warm deep espresso-chestnut ink
            text_secondary: Color::rgb(106, 78, 56),     // #6A4E38 Warm sepia umber ink
            text_disabled: Color::rgb(122, 108, 92),     // #7A6C5C Weathered paper-ink
            shadow_color: Color::rgb(78, 56, 38),        // #4E3826 Soft warm wood shadow
            danger: Color::rgb(214, 84, 58),             // #D6543A Warm coral-vermilion seal red
            success: Color::rgb(64, 138, 96),            // #408A60 Spirit jade green
        },
        geometry: GeometryGrammar {
            corner_style: CornerStyle::Rounded,
            corner_radius: 18.0,
            outer_border_width: 5.4,
            inner_border_width: 1.5,
            inner_inset: 2.4,
            ornament: OrnamentKind::RuyiClouds,
            ornament_size: 9.2,
            ink_outline_width: 2.3,
            ink_outline_color: Some(Color::rgb(92, 62, 42)), // #5C3E2A Warm chestnut ink (not harsh black!)
            stroke_grammar: StrokeGrammar::Default,
        },
        surface: SurfaceMaterial {
            kind: SurfaceKind::RicePaper,
            grain_strength: 0.68,
            grain_scale: 1.0,
            gradient_top_boost: 0.04,
            gradient_bottom_shade: 0.05,
            seed: 8808,
        },
        lighting: LightingRecipe {
            light_azimuth_deg: -132.0,
            light_elevation_deg: 56.0,
            bevel_width: 5.8,
            bevel_height: 1.8,
            bevel_profile: BevelProfile::Pillow,
            metallic: 0.20,
            roughness: 0.44,
            specular_strength: 0.38,
            rim_light_strength: 0.52,
            inner_ao_strength: 0.16,
            outer_glow_radius: 5.5,
            outer_glow_strength: 0.10,
            drop_shadow_offset: [0.0, 5.0],
            drop_shadow_blur: 9.0,
            drop_shadow_opacity: 0.30,
        },
        typography: TypographyStyle {
            font_path: None,
            title_font_path: None,
            title_size: 26.0,
            body_size: 15.0,
            label_size: 12.5,
            text_shadow_offset: [0.8, 1.3],
            text_outline_width: 1.15,
        },
        hierarchy: VisualHierarchyRules {
            hero_crown: HeroCrownStyle::XianxiaEave,
            close_button_straddle: true,
            subpanel_border_scale: 0.25,
            subpanel_ink_scale: 0.0,
            subpanel_shadow_enabled: false,
            subpanel_dashed_stitch: false,
            warm_trough_color: Some(Color::rgb(122, 92, 68)),
            dotted_section_dividers: true,
            max_primary_ctas: 1,
            target_whitespace_min: 0.16,
            target_whitespace_max: 0.62,
            visual_budget: VisualBudget::default(),
            color_policy_version: 0,
            luminance_key: None,
            shadow_material: None,
            ..VisualHierarchyRules::default()
        },
        asset_kit: AssetKit::default(),
    }
}

/// Preset 5: `wuxia_ink` (Calibrated from user references `110717.png` & `110742.png`)
/// Chinese ink-wash martial arts UI: Xuan rice-paper base, extended intersecting ink-brush corners
/// (`井`字出头墨框), subtle Chinese fretwork, vermilion wax-seal CTA, zero plastic gloss.
pub fn wuxia_ink() -> StyleDNA {
    StyleDNA { reference_images: Vec::new(),
        name: "wuxia_ink".to_owned(),
        description: "Chinese Wuxia ink-wash UI with Xuan rice-paper surfaces, extended intersecting ink-brush corners, calligraphic plaques, and vermilion wax-seal accents.".to_owned(),
        palette: PaletteTokens {
            bg_primary: Color::rgb(239, 236, 228),       // #EFECE4 Xuan rice paper
            bg_secondary: Color::rgb(226, 221, 209),     // #E2DDD1 Soft misty scroll paper
            surface_elevated: Color::rgb(46, 43, 40),    // #2E2B28 Pine-soot ink plaque
            frame_outer: Color::rgb(42, 39, 36),         // #2A2724 Calligraphic brush frame
            frame_inner: Color::rgb(156, 138, 110),      // #9C8A6E Subtle faded gold-ink trim
            frame_highlight: Color::rgb(248, 245, 238),  // #F8F5EE Paper highlight
            accent_primary: Color::rgb(186, 60, 46),     // #BA3C2E Cinnabar wax-seal red CTA
            accent_secondary: Color::rgb(70, 102, 90),   // #46665A Muted pine-ink jade
            accent_glow: Color::rgb(226, 110, 92),       // #E26E5C Warm vermilion halo
            text_primary: Color::rgb(34, 31, 28),        // #221F1C Deep charcoal ink
            text_secondary: Color::rgb(90, 84, 76),      // #5A544C Diluted ink wash
            text_disabled: Color::rgb(112, 106, 98),     // #706A62 Faint ink
            shadow_color: Color::rgb(32, 30, 28),        // #201E1C Ink wash drop shadow
            danger: Color::rgb(186, 56, 44),             // #BA382C Vermilion seal
            success: Color::rgb(64, 118, 88),            // #407658 Bamboo ink green
        },
        geometry: GeometryGrammar {
            corner_style: CornerStyle::Rounded,
            corner_radius: 5.0,
            outer_border_width: 4.2,
            inner_border_width: 1.2,
            inner_inset: 2.2,
            ornament: OrnamentKind::InkCrossCorners,
            ornament_size: 9.5,
            ink_outline_width: 2.2,
            ink_outline_color: Some(Color::rgb(36, 33, 30)),
            stroke_grammar: StrokeGrammar::Default,
        },
        surface: SurfaceMaterial {
            kind: SurfaceKind::RicePaper,
            grain_strength: 0.85,
            grain_scale: 1.05,
            gradient_top_boost: 0.03,
            gradient_bottom_shade: 0.04,
            seed: 6105,
        },
        lighting: LightingRecipe {
            light_azimuth_deg: -135.0,
            light_elevation_deg: 60.0,
            bevel_width: 4.0,
            bevel_height: 1.1,
            bevel_profile: BevelProfile::Round,
            metallic: 0.08,
            roughness: 0.72,
            specular_strength: 0.16,
            rim_light_strength: 0.24,
            inner_ao_strength: 0.16,
            outer_glow_radius: 4.0,
            outer_glow_strength: 0.06,
            drop_shadow_offset: [0.0, 4.0],
            drop_shadow_blur: 8.0,
            drop_shadow_opacity: 0.28,
        },
        typography: TypographyStyle {
            font_path: None,
            title_font_path: None,
            title_size: 25.5,
            body_size: 15.0,
            label_size: 12.5,
            text_shadow_offset: [0.6, 1.0],
            text_outline_width: 0.95,
        },
        hierarchy: VisualHierarchyRules {
            hero_crown: HeroCrownStyle::InkBrushFrame,
            close_button_straddle: true,
            subpanel_border_scale: 0.26,
            subpanel_ink_scale: 0.0,
            subpanel_shadow_enabled: false,
            subpanel_dashed_stitch: false,
            warm_trough_color: Some(Color::rgb(104, 98, 90)),
            dotted_section_dividers: true,
            max_primary_ctas: 1,
            target_whitespace_min: 0.16,
            target_whitespace_max: 0.62,
            visual_budget: VisualBudget::default(),
            color_policy_version: 0,
            luminance_key: None,
            shadow_material: None,
            ..VisualHierarchyRules::default()
        },
        asset_kit: AssetKit::default(),
    }
}

/// Preset 6: `vintage_emerald_rpg` (Calibrated from user references `110240.png` & `110603.png`)
/// Matte espresso-obsidian RPG interior framed by verdigris emerald-teal metalwork, antique brass trim,
/// curled emerald filigree corners, and floating scroll ribbon header.
pub fn vintage_emerald_rpg() -> StyleDNA {
    StyleDNA { reference_images: Vec::new(),
        name: "vintage_emerald_rpg".to_owned(),
        description: "Vintage fantasy RPG interface with matte espresso-obsidian interior, sculpted verdigris-emerald metalwork, antique brass filigree corners, and floating scroll ribbon header.".to_owned(),
        palette: PaletteTokens {
            bg_primary: Color::rgb(34, 30, 28),          // #221E1C Matte espresso obsidian
            bg_secondary: Color::rgb(24, 21, 19),        // #181513 Recessed dark velvet well
            surface_elevated: Color::rgb(34, 92, 86),    // #225C56 Verdigris emerald plaque
            frame_outer: Color::rgb(62, 148, 138),       // #3E948A Oxidized verdigris teal frame
            frame_inner: Color::rgb(214, 164, 74),       // #D6A44A Antique burnished brass trim
            frame_highlight: Color::rgb(246, 232, 186),  // #F6E8BA Brass specular catch-light
            accent_primary: Color::rgb(228, 174, 68),    // #E4AE44 Antique amber-gold CTA
            accent_secondary: Color::rgb(54, 156, 132),  // #369C84 Emerald spirit gem
            accent_glow: Color::rgb(106, 224, 198),      // #6AE0C6 Luminous emerald aura
            text_primary: Color::rgb(246, 238, 220),     // #F6EEDC Warm ivory parchment text
            text_secondary: Color::rgb(196, 184, 164),   // #C4B8A4 Soft warm stone text
            text_disabled: Color::rgb(122, 114, 104),    // #7A7268 Muted bronze text
            shadow_color: Color::rgb(8, 6, 6),           // #080606 Deep shadow
            danger: Color::rgb(204, 58, 62),             // #CC3A3E Ruby crimson
            success: Color::rgb(62, 176, 118),           // #3EB076 Emerald vitality
        },
        geometry: GeometryGrammar {
            corner_style: CornerStyle::Notched,
            corner_radius: 12.0,
            outer_border_width: 5.2,
            inner_border_width: 1.6,
            inner_inset: 2.8,
            ornament: OrnamentKind::EmeraldFiligree,
            ornament_size: 10.2,
            ink_outline_width: 0.0,
            ink_outline_color: None,
            stroke_grammar: StrokeGrammar::Default,
        },
        surface: SurfaceMaterial {
            kind: SurfaceKind::Leather,
            grain_strength: 0.52,
            grain_scale: 1.0,
            gradient_top_boost: 0.11,
            gradient_bottom_shade: 0.18,
            seed: 5206,
        },
        lighting: LightingRecipe {
            light_azimuth_deg: -132.0,
            light_elevation_deg: 50.0,
            bevel_width: 7.5,
            bevel_height: 3.0,
            bevel_profile: BevelProfile::Chisel,
            metallic: 0.78,
            roughness: 0.28,
            specular_strength: 1.06,
            rim_light_strength: 0.88,
            inner_ao_strength: 0.72,
            outer_glow_radius: 7.5,
            outer_glow_strength: 0.26,
            drop_shadow_offset: [0.0, 6.0],
            drop_shadow_blur: 11.0,
            drop_shadow_opacity: 0.74,
        },
        typography: TypographyStyle {
            font_path: None,
            title_font_path: None,
            title_size: 23.0,
            body_size: 14.5,
            label_size: 12.5,
            text_shadow_offset: [1.2, 1.6],
            text_outline_width: 0.80,
        },
        hierarchy: VisualHierarchyRules {
            hero_crown: HeroCrownStyle::ScrollRibbon,
            close_button_straddle: true,
            subpanel_border_scale: 0.28,
            subpanel_ink_scale: 0.0,
            subpanel_shadow_enabled: false,
            subpanel_dashed_stitch: false,
            warm_trough_color: None,
            dotted_section_dividers: true,
            max_primary_ctas: 1,
            target_whitespace_min: 0.16,
            target_whitespace_max: 0.62,
            visual_budget: VisualBudget::default(),
            color_policy_version: 0,
            luminance_key: None,
            shadow_material: None,
            ..VisualHierarchyRules::default()
        },
        asset_kit: AssetKit::default(),
    }
}

/// Preset 7: `chibi_cartoon_pop` (Calibrated from user references `110112.png`, `110514.png`, `110817.png`, `110914.png`)
/// Bold Q-version casual cartoon game UI: soft lavender-white card interior, royal-cobalt frame,
/// crisp dark-indigo outlines, chunky 3D header plaque with sparkle stars, stitched inner cards, golden CTA.
pub fn chibi_cartoon_pop() -> StyleDNA {
    StyleDNA { reference_images: Vec::new(),
        name: "chibi_cartoon_pop".to_owned(),
        description: "Punchy Q-version casual cartoon game UI with soft lavender-white interior, royal-indigo bold ink outlines, 3D extruded header plaque with stars, stitched subcards, and vivid golden CTA.".to_owned(),
        palette: PaletteTokens {
            bg_primary: Color::rgb(240, 242, 250),       // #F0F2FA Soft lavender-white card
            bg_secondary: Color::rgb(224, 228, 244),     // #E0E4F4 Cool pastel tray
            surface_elevated: Color::rgb(76, 86, 198),   // #4C56C6 Vibrant royal indigo plaque
            frame_outer: Color::rgb(92, 112, 224),       // #5C70E0 Bold candy cobalt frame
            frame_inner: Color::rgb(148, 168, 248),      // #94A8F8 Crisp pastel highlight rim
            frame_highlight: Color::rgb(255, 255, 255),  // #FFFFFF Candy specular highlight
            accent_primary: Color::rgb(247, 186, 42),    // #F7BA2A Vivid sunny gold CTA
            accent_secondary: Color::rgb(54, 178, 232),  // #36B2E8 Sky cyan secondary
            accent_glow: Color::rgb(255, 224, 112),      // #FFE070 Playful golden glow
            text_primary: Color::rgb(36, 38, 76),        // #24264C Deep indigo ink
            text_secondary: Color::rgb(82, 86, 128),     // #525680 Soft plum-slate ink
            text_disabled: Color::rgb(112, 116, 146),    // #707492 Muted cool slate
            shadow_color: Color::rgb(34, 34, 68),        // #222244 Crisp cartoon shadow
            danger: Color::rgb(228, 66, 78),             // #E4424E Candy coral red
            success: Color::rgb(58, 178, 108),           // #3AB26C Vivid emerald lime
        },
        geometry: GeometryGrammar {
            corner_style: CornerStyle::Rounded,
            corner_radius: 19.0,
            outer_border_width: 5.6,
            inner_border_width: 1.6,
            inner_inset: 2.2,
            ornament: OrnamentKind::Rivets,
            ornament_size: 8.5,
            ink_outline_width: 2.8,
            ink_outline_color: Some(Color::rgb(38, 36, 76)),
            stroke_grammar: StrokeGrammar::Default,
        },
        surface: SurfaceMaterial {
            kind: SurfaceKind::Smooth,
            grain_strength: 0.16,
            grain_scale: 1.0,
            gradient_top_boost: 0.05,
            gradient_bottom_shade: 0.06,
            seed: 9407,
        },
        lighting: LightingRecipe {
            light_azimuth_deg: -125.0,
            light_elevation_deg: 62.0,
            bevel_width: 6.2,
            bevel_height: 2.1,
            bevel_profile: BevelProfile::Pillow,
            metallic: 0.14,
            roughness: 0.30,
            specular_strength: 0.56,
            rim_light_strength: 0.72,
            inner_ao_strength: 0.14,
            outer_glow_radius: 5.0,
            outer_glow_strength: 0.12,
            drop_shadow_offset: [0.0, 6.0],
            drop_shadow_blur: 9.0,
            drop_shadow_opacity: 0.34,
        },
        typography: TypographyStyle {
            font_path: None,
            title_font_path: None,
            title_size: 24.5,
            body_size: 15.0,
            label_size: 12.5,
            text_shadow_offset: [0.8, 1.4],
            text_outline_width: 1.15,
        },
        hierarchy: VisualHierarchyRules {
            hero_crown: HeroCrownStyle::CartoonPlaque,
            close_button_straddle: true,
            subpanel_border_scale: 0.28,
            subpanel_ink_scale: 0.0,
            subpanel_shadow_enabled: false,
            subpanel_dashed_stitch: true,
            warm_trough_color: Some(Color::rgb(82, 86, 130)),
            dotted_section_dividers: true,
            max_primary_ctas: 1,
            target_whitespace_min: 0.16,
            target_whitespace_max: 0.62,
            visual_budget: VisualBudget::default(),
            color_policy_version: 0,
            luminance_key: None,
            shadow_material: None,
            ..VisualHierarchyRules::default()
        },
        asset_kit: AssetKit::default(),
    }
}

/// Build a full commercial Chinese Q-version Xianxia Guild Sanctum dialog (`仙盟灵殿 · 纵横四海`).
pub fn xianxia_chibi_dialog_spec(style: &StyleDNA) -> UISpec {
    let slots = [
        ("slot_common", ItemRarity::Common, "x12", SlotEmblem::ElixirGourd, "聚灵丹"),
        ("slot_rare", ItemRarity::Rare, "+6", SlotEmblem::Talisman, "御风符"),
        ("slot_epic", ItemRarity::Epic, "九品", SlotEmblem::JadeSword, "青莲剑"),
        ("slot_legend", ItemRarity::Legendary, "满阶", SlotEmblem::SpiritLotus, "九转金丹"),
    ];

    let slot_nodes = slots
        .into_iter()
        .map(|(id, rarity, badge, emblem, lbl)| UINode::IconSlot { skin: None,
            id: id.to_owned(),
            rarity,
            badge: Some(badge.to_owned()),
            emblem,
            label: Some(lbl.to_owned()),
            stamp_key: None,
            frame_style: crate::spec::SlotFrameStyle::default(),
            alert_dot: false,
            contour: None,
            surface_edge: None,
            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
            layout: LayoutProps {
                width: SizeSpec::Fixed(108.0),
                height: SizeSpec::Fixed(112.0),
                ..LayoutProps::default()
            },
        })
        .collect();

    UISpec {
        canvas_width: 960,
        canvas_height: 700,
        backdrop_color: Some(Color::rgb(176, 198, 178)), // Misty ink-wash celadon-sage backdrop
        backdrop_vignette: true,
        root: UINode::Column {
            id: "screen_margin".to_owned(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                padding: Edges::new(48.0, 44.0, 32.0, 44.0),
                align: Align::Stretch,
                justify: Justify::Center,
                ..LayoutProps::default()
            },
            children: vec![UINode::Panel {
                id: "main_dialog".to_owned(),
                title: Some("仙盟灵殿 · 纵横四海".to_owned()),
                panel_style: PanelStyle::Elevated,
                nine_slice: false,
                close_button: None,
                skin: None,
                bubble_tail: BubbleTail::None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::new(10.0, 22.0, 18.0, 22.0),
                    gap: 12.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::TabBar {
                        id: "main_tabs".to_owned(),
                        tabs: vec![
                            "大厅".to_owned(),
                            "炼丹房".to_owned(),
                            "灵脉秘境".to_owned(),
                            "宗门宝库".to_owned(),
                        ],
                        active_index: 0,
                        notification_dots: vec![1, 3],
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(42.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Divider {
                        id: "header_divider".to_owned(),
                        title: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(12.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Row {
                        id: "body_split".to_owned(),
                        skin: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            gap: 16.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Panel {
                                id: "inventory_vault".to_owned(),
                                title: None,
                                panel_style: PanelStyle::SectionCard,
                                nine_slice: true,
                                close_button: Some(false),
                                skin: None,
                                bubble_tail: BubbleTail::None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(296.0),
                                    height: SizeSpec::Fill,
                                    padding: Edges::symmetric(14.0, 16.0),
                                    gap: 10.0,
                                    align: Align::Stretch,
                                    ..LayoutProps::default()
                                },
                                children: vec![
                                    UINode::Row {
                                        id: "vault_hdr".to_owned(),
                                        skin: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(26.0),
                                            align: Align::Center,
                                            justify: Justify::SpaceBetween,
                                            ..LayoutProps::default()
                                        },
                                        children: vec![
                                            UINode::Label {
                                                id: "vault_lbl".to_owned(),
                                                text: "宗门灵宝".to_owned(),
                                                role: LabelRole::Subtitle,
                                                align: TextAlign::Left,
                                                color_override: None,
                                                layout: LayoutProps::default(),
                                            },
                                            UINode::Badge {
                                                id: "vault_count".to_owned(),
                                                text: "4 / 4".to_owned(),
                                                accent: Some(style.palette.accent_primary),
                                                layout: LayoutProps {
                                                    width: SizeSpec::Fixed(62.0),
                                                    height: SizeSpec::Fixed(24.0),
                                                    ..LayoutProps::default()
                                                },
                                            },
                                        ],
                                    },
                                    UINode::Grid {
                                        id: "rarity_grid".to_owned(),
                                        columns: 2,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fill,
                                            gap: 12.0,
                                            align: Align::Center,
                                            ..LayoutProps::default()
                                        },
                                        children: slot_nodes,
                                    },
                                ],
                            },
                            UINode::Panel {
                                id: "status_panel".to_owned(),
                                title: None,
                                panel_style: PanelStyle::SectionCard,
                                nine_slice: true,
                                close_button: Some(false),
                                skin: None,
                                bubble_tail: BubbleTail::None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fill,
                                    padding: Edges::symmetric(14.0, 18.0),
                                    gap: 10.0,
                                    align: Align::Stretch,
                                    ..LayoutProps::default()
                                },
                                children: vec![
                                    UINode::Row {
                                        id: "hero_row".to_owned(),
                                        skin: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(28.0),
                                            align: Align::Center,
                                            justify: Justify::SpaceBetween,
                                            ..LayoutProps::default()
                                        },
                                        children: vec![
                                            UINode::Label {
                                                id: "hero_name".to_owned(),
                                                text: "纵横四海 · 一阶仙盟".to_owned(),
                                                role: LabelRole::Subtitle,
                                                align: TextAlign::Left,
                                                color_override: None,
                                                layout: LayoutProps::default(),
                                            },
                                            UINode::Badge {
                                                id: "rank_badge".to_owned(),
                                                text: "筑基圆满".to_owned(),
                                                accent: Some(style.palette.danger),
                                                layout: LayoutProps {
                                                    width: SizeSpec::Fixed(86.0),
                                                    height: SizeSpec::Fixed(26.0),
                                                    ..LayoutProps::default()
                                                },
                                            },
                                        ],
                                    },
                                    UINode::Label {
                                        id: "hero_sub".to_owned(),
                                        text: "盟主：青云子  ·  灵气充盈  ·  仙盟战力 18,640".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(20.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Divider {
                                        id: "stat_div".to_owned(),
                                        title: Some("灵阵状态".to_owned()),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(24.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "hp_title".to_owned(),
                                        text: "护山大阵 · 气血结界".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(18.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::ProgressBar {
                                        id: "hp_bar".to_owned(),
                                        value: 0.86,
                                        label: Some("结界  2,580 / 3,000".to_owned()),
                                        fill_style: ProgressStyle::Health,
                                        segments: Some(10),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(28.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "mp_title".to_owned(),
                                        text: "聚灵阵眼 · 灵气充盈".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(18.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::ProgressBar {
                                        id: "mp_bar".to_owned(),
                                        value: 0.72,
                                        label: Some("灵气  720 / 1,000".to_owned()),
                                        fill_style: ProgressStyle::Mana,
                                        segments: Some(8),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(28.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "xp_title".to_owned(),
                                        text: "仙盟修为 · 升阶进度".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(18.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::ProgressBar {
                                        id: "xp_bar".to_owned(),
                                        value: 0.78,
                                        label: Some("修为  598 / 766  ·  灵气充盈".to_owned()),
                                        fill_style: ProgressStyle::Xp,
                                        segments: Some(6),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(26.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "flavor_note".to_owned(),
                                        text: "灵脉已贯通，今日前往修炼可领聚灵丹与双倍仙盟贡献。".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(22.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                ],
                            },
                        ],
                    },
                    UINode::Row {
                        id: "footer_actions".to_owned(),
                        skin: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(50.0),
                            gap: 14.0,
                            align: Align::Stretch,
                            justify: Justify::SpaceBetween,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Button { skin: None, visible_label: None,
                                id: "btn_danger".to_owned(),
                                label: "关闭".to_owned(),
                                variant: ButtonVariant::Danger,
                                state: InteractionState::Normal,
                                widget_state: None,
                                contour: None,
                                surface_edge: None,
                                text_align: None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(144.0),
                                    height: SizeSpec::Fill,
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::Row {
                                id: "footer_right".to_owned(),
                                skin: None,
                                layout: LayoutProps {
                                    width: SizeSpec::Auto,
                                    height: SizeSpec::Fill,
                                    gap: 14.0,
                                    align: Align::Stretch,
                                    ..LayoutProps::default()
                                },
                                children: vec![
                                    UINode::Button { skin: None, visible_label: None,
                                        id: "btn_cancel".to_owned(),
                                        label: "一键捐献".to_owned(),
                                        variant: ButtonVariant::Secondary,
                                        state: InteractionState::Normal,
                                        widget_state: None,
                                        contour: None,
                                        surface_edge: None,
                                        text_align: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fixed(164.0),
                                            height: SizeSpec::Fill,
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Button { skin: None, visible_label: None,
                                        id: "btn_confirm".to_owned(),
                                        label: "前往修炼".to_owned(),
                                        variant: ButtonVariant::Primary,
                                        state: InteractionState::Hover,
                                        widget_state: None,
                                        contour: None,
                                        surface_edge: None,
                                        text_align: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fixed(198.0),
                                            height: SizeSpec::Fill,
                                            ..LayoutProps::default()
                                        },
                                    },
                                ],
                            },
                        ],
                    },
                ],
            }],
        },
    }
}

/// Build a full commercial-grade Game Dialog `UISpec` themed to match `style_name`
/// (Equipment / Mecha Loadout / Astral Grimoire / Chinese Q-Version Xianxia Guild Sanctum).
pub fn sample_dialog_spec(style: &StyleDNA) -> UISpec {
    let lower = style.name.to_ascii_lowercase();
    if lower.contains("xianxia") || lower.contains("chibi") || lower.contains("guofeng") {
        return xianxia_chibi_dialog_spec(style);
    }
    let (title, tabs, hero_name, subtitle, stat_note, slots, confirm_lbl, danger_lbl, backdrop) =
        if lower.contains("scifi") || lower.contains("mecha") {
            (
                "AEGIS-09 MECHA LOADOUT",
                vec!["ARMORY", "REACTOR", "OPTICS", "TELEMETRY"],
                "VALKYRIE MK-IV FRAME",
                "TIER IV ASSAULT CHASSIS",
                "Synchronization stable. Ready to overclock plasma core.",
                [
                    ("slot_common", ItemRarity::Common, "MK.2", SlotEmblem::Shield, "Alloy Plate"),
                    ("slot_rare", ItemRarity::Rare, "x04", SlotEmblem::Potion, "Coolant Cell"),
                    ("slot_epic", ItemRarity::Epic, "LV.8", SlotEmblem::Crystal, "Prism Optic"),
                    ("slot_legend", ItemRarity::Legendary, "MAX", SlotEmblem::Core, "Nova Core"),
                ],
                "OVERCLOCK",
                "SCRAP",
                Color::rgb(7, 12, 20),
            )
        } else if lower.contains("glass") || lower.contains("stylized") {
            (
                "ASTRAL RELIC SANCTUM",
                vec!["RELICS", "TALENTS", "RESONANCE", "CODEX"],
                "SERAPHINA · STARWEAVER",
                "ASCENSION RANK VI",
                "Crystal resonance harmonized. All four astral conduits linked.",
                [
                    ("slot_common", ItemRarity::Common, "+4", SlotEmblem::Shield, "Aegis Crest"),
                    ("slot_rare", ItemRarity::Rare, "x12", SlotEmblem::Potion, "Mana Elixir"),
                    ("slot_epic", ItemRarity::Epic, "LV.9", SlotEmblem::Crystal, "Void Prism"),
                    ("slot_legend", ItemRarity::Legendary, "MAX", SlotEmblem::Star, "Astral Sigil"),
                ],
                "ASCEND RELIC",
                "UNBIND",
                Color::rgb(13, 19, 38),
            )
        } else {
            (
                "SOULFORGE SANCTUM",
                vec!["EQUIPMENT", "RUNES", "ATTRIBUTES", "CODEX"],
                "KHOREN · OATHBREAKER",
                "LEVEL 60 RUNESMITH",
                "Ancient gilding tempered. Ready to infuse solar ember rune.",
                [
                    ("slot_common", ItemRarity::Common, "+3", SlotEmblem::Shield, "Iron Ward"),
                    ("slot_rare", ItemRarity::Rare, "x12", SlotEmblem::Potion, "Blood Flask"),
                    ("slot_epic", ItemRarity::Epic, "LV.9", SlotEmblem::Crystal, "Soul Shard"),
                    ("slot_legend", ItemRarity::Legendary, "MAX", SlotEmblem::Sword, "Dawnblade"),
                ],
                "FORGE UPGRADE",
                "SALVAGE",
                Color::rgb(11, 10, 14),
            )
        };

    let slot_nodes = slots
        .into_iter()
        .map(|(id, rarity, badge, emblem, lbl)| UINode::IconSlot { skin: None,
            id: id.to_owned(),
            rarity,
            badge: Some(badge.to_owned()),
            emblem,
            label: Some(lbl.to_owned()),
            stamp_key: None,
            frame_style: crate::spec::SlotFrameStyle::default(),
            alert_dot: false,
            contour: None,
            surface_edge: None,
            interaction_state: crate::craft_primitives::WidgetInteractionState::Default,
            layout: LayoutProps {
                width: SizeSpec::Fixed(104.0),
                height: SizeSpec::Fixed(108.0),
                ..LayoutProps::default()
            },
        })
        .collect();

    UISpec {
        canvas_width: 940,
        canvas_height: 680,
        backdrop_color: Some(backdrop),
        backdrop_vignette: true,
        root: UINode::Column {
            id: "screen_margin".to_owned(),
            layout: LayoutProps {
                width: SizeSpec::Fill,
                height: SizeSpec::Fill,
                padding: Edges::new(48.0, 44.0, 32.0, 44.0),
                align: Align::Stretch,
                justify: Justify::Center,
                ..LayoutProps::default()
            },
            children: vec![UINode::Panel {
                id: "main_dialog".to_owned(),
                title: Some(title.to_owned()),
                panel_style: PanelStyle::Elevated,
                nine_slice: false,
                close_button: None,
                skin: None,
                bubble_tail: BubbleTail::None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::new(10.0, 20.0, 18.0, 20.0),
                    gap: 12.0,
                    align: Align::Stretch,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::TabBar {
                        id: "main_tabs".to_owned(),
                        tabs: tabs.into_iter().map(str::to_owned).collect(),
                        active_index: 0,
                        notification_dots: Vec::new(),
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(40.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Divider {
                        id: "header_divider".to_owned(),
                        title: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(14.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Row {
                        id: "body_split".to_owned(),
                        skin: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fill,
                            gap: 16.0,
                            align: Align::Stretch,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Panel {
                                id: "inventory_vault".to_owned(),
                                title: None,
                                panel_style: PanelStyle::SectionCard,
                                nine_slice: true,
                                close_button: Some(false),
                                skin: None,
                                bubble_tail: BubbleTail::None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(286.0),
                                    height: SizeSpec::Fill,
                                    padding: Edges::symmetric(12.0, 14.0),
                                    gap: 10.0,
                                    align: Align::Stretch,
                                    ..LayoutProps::default()
                                },
                                children: vec![
                                    UINode::Row {
                                        id: "vault_hdr".to_owned(),
                                        skin: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(26.0),
                                            align: Align::Center,
                                            justify: Justify::SpaceBetween,
                                            ..LayoutProps::default()
                                        },
                                        children: vec![
                                            UINode::Label {
                                                id: "vault_lbl".to_owned(),
                                                text: "ACTIVE SLOTS".to_owned(),
                                                role: LabelRole::Subtitle,
                                                align: TextAlign::Left,
                                                color_override: None,
                                                layout: LayoutProps::default(),
                                            },
                                            UINode::Badge {
                                                id: "vault_count".to_owned(),
                                                text: "4 / 4".to_owned(),
                                                accent: Some(style.palette.accent_primary),
                                                layout: LayoutProps {
                                                    width: SizeSpec::Fixed(58.0),
                                                    height: SizeSpec::Fixed(24.0),
                                                    ..LayoutProps::default()
                                                },
                                            },
                                        ],
                                    },
                                    UINode::Grid {
                                        id: "rarity_grid".to_owned(),
                                        columns: 2,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fill,
                                            gap: 12.0,
                                            align: Align::Center,
                                            ..LayoutProps::default()
                                        },
                                        children: slot_nodes,
                                    },
                                ],
                            },
                            UINode::Panel {
                                id: "status_panel".to_owned(),
                                title: None,
                                panel_style: PanelStyle::SectionCard,
                                nine_slice: true,
                                close_button: Some(false),
                                skin: None,
                                bubble_tail: BubbleTail::None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fill,
                                    height: SizeSpec::Fill,
                                    padding: Edges::symmetric(14.0, 18.0),
                                    gap: 10.0,
                                    align: Align::Stretch,
                                    ..LayoutProps::default()
                                },
                                children: vec![
                                    UINode::Row {
                                        id: "hero_row".to_owned(),
                                        skin: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(28.0),
                                            align: Align::Center,
                                            justify: Justify::SpaceBetween,
                                            ..LayoutProps::default()
                                        },
                                        children: vec![
                                            UINode::Label {
                                                id: "hero_name".to_owned(),
                                                text: hero_name.to_owned(),
                                                role: LabelRole::Subtitle,
                                                align: TextAlign::Left,
                                                color_override: None,
                                                layout: LayoutProps::default(),
                                            },
                                            UINode::Badge {
                                                id: "rank_badge".to_owned(),
                                                text: "TIER S".to_owned(),
                                                accent: Some(style.palette.accent_secondary),
                                                layout: LayoutProps {
                                                    width: SizeSpec::Fixed(72.0),
                                                    height: SizeSpec::Fixed(24.0),
                                                    ..LayoutProps::default()
                                                },
                                            },
                                        ],
                                    },
                                    UINode::Label {
                                        id: "hero_sub".to_owned(),
                                        text: subtitle.to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(20.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Divider {
                                        id: "stat_div".to_owned(),
                                        title: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(12.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "hp_title".to_owned(),
                                        text: "VITALITY / HULL INTEGRITY".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(18.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::ProgressBar {
                                        id: "hp_bar".to_owned(),
                                        value: 0.83,
                                        label: Some("HP  2,490 / 3,000".to_owned()),
                                        fill_style: ProgressStyle::Health,
                                        segments: Some(10),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(28.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "mp_title".to_owned(),
                                        text: "AETHER / ENERGY OUTPUT".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(18.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::ProgressBar {
                                        id: "mp_bar".to_owned(),
                                        value: 0.68,
                                        label: Some("MP  680 / 1,000".to_owned()),
                                        fill_style: if lower.contains("scifi") {
                                            ProgressStyle::Energy
                                        } else {
                                            ProgressStyle::Mana
                                        },
                                        segments: Some(8),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(28.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "xp_title".to_owned(),
                                        text: "MASTERY PROGRESS".to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(18.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::ProgressBar {
                                        id: "xp_bar".to_owned(),
                                        value: 0.76,
                                        label: Some("XP  76%  ·  +145 ATK".to_owned()),
                                        fill_style: ProgressStyle::Xp,
                                        segments: Some(5),
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(26.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Label {
                                        id: "flavor_note".to_owned(),
                                        text: stat_note.to_owned(),
                                        role: LabelRole::Caption,
                                        align: TextAlign::Left,
                                        color_override: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fill,
                                            height: SizeSpec::Fixed(22.0),
                                            ..LayoutProps::default()
                                        },
                                    },
                                ],
                            },
                        ],
                    },
                    UINode::Row {
                        id: "footer_actions".to_owned(),
                        skin: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fill,
                            height: SizeSpec::Fixed(48.0),
                            gap: 14.0,
                            align: Align::Stretch,
                            justify: Justify::SpaceBetween,
                            ..LayoutProps::default()
                        },
                        children: vec![
                            UINode::Button { skin: None, visible_label: None,
                                id: "btn_danger".to_owned(),
                                label: danger_lbl.to_owned(),
                                variant: ButtonVariant::Danger,
                                state: InteractionState::Normal,
                                widget_state: None,
                                contour: None,
                                surface_edge: None,
                                text_align: None,
                                layout: LayoutProps {
                                    width: SizeSpec::Fixed(152.0),
                                    height: SizeSpec::Fill,
                                    ..LayoutProps::default()
                                },
                            },
                            UINode::Row {
                                id: "footer_right".to_owned(),
                                skin: None,
                                layout: LayoutProps {
                                    width: SizeSpec::Auto,
                                    height: SizeSpec::Fill,
                                    gap: 12.0,
                                    align: Align::Stretch,
                                    ..LayoutProps::default()
                                },
                                children: vec![
                                    UINode::Button { skin: None, visible_label: None,
                                        id: "btn_cancel".to_owned(),
                                        label: "CANCEL".to_owned(),
                                        variant: ButtonVariant::Secondary,
                                        state: InteractionState::Normal,
                                        widget_state: None,
                                        contour: None,
                                        surface_edge: None,
                                        text_align: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fixed(140.0),
                                            height: SizeSpec::Fill,
                                            ..LayoutProps::default()
                                        },
                                    },
                                    UINode::Button { skin: None, visible_label: None,
                                        id: "btn_confirm".to_owned(),
                                        label: confirm_lbl.to_owned(),
                                        variant: ButtonVariant::Primary,
                                        state: InteractionState::Hover,
                                        widget_state: None,
                                        contour: None,
                                        surface_edge: None,
                                        text_align: None,
                                        layout: LayoutProps {
                                            width: SizeSpec::Fixed(208.0),
                                            height: SizeSpec::Fill,
                                            ..LayoutProps::default()
                                        },
                                    },
                                ],
                            },
                        ],
                    },
                ],
            }],
        },
    }
}
