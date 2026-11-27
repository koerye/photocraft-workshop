//! Live automation & MCP control methods for PhotoCraft's three independent studios
//! (`Photo` | `MaterialGraph` | `UiStudio`) and the runtime Case Library (`cases/`).
//!
//! All methods operate directly on the live desktop state without recompiling or restarting:
//! AI agents can inject `MaterialGraph`, `StyleDNA v2`, `UISpec`, or `UIBrief` JSON payloads
//! inline over MCP, open archived cases from `cases/`, tweak exposed material parameters with
//! incremental `EvalCache`, trigger PS <-> SD / PS -> UI bridges, and export production assets.

use std::path::{Path, PathBuf};

use craft_matgraph::{EnginePack, MaterialGraph};
use craft_ui_composer::{ScreenArchetype, StyleDNA, UIBrief, UISpec};
use serde_json::{Value, json};

use super::params::{err, ok};
use super::{ControlRequest, PhotocraftApp, Reply};
use crate::StudioMode;
use crate::material_studio::node_meta::PbrChannel;
use crate::studio_bridge::BridgeAction;
use crate::studio_project::{
    discover_cases_dir, open_case_by_id_or_path, open_studio_json_path, open_studio_json_value,
    path_display_slash, resolve_graph_bitmap_paths, resolve_style_asset_kit_paths,
    scan_case_library,
};

pub(super) fn studio_methods(
    app: &mut PhotocraftApp,
    ctx: &egui::Context,
    req: &ControlRequest,
) -> Option<Reply> {
    let p = &req.params;
    Some(match req.method.as_str() {
        "studio.status" => ok(status_json(app)),
        "studio.switch" => switch_studio(app, ctx, p),
        "studio.cases.list" => cases_list(app, p),
        "studio.case.open" => case_open(app, ctx, p),
        "studio.caseManager.set" => case_manager_set(app, ctx, p),
        "studio.material.load" => material_load(app, ctx, p),
        "studio.material.setParams" => material_set_params(app, ctx, p),
        "studio.material.export" => material_export(app, p),
        "studio.material.bridge" => material_bridge(app, ctx, p),
        "studio.ui.load" => ui_load(app, ctx, p),
        "studio.ui.export" => ui_export(app, ctx, p),
        "studio.ui.sendToPhoto" => ui_send_to_photo(app, ctx),
        "studio.ui.importPsStamp" => ui_import_ps_stamp(app, ctx, p),
        _ => return None,
    })
}

fn studio_mode_str(mode: StudioMode) -> &'static str {
    match mode {
        StudioMode::Photo => "photo",
        StudioMode::MaterialGraph => "material",
        StudioMode::UiStudio => "ui",
    }
}

