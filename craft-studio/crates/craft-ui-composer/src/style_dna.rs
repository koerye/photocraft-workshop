use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::asset_kit::AssetKit;
use crate::color::Color;
use crate::error::{Result, UiComposerError};

/// Semantic color tokens defining a commercial game UI theme.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaletteTokens {
    pub bg_primary: Color,
    pub bg_secondary: Color,
    pub surface_elevated: Color,
    pub frame_outer: Color,
    pub frame_inner: Color,
    pub frame_highlight: Color,
    pub accent_primary: Color,
    pub accent_secondary: Color,
    pub accent_glow: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_disabled: Color,
    pub shadow_color: Color,
    pub danger: Color,
    pub success: Color,
}

/// Outer corner silhouette grammar for panels, buttons, and cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CornerStyle {
    #[default]
    Rounded,
    Chamfer,
    Notched,
    ShieldHex,
    Pill,
    GothicArch,
}

/// Sculpted architectural ornament motif applied to corners and frame rails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OrnamentKind {
    #[default]
    None,
    CornerBrackets,
    Rivets,
    FiligreeDiamond,
    TechNotches,
    GlowBars,
    /// Chinese antique Ruyi cloud-scroll corner brackets and optional top/bottom cloud crest.
    RuyiClouds,
    /// Chinese Wuxia ink-wash extended intersecting corner strokes (`井`字出头墨框).
    InkCrossCorners,
    /// Sculpted vintage verdigris-emerald & antique-gold curled corner filigree.
    EmeraldFiligree,
}

/// Out-of-bounds architectural crown / header silhouette straddling the root `HeroFrame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HeroCrownStyle {
    /// Clean flush frame without protruding top silhouette.
    #[default]
    None,
    /// Sculpted Xianxia curved cedar-wood eave arch, jade title plaque, and blossom/lantern accents.
    XianxiaEave,
    /// Classic fantasy folded 3D scroll ribbon with swallowtail tips straddling the top rail.
    ScrollRibbon,
    /// Chinese ink-wash extended corner strokes (`井`字墨框) with calligraphy bar & vermilion seal.
    InkBrushFrame,
    /// Chunky Q-version casual game arched title plaque with 3D extrusion & flanking stars.
    CartoonPlaque,
}

/// Stroke & contour grammar governing how panel borders, ink outlines, and outer comic halos are baked (StyleDNA v3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StrokeGrammar {
    /// Standard legacy StyleDNA behavior (3D beveled frame + optional `ink_outline_width`).
    #[default]
    Default,
    /// Zero ink outline and zero chunky bevel — clean flat/minimalist fills (T6 Flat / T5 Pro Dark).
    None,
    /// Razor-crisp 1px–1.5px stroke in `palette.frame_outer`, zero shadow bloat (T5 DAW / T6 Settings).
    Hairline,
    /// Subtle deterministic organic contour perturbation along the SDF edge + bold comic ink outline.
    ComicWobble,
    /// Organic comic ink outline + crisp offset outer comic sketch halo with subtle artistic breaks.
    DoubleInkHalo,
    /// Expressive brush-stroke width variation along the ink contour.
    InkBrush,
    /// Crisp luminous neon rim with tight outer bloom.
    Neon,
}

/// Parametric visual restraint & ornament budget (StyleDNA v3).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualBudget {
    #[serde(default = "default_budget_emphasis")]
    pub emphasis: f32,
    #[serde(default = "default_budget_ornament")]
    pub ornament: f32,
    #[serde(default = "default_budget_boundary")]
    pub boundary: f32,
    #[serde(default = "default_budget_density")]
    pub density: f32,
    #[serde(default)]
    pub allow_borderless_subpanels: bool,
    #[serde(default)]
    pub outer_halo_color: Option<Color>,
}

const fn default_budget_emphasis() -> f32 {
    0.6
}

const fn default_budget_ornament() -> f32 {
    0.5
}

const fn default_budget_boundary() -> f32 {
    0.5
}

const fn default_budget_density() -> f32 {
    0.5
}

impl Default for VisualBudget {
    fn default() -> Self {
        Self {
            emphasis: default_budget_emphasis(),
            ornament: default_budget_ornament(),
            boundary: default_budget_boundary(),
            density: default_budget_density(),
            allow_borderless_subpanels: false,
            outer_halo_color: None,
        }
    }
}

