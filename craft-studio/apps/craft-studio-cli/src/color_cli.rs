use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};
use craft_ui_composer::{
    Color, ColorIntentSpec, FunctionalRole, LuminanceKey, MaterialShadowProfile,
    SemanticRegionSpec, derive_chromatic_outline, extract_palette_from_path,
    inspect_glyph_legibility_from_paths, resolve_functional_energy, shade_oklch,
    synthesize_palettes_from_intent,
};

#[derive(Clone, Copy, ValueEnum)]
pub enum FunctionalRoleArg {
    UrgentRewardClaim,
    GrandPrizeAnchor,
    ActiveMilestone,
    GridSelectionCursor,
    DetailInspectShowcase,
    StandardCard,
    RecededCompleted,
    SettingsFormSection,
}

impl From<FunctionalRoleArg> for FunctionalRole {
    fn from(v: FunctionalRoleArg) -> Self {
        match v {
            FunctionalRoleArg::UrgentRewardClaim => Self::UrgentRewardClaim,
            FunctionalRoleArg::GrandPrizeAnchor => Self::GrandPrizeAnchor,
            FunctionalRoleArg::ActiveMilestone => Self::ActiveMilestone,
            FunctionalRoleArg::GridSelectionCursor => Self::GridSelectionCursor,
            FunctionalRoleArg::DetailInspectShowcase => Self::DetailInspectShowcase,
            FunctionalRoleArg::StandardCard => Self::StandardCard,
            FunctionalRoleArg::RecededCompleted => Self::RecededCompleted,
            FunctionalRoleArg::SettingsFormSection => Self::SettingsFormSection,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum LuminanceKeyArg {
    HighKeySunlit,
    SplitChiaroscuro,
    LowKeyLuminous,
}

impl From<LuminanceKeyArg> for LuminanceKey {
    fn from(v: LuminanceKeyArg) -> Self {
        match v {
            LuminanceKeyArg::HighKeySunlit => Self::HighKeySunlit,
            LuminanceKeyArg::SplitChiaroscuro => Self::SplitChiaroscuro,
            LuminanceKeyArg::LowKeyLuminous => Self::LowKeyLuminous,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum MaterialArg {
    WoodCedar,
    CandyEnamel,
    ParchmentPaper,
    CyberMetal,
    GemGloss,
}

impl From<MaterialArg> for MaterialShadowProfile {
    fn from(v: MaterialArg) -> Self {
        match v {
            MaterialArg::WoodCedar => Self::WoodCedar,
            MaterialArg::CandyEnamel => Self::CandyEnamel,
            MaterialArg::ParchmentPaper => Self::ParchmentPaper,
            MaterialArg::CyberMetal => Self::CyberMetal,
            MaterialArg::GemGloss => Self::GemGloss,
        }
    }
}

#[derive(Subcommand)]
pub enum ColorCmd {
    /// Apply continuous OKLCH hue-shifted material shading (replaces naive RGB darken) and emit ShadingTrace JSON.
    Shade {
        /// Input sRGB hex color (e.g. `#3DB9CA` or `3DB9CA`).
        #[arg(long)]
        hex: String,
        /// Perceptual OKLab lightness shift (negative = shadow/thick lip, positive = highlight).
        #[arg(long, allow_hyphen_values = true)]
        delta_l: f32,
        /// Material shadow anchor curve.
        #[arg(long, value_enum, default_value_t = MaterialArg::CandyEnamel)]
        material: MaterialArg,
        /// Light temperature in `[-1.0 cool .. +1.0 warm]`.
        #[arg(long, allow_hyphen_values = true, default_value_t = 0.35)]
        temp: f32,
    },
    /// Inspect real rendered glyph legibility from `(bg_only, face_only, final)` PNGs using contour-normal & fixed-bbox EDT metrics.
    InspectGlyph {
        #[arg(long)]
        bg: PathBuf,
        #[arg(long)]
        face: PathBuf,
        #[arg(long = "final")]
        final_img: PathBuf,
        #[arg(long)]
        fg: String,
        #[arg(long)]
        font_px: f32,
        /// Effective stroke thickness exposed OUTSIDE the unstroked glyph face (`0.0` for unstroked).
        #[arg(long, default_value_t = 0.0)]
        outer_stroke_px: f32,
        #[arg(long, default_value_t = 0.0)]
        shadow_dy: f32,
        #[arg(long, default_value = "widget")]
        id: String,
    },
    /// Extract role-decoupled 6-role OKLab game UI palette from a reference image (Hybrid Agent regions or Pure-Rust fallback).
    Extract {
        #[arg(long)]
        image: PathBuf,
        /// Optional JSON array of `SemanticRegionSpec` rects provided by an Agent or manual benchmark.
        #[arg(long)]
        regions: Option<PathBuf>,
        /// Optional output JSON path.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Deterministically synthesize ranked OKLCH game UI palette candidates (including multi-modal variants) from a `ColorIntentSpec` JSON.
    Synthesize {
        #[arg(long)]
        intent: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Derive a chromatic self-tinted outline & 4-sided thick bezel ramp in OKLCH space (replaces uniform harsh black outlines on cozy cards).
    Outline {
        /// Surface base hex color (e.g. `#84D830` or `#F672AE`).
        #[arg(long)]
        hex: String,
        #[arg(long, value_enum, default_value_t = MaterialArg::CandyEnamel)]
        material: MaterialArg,
        /// Enable HighKeySunlit daylight curve (lighter outline shift & brighter interior paper tint).
        #[arg(long, default_value_t = true)]
        high_key: bool,
    },
    /// Query the deterministic Function-First Visual Energy Budget for a UI widget role (e.g. GridSelectionCursor vs UrgentRewardClaim).
    RoleBudget {
        #[arg(long, value_enum)]
        role: FunctionalRoleArg,
        #[arg(long, value_enum, default_value_t = LuminanceKeyArg::HighKeySunlit)]
        luminance_key: LuminanceKeyArg,
    },
}

pub fn run_color(cmd: ColorCmd) -> Result<String, String> {
    match cmd {
        ColorCmd::Shade {
            hex,
            delta_l,
            material,
            temp,
        } => {
            if !delta_l.is_finite() {
                return Err(format!("invalid --delta-l `{delta_l}`: must be finite"));
            }
            if !temp.is_finite() {
                return Err(format!("invalid --temp `{temp}`: must be finite"));
            }
            let color = Color::from_hex(&hex).map_err(|e| format!("invalid --hex `{hex}`: {e}"))?;
            let (_out_col, trace) = shade_oklch(color, delta_l, material.into(), temp);
            serde_json::to_string_pretty(&trace).map_err(|e| e.to_string())
        }
        ColorCmd::InspectGlyph {
            bg,
            face,
            final_img,
            fg,
            font_px,
            outer_stroke_px,
            shadow_dy,
            id,
        } => {
            if !font_px.is_finite() || font_px <= 0.0 {
                return Err(format!(
                    "invalid --font-px `{font_px}`: must be finite and > 0"
                ));
            }
            if !outer_stroke_px.is_finite() || outer_stroke_px < 0.0 {
                return Err(format!(
                    "invalid --outer-stroke-px `{outer_stroke_px}`: must be finite and >= 0"
                ));
            }
            if !shadow_dy.is_finite() {
                return Err(format!("invalid --shadow-dy `{shadow_dy}`: must be finite"));
            }
            let fg_col = Color::from_hex(&fg).map_err(|e| format!("invalid --fg `{fg}`: {e}"))?;
            let report = inspect_glyph_legibility_from_paths(
                &id,
                &bg,
                &face,
                &final_img,
                fg_col,
                font_px,
                outer_stroke_px,
                shadow_dy,
            )?;
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())
        }
        ColorCmd::Extract {
            image,
            regions,
            out,
        } => {
            let region_vec: Option<Vec<SemanticRegionSpec>> = match regions {
                Some(path) => {
                    let raw = std::fs::read_to_string(&path)
                        .map_err(|e| format!("failed to read `{}`: {e}", path.display()))?;
                    let parsed: Vec<SemanticRegionSpec> = serde_json::from_str(&raw)
                        .map_err(|e| format!("invalid regions JSON `{}`: {e}", path.display()))?;
                    Some(parsed)
                }
                None => None,
            };
            let report = extract_palette_from_path(&image, region_vec.as_deref())?;
            let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
            if let Some(out_path) = out {
                if let Some(parent) = out_path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&out_path, &json).map_err(|e| e.to_string())?;
            }
            Ok(json)
        }
        ColorCmd::Synthesize { intent, out } => {
            let raw = std::fs::read_to_string(&intent)
                .map_err(|e| format!("failed to read `{}`: {e}", intent.display()))?;
            let spec: ColorIntentSpec = serde_json::from_str(&raw)
                .map_err(|e| format!("invalid intent JSON `{}`: {e}", intent.display()))?;
            let report = synthesize_palettes_from_intent(&spec);
            let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
            if let Some(out_path) = out {
                if let Some(parent) = out_path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&out_path, &json).map_err(|e| e.to_string())?;
            }
            Ok(json)
        }
        ColorCmd::Outline {
            hex,
            material,
            high_key,
        } => {
            let color = Color::from_hex(&hex).map_err(|e| format!("invalid --hex `{hex}`: {e}"))?;
            let spec = derive_chromatic_outline(color, material.into(), high_key);
            serde_json::to_string_pretty(&spec).map_err(|e| e.to_string())
        }
        ColorCmd::RoleBudget {
            role,
            luminance_key,
        } => {
            let budget = resolve_functional_energy(role.into(), luminance_key.into());
            serde_json::to_string_pretty(&budget).map_err(|e| e.to_string())
        }
    }
}
