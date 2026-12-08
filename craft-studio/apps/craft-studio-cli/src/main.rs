mod color_cli;
mod material_cli;
mod ui_cli;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};
use craft_seamless::{
    ImageF32, SeamlessOptions, SeamlessStrategy, TileAxis, analyze_seams, make_seamless,
    offset_half, render_comparison_sheet, render_diagnostic_sheet, render_tiled,
};
use craft_ui_composer::svg_skin::{
    SvgIssueSeverity, audit_svg_functional_semantics, render_svg_to_rgba, split_svg_layers,
    validate_svg_safe_subset, validate_svg_with_geometry_gate,
};
use craft_ui_composer::svg_trace::{
    SvgFidelityReport, SvgPurifyOptions, SvgPurifyReport, SvgTraceMode,
    compare_svg_file_against_source, purify_traced_svg, read_image_dimensions, recolor_svg_oklch,
    trace_image_via_http,
};
use serde::Serialize;

#[derive(Parser)]
#[command(
    name = "craft-studio",
    version,
    about = "AI-Agent-first procedural game art workshop CLI (seamless, PBR materials, game UI)"
)]
struct Cli {
    #[command(subcommand)]
    domain: Domain,
}

#[derive(Subcommand)]
enum Domain {
    /// Four-way / unidirectional seamless texture analysis, repair, and visual sheets.
    Seamless {
        #[command(subcommand)]
        cmd: SeamlessCmd,
    },
    /// Substance-Designer-class procedural PBR material DAG engine & 3D GGX contact sheets.
    Material {
        #[command(subcommand)]
        cmd: material_cli::MaterialCmd,
    },
    /// Game UI StyleDNA + Auto-Layout + Pseudo-3D Heightfield Baker + 9-Slice & PSD compiler.
    Ui {
        #[command(subcommand)]
        cmd: ui_cli::UiCmd,
    },
    /// CraftSVG safe-subset validation, deterministic resvg rasterization, and top-level group layer splitting.
    Svg {
        #[command(subcommand)]
        cmd: SvgCmd,
    },
    /// Perceptual Game UI Color Intelligence (OKLCH shading, pixel glyph legibility, reference extraction, intent synthesis).
    Color {
        #[command(subcommand)]
        cmd: color_cli::ColorCmd,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum SvgValidateProfile {
    /// Strict CraftSVG template gate (includes single-contour double-stroke shell check).
    Template,
    /// Static traced icon/ornament safe-subset gate (flags security/resvg errors; keeps double-stroke as warning).
    Asset,
}

#[derive(Clone, Copy, ValueEnum)]
enum SvgTraceModeArg {
    Icon,
    Ornament,
    WidgetSkin,
}

impl From<SvgTraceModeArg> for SvgTraceMode {
    fn from(v: SvgTraceModeArg) -> Self {
        match v {
            SvgTraceModeArg::Icon => SvgTraceMode::Icon,
            SvgTraceModeArg::Ornament => SvgTraceMode::Ornament,
            SvgTraceModeArg::WidgetSkin => SvgTraceMode::WidgetSkin,
        }
    }
}

#[derive(Subcommand)]
enum SvgCmd {
    /// Validate an SVG file against the CraftSVG safe subset and inspect viewBox & top-level `<g id="...">` groups.
    Validate {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long, value_enum, default_value_t = SvgValidateProfile::Template)]
        profile: SvgValidateProfile,
        /// Optional Function-First semantic role gate (forbids sunburst rays on selection/inspect/settings skins & checks chromatic outlines).
        #[arg(long, value_enum)]
        role: Option<color_cli::FunctionalRoleArg>,
        /// Luminance key used alongside `--role` semantic audit.
        #[arg(long, value_enum, default_value_t = color_cli::LuminanceKeyArg::HighKeySunlit)]
        luminance_key: color_cli::LuminanceKeyArg,
    },
    /// Rasterize an SVG file to straight-alpha RGBA PNG via `resvg` with shared system fontdb.
    Render {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        height: Option<u32>,
        #[arg(long)]
        scale: Option<f32>,
    },
    /// Split an SVG file by top-level `<g id="...">` groups into composite PNG, layer PNGs, cropped part SVGs, ui_bounds.json, and photocraft_recipe.json.
    Split {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long)]
        out_dir: PathBuf,
    },
    /// Complete a traced SVG cut by its crop: strip named top-level groups (traced backdrop, cut
    /// fragments) and/or mirror it across a cut side, then report the sides still cut.
    Complete {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Comma-separated top-level group ids to remove.
        #[arg(long)]
        strip: Option<String>,
        /// Mirror across this cut side (`left` | `right` | `top` | `bottom`).
        #[arg(long)]
        mirror: Option<String>,
    },
    /// Propose decorative elements to vectorize from a reference image (normalized crops).
    Propose {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long, default_value_t = 12)]
        max: usize,
    },
    /// Purify a raw traced SVG (strip `<g id="background">`, optionally strip garbled text/labels, tight-crop viewBox via resvg alpha bbox).
    Purify {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value_t = SvgTraceModeArg::Icon)]
        mode: SvgTraceModeArg,
        #[arg(long)]
        orig_width: Option<u32>,
        #[arg(long)]
        orig_height: Option<u32>,
        /// Keep background shapes instead of stripping `<g id="background">`.
        #[arg(long, default_value_t = false)]
        keep_bg: bool,
        /// Force stripping `<g id="label|text|visible-numbers">` & `<text>` (always enabled for `widget-skin`).
        #[arg(long, default_value_t = false)]
        strip_text: bool,
        /// Disable exact resvg rendered-alpha tight viewBox cropping.
        #[arg(long, default_value_t = false)]
        no_tight_crop: bool,
    },
    /// Perceptually recolor chromatic fills & gradients inside an SVG in OKLCH space while preserving dark ink outlines and white highlights.
    Recolor {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Hue rotation in degrees (e.g. `150` shifts warm coral/gold toward jade/cyan).
        #[arg(long, allow_hyphen_values = true)]
        hue_shift: f32,
        #[arg(long, default_value_t = 1.0)]
        chroma_scale: f32,
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        lightness_shift: f32,
    },
    /// Quantitatively compare a traced CraftSVG (rendered by resvg) against its source PNG (Silhouette IoU, OKLab ΔE, BG-leak, verdict + 4-panel QA sheet).
    Compare {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        svg: PathBuf,
        #[arg(long, value_enum, default_value_t = SvgTraceModeArg::Icon)]
        mode: SvgTraceModeArg,
        #[arg(long)]
        qa_out: Option<PathBuf>,
    },
    /// End-to-end vectorization via local Unlimited-SVG server -> Rust purify -> optional OKLCH recolor -> quantitative Compare Gate + visual QA sheet.
    Trace {
        #[arg(long = "in")]
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value_t = SvgTraceModeArg::Icon)]
        mode: SvgTraceModeArg,
        #[arg(long)]
        server: Option<String>,
        #[arg(long)]
        qa_out: Option<PathBuf>,
        #[arg(long)]
        raw_out: Option<PathBuf>,
        #[arg(long, default_value_t = false)]
        strip_text: bool,
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        hue_shift: f32,
        #[arg(long, default_value_t = 0.0)]
        temperature: f32,
        #[arg(long, default_value_t = 8192)]
        max_tokens: u32,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum AxisArg {
    Both,
    Horizontal,
    Vertical,
}