/// Visual weight hierarchy & aesthetic discipline rules (StyleDNA v2/v3).
///
/// Prevents "visual weight flatness" by automatically attenuating inner subpanel borders/shadows,
/// tuning light-theme recessed troughs, and configuring out-of-bounds hero motifs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualHierarchyRules {
    /// Out-of-bounds top architectural crown rendered on the root `HeroFrame`.
    #[serde(default)]
    pub hero_crown: HeroCrownStyle,
    /// Render a straddling circular/octagonal close (`×`) badge on the top-right corner of the root `HeroFrame`.
    #[serde(default)]
    pub close_button_straddle: bool,
    /// Border width multiplier applied to nested inner subpanels (`0.2..=0.5` keeps subpanels calm).
    #[serde(default = "default_subpanel_border_scale")]
    pub subpanel_border_scale: f32,
    /// Hand-ink outline multiplier for nested inner subpanels (`0.0` removes harsh black inner boxes).
    #[serde(default = "default_subpanel_ink_scale")]
    pub subpanel_ink_scale: f32,
    /// Whether nested inner subpanels cast outer drop shadows (default `false` to prevent visual clutter).
    #[serde(default)]
    pub subpanel_shadow_enabled: bool,
    /// Render a delicate inner dashed/stitched craft border on `SectionCard` panels.
    #[serde(default)]
    pub subpanel_dashed_stitch: bool,
    /// Optional warm/tinted trough color for light-theme progress bars & sliders (avoids dark black holes).
    #[serde(default)]
    pub warm_trough_color: Option<Color>,
    /// Render `Section` dividers as pill label + dotted leader line (`技能介绍 • • • • ▸`).
    #[serde(default = "default_true")]
    pub dotted_section_dividers: bool,
    /// Maximum recommended Primary CTA buttons per screen (enforced by Aesthetic Linter).
    #[serde(default = "default_max_primary_ctas")]
    pub max_primary_ctas: usize,
    /// Minimum target whitespace ratio (`0.0..=1.0`) for balanced breathing room.
    #[serde(default = "default_whitespace_min")]
    pub target_whitespace_min: f32,
    /// Maximum target whitespace ratio (`0.0..=1.0`).
    #[serde(default = "default_whitespace_max")]
    pub target_whitespace_max: f32,
    /// Visual restraint, ornament suppression, boundary softness, and outer comic halo budget (StyleDNA v3).
    #[serde(default)]
    pub visual_budget: VisualBudget,
    /// Color resolution policy version:
    /// - `0` (default): Legacy behavior preserved identically for all archived `cases/001..008`.
    /// - `2`: Unified perceptual OKLCH shading + Hybrid V1+V2 legibility policy (zero forced `darken(0.24..0.58)`).
    #[serde(default)]
    pub color_policy_version: u8,
    /// Explicit three-state luminance architecture (`HighKeySunlit`, `SplitChiaroscuro`, `LowKeyLuminous`).
    #[serde(default)]
    pub luminance_key: Option<crate::color_intel::LuminanceKey>,
    /// Explicit OKLCH hue-shift shadow material family (`WoodCedar`, `CandyEnamel`, `ParchmentPaper`, `CyberMetal`, `GemGloss`).
    #[serde(default)]
    pub shadow_material: Option<crate::color_intel::MaterialShadowProfile>,
    /// Versioned 2.5D extrusion rendering mode (`None` -> `UnifiedSingleContourBevel` for
    /// `color_policy_version >= 2`, `LegacyDualStroke` for legacy `< 2`).
    #[serde(default)]
    pub extrusion_mode: Option<crate::craft_primitives::ExtrusionRenderMode>,
    /// Default fold crease treatment for `UnifiedSingleContourBevel` (default `None`).
    #[serde(default)]
    pub inner_crease: crate::craft_primitives::InnerCreaseMode,
    /// Semantic per-role 1× logical bevel depth policy (`primary_cta_px`, `secondary_button_px`, etc.).
    #[serde(default)]
    pub depth_roles: crate::craft_primitives::DepthRolePolicy,
}

const fn default_subpanel_border_scale() -> f32 {
    0.32
}

const fn default_subpanel_ink_scale() -> f32 {
    0.0
}

