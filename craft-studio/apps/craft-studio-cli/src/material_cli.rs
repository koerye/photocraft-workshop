use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};
use craft_matgraph::{
    EnginePack, EvalCache, MaterialEvalReport, MaterialExportManifest, MaterialGraph, ParamValue,
    evaluate_graph, get_preset, preset_names,
};
use craft_pbr_preview::{PreviewOptions, render_pbr_tiled_plane, save_image_f32_png, save_pbr_sheet};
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
        /// Optional studio light azimuth rotation in degrees around +Y (default `0.0`).
        #[arg(long, default_value_t = 0.0)]
        light_azimuth: f32,
        /// Optional key-light elevation override in degrees (e.g. `22.0` for raking grazing light).
        #[arg(long)]
        light_elevation: Option<f32>,
        /// Linear studio exposure before ACES filmic tone mapping (default `1.18`).
        #[arg(long, default_value_t = 1.18)]
        exposure: f32,
        /// Optional tiling factor on the oblique plane (`2.0` = 2×2, `3.0` = 3×3).
        #[arg(long, default_value_t = 2.0)]
        tiling_plane: f32,
        /// Optional standalone high-res oblique GGX tiled plane PNG output path.
        #[arg(long)]
        plane_out: Option<PathBuf>,
        /// Pixel size of standalone `--plane-out` image (square, default `768`).
        #[arg(long, default_value_t = 768)]
        plane_size: u32,
        /// Override exposed parameters as `name=value` (can be repeated).
        #[arg(long = "param")]
        params: Vec<String>,
    },
    /// Benchmark in-process cold evaluation AND per-exposed-param EvalCache hot-refresh timings.
    Bench {
        /// Path to a MaterialGraph JSON file, or a built-in preset name.
        graph: String,
        #[arg(long)]
        resolution: Option<u32>,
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
    let Some(existing) = g.exposed_params.get(key) else {
        let avail: Vec<&str> = g.exposed_params.keys().map(String::as_str).collect();
        return Err(format!(
            "unknown exposed parameter `{key}`; available: {}",
            if avail.is_empty() {
                "(none)".to_string()
            } else {
                avail.join(", ")
            }
        ));
    };
    match &existing.value {
        ParamValue::Bool { .. } => {
            let b = raw
                .parse::<bool>()
                .map_err(|_| format!("param `{key}` expects true/false, got `{raw}`"))?;
            Ok(ParamValue::Bool { value: b })
        }
        ParamValue::Int { .. } => {
            let i = raw
                .parse::<i64>()
                .map_err(|_| format!("param `{key}` expects integer, got `{raw}`"))?;
            Ok(ParamValue::Int { value: i })
        }
        ParamValue::Color { .. } => {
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
        ParamValue::Float { .. } => {
            let f = raw
                .parse::<f32>()
                .map_err(|_| format!("param `{key}` expects float, got `{raw}`"))?;
            Ok(ParamValue::Float { value: f })
        }
    }
}

fn perturb_param_for_bench(ep: &craft_matgraph::ExposedParam) -> ParamValue {
    match ep.value {
        ParamValue::Float { value } => {
            let lo = ep.min.unwrap_or(value - 1.0);
            let hi = ep.max.unwrap_or(value + 1.0);
            let step = ((hi - lo) * 0.15).max(0.01);
            let v2 = if value + step <= hi {
                value + step
            } else {
                (value - step).max(lo)
            };
            ParamValue::Float { value: v2 }
        }
        ParamValue::Int { value } => {
            let lo = ep
                .min
                .map(|m| m.ceil() as i64)
                .unwrap_or_else(|| value.saturating_sub(1));
            let hi = ep
                .max
                .map(|m| m.floor() as i64)
                .unwrap_or_else(|| value.saturating_add(1));
            let v2 = if value < hi {
                value + 1
            } else if value > lo {
                value - 1
            } else {
                value
            };
            ParamValue::Int { value: v2 }
        }
        ParamValue::Bool { value } => ParamValue::Bool { value: !value },
        ParamValue::Color { mut value } => {
            if value[0] >= 0.95 {
                value[0] = (value[0] - 0.05).max(0.0);
            } else {
                value[0] = (value[0] + 0.05).min(1.0);
            }
            ParamValue::Color { value }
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
            light_azimuth,
            light_elevation,
            exposure,
            tiling_plane,
            plane_out,
            plane_size,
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
                tiling_plane,
                exposure,
                light_azimuth_deg: light_azimuth,
                light_elevation_deg: light_elevation,
                ..PreviewOptions::default()
            };
            save_pbr_sheet(&mat, &opts, &out).map_err(|e| e.to_string())?;
            let plane_saved = if let Some(p_out) = plane_out {
                if let Some(parent) = p_out.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let plane_img = render_pbr_tiled_plane(&mat, plane_size, plane_size, &opts)
                    .map_err(|e| e.to_string())?;
                save_image_f32_png(&plane_img, &p_out).map_err(|e| e.to_string())?;
                Some(p_out.display().to_string())
            } else {
                None
            };
            #[derive(Serialize)]
            struct PreviewOut {
                preview_sheet: String,
                plane_out: Option<String>,
                report: MaterialEvalReport,
            }
            serde_json::to_string_pretty(&PreviewOut {
                preview_sheet: out.display().to_string(),
                plane_out: plane_saved,
                report,
            })
            .map_err(|e| e.to_string())
        }
        MaterialCmd::Bench { graph, resolution } => {
            let base_g = load_graph(&graph, resolution, &[])?;
            let mut cache = EvalCache::new();
            let (_, cold_report) =
                evaluate_graph(&base_g, Some(&mut cache)).map_err(|e| e.to_string())?;

            #[derive(Serialize)]
            struct ParamHotBench {
                param: String,
                hot_eval_ms: f64,
                cache_hits: usize,
                cache_misses: usize,
                total_nodes: usize,
            }

            let mut hot_results = Vec::new();
            let param_names: Vec<String> = base_g.exposed_params.keys().cloned().collect();
            for name in param_names {
                let mut g_mod = base_g.clone();
                if let Some(ep) = g_mod.exposed_params.get(&name) {
                    let next_val = perturb_param_for_bench(ep);
                    let _ = g_mod.set_param(&name, next_val);
                }
                let (_, hot_rep) =
                    evaluate_graph(&g_mod, Some(&mut cache)).map_err(|e| e.to_string())?;
                hot_results.push(ParamHotBench {
                    param: name,
                    hot_eval_ms: hot_rep.stats.eval_ms,
                    cache_hits: hot_rep.stats.cache_hits,
                    cache_misses: hot_rep.stats.cache_misses,
                    total_nodes: hot_rep.stats.total_nodes_evaluated,
                });
            }

            #[derive(Serialize)]
            struct BenchOut {
                name: String,
                resolution: u32,
                node_count: usize,
                cold_eval_ms: f64,
                base_color_seam_score: f32,
                height_seam_score: f32,
                hot_params: Vec<ParamHotBench>,
            }
            serde_json::to_string_pretty(&BenchOut {
                name: base_g.name,
                resolution: base_g.resolution,
                node_count: base_g.nodes.len(),
                cold_eval_ms: cold_report.stats.eval_ms,
                base_color_seam_score: cold_report.base_color_seam.overall_seam_score,
                height_seam_score: cold_report.height_seam.overall_seam_score,
                hot_params: hot_results,
            })
            .map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_matgraph::ExposedParam;

    #[test]
    fn unknown_param_reports_unknown_exposed_parameter() {
        let g = get_preset("weathered_mossy_bricks", 64)
            .unwrap_or_else(|| unreachable!("preset missing"));
        let err = parse_param_value(&g, "nonexistent_param", "not_a_float");
        assert!(err.is_err());
        let msg = err.err().unwrap_or_default();
        assert!(
            msg.contains("unknown exposed parameter `nonexistent_param`"),
            "unexpected error message: {msg}"
        );
    }

    #[test]
    fn bench_perturbation_clamps_int_and_handles_bright_red_color() {
        let ep_int_at_max = ExposedParam {
            description: String::new(),
            value: ParamValue::Int { value: 8 },
            min: Some(2.0),
            max: Some(8.0),
            bindings: vec![],
        };
        assert_eq!(
            perturb_param_for_bench(&ep_int_at_max),
            ParamValue::Int { value: 7 }
        );

        let ep_color_bright = ExposedParam {
            description: String::new(),
            value: ParamValue::Color {
                value: [1.0, 0.5, 0.2, 1.0],
            },
            min: None,
            max: None,
            bindings: vec![],
        };
        let perturbed = perturb_param_for_bench(&ep_color_bright);
        assert_eq!(
            perturbed,
            ParamValue::Color {
                value: [0.95, 0.5, 0.2, 1.0]
            }
        );
    }
}
