use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};
use craft_matgraph::{
    EnginePack, MaterialEvalReport, MaterialExportManifest, MaterialGraph, ParamValue,
    evaluate_graph, get_preset, preset_names,
};
use craft_pbr_preview::{PreviewOptions, save_pbr_sheet};
use serde::Serialize;

#[derive(Clone, Copy, ValueEnum)]
pub enum PackArg {
    None,
    Unity,
    Unreal,
    Godot,
    All,
}

impl From<PackArg> for EnginePack {
    fn from(v: PackArg) -> Self {
        match v {
            PackArg::None => EnginePack::None,
            PackArg::Unity => EnginePack::UnityMaskMap,
            PackArg::Unreal => EnginePack::UnrealOrm,
            PackArg::Godot => EnginePack::GodotOrm,
            PackArg::All => EnginePack::All,
        }
    }
}

#[derive(Subcommand)]
pub enum MaterialCmd {
    /// List all built-in Substance-class PBR material presets.
    Presets,
    /// Dump a built-in material preset as an editable MaterialGraph JSON IR file.
    Preset {
        name: String,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long, default_value_t = 512)]
        resolution: u32,
    },
    /// Evaluate a MaterialGraph JSON (or built-in preset name), export PBR maps + engine packs + optional 3D GGX sheet.
    Eval {
        /// Path to a MaterialGraph JSON file, or a built-in preset name.
        graph: String,
        #[arg(long)]
        out_dir: PathBuf,
        /// Optional resolution override (e.g. 512, 1024, 2048).
        #[arg(long)]
        resolution: Option<u32>,
        /// Target game engine channel-packing preset.
        #[arg(long, value_enum, default_value_t = PackArg::All)]
        pack: PackArg,
        /// Optional 3D GGX PBR verification contact sheet PNG output path.
        #[arg(long)]
        preview_out: Option<PathBuf>,
        /// Override exposed parameters as `name=value` (can be repeated).
        #[arg(long = "param")]
        params: Vec<String>,
    },
    /// Render a 3D GGX PBR verification contact sheet PNG without exporting individual maps.
    Preview {
        /// Path to a MaterialGraph JSON file, or a built-in preset name.
        graph: String,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long)]
        resolution: Option<u32>,
        #[arg(long, default_value_t = 560)]
        sphere_size: u32,
        /// Override exposed parameters as `name=value` (can be repeated).
        #[arg(long = "param")]
        params: Vec<String>,
    },
}

fn load_graph(spec: &str, resolution: Option<u32>, params: &[String]) -> Result<MaterialGraph, String> {
    let mut g = if let Some(preset) = get_preset(spec, resolution.unwrap_or(512)) {
        preset
    } else {
        let text = std::fs::read_to_string(spec)
            .map_err(|e| format!("failed to read material graph `{spec}` (not a built-in preset either): {e}"))?;
        let mut parsed = MaterialGraph::from_json(&text).map_err(|e| e.to_string())?;
        if let Some(res) = resolution {
            parsed.resolution = res;
        }
        parsed
    };

    for kv in params {
        let (k, raw_v) = kv
            .split_once('=')
            .ok_or_else(|| format!("invalid --param `{kv}`: expected `key=value`"))?;
        let val = parse_param_value(&g, k, raw_v)?;
        g.set_param(k, val).map_err(|e| e.to_string())?;
    }
    Ok(g)
}