impl From<AxisArg> for TileAxis {
    fn from(v: AxisArg) -> Self {
        match v {
            AxisArg::Both => TileAxis::Both,
            AxisArg::Horizontal => TileAxis::Horizontal,
            AxisArg::Vertical => TileAxis::Vertical,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum StrategyArg {
    Auto,
    Pyramid,
    Quilt,
    Inpaint,
}

impl From<StrategyArg> for SeamlessStrategy {
    fn from(v: StrategyArg) -> Self {
        match v {
            StrategyArg::Auto => SeamlessStrategy::Auto,
            StrategyArg::Pyramid => SeamlessStrategy::MultibandPyramid,
            StrategyArg::Quilt => SeamlessStrategy::MinCutQuilt,
            StrategyArg::Inpaint => SeamlessStrategy::OffsetInpaint,
        }
    }
}

#[derive(Subcommand)]
enum SeamlessCmd {
    /// Analyze edge discontinuity, lighting drift, repetitiveness, and recommend repair strategy.
    Analyze {
        input: PathBuf,
        #[arg(long, value_enum, default_value_t = AxisArg::Both)]
        axis: AxisArg,
        /// Optional diagnostic contact sheet output PNG (heatmap | 2x2 | 3x3).
        #[arg(long)]
        sheet_out: Option<PathBuf>,
        #[arg(long, default_value_t = 384)]
        panel_size: u32,
    },
    /// Make an image seamlessly tileable and output JSON before/after metrics + optional comparison sheet.
    Fix {
        input: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value_t = AxisArg::Both)]
        axis: AxisArg,
        #[arg(long, value_enum, default_value_t = StrategyArg::Auto)]
        strategy: StrategyArg,
        /// Illumination equalization strength [0.0..1.0]; omit to auto-decide from drift.
        #[arg(long)]
        equalize: Option<f32>,
        #[arg(long)]
        overlap: Option<f32>,
        #[arg(long, default_value_t = 120)]
        poisson_iters: usize,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Optional Before/After comparison contact sheet PNG.
        #[arg(long)]
        compare_out: Option<PathBuf>,
        #[arg(long, default_value_t = 384)]
        panel_size: u32,
    },
    /// Render an NxM tiled preview image (optionally with dashed seam guide lines).
    Tile {
        input: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long, default_value_t = 2)]
        nx: u32,
        #[arg(long, default_value_t = 2)]
        ny: u32,
        #[arg(long, default_value_t = false)]
        guides: bool,
    },
    /// Shift texture by 50% (wrap) so seams move to center for visual check or manual painting.
    OffsetHalf {
        input: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value_t = AxisArg::Both)]
        axis: AxisArg,
    },
    /// Generate 3 rich synthetic non-seamless benchmark textures (organic, stone_bricks, ui_metal_trim).
    GenSamples {
        #[arg(short, long)]
        out_dir: PathBuf,
        #[arg(long, default_value_t = 512)]
        size: u32,
    },
}

