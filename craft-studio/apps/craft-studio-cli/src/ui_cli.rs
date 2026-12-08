use std::path::{Path, PathBuf};

use clap::{Subcommand, ValueEnum};
use craft_ui_composer::{
    AestheticLintReport, ButtonVariant, ContourPolicy, ContrastReport, ExportManifest,
    FiveScreenBenchmarkOutcome, InteractionState, NineSliceMetadata, ScreenArchetype, StyleDNA,
    UIBrief, UINode, UISpec, bake_button_standalone, bake_panel_standalone, canonical_brief,
    compile_ui, compile_ui_scaled, evaluate_aesthetics, evaluate_aesthetics_with_telemetry,
    evaluate_contrast, evaluate_rendered_aesthetics, export_layered_output, list_presets, render_candidate_comparison_sheet,
    render_component_stress_sheet, render_dialog_showcase, render_five_screen_benchmark,
    sample_dialog_spec, solve_layout, style_by_name,
};
use serde::Serialize;

#[derive(Clone, Copy, ValueEnum)]
pub enum VariantArg {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

impl From<VariantArg> for ButtonVariant {
    fn from(v: VariantArg) -> Self {
        match v {
            VariantArg::Primary => ButtonVariant::Primary,
            VariantArg::Secondary => ButtonVariant::Secondary,
            VariantArg::Danger => ButtonVariant::Danger,
            VariantArg::Ghost => ButtonVariant::Ghost,
        }
    }
}

#[derive(Subcommand)]
pub enum UiCmd {
    /// List all built-in commercial Game UI StyleDNA presets.
    Presets,
    /// Dump a built-in StyleDNA preset (and optionally its sample dialog UISpec) as editable JSON.
    Preset {
        name: String,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long)]
        spec_out: Option<PathBuf>,
    },
    /// Render the 4-State + 9-Slice Stretch Stress Verification Sheet for a StyleDNA.
    Stress {
        /// Path to a StyleDNA JSON file, or a built-in preset name.
        #[arg(long)]
        style: String,
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Compile a declarative UISpec + StyleDNA into composite PNG, 7 separated PSD layers, recipe, and 9-slice JSON.
    Compile {
        /// Path to a StyleDNA JSON file, or a built-in preset name.
        #[arg(long)]
        style: String,
        /// Path to a UISpec JSON file.
        #[arg(long)]
        spec: PathBuf,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long, default_value = "ui_screen")]
        stem: String,
        /// Optional HiDPI/Retina pixel multiplier (e.g. `2.0` for crisp 2560x1440 2K output; clamped to [0.25, 3.0]).
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
    },
    /// Render the built-in full Game Dialog showcase + 7 layers + stress sheet for a StyleDNA.
    Showcase {
        #[arg(long)]
        style: String,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        stem: Option<String>,
    },
    /// Bake a standalone 9-slice panel PNG + separated layers + Unity/Godot/Unreal border metadata.
    NineSlice {
        #[arg(long)]
        style: String,
        #[arg(long, default_value_t = 180)]
        width: u32,
        #[arg(long, default_value_t = 140)]
        height: u32,
        #[arg(long, default_value_t = false)]
        recessed: bool,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long, default_value = "panel_9slice")]
        stem: String,
    },
    /// Bake all 4 interactive states (normal, hover, pressed, disabled) of a Game UI button.
    Button {
        #[arg(long)]
        style: String,
        #[arg(long)]
        label: String,
        #[arg(long, value_enum, default_value_t = VariantArg::Primary)]
        variant: VariantArg,
        #[arg(long, default_value_t = 220)]
        width: u32,
        #[arg(long, default_value_t = 54)]
        height: u32,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long, default_value = "button")]
        stem: String,
    },
    /// Compile a pure semantic UIBrief JSON (or canonical archetype name: guild/inventory/character/quest_log/settings)
    /// into 3 distinct layout candidates, a 3-up visual comparison board, aesthetic lint scores,
    /// and full 7-layer + PSD recipe + ui_bounds.json export for the top-ranked candidate.
    Brief {
        /// Path to a UIBrief JSON file, or a canonical archetype slug (`guild`, `inventory`, `character`, `quest_log`, `settings`).
        #[arg(long)]
        brief: String,
        /// Path to a StyleDNA JSON file, or a built-in preset name.
        #[arg(long)]
        style: String,
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        stem: Option<String>,
    },
    /// Run the 5-Screen Commercial UI Acceptance Benchmark (Guild, Inventory, Character, QuestLog, Settings)
    /// under one StyleDNA, exporting all 7-layer bundles + ui_bounds.json + unified 5-screen showcase board.
    #[command(alias = "benchmark-5")]
    Benchmark5 {
        #[arg(long)]
        style: String,
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Run the deterministic Aesthetic & Visual-Hierarchy Linter on a UISpec + StyleDNA.
    /// Bakes the screen at 1× and folds in the pixel-level render audit (rendered WCAG under real
    /// skins, flat-surface share) unless `--structural-only` is given.
    Lint {
        #[arg(long)]
        style: String,
        #[arg(long)]
        spec: PathBuf,
        /// Skip baking and lint the spec tree only (fast, but blind to skins, stamps and textures).
        #[arg(long)]
        structural_only: bool,
    },
}