fn status_json(app: &PhotocraftApp) -> Value {
    let mat = &app.material_studio;
    let mat_exposed: serde_json::Map<String, Value> = mat
        .graph
        .exposed_params
        .iter()
        .map(|(k, v)| {
            let val = serde_json::to_value(&v.value).unwrap_or(Value::Null);
            (
                k.clone(),
                json!({
                    "value": val,
                    "min": v.min,
                    "max": v.max,
                    "description": v.description,
                }),
            )
        })
        .collect();
    let mat_seam = mat.report.as_ref().map(|r| {
        json!({
            "baseColor": r.base_color_seam.overall_seam_score,
            "height": r.height_seam.overall_seam_score,
            "evalMs": r.stats.eval_ms,
            "cacheHits": r.stats.cache_hits,
            "cacheMisses": r.stats.cache_misses,
        })
    });

    let ui = &app.ui_studio;
    let ui_lint = ui.lint().map(|l| {
        json!({
            "overallScore": l.overall_score,
            "wcagAllPassed": l.wcag_all_passed,
            "wcagMinRatio": l.wcag_min_ratio,
            "siblingOverlaps": l.sibling_overlaps,
            "primaryCtaCount": l.primary_cta_count,
            "whitespaceRatio": l.whitespace_ratio,
            "subpanelWeightAttenuated": l.subpanel_weight_attenuated,
        })
    });
    let nine_slice = ui.nine_slice().map(|n| {
        json!({
            "unityBorder": n.unity_border,
            "godotPatchMargin": n.godot_patch_margin,
            "unrealSlateMargin": n.unreal_slate_margin,
        })
    });

    json!({
        "studioMode": studio_mode_str(app.studio_mode),
        "casesDir": discover_cases_dir().as_deref().map(path_display_slash),
        "caseManager": {
            "open": app.case_manager.open,
            "filter": app.case_manager.filter.as_str(),
            "batchMode": app.case_manager.batch_mode,
            "count": app.case_manager.cases_count(),
        },
        "photo": {
            "documents": app.session.documents().len(),
            "activeDocument": app.session.active().map(|d| d.doc.name.clone()),
        },
        "materialStudio": {
            "initialized": mat.initialized,
            "graphName": mat.graph.name,
            "customTitle": mat.custom_title,
            "activePreset": mat.active_preset,
            "resolution": mat.graph.resolution,
            "nodeCount": mat.graph.nodes.len(),
            "exposedParams": mat_exposed,
            "report": mat_seam,
            "lastError": mat.last_error,
        },
        "uiStudio": {
            "initialized": ui.initialized,
            "styleName": ui.style().name,
            "customSourceLabel": ui.custom_source_label(),
            "archetype": ui.archetype().slug(),
            "layoutVariant": ui.layout_variant(),
            "canvas": [ui.spec().canvas_width, ui.spec().canvas_height],
            "assetKitStamps": ui.style().asset_kit.configured_stamp_count(),
            "lint": ui_lint,
            "nineSlice": nine_slice,
        },
    })
}

fn switch_studio(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let Some(mode_raw) = p.get("mode").and_then(Value::as_str) else {
        return err("missing `mode` (`photo` | `material` | `ui`)");
    };
    let next = match mode_raw.trim().to_ascii_lowercase().as_str() {
        "photo" | "image" | "ps" => StudioMode::Photo,
        "material" | "material_graph" | "sd" | "mat" => StudioMode::MaterialGraph,
        "ui" | "ui_studio" | "game_ui" => StudioMode::UiStudio,
        other => return err(format!("unknown studio mode `{other}` (expected `photo`, `material`, or `ui`)")),
    };
    app.studio_mode = next;
    match next {
        StudioMode::MaterialGraph => {
            app.material_studio.ensure_initialized();
            app.material_studio
                .evaluate_if_dirty_with_assets(Some(&app.studio_bridge.assets));
        }
        StudioMode::UiStudio => {
            app.ui_studio.sync_bake_now(ctx);
        }
        StudioMode::Photo => {}
    }
    ctx.request_repaint();
    ok(json!({ "studioMode": studio_mode_str(app.studio_mode) }))
}

fn check_studio_path(app: &PhotocraftApp, path: &Path, write: bool) -> Result<PathBuf, String> {
    match app.services.automation_check_path.as_ref() {
        Some(check) => check(path, write),
        None => Ok(path.to_path_buf()),
    }
}

fn validate_graph_bitmaps(app: &PhotocraftApp, graph: &MaterialGraph) -> Result<(), String> {
    if app.services.automation_check_path.is_none() {
        return Ok(());
    }
    for node in &graph.nodes {
        if let craft_matgraph::NodeOp::BitmapInput { path } = &node.op {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                check_studio_path(app, Path::new(trimmed), false)?;
            }
        }
    }
    Ok(())
}

fn validate_style_stamps(app: &PhotocraftApp, style: &StyleDNA) -> Result<(), String> {
    if app.services.automation_check_path.is_none() {
        return Ok(());
    }
    let slots = [
        &style.asset_kit.hero_crown,
        &style.asset_kit.corner_tl,
        &style.asset_kit.corner_tr,
        &style.asset_kit.corner_bl,
        &style.asset_kit.corner_br,
        &style.asset_kit.close_badge,
        &style.asset_kit.footer_crest,
    ];
    for stamp in slots.into_iter().flatten().chain(style.asset_kit.icon_stamps.values()) {
        if let Some(raw) = stamp.path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            check_studio_path(app, Path::new(raw), false)?;
        }
    }
    Ok(())
}