fn parse_param_value(g: &MaterialGraph, key: &str, raw: &str) -> Result<ParamValue, String> {
    let existing = g.exposed_params.get(key);
    match existing.map(|p| &p.value) {
        Some(ParamValue::Bool { .. }) => {
            let b = raw
                .parse::<bool>()
                .map_err(|_| format!("param `{key}` expects true/false, got `{raw}`"))?;
            Ok(ParamValue::Bool { value: b })
        }
        Some(ParamValue::Int { .. }) => {
            let i = raw
                .parse::<i64>()
                .map_err(|_| format!("param `{key}` expects integer, got `{raw}`"))?;
            Ok(ParamValue::Int { value: i })
        }
        Some(ParamValue::Color { .. }) => {
            let parts: Vec<f32> = raw
                .split(',')
                .map(|s| s.trim().parse::<f32>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| format!("param `{key}` expects r,g,b[,a] floats, got `{raw}`"))?;
            if parts.len() == 3 {
                Ok(ParamValue::Color {
                    value: [parts[0], parts[1], parts[2], 1.0],
                })
            } else if parts.len() == 4 {
                Ok(ParamValue::Color {
                    value: [parts[0], parts[1], parts[2], parts[3]],
                })
            } else {
                Err(format!("param `{key}` expects 3 or 4 comma-separated floats"))
            }
        }
        _ => {
            let f = raw
                .parse::<f32>()
                .map_err(|_| format!("param `{key}` expects float, got `{raw}`"))?;
            Ok(ParamValue::Float { value: f })
        }
    }
}

pub fn run_material(cmd: MaterialCmd) -> Result<String, String> {
    match cmd {
        MaterialCmd::Presets => {
            #[derive(Serialize)]
            struct PresetsOut {
                presets: Vec<&'static str>,
            }
            serde_json::to_string_pretty(&PresetsOut {
                presets: preset_names().to_vec(),
            })
            .map_err(|e| e.to_string())
        }
        MaterialCmd::Preset {
            name,
            out,
            resolution,
        } => {
            let g = get_preset(&name, resolution).ok_or_else(|| {
                format!(
                    "unknown material preset `{name}`; available: {}",
                    preset_names().join(", ")
                )
            })?;
            let json = g.to_json_pretty().map_err(|e| e.to_string())?;
            if let Some(parent) = out.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out, json).map_err(|e| e.to_string())?;
            #[derive(Serialize)]
            struct DumpOut {
                preset: String,
                resolution: u32,
                out: String,
                exposed_params: Vec<String>,
            }
            serde_json::to_string_pretty(&DumpOut {
                preset: g.name,
                resolution: g.resolution,
                out: out.display().to_string(),
                exposed_params: g.exposed_params.keys().cloned().collect(),
            })
            .map_err(|e| e.to_string())
        }
        MaterialCmd::Eval {
            graph,
            out_dir,
            resolution,
            pack,
            preview_out,
            params,
        } => {
            let g = load_graph(&graph, resolution, &params)?;
            let (mat, report) = evaluate_graph(&g, None).map_err(|e| e.to_string())?;
            let manifest = mat.save_to_dir(&out_dir, pack.into()).map_err(|e| e.to_string())?;

            let preview_saved = if let Some(p_out) = preview_out {
                if let Some(parent) = p_out.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                save_pbr_sheet(&mat, &PreviewOptions::default(), &p_out)
                    .map_err(|e| e.to_string())?;
                Some(p_out.display().to_string())
            } else {
                None
            };

            #[derive(Serialize)]
            struct EvalOut {
                manifest: MaterialExportManifest,
                preview_sheet: Option<String>,
                report: MaterialEvalReport,
            }
            serde_json::to_string_pretty(&EvalOut {
                manifest,
                preview_sheet: preview_saved,
                report,
            })
            .map_err(|e| e.to_string())
        }
        MaterialCmd::Preview {
            graph,
            out,
            resolution,
            sphere_size,
            params,
        } => {
            let g = load_graph(&graph, resolution, &params)?;
            let (mat, report) = evaluate_graph(&g, None).map_err(|e| e.to_string())?;
            if let Some(parent) = out.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let opts = PreviewOptions {
                sphere_size,
                ..PreviewOptions::default()
            };
            save_pbr_sheet(&mat, &opts, &out).map_err(|e| e.to_string())?;
            #[derive(Serialize)]
            struct PreviewOut {
                preview_sheet: String,
                report: MaterialEvalReport,
            }
            serde_json::to_string_pretty(&PreviewOut {
                preview_sheet: out.display().to_string(),
                report,
            })
            .map_err(|e| e.to_string())
        }
    }
}