fn load_style(spec: &str) -> Result<StyleDNA, String> {
    if let Some(s) = style_by_name(spec) {
        return Ok(s);
    }
    StyleDNA::from_json_file(Path::new(spec))
        .map_err(|e| format!("failed to load StyleDNA `{spec}` (not a built-in preset either): {e}"))
}

pub fn run_ui(cmd: UiCmd) -> Result<String, String> {
    match cmd {
        UiCmd::Presets => {
            #[derive(Serialize)]
            struct PresetsOut {
                styles: Vec<&'static str>,
            }
            let styles = list_presets();
            serde_json::to_string_pretty(&PresetsOut { styles }).map_err(|e| e.to_string())
        }
        UiCmd::Preset {
            name,
            out,
            spec_out,
        } => {
            let style = style_by_name(&name).ok_or_else(|| {
                format!(
                    "unknown style preset `{name}`; available: {}",
                    list_presets().join(", ")
                )
            })?;
            let json = style.to_json_pretty().map_err(|e| e.to_string())?;
            if let Some(parent) = out.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out, json).map_err(|e| e.to_string())?;

            let spec_path = if let Some(sp) = spec_out {
                let sample = sample_dialog_spec(&style);
                let sp_json = serde_json::to_string_pretty(&sample).map_err(|e| e.to_string())?;
                if let Some(parent) = sp.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&sp, sp_json).map_err(|e| e.to_string())?;
                Some(sp.display().to_string())
            } else {
                None
            };

            #[derive(Serialize)]
            struct DumpOut {
                style: String,
                out: String,
                spec_out: Option<String>,
            }
            serde_json::to_string_pretty(&DumpOut {
                style: style.name,
                out: out.display().to_string(),
                spec_out: spec_path,
            })
            .map_err(|e| e.to_string())
        }
        UiCmd::Stress { style, out } => {
            let dna = load_style(&style)?;
            let outcome = render_component_stress_sheet(&dna).map_err(|e| e.to_string())?;
            if let Some(parent) = out.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            outcome.sheet.save(&out).map_err(|e| e.to_string())?;

            #[derive(Serialize)]
            struct StressOut {
                style: String,
                out: String,
                max_corner_channel_diff: u8,
                nine_slice: NineSliceMetadata,
                widget_contrast: ContrastReport,
            }
            serde_json::to_string_pretty(&StressOut {
                style: dna.name,
                out: out.display().to_string(),
                max_corner_channel_diff: outcome.max_corner_channel_diff,
                nine_slice: outcome.nine_slice,
                widget_contrast: outcome.widget_contrast,
            })
            .map_err(|e| e.to_string())
        }
        UiCmd::Compile {
            style,
            spec,
            out_dir,
            stem,
            scale,
        } => {
            let dna = load_style(&style)?;
            let ui_spec = UISpec::from_json_file(&spec).map_err(|e| e.to_string())?;
            let outcome = compile_ui_scaled(&ui_spec, &dna, scale).map_err(|e| e.to_string())?;
            let manifest = export_layered_output(&outcome, &out_dir, &stem)
                .map_err(|e| e.to_string())?;
            let lint = evaluate_rendered_aesthetics(&ui_spec, &dna, &outcome);
            std::fs::write(
                out_dir.join(format!("{stem}_lint.json")),
                serde_json::to_string_pretty(&lint).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())
        }
        UiCmd::Showcase {
            style,
            out_dir,
            stem,
        } => {
            let dna = load_style(&style)?;
            let stem_name = stem.unwrap_or_else(|| dna.name.clone());
            let dialog = render_dialog_showcase(&dna).map_err(|e| e.to_string())?;
            let manifest = export_layered_output(&dialog, &out_dir, &stem_name)
                .map_err(|e| e.to_string())?;

            let stress = render_component_stress_sheet(&dna).map_err(|e| e.to_string())?;
            let stress_path = out_dir.join(format!("{stem_name}_stress_sheet.png"));
            stress.sheet.save(&stress_path).map_err(|e| e.to_string())?;

            #[derive(Serialize)]
            struct ShowcaseOut {
                manifest: ExportManifest,
                stress_sheet: String,
                max_corner_channel_diff: u8,
            }
            serde_json::to_string_pretty(&ShowcaseOut {
                manifest,
                stress_sheet: stress_path.display().to_string(),
                max_corner_channel_diff: stress.max_corner_channel_diff,
            })
            .map_err(|e| e.to_string())
        }
        UiCmd::NineSlice {
            style,
            width,
            height,
            recessed,
            out_dir,
            stem,
        } => {
            let dna = load_style(&style)?;
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let (composite, layers, recipe, meta) =
                bake_panel_standalone(&dna, width, height, recessed, true)
                    .map_err(|e| e.to_string())?;

            let comp_path = out_dir.join(format!("{stem}.png"));
            composite.save(&comp_path).map_err(|e| e.to_string())?;

            let layers_dir = out_dir.join("layers");
            std::fs::create_dir_all(&layers_dir).map_err(|e| e.to_string())?;
            let mut layer_files = Vec::new();
            for (name, img) in layers.named_layers() {
                let p = layers_dir.join(format!("{name}.png"));
                img.save(&p).map_err(|e| e.to_string())?;
                layer_files.push(p.display().to_string());
            }

            let meta_path = out_dir.join(format!("{stem}_nine_slice.json"));
            std::fs::write(
                &meta_path,
                serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;

            let recipe_path = out_dir.join(format!("{stem}_photocraft_recipe.json"));
            std::fs::write(
                &recipe_path,
                serde_json::to_string_pretty(&recipe).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;

            #[derive(Serialize)]
            struct NineOut {
                composite_png: String,
                nine_slice_json: String,
                photocraft_recipe_json: String,
                layer_pngs: Vec<String>,
                nine_slice: NineSliceMetadata,
            }
            serde_json::to_string_pretty(&NineOut {
                composite_png: comp_path.display().to_string(),
                nine_slice_json: meta_path.display().to_string(),
                photocraft_recipe_json: recipe_path.display().to_string(),
                layer_pngs: layer_files,
                nine_slice: meta,
            })
            .map_err(|e| e.to_string())
        }
        UiCmd::Button {
            style,
            label,
            variant,
            width,
            height,
            out_dir,
            stem,
        } => {
            let dna = load_style(&style)?;
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let mut files = Vec::new();
            let states = [
                ("normal", InteractionState::Normal),
                ("hover", InteractionState::Hover),
                ("pressed", InteractionState::Pressed),
                ("disabled", InteractionState::Disabled),
            ];
            for (sname, st) in states {
                let (img, _layers, _recipe) =
                    bake_button_standalone(&dna, &label, variant.into(), st, width, height)
                        .map_err(|e| e.to_string())?;
                let p = out_dir.join(format!("{stem}_{sname}.png"));
                img.save(&p).map_err(|e| e.to_string())?;
                files.push(p.display().to_string());
            }
            #[derive(Serialize)]
            struct BtnOut {
                style: String,
                label: String,
                states: Vec<String>,
            }
            serde_json::to_string_pretty(&BtnOut {
                style: dna.name,
                label,
                states: files,
            })
            .map_err(|e| e.to_string())
        }
        UiCmd::Brief {
            brief,
            style,
            out_dir,
            stem,
        } => {
            let dna = load_style(&style)?;
            let ui_brief = if let Some(arch) = ScreenArchetype::from_name(&brief) {
                canonical_brief(arch)
            } else {
                UIBrief::from_json_file(Path::new(&brief))
                    .map_err(|e| format!("failed to load UIBrief `{brief}`: {e}"))?
            };
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let cmp = render_candidate_comparison_sheet(&ui_brief, &dna)
                .map_err(|e| e.to_string())?;

            let stem_name = stem.unwrap_or_else(|| {
                format!("{}_{}", dna.name, ui_brief.archetype.slug())
            });
            let compare_png = out_dir.join(format!("{stem_name}_candidates_compare.png"));
            cmp.sheet.save(&compare_png).map_err(|e| e.to_string())?;

            let best = &cmp.candidates[cmp.recommended_index];
            let manifest = export_layered_output(&best.outcome, &out_dir, &stem_name)
                .map_err(|e| e.to_string())?;

            let brief_dump = out_dir.join(format!("{stem_name}_brief.json"));
            std::fs::write(
                &brief_dump,
                ui_brief.to_json_pretty().map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;

            #[derive(Serialize)]
            struct CandidateSummary {
                variant_index: usize,
                strategy_id: &'static str,
                strategy_name_zh: &'static str,
                score: u32,
                wcag_min_ratio: f32,
                overlaps: usize,
                primary_ctas: usize,
            }
            #[derive(Serialize)]
            struct BriefOut {
                style: String,
                archetype: ScreenArchetype,
                recommended_index: usize,
                comparison_sheet_png: String,
                manifest: ExportManifest,
                recommended_lint: AestheticLintReport,
                candidates: Vec<CandidateSummary>,
            }
            let candidates = cmp
                .candidates
                .iter()
                .map(|c| CandidateSummary {
                    variant_index: c.candidate.variant_index,
                    strategy_id: c.candidate.strategy_id,
                    strategy_name_zh: c.candidate.strategy_name_zh,
                    score: c.lint.overall_score,
                    wcag_min_ratio: c.lint.wcag_min_ratio,
                    overlaps: c.lint.sibling_overlaps,
                    primary_ctas: c.lint.primary_cta_count,
                })
                .collect();
            serde_json::to_string_pretty(&BriefOut {
                style: dna.name,
                archetype: ui_brief.archetype,
                recommended_index: cmp.recommended_index,
                comparison_sheet_png: compare_png.display().to_string(),
                manifest,
                recommended_lint: best.lint.clone(),
                candidates,
            })
            .map_err(|e| e.to_string())
        }
        UiCmd::Benchmark5 { style, out_dir } => {
            let dna = load_style(&style)?;
            let out: FiveScreenBenchmarkOutcome =
                render_five_screen_benchmark(&dna, &out_dir).map_err(|e| e.to_string())?;
            serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
        }
        UiCmd::Lint {
            style,
            spec,
            structural_only,
        } => {
            let dna = load_style(&style)?;
            dna.validate().map_err(|e| e.to_string())?;
            let ui_spec = UISpec::from_json_file(&spec).map_err(|e| e.to_string())?;
            let report = if !structural_only {
                let outcome = compile_ui(&ui_spec, &dna).map_err(|e| e.to_string())?;
                evaluate_rendered_aesthetics(&ui_spec, &dna, &outcome)
            } else if tree_has_die_cut(&ui_spec.root) {
                let outcome = compile_ui(&ui_spec, &dna).map_err(|e| e.to_string())?;
                evaluate_aesthetics_with_telemetry(
                    &ui_spec,
                    &dna,
                    &outcome.layout,
                    &outcome.contrast,
                    &outcome.die_cut_telemetry,
                )
            } else {
                // Fast path: skip full pixel baking when no `ConstrainedDieCut` node needs EDT telemetry.
                let fonts = craft_ui_composer::text::FontEngine::from_typography(
                    &dna.typography,
                    &dna.name,
                );
                let layout = solve_layout(&ui_spec, &dna, &fonts);
                let contrast = evaluate_contrast(&ui_spec, &dna);
                evaluate_aesthetics(&ui_spec, &dna, &layout, &contrast)
            };
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())
        }
    }
}

fn tree_has_die_cut(node: &UINode) -> bool {
    match node {
        UINode::Button { contour, .. } | UINode::IconSlot { contour, .. } => {
            matches!(contour, Some(ContourPolicy::ConstrainedDieCut(_)))
        }
        UINode::Column { children, .. }
        | UINode::Row { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. }
        | UINode::Panel { children, .. } => children.iter().any(tree_has_die_cut),
        UINode::AnchorOverlay { items, .. } => items.iter().any(|it| tree_has_die_cut(&it.node)),
        UINode::DockSplit { panes, .. } => panes.iter().any(|p| tree_has_die_cut(&p.node)),
        UINode::ProgressBar { .. }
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
        | UINode::EqCurve { .. } => false,
    }
}