const fn default_true() -> bool {
    true
}

const fn default_max_primary_ctas() -> usize {
    1
}

const fn default_whitespace_min() -> f32 {
    0.16
}

const fn default_whitespace_max() -> f32 {
    0.62
}

impl Default for VisualHierarchyRules {
    fn default() -> Self {
        Self {
            hero_crown: HeroCrownStyle::None,
            close_button_straddle: false,
            subpanel_border_scale: default_subpanel_border_scale(),
            subpanel_ink_scale: default_subpanel_ink_scale(),
            subpanel_shadow_enabled: false,
            subpanel_dashed_stitch: false,
            warm_trough_color: None,
            dotted_section_dividers: true,
            max_primary_ctas: default_max_primary_ctas(),
            target_whitespace_min: default_whitespace_min(),
            target_whitespace_max: default_whitespace_max(),
            visual_budget: VisualBudget::default(),
            color_policy_version: 0,
            luminance_key: None,
            shadow_material: None,
            extrusion_mode: None,
            inner_crease: crate::craft_primitives::InnerCreaseMode::None,
            depth_roles: crate::craft_primitives::DepthRolePolicy::default(),
        }
    }
}

/// Structural silhouette, concentric framing, and ornament rules.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometryGrammar {
    #[serde(default)]
    pub corner_style: CornerStyle,
    pub corner_radius: f32,
    pub outer_border_width: f32,
    pub inner_border_width: f32,
    pub inner_inset: f32,
    #[serde(default)]
    pub ornament: OrnamentKind,
    pub ornament_size: f32,
    /// Optional hand-inked outer contour width in pixels (0.0 = disabled; ideal for Q-version / ink-wash UI).
    #[serde(default)]
    pub ink_outline_width: f32,
    /// Optional hand-inked outer contour color (defaults to warm ink `#3D342B` when `ink_outline_width > 0`).
    #[serde(default)]
    pub ink_outline_color: Option<Color>,
    /// Stroke & contour grammar governing flat/hairline/comic/halo/ink-brush/neon border rendering (StyleDNA v3).
    #[serde(default)]
    pub stroke_grammar: StrokeGrammar,
}

/// Procedural micro-surface material type for tactile UI backgrounds and frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    #[default]
    Smooth,
    BrushedMetal,
    HammeredMetal,
    CarvedStone,
    Parchment,
    FrostedGlass,
    CarbonWeave,
    Leather,
    /// Handmade Xuan rice paper with delicate mulberry fibers and serene ink-wash tinting.
    RicePaper,
}

/// Procedural surface grain and vertical tone-shaping parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurfaceMaterial {
    #[serde(default)]
    pub kind: SurfaceKind,
    pub grain_strength: f32,
    pub grain_scale: f32,
    pub gradient_top_boost: f32,
    pub gradient_bottom_shade: f32,
    #[serde(default = "default_seed")]
    pub seed: u64,
}

const fn default_seed() -> u64 {
    1337
}

/// Cross-sectional heightfield bevel profile for pseudo-3D UI baking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BevelProfile {
    #[default]
    Round,
    Chisel,
    Stepped,
    Pillow,
    Recessed,
}

/// Pseudo-3D heightfield lighting, specular, rim, AO, glow, and shadow parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightingRecipe {
    pub light_azimuth_deg: f32,
    pub light_elevation_deg: f32,
    pub bevel_width: f32,
    pub bevel_height: f32,
    #[serde(default)]
    pub bevel_profile: BevelProfile,
    pub metallic: f32,
    pub roughness: f32,
    pub specular_strength: f32,
    pub rim_light_strength: f32,
    pub inner_ao_strength: f32,
    pub outer_glow_radius: f32,
    pub outer_glow_strength: f32,
    pub drop_shadow_offset: [f32; 2],
    pub drop_shadow_blur: f32,
    pub drop_shadow_opacity: f32,
}

/// Typography sizing, optional font path override, and readability backing effects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypographyStyle {
    #[serde(default)]
    pub font_path: Option<String>,
    /// Optional calligraphy/display font path for Panel titles & Title labels.
    #[serde(default)]
    pub title_font_path: Option<String>,
    pub title_size: f32,
    pub body_size: f32,
    pub label_size: f32,
    pub text_shadow_offset: [f32; 2],
    pub text_outline_width: f32,
}

