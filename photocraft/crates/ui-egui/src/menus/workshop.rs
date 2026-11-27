//! AI Workshop (`AI工坊`): top-level menu and top options bar entry points for
//! four-way seamless texture workflows, procedural Substance-class PBR materials,
//! and layered StyleDNA Game UI generation powered by `craft-studio`.

use craft::menu::{ItemKind, Row};
use craft::theme::variant::Tone;
use serde_json::{Value, json};

use crate::PhotocraftApp;

/// One built-in preset exposed in the AI Workshop menu and top Options Bar dropdowns.
#[derive(Clone, Copy, Debug)]
pub struct PresetEntry {
    /// Registered shell command id (`workshop.material.*` or `workshop.ui.*`).
    pub command_id: &'static str,
    /// Preset slug passed to `craft-studio`.
    pub preset: &'static str,
    /// English label (translated via `craft-i18n`).
    pub label: &'static str,
}

/// Top-level menu name in `TOP_MENUS`.
pub const MENU_TITLE: &str = "AI Workshop";
/// Submenu titles under `AI Workshop`.
pub const SUBMENU_SEAMLESS: &str = "Four-Way Seamless Textures";
pub const SUBMENU_MATERIAL: &str = "Procedural PBR Material (Substance)";
pub const SUBMENU_UI: &str = "Game UI Generator (StyleDNA)";

/// Built-in procedural PBR material presets (`craft-studio material eval`).
pub const MATERIAL_PRESETS: &[PresetEntry] = &[
    PresetEntry {
        command_id: "workshop.material.stylized_painted_tiles",
        preset: "stylized_painted_tiles",
        label: "Generate: Stylized Painted Tiles (stylized_painted_tiles)",
    },
    PresetEntry {
        command_id: "workshop.material.weathered_mossy_bricks",
        preset: "weathered_mossy_bricks",
        label: "Generate: Weathered Mossy Bricks (weathered_mossy_bricks)",
    },
    PresetEntry {
        command_id: "workshop.material.scifi_brushed_metal_panel",
        preset: "scifi_brushed_metal_panel",
        label: "Generate: Sci-Fi Brushed Metal Panel (scifi_brushed_metal_panel)",
    },
    PresetEntry {
        command_id: "workshop.material.stylized_cobblestone",
        preset: "stylized_cobblestone",
        label: "Generate: Stylized Cobblestone (stylized_cobblestone)",
    },
    PresetEntry {
        command_id: "workshop.material.aged_wood_planks",
        preset: "aged_wood_planks",
        label: "Generate: Aged Wood Planks (aged_wood_planks)",
    },
];

/// Built-in commercial Game UI StyleDNA presets (in-process `craft-ui-composer`).
pub const UI_PRESETS: &[PresetEntry] = &[
    PresetEntry {
        command_id: "workshop.ui.xianxia_chibi",
        preset: "xianxia_chibi",
        label: "Generate: Xianxia Chibi UI (xianxia_chibi)",
    },
    PresetEntry {
        command_id: "workshop.ui.wuxia_ink",
        preset: "wuxia_ink",
        label: "Generate: Wuxia Ink UI (wuxia_ink)",
    },
    PresetEntry {
        command_id: "workshop.ui.vintage_emerald_rpg",
        preset: "vintage_emerald_rpg",
        label: "Generate: Vintage Emerald RPG UI (vintage_emerald_rpg)",
    },
    PresetEntry {
        command_id: "workshop.ui.chibi_cartoon_pop",
        preset: "chibi_cartoon_pop",
        label: "Generate: Chibi Cartoon Pop UI (chibi_cartoon_pop)",
    },
    PresetEntry {
        command_id: "workshop.ui.dark_fantasy_gold",
        preset: "dark_fantasy_gold",
        label: "Generate: Dark Fantasy Gold UI (dark_fantasy_gold)",
    },
    PresetEntry {
        command_id: "workshop.ui.scifi_mecha_neon",
        preset: "scifi_mecha_neon",
        label: "Generate: Sci-Fi Mecha Neon UI (scifi_mecha_neon)",
    },
    PresetEntry {
        command_id: "workshop.ui.stylized_glass_rpg",
        preset: "stylized_glass_rpg",
        label: "Generate: Stylized Glass RPG UI (stylized_glass_rpg)",
    },
];

