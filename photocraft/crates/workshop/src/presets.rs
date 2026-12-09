//! One-click in-process preset generators invoked from the AI Workshop menu / toolbar
//! (`workshop.material.*`, `workshop.ui.*`, `workspace.mode.*`, `workshop.bridge.*`).

use photocraft_ui_egui::menus::workshop::{
    CMD_BRIDGE_IMPORT_AS_PBR, CMD_BRIDGE_IMPORT_TO_MATERIAL, CMD_BRIDGE_SYNC_TO_MATERIAL,
    CMD_MODE_MATERIAL, CMD_MODE_PHOTO, CMD_MODE_UI, MATERIAL_PRESETS, PresetEntry, UI_PRESETS,
    notify_material_generated, notify_ui_generated, notify_workshop_error,
};
use photocraft_ui_egui::{PhotocraftApp, StudioMode};
use serde_json::{Value, json};

use crate::WorkshopPlugin;

fn find_material(id: &str) -> Option<&'static PresetEntry> {
    MATERIAL_PRESETS.iter().find(|entry| entry.command_id == id)
}

fn find_ui(id: &str) -> Option<&'static PresetEntry> {
    UI_PRESETS.iter().find(|entry| entry.command_id == id)
}

/// Dispatch AI Workshop menu/toolbar commands on the installed [`WorkshopPlugin`].
pub fn invoke_command(
    ws: &mut WorkshopPlugin,
    app: &mut PhotocraftApp,
    id: &str,
    params: &Value,
) -> Option<Result<Value, String>> {
    match id {
        CMD_MODE_PHOTO => {
            app.studio_mode = StudioMode::Photo;
            return Some(Ok(json!({ "studioMode": "photo" })));
        }
        CMD_MODE_MATERIAL => {
            app.studio_mode = StudioMode::MaterialGraph;
            if let Some(preset) = params.get("preset").and_then(Value::as_str) {
                ws.material_studio.load_preset(preset);
            }
            crate::studio_bridge::auto_sync_dirty_links(ws, app);
            return Some(Ok(json!({ "studioMode": "material_graph" })));
        }
        CMD_MODE_UI => {
            app.studio_mode = StudioMode::UiStudio;
            if let Some(preset) = params.get("preset").and_then(Value::as_str) {
                ws.ui_studio.load_preset(preset);
            }
            return Some(Ok(json!({ "studioMode": "ui_studio" })));
        }
        CMD_BRIDGE_SYNC_TO_MATERIAL => {
            let Some(doc_id) = app.session.active().map(|st| st.doc.id) else {
                return Some(Err("no active document".to_string()));
            };
            let res = if ws.studio_bridge.has_link_for_doc(doc_id) {
                crate::studio_bridge::sync_doc_to_material(ws, app, doc_id, true)
                    .map(|synced| json!({ "synced": synced, "studioMode": "material_graph" }))
            } else {
                crate::studio_bridge::import_active_photo_to_material(ws, app, false)
                    .map(|node_id| json!({ "nodeId": node_id, "studioMode": "material_graph" }))
            };
            return Some(res);
        }
        CMD_BRIDGE_IMPORT_TO_MATERIAL => {
            let res = crate::studio_bridge::import_active_photo_to_material(ws, app, false)
                .map(|node_id| json!({ "nodeId": node_id, "studioMode": "material_graph" }));
            return Some(res);
        }
        CMD_BRIDGE_IMPORT_AS_PBR => {
            let res = crate::studio_bridge::import_active_photo_to_material(ws, app, true)
                .map(|node_id| json!({ "nodeId": node_id, "studioMode": "material_graph" }));
            return Some(res);
        }
        _ => {}
    }
    if let Some(entry) = find_material(id) {
        return Some(run_material(app, entry, params));
    }
    if let Some(entry) = find_ui(id) {
        return Some(run_ui(app, entry));
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn run_material(_app: &mut PhotocraftApp, _entry: &PresetEntry, _params: &Value) -> Result<Value, String> {
    Err("AI Workshop CLI generation is unavailable on the web".to_string())
}

#[cfg(target_arch = "wasm32")]
fn run_ui(_app: &mut PhotocraftApp, _entry: &PresetEntry) -> Result<Value, String> {
    Err("AI Workshop CLI generation is unavailable on the web".to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_material(app: &mut PhotocraftApp, entry: &PresetEntry, params: &Value) -> Result<Value, String> {
    let resolution = params
        .get("resolution")
        .and_then(Value::as_u64)
        .filter(|&r| (128..=2048).contains(&r))
        .unwrap_or(512) as u32;
    let out_dir = output_dir(entry.preset)?;
    let preview_path = out_dir.join(format!("{}_3d_preview.png", entry.preset));

    let Some(graph) = craft_matgraph::get_preset(entry.preset, resolution) else {
        let err = format!("Unknown material preset `{}`", entry.preset);
        notify_workshop_error(app, &err);
        return Err(err);
    };
    let (mat, _report) = match craft_matgraph::evaluate_graph(&graph, None) {
        Ok(res) => res,
        Err(e) => {
            let err = e.to_string();
            notify_workshop_error(app, &err);
            return Err(err);
        }
    };
    if let Err(e) = mat.save_to_dir(&out_dir, craft_matgraph::EnginePack::All) {
        let err = e.to_string();
        notify_workshop_error(app, &err);
        return Err(err);
    }
    let opts = craft_pbr_preview::PreviewOptions {
        sphere_size: 440,
        material_name: Some(mat.name.clone()),
        ..Default::default()
    };
    if let Err(e) = craft_pbr_preview::save_pbr_sheet(&mat, &opts, &preview_path) {
        let err = e.to_string();
        notify_workshop_error(app, &err);
        return Err(err);
    }

    let mut opened = Vec::new();
    let base_color = out_dir.join("base_color.png");
    if base_color.is_file() {
        let p = base_color.to_string_lossy().into_owned();
        if app.open_path(&p).is_ok() {
            opened.push(p);
        }
    }
    if preview_path.is_file() {
        let p = preview_path.to_string_lossy().into_owned();
        if app.open_path(&p).is_ok() {
            opened.push(p);
        }
    }

    let out_str = out_dir.to_string_lossy().into_owned();
    notify_material_generated(app, entry.label, &out_str);
    Ok(json!({
        "preset": entry.preset,
        "kind": "material",
        "outDir": out_str,
        "opened": opened,
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn build_ui_preset_style(slug: &str) -> Result<craft_ui_composer::StyleDNA, String> {
    match slug {
        "xianxia_chibi" => Ok(craft_ui_composer::xianxia_chibi()),
        "wuxia_ink" => Ok(craft_ui_composer::wuxia_ink()),
        "vintage_emerald_rpg" => Ok(craft_ui_composer::vintage_emerald_rpg()),
        "chibi_cartoon_pop" => Ok(craft_ui_composer::chibi_cartoon_pop()),
        "dark_fantasy_gold" => Ok(craft_ui_composer::dark_fantasy_gold()),
        "scifi_mecha_neon" => Ok(craft_ui_composer::scifi_mecha_neon()),
        "stylized_glass_rpg" => Ok(craft_ui_composer::stylized_glass_rpg()),
        other => Err(format!("Unknown UI preset `{other}`")),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_ui(app: &mut PhotocraftApp, entry: &PresetEntry) -> Result<Value, String> {
    let out_dir = output_dir(entry.preset)?;
    let style = match build_ui_preset_style(entry.preset) {
        Ok(s) => s,
        Err(err) => {
            notify_workshop_error(app, &err);
            return Err(err);
        }
    };
    let spec = craft_ui_composer::compose_screen(craft_ui_composer::ScreenArchetype::Guild, &style, 0);
    let outcome = match craft_ui_composer::compile_ui(&spec, &style) {
        Ok(o) => o,
        Err(e) => {
            let err = e.to_string();
            notify_workshop_error(app, &err);
            return Err(err);
        }
    };
    let manifest = match craft_ui_composer::export_layered_output(&outcome, &out_dir, entry.preset) {
        Ok(m) => m,
        Err(e) => {
            let err = e.to_string();
            notify_workshop_error(app, &err);
            return Err(err);
        }
    };

    let layer_paths: Vec<String> = manifest
        .layer_pngs
        .iter()
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let composite = manifest
        .composite_png
        .is_file()
        .then(|| manifest.composite_png.to_string_lossy().into_owned());

    let mut opened_layers = 0usize;
    if !layer_paths.is_empty()
        && app
            .session
            .execute("file.scripts.loadFilesIntoStack", json!({"paths": layer_paths, "align": false}))
            .is_ok()
    {
        app.sync_views();
        opened_layers = layer_paths.len();
    } else if let Some(ref comp) = composite {
        let _ = app.open_path(comp);
    }

    let out_str = out_dir.to_string_lossy().into_owned();
    notify_ui_generated(app, entry.label, &out_str);
    Ok(json!({
        "preset": entry.preset,
        "kind": "ui",
        "outDir": out_str,
        "layers": opened_layers,
        "composite": composite,
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn output_dir(preset: &str) -> Result<std::path::PathBuf, String> {
    use std::path::PathBuf;
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .map(|home| home.join("Documents"))
        .filter(|docs| docs.is_dir())
        .map(|docs| docs.join("PhotoCraftExports").join("AIWorkshop"))
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|d| d.join("AIWorkshopExports")))
        })
        .unwrap_or_else(|| std::env::temp_dir().join("AIWorkshopExports"));
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dir = base.join(format!("{preset}_{ts}"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{MATERIAL_PRESETS, UI_PRESETS, build_ui_preset_style};

    #[test]
    fn all_workshop_presets_resolve_in_process_without_subprocess() {
        assert_eq!(UI_PRESETS.len(), 7);
        for entry in UI_PRESETS {
            let style = build_ui_preset_style(entry.preset);
            assert!(style.is_ok(), "UI preset `{}` must resolve in-process", entry.preset);
        }
        for entry in MATERIAL_PRESETS {
            let graph = craft_matgraph::get_preset(entry.preset, 64);
            assert!(
                graph.is_some(),
                "Material preset `{}` must resolve in-process",
                entry.preset
            );
        }
    }
}