fn cases_list(app: &PhotocraftApp, p: &Value) -> Reply {
    let root_override = match p
        .get("dir")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        Some(raw) => match check_studio_path(app, Path::new(raw), false) {
            Ok(checked) => Some(checked),
            Err(e) => return err(e),
        },
        None => {
            if let Some(discovered) = discover_cases_dir()
                && let Err(e) = check_studio_path(app, &discovered, false)
            {
                return err(e);
            }
            None
        }
    };
    let (root, cases) = scan_case_library(root_override.as_deref());
    ok(json!({
        "casesDir": root.as_deref().map(path_display_slash),
        "count": cases.len(),
        "cases": cases.iter().map(|c| c.to_json()).collect::<Vec<_>>(),
    }))
}

fn case_open(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let id = p.get("id").and_then(Value::as_str);
    let checked_path = match p
        .get("path")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        Some(raw) => match check_studio_path(app, Path::new(raw), false) {
            Ok(p) => Some(p.to_string_lossy().into_owned()),
            Err(e) => return err(e),
        },
        None => None,
    };
    let screen = p.get("screen").and_then(Value::as_str);
    let checked_dir = match p
        .get("dir")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        Some(raw) => match check_studio_path(app, Path::new(raw), false) {
            Ok(d) => Some(d),
            Err(e) => return err(e),
        },
        None => {
            if checked_path.is_none()
                && let Some(discovered) = discover_cases_dir()
                && let Err(e) = check_studio_path(app, &discovered, false)
            {
                return err(e);
            }
            None
        }
    };
    match open_case_by_id_or_path(
        app,
        Some(ctx),
        id,
        checked_path.as_deref(),
        screen,
        checked_dir.as_deref(),
    ) {
        Ok(outcome) => {
            app.material_studio.refresh_case_library();
            app.ui_studio.refresh_case_library();
            ok(outcome.to_json())
        }
        Err(e) => err(e),
    }
}

fn case_manager_set(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let open = p.get("open").and_then(Value::as_bool).unwrap_or(true);
    let filter = p
        .get("filter")
        .and_then(Value::as_str)
        .and_then(crate::case_manager::CaseFilterTab::from_str_loose)
        .unwrap_or(match app.studio_mode {
            StudioMode::MaterialGraph => crate::case_manager::CaseFilterTab::PbrMaterial,
            _ => crate::case_manager::CaseFilterTab::GameUi,
        });
    if open {
        app.case_manager.open_for(filter);
        if let Some(batch) = p.get("batchMode").and_then(Value::as_bool) {
            app.case_manager.batch_mode = batch;
        }
        if let Some(q) = p.get("search").and_then(Value::as_str) {
            app.case_manager.search_query = q.to_owned();
        }
    } else {
        app.case_manager.close();
    }
    ctx.request_repaint();
    ok(json!({
        "open": app.case_manager.open,
        "filter": app.case_manager.filter.as_str(),
        "batchMode": app.case_manager.batch_mode,
        "count": app.case_manager.cases_count(),
    }))
}