/// Registered workspace-switching command ids for the three independent studio panels.
pub const CMD_MODE_PHOTO: &str = "workspace.mode.photo";
pub const CMD_MODE_MATERIAL: &str = "workspace.mode.material";
pub const CMD_MODE_UI: &str = "workspace.mode.ui";

/// Registered bidirectional PS <-> SD live asset bridge command ids.
pub const CMD_BRIDGE_SYNC_TO_MATERIAL: &str = "workshop.bridge.syncToMaterial";
pub const CMD_BRIDGE_IMPORT_TO_MATERIAL: &str = "workshop.bridge.importToMaterial";
pub const CMD_BRIDGE_IMPORT_AS_PBR: &str = "workshop.bridge.importAsPbrMaterial";

/// Whether `id` is an AI Workshop preset generation, studio-mode, or live bridge command.
pub fn handles(id: &str) -> bool {
    matches!(
        id,
        CMD_MODE_PHOTO
            | CMD_MODE_MATERIAL
            | CMD_MODE_UI
            | CMD_BRIDGE_SYNC_TO_MATERIAL
            | CMD_BRIDGE_IMPORT_TO_MATERIAL
            | CMD_BRIDGE_IMPORT_AS_PBR
    ) || find_material(id).is_some()
        || find_ui(id).is_some()
}

/// Enablement for AI Workshop commands (`None` for non-workshop commands).
pub fn is_enabled(app: &PhotocraftApp, id: &str) -> Option<bool> {
    if matches!(id, CMD_MODE_PHOTO | CMD_MODE_MATERIAL | CMD_MODE_UI) {
        return Some(true);
    }
    if matches!(
        id,
        CMD_BRIDGE_SYNC_TO_MATERIAL | CMD_BRIDGE_IMPORT_TO_MATERIAL | CMD_BRIDGE_IMPORT_AS_PBR
    ) {
        return Some(app.session.active().is_some());
    }
    if !handles(id) {
        return None;
    }
    Some(!cfg!(target_arch = "wasm32"))
}

fn find_material(id: &str) -> Option<&'static PresetEntry> {
    MATERIAL_PRESETS.iter().find(|entry| entry.command_id == id)
}

fn find_ui(id: &str) -> Option<&'static PresetEntry> {
    UI_PRESETS.iter().find(|entry| entry.command_id == id)
}

/// Inserts the Four-Way Seamless section at the start of the `AI Workshop` menu,
/// ahead of the Procedural PBR Material and Game UI Generator sections.
pub fn rows(app: &PhotocraftApp, rows: &mut Vec<Row>) {
    let path = [MENU_TITLE, SUBMENU_SEAMLESS];
    let seam_rows = [
        Row::new(&path, "view.seamHeatmap", "Seam Heatmap & Four-Way Tiling")
            .enabled(crate::menus::is_enabled(app, "view.seamHeatmap"))
            .kind(ItemKind::Check(app.ui.view.seam_heatmap)),
        Row::new(&path, "view.patternPreview", "Pattern Preview (Infinite Tiling)")
            .enabled(crate::menus::is_enabled(app, "view.patternPreview"))
            .kind(ItemKind::Check(app.ui.view.pattern_preview)),
        Row::separator(&path),
        Row::new(&path, "tile.makeSeamless", "One-Click Make Seamless")
            .enabled(crate::menus::is_enabled(app, "tile.makeSeamless")),
        Row::new(&path, "tile.offsetHalf", "Offset 50% (Wrap)")
            .enabled(crate::menus::is_enabled(app, "tile.offsetHalf")),
        Row::new(&path, "tile.analyze", "Analyze Four-Way Seams")
            .enabled(crate::menus::is_enabled(app, "tile.analyze")),
    ];
    let at = rows.iter().position(|r| r.path.first().map(String::as_str) == Some(MENU_TITLE)).unwrap_or(rows.len());
    rows.splice(at..at, seam_rows);
}