/// Declarative Game UI StyleDNA — single source of truth for palette, geometry,
/// tactile surface material, pseudo-3D heightfield lighting, and typography.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleDNA {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub palette: PaletteTokens,
    pub geometry: GeometryGrammar,
    pub surface: SurfaceMaterial,
    pub lighting: LightingRecipe,
    pub typography: TypographyStyle,
    /// Visual weight attenuation, out-of-bounds hero crowns, and aesthetic discipline rules (StyleDNA v2).
    #[serde(default)]
    pub hierarchy: VisualHierarchyRules,
    /// Optional hybrid sprite / PS-painted stamp kit composited cleanly onto ornaments & icon slots.
    #[serde(default)]
    pub asset_kit: AssetKit,
    /// Reference images this style is calibrated from. When set, every ornament and skin must be
    /// vectorized from them (`TraceProvenance`) instead of hand-drawn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_images: Vec<String>,
}

impl StyleDNA {
    /// Returns `true` when this theme uses a light base surface (e.g. rice paper / celadon ink-wash).
    #[inline]
    pub fn is_light_theme(&self) -> bool {
        self.palette.bg_primary.relative_luminance() > 0.38
    }

    /// Returns `true` when crisp hand-inked outlines are enabled on this theme.
    #[inline]
    pub fn has_ink_outline(&self) -> bool {
        match self.geometry.stroke_grammar {
            StrokeGrammar::None | StrokeGrammar::Hairline => false,
            StrokeGrammar::ComicWobble | StrokeGrammar::DoubleInkHalo => true,
            StrokeGrammar::Default | StrokeGrammar::InkBrush | StrokeGrammar::Neon => {
                self.geometry.ink_outline_width > 0.1
            }
        }
    }

    /// Effective outer ink outline width respecting `geometry.stroke_grammar`.
    #[inline]
    pub fn effective_ink_outline_width(&self) -> f32 {
        match self.geometry.stroke_grammar {
            StrokeGrammar::None | StrokeGrammar::Hairline => 0.0,
            StrokeGrammar::ComicWobble | StrokeGrammar::DoubleInkHalo => {
                if self.geometry.ink_outline_width > 0.1 {
                    self.geometry.ink_outline_width
                } else {
                    2.6
                }
            }
            StrokeGrammar::Default | StrokeGrammar::InkBrush | StrokeGrammar::Neon => {
                if self.geometry.ink_outline_width > 0.1 {
                    self.geometry.ink_outline_width
                } else {
                    0.0
                }
            }
        }
    }

    /// Returns `true` when decorative brackets/rivets/stars should be suppressed by `visual_budget`.
    #[inline]
    pub fn ornaments_suppressed(&self) -> bool {
        self.hierarchy.visual_budget.ornament <= 0.05
    }

    /// Effective outer ink contour color when `geometry.ink_outline_width > 0.0`.
    #[inline]
    pub fn effective_ink_outline_color(&self) -> Color {
        self.geometry.ink_outline_color.unwrap_or_else(|| {
            match self.geometry.stroke_grammar {
                StrokeGrammar::ComicWobble | StrokeGrammar::DoubleInkHalo => Color::rgb(18, 16, 20),
                _ => Color::rgb(61, 52, 43),
            }
        })
    }

    /// Returns `true` when this `StyleDNA` explicitly opts into the v2 perceptual color policy
    /// (`color_policy_version >= 2`). Legacy styles (`0` or missing field) remain 100% untouched.
    #[inline]
    pub fn uses_color_policy_v2(&self) -> bool {
        self.hierarchy.color_policy_version >= 2
    }

    /// Resolve the three-state game UI luminance architecture for v2 shading & adaptive scrims.
    #[inline]
    pub fn effective_luminance_key(&self) -> crate::color_intel::LuminanceKey {
        if let Some(explicit) = self.hierarchy.luminance_key {
            return explicit;
        }
        let stage_l = self.palette.bg_primary.relative_luminance();
        let anchor_l = self.palette.frame_outer.relative_luminance();
        if stage_l >= 0.42 {
            if anchor_l < 0.14 {
                crate::color_intel::LuminanceKey::SplitChiaroscuro
            } else {
                crate::color_intel::LuminanceKey::HighKeySunlit
            }
        } else {
            crate::color_intel::LuminanceKey::LowKeyLuminous
        }
    }