fn material_load(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let res_override = p
        .get("resolution")
        .and_then(Value::as_u64)
        .map(|v| (v as u32).clamp(64, 2048));

    if let Some(graph_val) = p.get("graph") {
        let mut graph: MaterialGraph = match serde_json::from_value(graph_val.clone()) {
            Ok(g) => g,
            Err(e) => return err(format!("invalid inline `graph` JSON: {e}")),
        };
        if let Some(base) = p
            .get("baseDir")
            .or_else(|| p.get("base_dir"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            let checked_base = match check_studio_path(app, Path::new(base), false) {
                Ok(b) => b,
                Err(e) => return err(e),
            };
            resolve_graph_bitmap_paths(&mut graph, &checked_base);
        }
        if let Err(e) = validate_graph_bitmaps(app, &graph) {
            return err(e);
        }
        if let Some(res) = res_override {
            graph.resolution = res;
        } else if graph.resolution > 512 {
            graph.resolution = 512;
        }
        let label = if graph.name.trim().is_empty() {
            "mcp_injected_material".to_owned()
        } else {
            graph.name.clone()
        };
        let nodes = graph.nodes.len();
        app.material_studio.load_graph(graph, label.clone());
        app.studio_mode = StudioMode::MaterialGraph;
        app.material_studio
            .evaluate_if_dirty_with_assets(Some(&app.studio_bridge.assets));
        ctx.request_repaint();
        return ok(json!({
            "studioMode": "material",
            "label": label,
            "nodeCount": nodes,
            "resolution": app.material_studio.graph.resolution,
            "exposedParams": app.material_studio.graph.exposed_params.keys().cloned().collect::<Vec<_>>(),
            "error": app.material_studio.last_error,
        }));
    }

    if let Some(path_str) = p.get("path").and_then(Value::as_str) {
        let checked = match check_studio_path(app, Path::new(path_str), false) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        let res = open_studio_json_path(app, Some(ctx), &checked, None);
        return match res {
            Ok(mut outcome) => {
                if let Some(r) = res_override
                    && app.studio_mode == StudioMode::MaterialGraph
                    && app.material_studio.graph.resolution != r
                {
                    app.material_studio.graph.resolution = r;
                    app.material_studio.eval_cache.clear();
                    app.material_studio.dirty = true;
                    app.material_studio
                        .evaluate_if_dirty_with_assets(Some(&app.studio_bridge.assets));
                    ctx.request_repaint();
                }
                if let Some(obj) = outcome.details.as_object_mut() {
                    obj.insert("resolution".into(), json!(app.material_studio.graph.resolution));
                }
                ok(outcome.to_json())
            }
            Err(e) => err(e),
        };
    }

    if let Some(preset) = p.get("preset").and_then(Value::as_str) {
        app.material_studio.load_preset(preset);
        if let Some(r) = res_override {
            app.material_studio.graph.resolution = r;
            app.material_studio.eval_cache.clear();
            app.material_studio.dirty = true;
        }
        app.studio_mode = StudioMode::MaterialGraph;
        app.material_studio
            .evaluate_if_dirty_with_assets(Some(&app.studio_bridge.assets));
        ctx.request_repaint();
        return ok(json!({
            "studioMode": "material",
            "preset": app.material_studio.active_preset,
            "resolution": app.material_studio.graph.resolution,
            "nodeCount": app.material_studio.graph.nodes.len(),
        }));
    }

    err("provide `graph` (inline MaterialGraph JSON), `path` (JSON file path), or `preset`")
}

fn material_set_params(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    app.material_studio.ensure_initialized();
    let mut updated: Vec<String> = Vec::new();

    if let Some(res) = p.get("resolution").and_then(Value::as_u64) {
        let clamped = (res as u32).clamp(64, 2048);
        if app.material_studio.graph.resolution != clamped {
            app.material_studio.graph.resolution = clamped;
            app.material_studio.eval_cache.clear();
            app.material_studio.dirty = true;
            updated.push(format!("resolution={clamped}"));
        }
    }

    if let Some(map) = p.get("params").and_then(Value::as_object) {
        for (k, v) in map {
            if let Err(e) = app.material_studio.set_exposed_param_json(k, v) {
                return err(e);
            }
            updated.push(k.clone());
        }
    } else if let Some(name) = p.get("name").and_then(Value::as_str)
        && let Some(val) = p.get("value")
    {
        if let Err(e) = app.material_studio.set_exposed_param_json(name, val) {
            return err(e);
        }
        updated.push(name.to_owned());
    }

    if updated.is_empty() {
        return err("provide `params` object, `{name, value}`, or `resolution`");
    }

    app.material_studio
        .evaluate_if_dirty_with_assets(Some(&app.studio_bridge.assets));
    ctx.request_repaint();

    let stats = app.material_studio.report.as_ref().map(|r| {
        json!({
            "evalMs": r.stats.eval_ms,
            "cacheHits": r.stats.cache_hits,
            "cacheMisses": r.stats.cache_misses,
            "baseColorSeam": r.base_color_seam.overall_seam_score,
            "heightSeam": r.height_seam.overall_seam_score,
        })
    });
    ok(json!({
        "updated": updated,
        "resolution": app.material_studio.graph.resolution,
        "stats": stats,
        "error": app.material_studio.last_error,
    }))
}

fn material_export(app: &mut PhotocraftApp, p: &Value) -> Reply {
    let Some(out_dir) = p
        .get("outDir")
        .or_else(|| p.get("out_dir"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    else {
        return err("missing `outDir`");
    };
    let checked_out_dir = match check_studio_path(app, Path::new(out_dir), true) {
        Ok(d) => d,
        Err(e) => return err(e),
    };
    let resolution = p.get("resolution").and_then(Value::as_u64).map(|v| v as u32);
    let pack = match p
        .get("pack")
        .and_then(Value::as_str)
        .unwrap_or("all")
        .to_ascii_lowercase()
        .as_str()
    {
        "none" => EnginePack::None,
        "unity" | "mask_map" => EnginePack::UnityMaskMap,
        "unreal" | "ue" => EnginePack::UnrealOrm,
        "godot" => EnginePack::GodotOrm,
        _ => EnginePack::All,
    };
    let preview_out = match p
        .get("previewOut")
        .or_else(|| p.get("preview_out"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        Some(raw) => match check_studio_path(app, Path::new(raw), true) {
            Ok(checked) => Some(checked),
            Err(e) => return err(e),
        },
        None => None,
    };
    match crate::material_studio::export_pbr_to_dir(
        app,
        &checked_out_dir,
        resolution,
        pack,
        preview_out.as_deref(),
    ) {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

fn material_bridge(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let Some(act) = p.get("action").and_then(Value::as_str) else {
        return err("missing `action` (`send_to_photo` | `import_from_photo` | `import_as_pbr`)");
    };
    let bridge_act = match act.trim().to_ascii_lowercase().as_str() {
        "send_to_photo" | "send" => {
            let ch = match p
                .get("channel")
                .and_then(Value::as_str)
                .unwrap_or("base_color")
                .to_ascii_lowercase()
                .as_str()
            {
                "height" => PbrChannel::Height,
                "normal" => PbrChannel::Normal,
                "roughness" => PbrChannel::Roughness,
                "metallic" => PbrChannel::Metallic,
                "ao" => PbrChannel::Ao,
                _ => PbrChannel::BaseColor,
            };
            BridgeAction::SendSinkToPhoto(ch)
        }
        "import_from_photo" | "import" => BridgeAction::ImportActivePhoto {
            build_pbr_graph: false,
        },
        "import_as_pbr" => BridgeAction::ImportActivePhoto {
            build_pbr_graph: true,
        },
        other => {
            return err(format!(
                "unknown bridge action `{other}` (`send_to_photo` | `import_from_photo` | `import_as_pbr`)"
            ));
        }
    };
    crate::studio_bridge::execute_bridge_action(app, bridge_act);
    app.material_studio
        .evaluate_if_dirty_with_assets(Some(&app.studio_bridge.assets));
    ctx.request_repaint();
    ok(json!({
        "action": act,
        "studioMode": studio_mode_str(app.studio_mode),
        "status": app.ui.status,
    }))
}

fn load_ui_style_from_params(app: &mut PhotocraftApp, p: &Value) -> Result<bool, String> {
    let mut touched = false;
    if let Some(preset) = p.get("preset").and_then(Value::as_str) {
        app.ui_studio.load_preset(preset);
        touched = true;
    }
    if let Some(style_path) = p
        .get("stylePath")
        .or_else(|| p.get("style_path"))
        .and_then(Value::as_str)
    {
        let checked = check_studio_path(app, Path::new(style_path), false)?;
        let raw = std::fs::read_to_string(&checked)
            .map_err(|e| format!("failed to read stylePath `{style_path}`: {e}"))?;
        let mut style: StyleDNA = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid StyleDNA JSON `{style_path}`: {e}"))?;
        style
            .validate()
            .map_err(|e| format!("StyleDNA validation failed: {e}"))?;
        if let Some(dir) = checked.parent() {
            resolve_style_asset_kit_paths(&mut style, dir);
        }
        validate_style_stamps(app, &style)?;
        let lbl = style.name.clone();
        app.ui_studio.load_custom_style(style, Some(lbl));
        touched = true;
    } else if let Some(style_val) = p.get("style") {
        let mut style: StyleDNA = serde_json::from_value(style_val.clone())
            .map_err(|e| format!("invalid inline `style` StyleDNA JSON: {e}"))?;
        style
            .validate()
            .map_err(|e| format!("StyleDNA validation failed: {e}"))?;
        if let Some(base) = p
            .get("baseDir")
            .or_else(|| p.get("base_dir"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            let checked_base = check_studio_path(app, Path::new(base), false)?;
            resolve_style_asset_kit_paths(&mut style, &checked_base);
        }
        validate_style_stamps(app, &style)?;
        let lbl = style.name.clone();
        app.ui_studio.load_custom_style(style, Some(lbl));
        touched = true;
    }
    Ok(touched)
}

fn load_ui_spec_from_params(
    app: &mut PhotocraftApp,
    p: &Value,
    variant: Option<usize>,
) -> Result<bool, String> {
    if let Some(spec_path) = p
        .get("specPath")
        .or_else(|| p.get("spec_path"))
        .and_then(Value::as_str)
    {
        let checked = check_studio_path(app, Path::new(spec_path), false)?;
        let raw = std::fs::read_to_string(&checked)
            .map_err(|e| format!("failed to read specPath `{spec_path}`: {e}"))?;
        let spec: UISpec = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid UISpec JSON `{spec_path}`: {e}"))?;
        app.ui_studio.load_custom_spec(spec, None);
        return Ok(true);
    }
    if let Some(spec_val) = p.get("spec") {
        let spec: UISpec = serde_json::from_value(spec_val.clone())
            .map_err(|e| format!("invalid inline `spec` UISpec JSON: {e}"))?;
        app.ui_studio.load_custom_spec(spec, None);
        return Ok(true);
    }
    if let Some(brief_path) = p
        .get("briefPath")
        .or_else(|| p.get("brief_path"))
        .and_then(Value::as_str)
    {
        let checked = check_studio_path(app, Path::new(brief_path), false)?;
        let raw = std::fs::read_to_string(&checked)
            .map_err(|e| format!("failed to read briefPath `{brief_path}`: {e}"))?;
        let brief: UIBrief = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid UIBrief JSON `{brief_path}`: {e}"))?;
        let lbl = brief.title.clone();
        app.ui_studio
            .load_custom_brief(brief, variant.unwrap_or(0), Some(lbl));
        return Ok(true);
    }
    if let Some(brief_val) = p.get("brief") {
        let brief: UIBrief = serde_json::from_value(brief_val.clone())
            .map_err(|e| format!("invalid inline `brief` UIBrief JSON: {e}"))?;
        let lbl = brief.title.clone();
        app.ui_studio
            .load_custom_brief(brief, variant.unwrap_or(0), Some(lbl));
        return Ok(true);
    }
    if let Some(arch_str) = p.get("archetype").and_then(Value::as_str) {
        let Some(arch) = ScreenArchetype::from_name(arch_str) else {
            return Err(format!(
                "unknown archetype `{arch_str}` (`guild` | `inventory` | `character` | `quest_log` | `settings`)"
            ));
        };
        app.ui_studio.apply_archetype(arch, variant.unwrap_or(0));
        return Ok(true);
    }
    if let Some(v) = variant {
        app.ui_studio.switch_layout_variant(v);
        return Ok(true);
    }
    Ok(false)
}

fn ui_load(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let variant = p
        .get("variant")
        .and_then(Value::as_u64)
        .map(|v| v as usize);

    // Shortcut: single auto-detected project/case path
    if let Some(path) = p.get("path").and_then(Value::as_str) {
        let checked = match check_studio_path(app, Path::new(path), false) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        let screen = p.get("screen").and_then(Value::as_str);
        return match open_studio_json_path(app, Some(ctx), &checked, screen) {
            Ok(outcome) => ok(outcome.to_json()),
            Err(e) => err(e),
        };
    }

    // 1. Optional StyleDNA (from preset, file path, or inline JSON!)
    let mut touched = match load_ui_style_from_params(app, p) {
        Ok(t) => t,
        Err(e) => return err(e),
    };

    // 2. Optional UISpec, UIBrief, ScreenArchetype, variant, or unified `.pcui.json` project
    match load_ui_spec_from_params(app, p, variant) {
        Ok(true) => touched = true,
        Ok(false) => {
            if let Some(project_val) = p.get("project") {
                let checked_base = match p
                    .get("baseDir")
                    .or_else(|| p.get("base_dir"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    Some(raw) => match check_studio_path(app, Path::new(raw), false) {
                        Ok(b) => Some(b),
                        Err(e) => return err(e),
                    },
                    None => None,
                };
                return match open_studio_json_value(
                    app,
                    Some(ctx),
                    project_val.clone(),
                    checked_base.as_deref(),
                    "mcp_project.pcui.json",
                    None,
                ) {
                    Ok(o) => ok(o.to_json()),
                    Err(e) => err(e),
                };
            }
        }
        Err(e) => return err(e),
    }

    if !touched {
        return err("provide at least one of `path`, `style`/`stylePath`, `spec`/`specPath`, `brief`/`briefPath`, `preset`, `archetype`, or `variant`");
    }

    app.studio_mode = StudioMode::UiStudio;
    app.ui_studio.sync_bake_now(ctx);
    ctx.request_repaint();

    ok(json!({
        "studioMode": "ui",
        "styleName": app.ui_studio.style().name,
        "customSourceLabel": app.ui_studio.custom_source_label(),
        "canvas": [app.ui_studio.spec().canvas_width, app.ui_studio.spec().canvas_height],
        "assetKitStamps": app.ui_studio.style().asset_kit.configured_stamp_count(),
        "lintScore": app.ui_studio.lint().map(|l| l.overall_score),
        "wcagAllPassed": app.ui_studio.contrast().map(|c| c.all_passed),
        "wcagMinRatio": app.ui_studio.contrast().map(|c| c.min_ratio),
    }))
}

fn ui_export(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let Some(out_dir) = p
        .get("outDir")
        .or_else(|| p.get("out_dir"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    else {
        return err("missing `outDir`");
    };
    let checked_out_dir = match check_studio_path(app, Path::new(out_dir), true) {
        Ok(d) => d,
        Err(e) => return err(e),
    };
    let stem = p.get("stem").and_then(Value::as_str);
    match crate::ui_studio::export_to_dir(app, ctx, &checked_out_dir, stem) {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

fn ui_send_to_photo(app: &mut PhotocraftApp, ctx: &egui::Context) -> Reply {
    match crate::ui_studio::send_to_photo_now(app, ctx) {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

fn ui_import_ps_stamp(app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let target = p
        .get("target")
        .and_then(Value::as_str)
        .unwrap_or("hero_crown");
    match crate::ui_studio::import_ps_stamp_now(app, ctx, target) {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use serde_json::{Value, json};

    use crate::control::{ControlRequest, Reply, handle};
    use crate::{PhotocraftApp, Services};

    fn scoped_app(read_root: PathBuf, write_root: PathBuf) -> Box<PhotocraftApp> {
        let canon_read = std::fs::canonicalize(&read_root).unwrap_or(read_root);
        let canon_write = std::fs::canonicalize(&write_root).unwrap_or(write_root);
        let checker = Arc::new(move |path: &Path, write: bool| -> Result<PathBuf, String> {
            let root = if write { &canon_write } else { &canon_read };
            let target = if path.exists() {
                std::fs::canonicalize(path).map_err(|e| format!("cannot canonicalize: {e}"))?
            } else {
                let Some(parent) = path.parent().filter(|p| p.exists()) else {
                    return Err(format!("path rejected outside authorized root: {}", path.display()));
                };
                let canon_parent = std::fs::canonicalize(parent).map_err(|e| format!("cannot canonicalize parent: {e}"))?;
                let Some(name) = path.file_name() else {
                    return Err("invalid path".to_owned());
                };
                canon_parent.join(name)
            };
            if target.starts_with(root) {
                Ok(target)
            } else {
                Err(format!(
                    "automation path rejected: outside authorized {} root: `{}`",
                    if write { "write" } else { "read" },
                    path.display()
                ))
            }
        });
        let services = Services {
            automation_check_path: Some(checker),
            ..Default::default()
        };
        PhotocraftApp::new(photocraft_engine::Session::new(), services)
    }

    fn call(app: &mut PhotocraftApp, ctx: &egui::Context, method: &str, params: Value) -> Value {
        let (req, _rx) = ControlRequest::new(method, params);
        match handle(app, ctx, &req) {
            Reply::Done(v) => v,
            _ => json!({"ok": false, "error": "unexpected deferred reply"}),
        }
    }

    #[test]
    fn studio_control_methods_reject_paths_outside_authorized_roots() {
        let Ok(tmp) = tempfile::tempdir() else {
            assert!(false, "create temp dir");
            return;
        };
        let read_root = tmp.path().join("read_cases");
        let write_root = tmp.path().join("write_outputs");
        let outside = tmp.path().join("outside_secret");
        assert!(std::fs::create_dir_all(&read_root).is_ok());
        assert!(std::fs::create_dir_all(&write_root).is_ok());
        assert!(std::fs::create_dir_all(&outside).is_ok());
        let outside_json = outside.join("secret.json");
        assert!(std::fs::write(&outside_json, "{}").is_ok());

        let mut app = scoped_app(read_root.clone(), write_root.clone());
        let ctx = app.ctx().clone();

        // Read methods must reject `outside` paths:
        for (method, params) in [
            ("studio.cases.list", json!({"dir": outside.to_string_lossy()})),
            ("studio.case.open", json!({"path": outside_json.to_string_lossy()})),
            ("studio.case.open", json!({"id": "001", "dir": outside.to_string_lossy()})),
            ("studio.material.load", json!({"path": outside_json.to_string_lossy()})),
            (
                "studio.material.load",
                json!({
                    "graph": {"name": "g", "seed": 1, "resolution": 64, "nodes": [], "outputs": {}},
                    "baseDir": outside.to_string_lossy(),
                }),
            ),
            ("studio.ui.load", json!({"path": outside_json.to_string_lossy()})),
            ("studio.ui.load", json!({"stylePath": outside_json.to_string_lossy()})),
            ("studio.ui.load", json!({"specPath": outside_json.to_string_lossy()})),
            ("studio.ui.load", json!({"briefPath": outside_json.to_string_lossy()})),
        ] {
            let reply = call(&mut app, &ctx, method, params);
            assert_eq!(reply["ok"], false, "{method} should reject outside read path: {reply}");
            let msg = reply["error"].as_str().unwrap_or_default();
            assert!(msg.contains("authorized"), "{method} error should explain refusal: {msg}");
        }

        // Write methods must reject `outside` AND read-only `read_root`:
        let read_only_export = read_root.join("disallowed_export");
        let outside_export = outside.join("disallowed_export");
        let allowed_export = write_root.join("allowed_export");
        let outside_preview = outside.join("preview.png");
        for (method, params) in [
            ("studio.material.export", json!({"outDir": outside_export.to_string_lossy()})),
            ("studio.material.export", json!({"outDir": read_only_export.to_string_lossy()})),
            (
                "studio.material.export",
                json!({
                    "outDir": allowed_export.to_string_lossy(),
                    "previewOut": outside_preview.to_string_lossy(),
                }),
            ),
            ("studio.ui.export", json!({"outDir": outside_export.to_string_lossy()})),
            ("studio.ui.export", json!({"outDir": read_only_export.to_string_lossy()})),
        ] {
            let reply = call(&mut app, &ctx, method, params);
            assert_eq!(reply["ok"], false, "{method} should reject outside write path: {reply}");
            let msg = reply["error"].as_str().unwrap_or_default();
            assert!(msg.contains("authorized"), "{method} error should explain refusal: {msg}");
        }

        // Authorized read path succeeds:
        let ok_list = call(&mut app, &ctx, "studio.cases.list", json!({"dir": read_root.to_string_lossy()}));
        assert_eq!(ok_list["ok"], true, "authorized read_root must be allowed: {ok_list}");
    }
}