/// Runs an AI Workshop command (`workspace.mode.*`, `workshop.material.*`, or `workshop.ui.*`).
pub fn invoke(app: &mut PhotocraftApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    match id {
        CMD_MODE_PHOTO => {
            app.studio_mode = crate::StudioMode::Photo;
            return Some(Ok(json!({ "studioMode": "photo" })));
        }
        CMD_MODE_MATERIAL => {
            app.studio_mode = crate::StudioMode::MaterialGraph;
            if let Some(preset) = params.get("preset").and_then(Value::as_str) {
                app.material_studio.load_preset(preset);
            }
            crate::studio_bridge::auto_sync_dirty_links(app);
            return Some(Ok(json!({ "studioMode": "material_graph" })));
        }
        CMD_MODE_UI => {
            app.studio_mode = crate::StudioMode::UiStudio;
            if let Some(preset) = params.get("preset").and_then(Value::as_str) {
                app.ui_studio.load_preset(preset);
            }
            return Some(Ok(json!({ "studioMode": "ui_studio" })));
        }
        CMD_BRIDGE_SYNC_TO_MATERIAL => {
            let Some(doc_id) = app.session.active().map(|st| st.doc.id) else {
                return Some(Err("no active document".to_string()));
            };
            let res = if app.studio_bridge.has_link_for_doc(doc_id) {
                crate::studio_bridge::sync_doc_to_material(app, doc_id, true)
                    .map(|synced| json!({ "synced": synced, "studioMode": "material_graph" }))
            } else {
                crate::studio_bridge::import_active_photo_to_material(app, false)
                    .map(|node_id| json!({ "nodeId": node_id, "studioMode": "material_graph" }))
            };
            return Some(res);
        }
        CMD_BRIDGE_IMPORT_TO_MATERIAL => {
            let res = crate::studio_bridge::import_active_photo_to_material(app, false)
                .map(|node_id| json!({ "nodeId": node_id, "studioMode": "material_graph" }));
            return Some(res);
        }
        CMD_BRIDGE_IMPORT_AS_PBR => {
            let res = crate::studio_bridge::import_active_photo_to_material(app, true)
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

/// Surfaces a localized status bar line and toast notice after interactive `tile.analyze` or `tile.makeSeamless`.
pub fn notice_seamless_result(app: &mut PhotocraftApp, id: &str, result: &Value) {
    match id {
        "tile.analyze" => {
            let verdict = localized_verdict(result.get("verdict").and_then(Value::as_str).unwrap_or("unknown"));
            let score = result.get("overall_seam_score").and_then(Value::as_f64).unwrap_or(0.0);
            let h = result.pointer("/horizontal/edge_delta_e_mean").and_then(Value::as_f64).unwrap_or(0.0);
            let v = result.pointer("/vertical/edge_delta_e_mean").and_then(Value::as_f64).unwrap_or(0.0);
            let title = crate::i18n::fmt(
                tl!("Seamless analysis: {verdict} ({score})"),
                &[("verdict", verdict), ("score", &format!("{score:.2}"))],
            );
            let detail = crate::i18n::fmt(
                tl!("Horizontal: {h} ΔE · Vertical: {v} ΔE"),
                &[("h", &format!("{h:.1}")), ("v", &format!("{v:.1}"))],
            );
            app.ui.status = format!("{title} | {detail}");
            app.ui.status_error = false;
            crate::notices::post(app, title, vec![detail], Tone::Neutral, None);
        }
        "tile.makeSeamless" => {
            let before = result.pointer("/before/overall_seam_score").and_then(Value::as_f64).unwrap_or(0.0);
            let after = result.pointer("/after/overall_seam_score").and_then(Value::as_f64).unwrap_or(0.0);
            let verdict = localized_verdict(result.pointer("/after/verdict").and_then(Value::as_str).unwrap_or("seamless"));
            let title = crate::i18n::fmt(
                tl!("Seamless repair complete: {verdict} ({before} → {after})"),
                &[("verdict", verdict), ("before", &format!("{before:.2}")), ("after", &format!("{after:.2}"))],
            );
            app.ui.status = title.clone();
            app.ui.status_error = false;
            crate::notices::post(app, title, Vec::new(), Tone::Neutral, None);
        }
        _ => {}
    }
}

/// Translates a `craft-seamless` verdict slug for display.
pub fn localized_verdict(verdict: &str) -> &str {
    match verdict {
        "seamless" => tl!("Seamless"),
        "minor_seam" => tl!("Minor"),
        "visible_seam" => tl!("Visible"),
        "severe_seam" => tl!("Severe"),
        other => other,
    }
}

#[cfg(target_arch = "wasm32")]
fn run_material(_app: &mut PhotocraftApp, _entry: &PresetEntry, _params: &Value) -> Result<Value, String> {
    Err(tl!("AI Workshop CLI generation is unavailable on the web").to_string())
}

#[cfg(target_arch = "wasm32")]
fn run_ui(_app: &mut PhotocraftApp, _entry: &PresetEntry) -> Result<Value, String> {
    Err(tl!("AI Workshop CLI generation is unavailable on the web").to_string())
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
        report_error(app, &err);
        return Err(err);
    };
    let (mat, _report) = match craft_matgraph::evaluate_graph(&graph, None) {
        Ok(res) => res,
        Err(e) => {
            let err = e.to_string();
            report_error(app, &err);
            return Err(err);
        }
    };
    if let Err(e) = mat.save_to_dir(&out_dir, craft_matgraph::EnginePack::All) {
        let err = e.to_string();
        report_error(app, &err);
        return Err(err);
    }
    let opts = craft_pbr_preview::PreviewOptions {
        sphere_size: 440,
        material_name: Some(mat.name.clone()),
        ..Default::default()
    };
    if let Err(e) = craft_pbr_preview::save_pbr_sheet(&mat, &opts, &preview_path) {
        let err = e.to_string();
        report_error(app, &err);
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
    let name = crate::i18n::t(entry.label);
    let title = crate::i18n::fmt(tl!("Generated PBR material: {name}"), &[("name", name)]);
    let line_maps = tl!("Full PBR maps + 3D GGX contact sheet opened in PhotoCraft").to_string();
    let line_dir = crate::i18n::fmt(tl!("Output folder: {dir}"), &[("dir", &out_str)]);
    app.ui.status = format!("{title} — {out_str}");
    app.ui.status_error = false;
    crate::notices::post(app, title, vec![line_maps, line_dir], Tone::Neutral, None);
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
            report_error(app, &err);
            return Err(err);
        }
    };
    let spec = craft_ui_composer::compose_screen(craft_ui_composer::ScreenArchetype::Guild, &style, 0);
    let outcome = match craft_ui_composer::compile_ui(&spec, &style) {
        Ok(o) => o,
        Err(e) => {
            let err = e.to_string();
            report_error(app, &err);
            return Err(err);
        }
    };
    let manifest = match craft_ui_composer::export_layered_output(&outcome, &out_dir, entry.preset) {
        Ok(m) => m,
        Err(e) => {
            let err = e.to_string();
            report_error(app, &err);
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
    let name = crate::i18n::t(entry.label);
    let title = crate::i18n::fmt(tl!("Generated Game UI: {name}"), &[("name", name)]);
    let line_layers = tl!("7 RGBA layers + 9-Slice metadata loaded into PhotoCraft").to_string();
    let line_dir = crate::i18n::fmt(tl!("Output folder: {dir}"), &[("dir", &out_str)]);
    app.ui.status = format!("{title} — {out_str}");
    app.ui.status_error = false;
    crate::notices::post(app, title, vec![line_layers, line_dir], Tone::Neutral, None);
    Ok(json!({
        "preset": entry.preset,
        "kind": "ui",
        "outDir": out_str,
        "layers": opened_layers,
        "composite": composite,
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn report_error(app: &mut PhotocraftApp, err: &str) {
    let title = crate::i18n::fmt(tl!("AI Workshop generation failed: {error}"), &[("error", err)]);
    app.ui.status = title.clone();
    app.ui.status_error = true;
    crate::notices::post(app, title, Vec::new(), Tone::Bad, None);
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