    /// Resolve the default material hue-shift profile for `shade_oklch`.
    #[inline]
    pub fn effective_shadow_material(&self) -> crate::color_intel::MaterialShadowProfile {
        if let Some(explicit) = self.hierarchy.shadow_material {
            return explicit;
        }
        if self.lighting.metallic >= 0.55 {
            crate::color_intel::MaterialShadowProfile::CyberMetal
        } else if self.is_light_theme() {
            if self.lighting.specular_strength >= 0.45 {
                crate::color_intel::MaterialShadowProfile::CandyEnamel
            } else {
                crate::color_intel::MaterialShadowProfile::ParchmentPaper
            }
        } else {
            crate::color_intel::MaterialShadowProfile::GemGloss
        }
    }

    /// Recommended role-driven adaptive modal backdrop scrim `(r, g, b, alpha)` for `V3b`.
    #[inline]
    pub fn recommended_adaptive_scrim(&self) -> Color {
        match self.effective_luminance_key() {
            // Sunlit high-key cozy modal: subtle warm coastal cream veil, never a gloomy black mask!
            crate::color_intel::LuminanceKey::HighKeySunlit => Color::rgba(255, 248, 232, 34),
            // Split chiaroscuro (dark world + bright stage): warm deep-umber vignette framing.
            crate::color_intel::LuminanceKey::SplitChiaroscuro => Color::rgba(28, 22, 18, 96),
            // Low-key luminous dark sci-fi / fantasy: deep chromatic midnight focus veil.
            crate::color_intel::LuminanceKey::LowKeyLuminous => Color::rgba(12, 16, 28, 132),
        }
    }

    /// Load a `StyleDNA` JSON file from disk and validate its parameters.
    pub fn from_json_file(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        let style: Self = serde_json::from_str(&raw)?;
        style.validate()?;
        Ok(style)
    }

    /// Parse a `StyleDNA` from a JSON string and validate its parameters.
    pub fn from_json_str(json: &str) -> Result<Self> {
        let style: Self = serde_json::from_str(json)?;
        style.validate()?;
        Ok(style)
    }

