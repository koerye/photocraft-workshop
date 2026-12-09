//! Live automation & MCP control methods for PhotoCraft's three independent studios
//! (`Photo` | `MaterialGraph` | `UiStudio`) and the runtime Case Library (`cases/`).
//!
//! All methods operate directly on the live desktop state without recompiling or restarting:
//! AI agents can inject `MaterialGraph`, `StyleDNA v2`, `UISpec`, or `UIBrief` JSON payloads
//! inline over MCP, open archived cases from `cases/`, tweak exposed material parameters with
//! incremental `EvalCache`, trigger PS <-> SD / PS -> UI bridges, and export production assets.

use std::path::{Path, PathBuf};

use craft_matgraph::{EnginePack, MaterialGraph};
use craft_ui_composer::{
    AestheticLintReport, LintSeverity, RenderAudit, ScreenArchetype, StyleDNA, UIBrief, UISpec,
};
use serde_json::{Value, json};

use photocraft_ui_egui::control::{ControlRequest, Reply};
use photocraft_ui_egui::PhotocraftApp;
use crate::WorkshopPlugin;

fn ok(v: Value) -> Reply {
    Reply::from_result(Ok(v))
}

fn err(e: impl std::fmt::Display) -> Reply {
    Reply::from_result(Err(e.to_string()))
}
use photocraft_ui_egui::StudioMode;
use crate::material_studio::node_meta::PbrChannel;
use crate::studio_bridge::BridgeAction;
use crate::studio_project::{
    discover_cases_dir, open_case_by_id_or_path, open_studio_json_path, open_studio_json_value,
    path_display_slash, resolve_graph_bitmap_paths, resolve_style_asset_kit_paths,
    scan_case_library,
};