fn ensure_parent_dir(path: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create directory `{}`: {e}", parent.display()))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok((json, code)) => {
            println!("{json}");
            code
        }
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(String, ExitCode), String> {
    match cli.domain {
        Domain::Seamless { cmd } => run_seamless(cmd).map(|s| (s, ExitCode::SUCCESS)),
        Domain::Material { cmd } => material_cli::run_material(cmd).map(|s| (s, ExitCode::SUCCESS)),
        Domain::Ui { cmd } => ui_cli::run_ui(cmd).map(|s| (s, ExitCode::SUCCESS)),
        Domain::Svg { cmd } => run_svg(cmd),
        Domain::Color { cmd } => color_cli::run_color(cmd).map(|s| (s, ExitCode::SUCCESS)),
    }
}

fn run_svg(cmd: SvgCmd) -> Result<(String, ExitCode), String> {
    match cmd {
        SvgCmd::Validate {
            input,
            profile,
            role,
            luminance_key,
        } => {
            let svg = std::fs::read_to_string(&input)
                .map_err(|e| format!("failed to read `{}`: {e}", input.display()))?;
            let report = if let Some(role_arg) = role {
                audit_svg_functional_semantics(&svg, role_arg.into(), luminance_key.into())
            } else {
                match profile {
                    SvgValidateProfile::Template => validate_svg_with_geometry_gate(&svg),
                    SvgValidateProfile::Asset => validate_svg_safe_subset(&svg),
                }
            };
            let code = if report.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            };
            let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
            Ok((json, code))
        }
        SvgCmd::Render {
            input,
            out,
            width,
            height,
            scale,
        } => {
            let svg = std::fs::read_to_string(&input)
                .map_err(|e| format!("failed to read `{}`: {e}", input.display()))?;
            let report = validate_svg_safe_subset(&svg);
            if !report.valid {
                let err_summary = report
                    .issues
                    .iter()
                    .filter(|i| i.severity == SvgIssueSeverity::Error)
                    .map(|i| format!("line {} [{}]: {}", i.line, i.code, i.message))
                    .collect::<Vec<_>>()
                    .join("; ");
                return Err(format!("SVG validation failed: {err_summary}"));
            }

            let nat_w = report.width.max(1.0);
            let nat_h = report.height.max(1.0);
            let s = scale.unwrap_or(1.0);
            if !s.is_finite() || s <= 0.0 {
                return Err(format!("invalid --scale `{s}`: must be finite and > 0"));
            }

            let (target_w, target_h) = match (width, height) {
                (Some(w), Some(h)) => (w, h),
                (Some(w), None) => (w, ((w as f32 * nat_h / nat_w).round() as u32).max(1)),
                (None, Some(h)) => (((h as f32 * nat_w / nat_h).round() as u32).max(1), h),
                (None, None) => (
                    ((nat_w * s).round() as u32).max(1),
                    ((nat_h * s).round() as u32).max(1),
                ),
            };

            let t0 = Instant::now();
            let img = render_svg_to_rgba(&svg, target_w, target_h).map_err(|e| e.to_string())?;
            let render_ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;

            ensure_parent_dir(&out)?;
            img.save(&out).map_err(|e| e.to_string())?;

            #[derive(Serialize)]
            struct SvgRenderOut {
                out_png: String,
                width: u32,
                height: u32,
                render_ms: f64,
                warnings: Vec<String>,
            }
            let json = serde_json::to_string_pretty(&SvgRenderOut {
                out_png: out.display().to_string(),
                width: target_w,
                height: target_h,
                render_ms,
                warnings: report.warnings,
            })
            .map_err(|e| e.to_string())?;
            Ok((json, ExitCode::SUCCESS))
        }
        SvgCmd::Split { input, out_dir } => {
            let svg = std::fs::read_to_string(&input)
                .map_err(|e| format!("failed to read `{}`: {e}", input.display()))?;
            let manifest = split_svg_layers(&svg, &out_dir).map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
            Ok((json, ExitCode::SUCCESS))
        }
        SvgCmd::Complete {
            input,
            out,
            strip,
            mirror,
        } => {
            let mut svg = std::fs::read_to_string(&input)
                .map_err(|e| format!("failed to read `{}`: {e}", input.display()))?;
            if let Some(ids) = strip.as_deref() {
                let ids: Vec<&str> = ids.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
                svg = craft_ui_composer::strip_svg_groups(&svg, &ids);
            }
            if let Some(side) = mirror.as_deref() {
                svg = craft_ui_composer::mirror_complete_svg(&svg, side).map_err(|e| e.to_string())?;
            }
            let (nw, nh) = craft_ui_composer::parse_svg_natural_size(&svg).map_err(|e| e.to_string())?;
            let raster = craft_ui_composer::render_svg_to_rgba(&svg, nw.round().max(16.0) as u32, nh.round().max(16.0) as u32)
                .map_err(|e| e.to_string())?;
            ensure_parent_dir(&out)?;
            std::fs::write(&out, &svg).map_err(|e| format!("failed to write `{}`: {e}", out.display()))?;
            Ok(serde_json::json!({
                "out": out.display().to_string(),
                "valid": craft_ui_composer::validate_svg_safe_subset(&svg).valid,
                "bytes": svg.len(),
                "cut_edges": craft_ui_composer::detect_cut_edges(&raster),
            })
            .to_string())
            .map(|s| (s, ExitCode::SUCCESS))
        }
        SvgCmd::Propose { input, max } => {
            let frame = craft_ui_composer::decode_image_path_to_rgba(&input).map_err(|e| e.to_string())?;
            let img = craft_ui_composer::RgbaImageBuf::from_raw(frame.width, frame.height, frame.rgba)
                .ok_or_else(|| "decoded image has an invalid size".to_owned())?;
            serde_json::to_string_pretty(&craft_ui_composer::propose_reference_elements(&img, max))
                .map(|s| (s, ExitCode::SUCCESS))
                .map_err(|e| e.to_string())
        }
        SvgCmd::Purify {
            input,
            out,
            mode,
            orig_width,
            orig_height,
            keep_bg,
            strip_text,
            no_tight_crop,
        } => {
            let raw = std::fs::read_to_string(&input)
                .map_err(|e| format!("failed to read `{}`: {e}", input.display()))?;
            let m: SvgTraceMode = mode.into();
            let mut opts = SvgPurifyOptions::for_mode(m);
            opts.orig_size = orig_width.zip(orig_height);
            opts.strip_bg = !keep_bg;
            opts.strip_text = opts.strip_text || strip_text;
            opts.tight_crop = !no_tight_crop;

            let (clean, report) = purify_traced_svg(&raw, &opts).map_err(|e| e.to_string())?;
            ensure_parent_dir(&out)?;
            std::fs::write(&out, &clean)
                .map_err(|e| format!("failed to write `{}`: {e}", out.display()))?;
            let code = if report.safe_subset_valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            };
            let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
            Ok((json, code))
        }
        SvgCmd::Recolor {
            input,
            out,
            hue_shift,
            chroma_scale,
            lightness_shift,
        } => {
            let raw = std::fs::read_to_string(&input)
                .map_err(|e| format!("failed to read `{}`: {e}", input.display()))?;
            let recolored = recolor_svg_oklch(&raw, hue_shift, chroma_scale, lightness_shift);
            ensure_parent_dir(&out)?;
            std::fs::write(&out, &recolored)
                .map_err(|e| format!("failed to write `{}`: {e}", out.display()))?;
            #[derive(Serialize)]
            struct RecolorOut {
                out_svg: String,
                bytes: usize,
                hue_shift_deg: f32,
                chroma_scale: f32,
                lightness_shift: f32,
            }
            let json = serde_json::to_string_pretty(&RecolorOut {
                out_svg: out.display().to_string(),
                bytes: recolored.len(),
                hue_shift_deg: hue_shift,
                chroma_scale,
                lightness_shift,
            })
            .map_err(|e| e.to_string())?;
            Ok((json, ExitCode::SUCCESS))
        }
        SvgCmd::Compare {
            source,
            svg,
            mode,
            qa_out,
        } => {
            let svg_str = std::fs::read_to_string(&svg)
                .map_err(|e| format!("failed to read `{}`: {e}", svg.display()))?;
            let report = compare_svg_file_against_source(
                &source,
                &svg_str,
                mode.into(),
                qa_out.as_deref(),
            )
            .map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
            Ok((json, ExitCode::SUCCESS))
        }
        SvgCmd::Trace {
            input,
            out,
            mode,
            server,
            qa_out,
            raw_out,
            strip_text,
            hue_shift,
            temperature,
            max_tokens,
        } => {
            let m: SvgTraceMode = mode.into();
            let server_url = server
                .or_else(|| std::env::var("UNLIMITED_SVG_URL").ok())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "http://127.0.0.1:10086".to_owned());
            let orig_dims = read_image_dimensions(&input).map_err(|e| e.to_string())?;
            let trace_resp = trace_image_via_http(
                &server_url,
                &input,
                m.default_pad_white(),
                temperature,
                max_tokens,
            )
            .map_err(|e| e.to_string())?;

            if let Some(raw_p) = &raw_out {
                ensure_parent_dir(raw_p)?;
                std::fs::write(raw_p, &trace_resp.svg)
                    .map_err(|e| format!("failed to write `{}`: {e}", raw_p.display()))?;
            }

            let mut opts = SvgPurifyOptions::for_mode(m);
            opts.orig_size = Some(orig_dims);
            opts.strip_text = opts.strip_text || strip_text;
            let (mut clean_svg, purify_report) =
                purify_traced_svg(&trace_resp.svg, &opts).map_err(|e| e.to_string())?;

            // Run Compare Gate BEFORE optional theme hue shift so fidelity is measured faithfully against source!
            let fidelity = compare_svg_file_against_source(
                &input,
                &clean_svg,
                m,
                qa_out.as_deref(),
            )
            .map_err(|e| e.to_string())?;

            if hue_shift.abs() > 0.01 {
                clean_svg = recolor_svg_oklch(&clean_svg, hue_shift, 1.0, 0.0);
            }

            ensure_parent_dir(&out)?;
            std::fs::write(&out, &clean_svg)
                .map_err(|e| format!("failed to write `{}`: {e}", out.display()))?;

            #[derive(Serialize)]
            struct SvgTraceOut {
                out_svg: String,
                tokens: u32,
                elapsed_s: f32,
                tok_per_s: f32,
                loop_detected: bool,
                hue_shift_applied: f32,
                purify: SvgPurifyReport,
                fidelity: SvgFidelityReport,
            }
            let json = serde_json::to_string_pretty(&SvgTraceOut {
                out_svg: out.display().to_string(),
                tokens: trace_resp.tokens,
                elapsed_s: trace_resp.elapsed_s,
                tok_per_s: trace_resp.tok_per_s,
                loop_detected: trace_resp.loop_detected,
                hue_shift_applied: hue_shift,
                purify: purify_report,
                fidelity,
            })
            .map_err(|e| e.to_string())?;
            Ok((json, ExitCode::SUCCESS))
        }
    }
}