    /// Serialize `StyleDNA` to pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Validate numeric invariants so downstream SDF/heightfield/9-slice math stays well-defined.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(UiComposerError::InvalidStyle {
                field: "name",
                reason: "style name must not be empty".to_owned(),
            });
        }
        if !self.geometry.corner_radius.is_finite() || self.geometry.corner_radius < 0.0 {
            return Err(UiComposerError::InvalidStyle {
                field: "geometry.corner_radius",
                reason: "must be finite and >= 0".to_owned(),
            });
        }
        if !self.geometry.outer_border_width.is_finite() || self.geometry.outer_border_width < 0.0 {
            return Err(UiComposerError::InvalidStyle {
                field: "geometry.outer_border_width",
                reason: "must be finite and >= 0".to_owned(),
            });
        }
        if !self.geometry.ink_outline_width.is_finite() || self.geometry.ink_outline_width < 0.0 {
            return Err(UiComposerError::InvalidStyle {
                field: "geometry.ink_outline_width",
                reason: "must be finite and >= 0".to_owned(),
            });
        }
        if !self.geometry.inner_border_width.is_finite()
            || self.geometry.inner_border_width < 0.0
            || !self.geometry.inner_inset.is_finite()
            || self.geometry.inner_inset < 0.0
            || !self.geometry.ornament_size.is_finite()
            || self.geometry.ornament_size < 0.0
        {
            return Err(UiComposerError::InvalidStyle {
                field: "geometry",
                reason: "inner_border_width, inner_inset, and ornament_size must be finite and >= 0"
                    .to_owned(),
            });
        }
        if !self.surface.grain_strength.is_finite()
            || self.surface.grain_strength < 0.0
            || !self.surface.grain_scale.is_finite()
            || self.surface.grain_scale <= 0.0
            || !self.surface.gradient_top_boost.is_finite()
            || !self.surface.gradient_bottom_shade.is_finite()
        {
            return Err(UiComposerError::InvalidStyle {
                field: "surface",
                reason: "surface grain/gradient parameters must be finite (grain_strength >= 0, grain_scale > 0)"
                    .to_owned(),
            });
        }
        if !self.lighting.bevel_width.is_finite() || self.lighting.bevel_width < 0.0 {
            return Err(UiComposerError::InvalidStyle {
                field: "lighting.bevel_width",
                reason: "must be finite and >= 0".to_owned(),
            });
        }
        if !self.lighting.light_azimuth_deg.is_finite()
            || !self.lighting.light_elevation_deg.is_finite()
            || !self.lighting.bevel_height.is_finite()
            || !self.lighting.specular_strength.is_finite()
            || !self.lighting.rim_light_strength.is_finite()
            || !self.lighting.inner_ao_strength.is_finite()
            || !self.lighting.outer_glow_radius.is_finite()
            || !self.lighting.outer_glow_strength.is_finite()
            || !self.lighting.drop_shadow_offset[0].is_finite()
            || !self.lighting.drop_shadow_offset[1].is_finite()
            || !self.lighting.drop_shadow_blur.is_finite()
            || !self.lighting.drop_shadow_opacity.is_finite()
        {
            return Err(UiComposerError::InvalidStyle {
                field: "lighting",
                reason: "all lighting parameters must be finite".to_owned(),
            });
        }
        if !(0.0..=1.0).contains(&self.lighting.metallic) {
            return Err(UiComposerError::InvalidStyle {
                field: "lighting.metallic",
                reason: "must be within [0.0, 1.0]".to_owned(),
            });
        }
        if !(0.02..=1.0).contains(&self.lighting.roughness) {
            return Err(UiComposerError::InvalidStyle {
                field: "lighting.roughness",
                reason: "must be within [0.02, 1.0]".to_owned(),
            });
        }
        if !self.typography.title_size.is_finite()
            || !self.typography.body_size.is_finite()
            || !self.typography.label_size.is_finite()
            || self.typography.title_size <= 4.0
            || self.typography.body_size <= 4.0
            || self.typography.label_size <= 4.0
        {
            return Err(UiComposerError::InvalidStyle {
                field: "typography",
                reason: "font sizes must be finite and > 4.0 px".to_owned(),
            });
        }
        if !self.typography.text_shadow_offset[0].is_finite()
            || !self.typography.text_shadow_offset[1].is_finite()
            || !self.typography.text_outline_width.is_finite()
            || self.typography.text_outline_width < 0.0
        {
            return Err(UiComposerError::InvalidStyle {
                field: "typography",
                reason: "text shadow offset and outline width must be finite (outline >= 0)"
                    .to_owned(),
            });
        }
        if !self.hierarchy.subpanel_border_scale.is_finite()
            || !self.hierarchy.subpanel_ink_scale.is_finite()
            || !self.hierarchy.target_whitespace_min.is_finite()
            || !self.hierarchy.target_whitespace_max.is_finite()
            || !self.hierarchy.visual_budget.emphasis.is_finite()
            || !self.hierarchy.visual_budget.ornament.is_finite()
            || !self.hierarchy.visual_budget.boundary.is_finite()
            || !self.hierarchy.visual_budget.density.is_finite()
        {
            return Err(UiComposerError::InvalidStyle {
                field: "hierarchy",
                reason: "hierarchy and visual_budget numeric parameters must be finite".to_owned(),
            });
        }
        Ok(())
    }

    /// Resolve effective 2.5D extrusion rendering mode:
    /// explicit `hierarchy.extrusion_mode` > `UnifiedSingleContourBevel` for `color_policy_version >= 2`
    /// > `LegacyDualStroke` for archived legacy themes (`color_policy_version < 2`).
    #[inline]
    pub fn effective_extrusion_mode(&self) -> crate::craft_primitives::ExtrusionRenderMode {
        if let Some(m) = self.hierarchy.extrusion_mode {
            m
        } else if self.uses_color_policy_v2() {
            crate::craft_primitives::ExtrusionRenderMode::UnifiedSingleContourBevel
        } else {
            crate::craft_primitives::ExtrusionRenderMode::LegacyDualStroke
        }
    }

    /// Resolve effective inner fold crease treatment for `UnifiedSingleContourBevel`.
    #[inline]
    pub fn effective_inner_crease(&self) -> crate::craft_primitives::InnerCreaseMode {
        self.hierarchy.inner_crease
    }
}