pub fn studio_methods(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    ctx: &egui::Context,
    req: &ControlRequest,
) -> Option<Reply> {
    let p = &req.params;
    Some(match req.method.as_str() {
        "studio.status" => ok(status_json(ws, app)),
        "studio.switch" => switch_studio(ws, app, ctx, p),
        "studio.cases.list" => cases_list(ws, app, p),
        "studio.case.open" => case_open(ws, app, ctx, p),
        "studio.caseManager.set" => case_manager_set(ws, app, ctx, p),
        "studio.material.load" => material_load(ws, app, ctx, p),
        "studio.material.setParams" => material_set_params(ws, app, ctx, p),
        "studio.material.export" => material_export(ws, app, p),
        "studio.material.bridge" => material_bridge(ws, app, ctx, p),
        "studio.ui.load" => ui_load(ws, app, ctx, p),
        "studio.ui.playtest" => ui_playtest(ws, app, ctx, p),
        "studio.ui.svg_workshop" => ui_svg_workshop(ws, app, ctx, p),
        "studio.ui.export" => ui_export(ws, app, ctx, p),
        "studio.ui.sendToPhoto" => ui_send_to_photo(ws, app, ctx),
        "studio.ui.importPsStamp" => ui_import_ps_stamp(ws, app, ctx, p),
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

fn status_json(ws: &WorkshopPlugin, app: &PhotocraftApp) -> Value {
    let mat = &ws.material_studio;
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

    let ui = &ws.ui_studio;
    let ui_lint = ui.lint().map(|l| {
        json!({
            "overallScore": l.overall_score,
            "wcagAllPassed": l.wcag_all_passed,
            "wcagMinRatio": l.wcag_min_ratio,
            "siblingOverlaps": l.sibling_overlaps,
            "primaryCtaCount": l.primary_cta_count,
            "whitespaceRatio": l.whitespace_ratio,
            "subpanelWeightAttenuated": l.subpanel_weight_attenuated,
            "issues": lint_issues_json(l),
            "renderAudit": ui.render_audit().map(render_audit_json),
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
            "open": ws.case_manager.open,
            "filter": ws.case_manager.filter.as_str(),
            "batchMode": ws.case_manager.batch_mode,
            "count": ws.case_manager.cases_count(),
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
            "playtest": {
                "active": ui.is_playtest_active(),
                "device": ui.playtest.device.slug(),
                "usabilityScore": ui.playtest.audit.usability_score,
                "verdict": ui.playtest.audit.verdict_zh,
                "totalTargets": ui.playtest.audit.total_targets,
                "testedTargets": ui.playtest.tested_count(),
                "tooSmallTargets": ui.playtest.audit.too_small_targets,
                "safeAreaCollisions": ui.playtest.audit.safe_area_collisions,
                "crowdedPairs": ui.playtest.audit.crowded_pair_count,
                "textStress": ui.playtest.text_stress_enabled,
            },
            "svgWorkshop": ui.svg_workshop.to_status_json(),
        },
    })
}

fn switch_studio(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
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
            ws.material_studio.ensure_initialized();
            ws.material_studio
                .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
        }
        StudioMode::UiStudio => {
            ws.ui_studio.sync_bake_now(ctx);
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

fn cases_list(_ws: &WorkshopPlugin, app: &PhotocraftApp, p: &Value) -> Reply {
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

fn case_open(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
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
        ws,
        app,
        Some(ctx),
        id,
        checked_path.as_deref(),
        screen,
        checked_dir.as_deref(),
    ) {
        Ok(outcome) => {
            ws.material_studio.refresh_case_library();
            ws.ui_studio.refresh_case_library();
            ok(outcome.to_json())
        }
        Err(e) => err(e),
    }
}

fn case_manager_set(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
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
        ws.case_manager.open_for(filter);
        if let Some(batch) = p.get("batchMode").and_then(Value::as_bool) {
            ws.case_manager.batch_mode = batch;
        }
        if let Some(q) = p.get("search").and_then(Value::as_str) {
            ws.case_manager.search_query = q.to_owned();
        }
    } else {
        ws.case_manager.close();
    }
    ctx.request_repaint();
    ok(json!({
        "open": ws.case_manager.open,
        "filter": ws.case_manager.filter.as_str(),
        "batchMode": ws.case_manager.batch_mode,
        "count": ws.case_manager.cases_count(),
    }))
}

fn material_load(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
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
        ws.material_studio.load_graph(graph, label.clone());
        app.studio_mode = StudioMode::MaterialGraph;
        ws.material_studio
            .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
        ctx.request_repaint();
        return ok(json!({
            "studioMode": "material",
            "label": label,
            "nodeCount": nodes,
            "resolution": ws.material_studio.graph.resolution,
            "exposedParams": ws.material_studio.graph.exposed_params.keys().cloned().collect::<Vec<_>>(),
            "error": ws.material_studio.last_error,
        }));
    }

    if let Some(path_str) = p.get("path").and_then(Value::as_str) {
        let checked = match check_studio_path(app, Path::new(path_str), false) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        let res = open_studio_json_path(ws, app, Some(ctx), &checked, None);
        return match res {
            Ok(mut outcome) => {
                if let Some(r) = res_override
                    && app.studio_mode == StudioMode::MaterialGraph
                    && ws.material_studio.graph.resolution != r
                {
                    ws.material_studio.graph.resolution = r;
                    ws.material_studio.eval_cache.clear();
                    ws.material_studio.dirty = true;
                    ws.material_studio
                        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
                    ctx.request_repaint();
                }
                if let Some(obj) = outcome.details.as_object_mut() {
                    obj.insert("resolution".into(), json!(ws.material_studio.graph.resolution));
                }
                ok(outcome.to_json())
            }
            Err(e) => err(e),
        };
    }

    if let Some(preset) = p.get("preset").and_then(Value::as_str) {
        ws.material_studio.load_preset(preset);
        if let Some(r) = res_override {
            ws.material_studio.graph.resolution = r;
            ws.material_studio.eval_cache.clear();
            ws.material_studio.dirty = true;
        }
        app.studio_mode = StudioMode::MaterialGraph;
        ws.material_studio
            .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
        ctx.request_repaint();
        return ok(json!({
            "studioMode": "material",
            "preset": ws.material_studio.active_preset,
            "resolution": ws.material_studio.graph.resolution,
            "nodeCount": ws.material_studio.graph.nodes.len(),
        }));
    }

    err("provide `graph` (inline MaterialGraph JSON), `path` (JSON file path), or `preset`")
}

fn material_set_params(ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    ws.material_studio.ensure_initialized();
    let mut updated: Vec<String> = Vec::new();

    if let Some(res) = p.get("resolution").and_then(Value::as_u64) {
        let clamped = (res as u32).clamp(64, 2048);
        if ws.material_studio.graph.resolution != clamped {
            ws.material_studio.graph.resolution = clamped;
            ws.material_studio.eval_cache.clear();
            ws.material_studio.dirty = true;
            updated.push(format!("resolution={clamped}"));
        }
    }

    if let Some(map) = p.get("params").and_then(Value::as_object) {
        for (k, v) in map {
            if let Err(e) = ws.material_studio.set_exposed_param_json(k, v) {
                return err(e);
            }
            updated.push(k.clone());
        }
    } else if let Some(name) = p.get("name").and_then(Value::as_str)
        && let Some(val) = p.get("value")
    {
        if let Err(e) = ws.material_studio.set_exposed_param_json(name, val) {
            return err(e);
        }
        updated.push(name.to_owned());
    }

    if updated.is_empty() {
        return err("provide `params` object, `{name, value}`, or `resolution`");
    }

    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
    ctx.request_repaint();

    let stats = ws.material_studio.report.as_ref().map(|r| {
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
        "resolution": ws.material_studio.graph.resolution,
        "stats": stats,
        "error": ws.material_studio.last_error,
    }))
}

fn material_export(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, p: &Value) -> Reply {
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
        ws,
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

fn material_bridge(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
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
    crate::studio_bridge::execute_bridge_action(ws, app, bridge_act);
    ws.material_studio
        .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
    ctx.request_repaint();
    ok(json!({
        "action": act,
        "studioMode": studio_mode_str(app.studio_mode),
        "status": app.ui.status,
    }))
}

fn load_ui_style_from_params(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, p: &Value) -> Result<bool, String> {
    let mut touched = false;
    if let Some(preset) = p.get("preset").and_then(Value::as_str) {
        ws.ui_studio.load_preset(preset);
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
        ws.ui_studio.load_custom_style(style, Some(lbl));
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
        ws.ui_studio.load_custom_style(style, Some(lbl));
        touched = true;
    }
    Ok(touched)
}

fn load_ui_spec_from_params(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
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
        ws.ui_studio.load_custom_spec(spec, None);
        return Ok(true);
    }
    if let Some(spec_val) = p.get("spec") {
        let spec: UISpec = serde_json::from_value(spec_val.clone())
            .map_err(|e| format!("invalid inline `spec` UISpec JSON: {e}"))?;
        ws.ui_studio.load_custom_spec(spec, None);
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
        ws.ui_studio
            .load_custom_brief(brief, variant.unwrap_or(0), Some(lbl));
        return Ok(true);
    }
    if let Some(brief_val) = p.get("brief") {
        let brief: UIBrief = serde_json::from_value(brief_val.clone())
            .map_err(|e| format!("invalid inline `brief` UIBrief JSON: {e}"))?;
        let lbl = brief.title.clone();
        ws.ui_studio
            .load_custom_brief(brief, variant.unwrap_or(0), Some(lbl));
        return Ok(true);
    }
    if let Some(arch_str) = p.get("archetype").and_then(Value::as_str) {
        let Some(arch) = ScreenArchetype::from_name(arch_str) else {
            return Err(format!(
                "unknown archetype `{arch_str}` (`guild` | `inventory` | `character` | `quest_log` | `settings`)"
            ));
        };
        ws.ui_studio.apply_archetype(arch, variant.unwrap_or(0));
        return Ok(true);
    }
    if let Some(v) = variant {
        ws.ui_studio.switch_layout_variant(v);
        return Ok(true);
    }
    Ok(false)
}

fn ui_load(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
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
        return match open_studio_json_path(ws, app, Some(ctx), &checked, screen) {
            Ok(outcome) => ok(outcome.to_json()),
            Err(e) => err(e),
        };
    }

    // 1. Optional StyleDNA (from preset, file path, or inline JSON!)
    let mut touched = match load_ui_style_from_params(ws, app, p) {
        Ok(t) => t,
        Err(e) => return err(e),
    };

    // 2. Optional UISpec, UIBrief, ScreenArchetype, variant, or unified `.pcui.json` project
    match load_ui_spec_from_params(ws, app, p, variant) {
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
                    ws,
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
    ws.ui_studio.sync_bake_now(ctx);
    ctx.request_repaint();

    ok(json!({
        "studioMode": "ui",
        "styleName": ws.ui_studio.style().name,
        "customSourceLabel": ws.ui_studio.custom_source_label(),
        "canvas": [ws.ui_studio.spec().canvas_width, ws.ui_studio.spec().canvas_height],
        "assetKitStamps": ws.ui_studio.style().asset_kit.configured_stamp_count(),
        "lintScore": ws.ui_studio.lint().map(|l| l.overall_score),
        "wcagAllPassed": ws.ui_studio.lint().map(|l| l.wcag_all_passed),
        "wcagMinRatio": ws.ui_studio.lint().map(|l| l.wcag_min_ratio),
        "lintIssues": ws.ui_studio.lint().map(lint_issues_json),
        "renderAudit": ws.ui_studio.render_audit().map(render_audit_json),
    }))
}

/// Every non-passing lint finding, so an agent sees *why* a score is what it is.
fn lint_issues_json(l: &AestheticLintReport) -> Value {
    l.issues
        .iter()
        .filter(|i| i.severity != LintSeverity::Pass)
        .map(|i| json!({ "severity": i.severity, "code": i.code, "message": i.message }))
        .collect()
}

/// Pixel-level audit summary: rendered WCAG under the real skins and barren light expanses.
fn render_audit_json(a: &RenderAudit) -> Value {
    let failing: Vec<Value> = a
        .failing_checks()
        .take(8)
        .map(|c| {
            json!({
                "nodeId": c.node_id,
                "text": c.text,
                "role": c.role,
                "renderedRatio": c.rendered_ratio,
                "requiredRatio": c.required_ratio,
                "nominalRatio": c.nominal_ratio,
                "renderedBg": c.rendered_bg.to_hex(),
            })
        })
        .collect();
    json!({
        "measuredTexts": a.measured_texts,
        "renderedWcagMinRatio": a.rendered_wcag_min_ratio,
        "renderedWcagFailures": a.rendered_wcag_failures,
        "hiddenWcagFailures": a.hidden_wcag_failures,
        "barrenAreaApplicable": a.barren_area_applicable,
        "barrenAreaRatio": a.barren_area_ratio,
        "failingTexts": failing,
    })
}

fn ui_playtest(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let enabled = p.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    if enabled {
        app.studio_mode = StudioMode::UiStudio;
        ws.ui_studio.enter_playtest();
        if let Some(dev_raw) = p.get("device").and_then(Value::as_str) {
            let Some(dev) = crate::ui_studio::playtest::DeviceProfile::from_str_loose(dev_raw) else {
                return err(format!(
                    "unknown `device` `{dev_raw}` (expected `desktop` | `game_window` | `mobile` | `handheld`)"
                ));
            };
            ws.ui_studio.playtest.device = dev;
        }
        if let Some(v) = p.get("showHitTargets").and_then(Value::as_bool) {
            ws.ui_studio.playtest.show_hit_targets = v;
        }
        if let Some(v) = p.get("showThumbZones").and_then(Value::as_bool) {
            ws.ui_studio.playtest.show_thumb_zones = v;
        }
        if let Some(v) = p.get("showClickTrail").and_then(Value::as_bool) {
            ws.ui_studio.playtest.show_click_trail = v;
        }
        if let Some(v) = p.get("consoleCollapsed").and_then(Value::as_bool) {
            ws.ui_studio.playtest.console_collapsed = v;
        }
        if p.get("reset").and_then(Value::as_bool) == Some(true) {
            ws.ui_studio.reset_playtest_sandbox();
        }
        if let Some(stress) = p.get("textStress").and_then(Value::as_bool) {
            ws.ui_studio.set_playtest_text_stress(stress);
        }
        if let Some(path_arr) = p.get("clickPath").and_then(Value::as_array) {
            let path: Vec<usize> = path_arr
                .iter()
                .filter_map(|v| v.as_u64().map(|n| n as usize))
                .collect();
            let sub = p.get("clickSubIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
            ws.ui_studio.trigger_playtest_click(&path, sub);
        }
        ws.ui_studio.refresh_playtest_audit();
        ws.ui_studio.sync_bake_now(ctx);
    } else {
        ws.ui_studio.exit_playtest();
        ws.ui_studio.sync_bake_now(ctx);
    }
    ctx.request_repaint();

    let audit = &ws.ui_studio.playtest.audit;
    ok(json!({
        "active": ws.ui_studio.is_playtest_active(),
        "device": ws.ui_studio.playtest.device.slug(),
        "showHitTargets": ws.ui_studio.playtest.show_hit_targets,
        "showThumbZones": ws.ui_studio.playtest.show_thumb_zones,
        "textStress": ws.ui_studio.playtest.text_stress_enabled,
        "usabilityScore": audit.usability_score,
        "verdict": audit.verdict_zh,
        "totalTargets": audit.total_targets,
        "goodTargets": audit.good_targets,
        "tightTargets": audit.tight_targets,
        "tooSmallTargets": audit.too_small_targets,
        "crowdedPairs": audit.crowded_pair_count,
        "safeAreaCollisions": audit.safe_area_collisions,
        "testedTargets": ws.ui_studio.playtest.tested_count(),
        "interactionCount": ws.ui_studio.playtest.interaction_count,
    }))
}

fn ui_export(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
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
    match crate::ui_studio::export_to_dir(ws, app, ctx, &checked_out_dir, stem) {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

fn ui_send_to_photo(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context) -> Reply {
    match crate::ui_studio::send_to_photo_now(ws, app, ctx) {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

fn ui_import_ps_stamp(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    let target = p
        .get("target")
        .and_then(Value::as_str)
        .unwrap_or("hero_crown");
    match crate::ui_studio::import_ps_stamp_now(ws, app, ctx, target) {
        Ok(v) => ok(v),
        Err(e) => err(e),
    }
}

/// Completion of a trace cut by its crop: `stripGroups` (traced backdrop / fragments) and`mirror`
/// (across a cut side).
fn apply_workshop_completion(ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Result<(), String> {
    let strip: Vec<String> = p
        .get("stripGroups")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let mirror = p.get("mirror").and_then(Value::as_str);
    if strip.is_empty() && mirror.is_none() {
        return Ok(());
    }
    let surface = ws.ui_studio.style().palette.surface_elevated;
    ws.ui_studio.svg_workshop.complete_sync(ctx, &strip, mirror, surface)
}

/// Provenance sidecar next to a saved trace: paste it into the stamp / skin that uses the SVG.
fn write_workshop_provenance(ws: &WorkshopPlugin, _app: &PhotocraftApp, svg_path: &std::path::Path) {
    let source = ws.ui_studio.svg_workshop.source_label.clone();
    let prov = ws.ui_studio.svg_workshop.provenance(&source);
    if let Ok(text) = serde_json::to_string_pretty(&prov) {
        let _ = std::fs::write(svg_path.with_extension("provenance.json"), text);
    }
}

fn ui_svg_workshop(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp, ctx: &egui::Context, p: &Value) -> Reply {
    use craft_ui_composer::{SvgTraceMode, compute_theme_hue_shift};
    use crate::ui_studio::svg_workshop::WorkshopInjectTarget;

    let open = p.get("open").and_then(Value::as_bool).unwrap_or(true);
    if open {
        app.studio_mode = StudioMode::UiStudio;
        ws.ui_studio.svg_workshop.open = true;
    } else {
        ws.ui_studio.svg_workshop.close_workshop();
    }

    if let Some(mode_raw) = p.get("mode").and_then(Value::as_str) {
        let mode = match mode_raw.trim().to_ascii_lowercase().as_str() {
            "icon" => SvgTraceMode::Icon,
            "ornament" => SvgTraceMode::Ornament,
            "widget_skin" | "widget-skin" | "skin" => SvgTraceMode::WidgetSkin,
            other => {
                return err(format!(
                    "unknown `mode` `{other}` (expected `icon` | `ornament` | `widget_skin`)"
                ));
            }
        };
        ws.ui_studio.svg_workshop.set_mode(mode);
    }
    if let Some(v) = p.get("stripBg").and_then(Value::as_bool) {
        ws.ui_studio.svg_workshop.strip_bg = v;
    }
    if let Some(v) = p.get("stripText").and_then(Value::as_bool) {
        ws.ui_studio.svg_workshop.strip_text = v;
    }
    if let Some(v) = p.get("tightCrop").and_then(Value::as_bool) {
        ws.ui_studio.svg_workshop.tight_crop = v;
    }
    if let Some(target_raw) = p.get("injectTarget").and_then(Value::as_str) {
        let Some(t) = WorkshopInjectTarget::from_str_loose(target_raw) else {
            return err(format!(
                "unknown `injectTarget` `{target_raw}` (expected `selected_widget` | `hero_crown` | `panel_svg_skin` | `asset_kit_only`)"
            ));
        };
        ws.ui_studio.svg_workshop.inject_target = t;
    }
    if let Some(s) = p.get("injectScale").and_then(Value::as_f64) {
        ws.ui_studio.svg_workshop.inject_scale = (s as f32).clamp(0.4, 2.5);
    }

    // Source image ingestion (disk path OR live PS canvas)
    if let Some(src_raw) = p
        .get("sourcePath")
        .or_else(|| p.get("source_path"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        let checked = match check_studio_path(app, Path::new(src_raw), false) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        if let Err(e) = ws.ui_studio.svg_workshop.load_source_path_sync(ctx, &checked) {
            return err(e);
        }
    } else if p.get("importPsCanvas").and_then(Value::as_bool) == Some(true)
        && let Err(e) = crate::ui_studio::import_active_ps_canvas_to_workshop(ws, app, ctx)
    {
        return err(e);
    }

    // Apply explicit `stampName` AFTER sourcePath so caller override takes priority over filename stem.
    if let Some(name) = p.get("stampName").and_then(Value::as_str)
        && !name.trim().is_empty()
    {
        ws.ui_studio.svg_workshop.stamp_name = name.trim().to_owned();
    }

    if let Some(arr) = p.get("crop").and_then(Value::as_array)
        && arr.len() == 4
    {
        let nums: Vec<f32> = arr.iter().filter_map(|v| v.as_f64().map(|n| n as f32)).collect();
        if nums.len() == 4 {
            ws.ui_studio.svg_workshop.crop_norm = [
                nums[0].clamp(0.0, 0.98),
                nums[1].clamp(0.0, 0.98),
                nums[2].clamp(0.02, 1.0),
                nums[3].clamp(0.02, 1.0),
            ];
        }
    }

    let theme_surface = ws.ui_studio.style().palette.surface_elevated;

    // SVG ingestion (disk path OR inline SVG string)
    if let Some(svg_raw) = p
        .get("svgPath")
        .or_else(|| p.get("svg_path"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        let checked = match check_studio_path(app, Path::new(svg_raw), false) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        let raw_svg = match std::fs::read_to_string(&checked) {
            Ok(s) => s,
            Err(e) => return err(format!("failed to read svgPath `{svg_raw}`: {e}")),
        };
        let label = checked
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "imported.svg".to_owned());
        if let Err(e) = ws
            .ui_studio
            .svg_workshop
            .load_and_purify_svg_sync(ctx, raw_svg, Some(&label), theme_surface)
        {
            return err(e);
        }
    } else if let Some(svg_inline) = p
        .get("svgInline")
        .or_else(|| p.get("svg_inline"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        && let Err(e) = ws.ui_studio.svg_workshop.load_and_purify_svg_sync(
            ctx,
            svg_inline.to_owned(),
            None,
            theme_surface,
        )
    {
        return err(e);
    }

    // Perceptual OKLCH theme alignment or manual sliders
    let mut oklch_touched = false;
    if let Some(align) = p.get("alignToTheme").and_then(Value::as_str) {
        match align.trim().to_ascii_lowercase().as_str() {
            "primary" => {
                let accent = ws.ui_studio.style().palette.accent_primary;
                if let Some(svg) = ws.ui_studio.svg_workshop.purified_svg() {
                    ws.ui_studio.svg_workshop.hue_shift_deg = compute_theme_hue_shift(svg, accent);
                    ws.ui_studio.svg_workshop.chroma_scale = 1.05;
                    ws.ui_studio.svg_workshop.lightness_shift = 0.0;
                    oklch_touched = true;
                }
            }
            "secondary" => {
                let accent = ws.ui_studio.style().palette.accent_secondary;
                if let Some(svg) = ws.ui_studio.svg_workshop.purified_svg() {
                    ws.ui_studio.svg_workshop.hue_shift_deg = compute_theme_hue_shift(svg, accent);
                    ws.ui_studio.svg_workshop.chroma_scale = 1.0;
                    ws.ui_studio.svg_workshop.lightness_shift = 0.0;
                    oklch_touched = true;
                }
            }
            "reset" => {
                ws.ui_studio.svg_workshop.reset_oklch();
                oklch_touched = true;
            }
            other => {
                return err(format!(
                    "unknown `alignToTheme` `{other}` (expected `primary` | `secondary` | `reset`)"
                ));
            }
        }
    }
    if let Some(h) = p.get("hueShiftDeg").and_then(Value::as_f64) {
        ws.ui_studio.svg_workshop.hue_shift_deg = (h as f32).clamp(-180.0, 180.0);
        oklch_touched = true;
    }
    if let Some(c) = p.get("chromaScale").and_then(Value::as_f64) {
        ws.ui_studio.svg_workshop.chroma_scale = (c as f32).clamp(0.2, 1.8);
        oklch_touched = true;
    }
    if let Some(l) = p.get("lightnessShift").and_then(Value::as_f64) {
        ws.ui_studio.svg_workshop.lightness_shift = (l as f32).clamp(-0.2, 0.2);
        oklch_touched = true;
    }
    if oklch_touched
        && let Err(e) = ws
            .ui_studio
            .svg_workshop
            .recompute_preview_sync(ctx, theme_surface)
    {
        return err(e);
    }

    // Optional authorized SVG export
    if let Some(save_raw) = p
        .get("savePath")
        .or_else(|| p.get("save_path"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        let checked = match check_studio_path(app, Path::new(save_raw), true) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        let Some(svg) = ws.ui_studio.svg_workshop.display_svg() else {
            return err("no purified SVG available to save");
        };
        if let Some(parent) = checked.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            return err(format!("failed to create save parent dir: {e}"));
        }
        if let Err(e) = std::fs::write(&checked, svg.as_bytes()) {
            return err(format!("failed to write SVG `{save_raw}`: {e}"));
        }
        write_workshop_provenance(ws, app, &checked);
    }

    if let Err(e) = apply_workshop_completion(ws, app, ctx, p) {
        return err(e);
    }

    // Optional action (`trace` | `propose` | `apply_svg` | `apply_fallback_png` | `probe_server`)
    let mut action_msg: Option<String> = None;
    if let Some(act) = p.get("action").and_then(Value::as_str) {
        match act.trim().to_ascii_lowercase().as_str() {
            "none" | "" => {}
            "apply_svg" | "apply" => {
                match crate::ui_studio::apply_svg_workshop_inject_now(ws, app, ctx, false) {
                    Ok(m) => action_msg = Some(m),
                    Err(e) => return err(e),
                }
            }
            "apply_fallback_png" | "fallback_png" => {
                match crate::ui_studio::apply_svg_workshop_inject_now(ws, app, ctx, true) {
                    Ok(m) => action_msg = Some(m),
                    Err(e) => return err(e),
                }
            }
            "probe_server" | "probe" => {
                ws.ui_studio.svg_workshop.trigger_health_probe(ctx);
            }
            // The toolbar's trace button: vectorize the current crop on the local server in the
            // background; poll `studio_status` (`svgWorkshop.busy` / `fidelity`) for the result.
            "propose" => {
                let Some(frame) = ws.ui_studio.svg_workshop.source_rgba_image() else {
                    return err("load a reference with `sourcePath` first");
                };
                let proposals = craft_ui_composer::propose_reference_elements(&frame, 16);
                return ok(json!({ "proposals": proposals }));
            }
            "trace" => {
                let surface = ws.ui_studio.style().palette.surface_elevated;
                ws.ui_studio.svg_workshop.submit_trace_job(ctx, surface);
            }
            other => {
                return err(format!(
                    "unknown `action` `{other}` (expected `trace` | `apply_svg` | `apply_fallback_png` | `probe_server`)"
                ));
            }
        }
    }

    ctx.request_repaint();
    let mut out = ws.ui_studio.svg_workshop.to_status_json();
    if let Some(m) = action_msg
        && let Some(obj) = out.as_object_mut()
    {
        obj.insert("actionMessage".to_owned(), Value::String(m));
    }
    ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use serde_json::{Value, json};

    use photocraft_ui_egui::control::{ControlRequest, Reply, handle};
    use photocraft_ui_egui::{PhotocraftApp, Services};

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
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), services);
        crate::install(&mut app);
        app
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
            ("studio.ui.svg_workshop", json!({"sourcePath": outside_json.to_string_lossy()})),
            ("studio.ui.svg_workshop", json!({"svgPath": outside_json.to_string_lossy()})),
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
            ("studio.ui.svg_workshop", json!({"savePath": outside.join("leak.svg").to_string_lossy()})),
            ("studio.ui.svg_workshop", json!({"savePath": read_root.join("leak.svg").to_string_lossy()})),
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

    #[test]
    fn svg_workshop_rpc_purifies_aligns_theme_and_injects_into_ui() {
        let mut app = PhotocraftApp::new(photocraft_engine::Session::new(), Services::default());
        crate::install(&mut app);
        let ctx = app.ctx().clone();
        let raw_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <g id="background"><rect x="0" y="0" width="512" height="512" fill="#ffffff"/></g>
  <g id="badge"><circle cx="256" cy="256" r="180" fill="#ff6644" stroke="#3b2218" stroke-width="18"/></g>
</svg>"##;

        let res = call(
            &mut app,
            &ctx,
            "studio.ui.svg_workshop",
            json!({
                "open": true,
                "mode": "icon",
                "stampName": "rpc_orb",
                "svgInline": raw_svg,
                "alignToTheme": "primary",
                "injectTarget": "selected_widget",
                "action": "apply_svg"
            }),
        );
        assert_eq!(res["ok"], true, "svg_workshop RPC failed: {res}");
        let body = &res["result"];
        assert_eq!(body["hasSvg"], true, "unexpected result payload: {res}");
        assert_eq!(body["purify"]["removedBgNodes"], 1);
        assert!(body["actionMessage"].as_str().unwrap_or_default().contains("rpc_orb"));
        assert!(crate::plugin_ref(&app).unwrap().ui_studio.style().asset_kit.icon_stamps.contains_key("rpc_orb"));
    }
}