fn run_seamless(cmd: SeamlessCmd) -> Result<String, String> {
    match cmd {
        SeamlessCmd::Analyze {
            input,
            axis,
            sheet_out,
            panel_size,
        } => {
            let img = ImageF32::load_path(&input).map_err(|e| e.to_string())?;
            let axis: TileAxis = axis.into();
            let report = analyze_seams(&img, axis, false);
            if let Some(sheet_path) = sheet_out {
                ensure_parent_dir(&sheet_path)?;
                let sheet = render_diagnostic_sheet(&img, axis, panel_size)
                    .map_err(|e| e.to_string())?;
                sheet.save_path(&sheet_path).map_err(|e| e.to_string())?;
            }
            serde_json::to_string_pretty(&report).map_err(|e| e.to_string())
        }
        SeamlessCmd::Fix {
            input,
            out,
            axis,
            strategy,
            equalize,
            overlap,
            poisson_iters,
            seed,
            compare_out,
            panel_size,
        } => {
            let img = ImageF32::load_path(&input).map_err(|e| e.to_string())?;
            let axis: TileAxis = axis.into();
            let opts = SeamlessOptions {
                axis,
                strategy: strategy.into(),
                equalize_lighting: equalize,
                overlap,
                pyramid_levels: None,
                poisson_iters,
                seed,
            };
            let outcome = make_seamless(&img, &opts).map_err(|e| e.to_string())?;
            ensure_parent_dir(&out)?;
            outcome.image.save_path(&out).map_err(|e| e.to_string())?;

            if let Some(cmp_path) = compare_out {
                ensure_parent_dir(&cmp_path)?;
                let cmp = render_comparison_sheet(&img, &outcome.image, axis, panel_size)
                    .map_err(|e| e.to_string())?;
                cmp.save_path(&cmp_path).map_err(|e| e.to_string())?;
            }
            serde_json::to_string_pretty(&outcome.summary()).map_err(|e| e.to_string())
        }
        SeamlessCmd::Tile {
            input,
            out,
            nx,
            ny,
            guides,
        } => {
            let img = ImageF32::load_path(&input).map_err(|e| e.to_string())?;
            let tiled = render_tiled(&img, nx, ny, guides).map_err(|e| e.to_string())?;
            ensure_parent_dir(&out)?;
            tiled.save_path(&out).map_err(|e| e.to_string())?;
            #[derive(Serialize)]
            struct TileOut {
                width: u32,
                height: u32,
                nx: u32,
                ny: u32,
            }
            serde_json::to_string_pretty(&TileOut {
                width: tiled.width,
                height: tiled.height,
                nx,
                ny,
            })
            .map_err(|e| e.to_string())
        }
        SeamlessCmd::OffsetHalf { input, out, axis } => {
            let img = ImageF32::load_path(&input).map_err(|e| e.to_string())?;
            let shifted = offset_half(&img, axis.into());
            ensure_parent_dir(&out)?;
            shifted.save_path(&out).map_err(|e| e.to_string())?;
            Ok(r#"{"ok": true}"#.to_string())
        }
        SeamlessCmd::GenSamples { out_dir, size } => {
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let s = size.clamp(128, 1024);

            let organic = synth_mossy_ground(s, s)?;
            let bricks = synth_weathered_bricks(s, s)?;
            let trim = synth_ui_metal_trim(s, s / 2)?;

            let p1 = out_dir.join("sample_organic_ground.png");
            let p2 = out_dir.join("sample_stone_bricks.png");
            let p3 = out_dir.join("sample_ui_metal_trim.png");
            organic.save_path(&p1).map_err(|e| e.to_string())?;
            bricks.save_path(&p2).map_err(|e| e.to_string())?;
            trim.save_path(&p3).map_err(|e| e.to_string())?;

            #[derive(Serialize)]
            struct GenOut {
                files: Vec<String>,
            }
            serde_json::to_string_pretty(&GenOut {
                files: vec![
                    p1.display().to_string(),
                    p2.display().to_string(),
                    p3.display().to_string(),
                ],
            })
            .map_err(|e| e.to_string())
        }
    }
}

fn hash2(x: i32, y: i32) -> f32 {
    let mut n = (x.wrapping_mul(374_761_393))
        .wrapping_add(y.wrapping_mul(668_265_263)) as u32;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

fn value_noise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let a = hash2(xi, yi);
    let b = hash2(xi + 1, yi);
    let c = hash2(xi, yi + 1);
    let d = hash2(xi + 1, yi + 1);
    (a + (b - a) * u) + ((c + (d - c) * u) - (a + (b - a) * u)) * v
}

fn fbm(mut x: f32, mut y: f32, octaves: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    for _ in 0..octaves {
        sum += value_noise(x, y) * amp;
        norm += amp;
        x = x * 2.03 + 17.3;
        y = y * 2.01 - 11.7;
        amp *= 0.5;
    }
    sum / norm
}

/// Non-seamless organic mossy earth with diagonal sunlight gradient.
fn synth_mossy_ground(w: u32, h: u32) -> Result<ImageF32, String> {
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let yn = y as f32 / h as f32;
        for x in 0..w {
            let xn = x as f32 / w as f32;
            let n1 = fbm(xn * 6.7 + 1.2, yn * 6.3 + 2.4, 5);
            let n2 = fbm(xn * 19.4 + 8.1, yn * 18.9 + 3.7, 4);
            let moss = ((fbm(xn * 4.5 + 3.1, yn * 4.9 + 7.2, 4) - 0.48) * 4.2).clamp(0.0, 1.0);
            // Strong uneven directional illumination (classic real-photo problem)
            let light = 0.78 + 0.34 * xn - 0.22 * yn;

            let soil_r = 0.38 + 0.22 * n1 + 0.08 * n2;
            let soil_g = 0.28 + 0.16 * n1 + 0.06 * n2;
            let soil_b = 0.18 + 0.10 * n1 + 0.04 * n2;

            let moss_r = 0.22 + 0.12 * n2;
            let moss_g = 0.44 + 0.20 * n1;
            let moss_b = 0.16 + 0.08 * n2;

            let r = ((soil_r * (1.0 - moss) + moss_r * moss) * light).clamp(0.0, 1.0);
            let g = ((soil_g * (1.0 - moss) + moss_g * moss) * light).clamp(0.0, 1.0);
            let b = ((soil_b * (1.0 - moss) + moss_b * moss) * light).clamp(0.0, 1.0);
            pixels.push([r, g, b, 1.0]);
        }
    }
    ImageF32::from_pixels(w, h, pixels).map_err(|e| e.to_string())
}

/// Non-seamless weathered stone brick wall with non-dividing brick dimensions & per-brick tint.
fn synth_weathered_bricks(w: u32, h: u32) -> Result<ImageF32, String> {
    let mut pixels = Vec::with_capacity((w * h) as usize);
    let bh = 58.0f32;
    let bw = 114.0f32;
    for y in 0..h {
        let yn = y as f32 / h as f32;
        for x in 0..w {
            let xn = x as f32 / w as f32;
            // Subtle organic warp on brick mortar
            let wx = (fbm(xn * 12.0, yn * 12.0, 3) - 0.5) * 4.5;
            let wy = (fbm(xn * 12.0 + 4.3, yn * 12.0 + 9.1, 3) - 0.5) * 4.0;
            let sy = y as f32 + wy;
            let row = (sy / bh).floor() as i32;
            let ly = sy.rem_euclid(bh);
            let sx = x as f32 + wx + if row.rem_euclid(2) == 0 { 0.0 } else { bw * 0.5 };
            let col = (sx / bw).floor() as i32;
            let lx = sx.rem_euclid(bw);

            let edge_d = lx.min(bw - lx).min(ly.min(bh - ly));
            let grain = fbm(xn * 26.0, yn * 26.0, 4);
            let light = 0.85 + 0.24 * xn - 0.14 * yn;

            if edge_d < 4.5 {
                let m = (0.20 + 0.12 * grain) * light;
                pixels.push([m, m * 0.98, m * 0.94, 1.0]);
            } else {
                let bevel = ((edge_d - 4.5) / 7.0).clamp(0.0, 1.0);
                let id_h = hash2(col * 7 + 13, row * 19 + 5);
                let warm = (id_h - 0.5) * 0.16;
                let base = (0.44 + 0.18 * grain + warm) * (0.72 + 0.28 * bevel) * light;
                let r = (base * 1.18).clamp(0.0, 1.0);
                let g = (base * 0.82).clamp(0.0, 1.0);
                let b = (base * 0.68).clamp(0.0, 1.0);
                pixels.push([r, g, b, 1.0]);
            }
        }
    }
    ImageF32::from_pixels(w, h, pixels).map_err(|e| e.to_string())
}

/// Non-seamless horizontal game-UI brushed bronze trim strip (meant for Horizontal-only seamless!).
fn synth_ui_metal_trim(w: u32, h: u32) -> Result<ImageF32, String> {
    let mut pixels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let yn = y as f32 / h as f32;
        // Top/bottom bevel profile (should NOT wrap vertically!)
        let rim = if yn < 0.12 {
            0.35 + (yn / 0.12) * 0.65
        } else if yn > 0.88 {
            0.35 + ((1.0 - yn) / 0.12) * 0.35
        } else {
            0.78 + 0.12 * (yn * std::f32::consts::PI).sin()
        };
        let gold_line = ((yn - 0.16).abs() < 0.025 || (yn - 0.84).abs() < 0.025) as u8 as f32;
        for x in 0..w {
            let xn = x as f32 / w as f32;
            let brush = fbm(xn * 5.2, yn * 48.0, 4);
            let patina = fbm(xn * 7.7 + 2.0, yn * 6.1, 4);
            let light_x = 0.82 + 0.32 * xn; // horizontal lighting drift
            let mut r = (0.44 + 0.18 * brush + 0.10 * patina) * rim * light_x;
            let mut g = (0.34 + 0.14 * brush + 0.08 * patina) * rim * light_x;
            let mut b = (0.20 + 0.08 * brush + 0.04 * patina) * rim * light_x;
            if gold_line > 0.5 {
                r = (0.88 * light_x).clamp(0.0, 1.0);
                g = (0.72 * light_x).clamp(0.0, 1.0);
                b = (0.32 * light_x).clamp(0.0, 1.0);
            }
            pixels.push([r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0]);
        }
    }
    ImageF32::from_pixels(w, h, pixels).map_err(|e| e.to_string())
}
