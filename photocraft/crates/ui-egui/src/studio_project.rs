//! Zero-recompile portable project loader, runtime Case Library (`cases/`) scanner, and
//! JSON auto-router for PhotoCraft's Material Node Studio and Game UI Studio.
//!
//! New AI-generated UI kits, `StyleDNA v2` themes, `UISpec`/`UIBrief` screens, and Substance
//! `MaterialGraph` DAGs are pure data on disk (or injected live over MCP): PhotoCraft discovers
//! and opens them dynamically at runtime with zero Rust registration or recompilation.

use std::path::{Path, PathBuf};

use craft::theme::variant::Tone;
use craft_matgraph::{MaterialGraph, NodeOp};
use craft_ui_composer::{SpriteStampSpec, StyleDNA, UIBrief, UISpec, compose_candidates};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{PhotocraftApp, StudioMode};

/// Category of an archived Case Library entry on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseCategory {
    GameUi,
    PbrMaterial,
}

impl CaseCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GameUi => "game_ui",
            Self::PbrMaterial => "pbr_material",
        }
    }
}

/// One selectable screen inside a multi-screen Game UI case (e.g. `01_confirm_dialog`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseScreenEntry {
    pub id: String,
    pub title: String,
    pub spec_path: PathBuf,
}

/// One dynamically discovered case inside the runtime Case Library (`cases/`).
#[derive(Clone, Debug)]
pub struct CaseEntry {
    pub id: String,
    pub title: String,
    pub category: CaseCategory,
    pub dir: PathBuf,
    pub meta_path: Option<PathBuf>,
    pub style_path: Option<PathBuf>,
    pub brief_path: Option<PathBuf>,
    pub graph_path: Option<PathBuf>,
    pub screens: Vec<CaseScreenEntry>,
}

impl CaseEntry {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "category": self.category.as_str(),
            "dir": path_display_slash(&self.dir),
            "metaPath": self.meta_path.as_deref().map(path_display_slash),
            "stylePath": self.style_path.as_deref().map(path_display_slash),
            "briefPath": self.brief_path.as_deref().map(path_display_slash),
            "graphPath": self.graph_path.as_deref().map(path_display_slash),
            "screens": self.screens.iter().map(|s| json!({
                "id": s.id,
                "title": s.title,
                "specPath": path_display_slash(&s.spec_path),
            })).collect::<Vec<_>>(),
        })
    }
}

/// Single-file portable Game UI project bundle (`.pcui.json`) combining `StyleDNA` + `UISpec` / `UIBrief`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortableUiProject {
    #[serde(default = "default_ui_project_format")]
    pub format: String,
    #[serde(default = "default_ui_project_version")]
    pub version: u32,
    #[serde(default)]
    pub name: Option<String>,
    pub style: StyleDNA,
    #[serde(default)]
    pub spec: Option<UISpec>,
    #[serde(default)]
    pub brief: Option<UIBrief>,
    #[serde(default)]
    pub variant: Option<usize>,
}

fn default_ui_project_format() -> String {
    "photocraft_ui_project".to_owned()
}

const fn default_ui_project_version() -> u32 {
    1
}

/// Structured result reported back to UI toasts and live MCP callers after opening a studio project.
#[derive(Clone, Debug)]
pub struct StudioLoadOutcome {
    pub kind: &'static str,
    pub studio_mode: &'static str,
    pub label: String,
    pub path: Option<String>,
    pub details: Value,
}

impl StudioLoadOutcome {
    pub fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "studioMode": self.studio_mode,
            "label": self.label,
            "path": self.path,
            "details": self.details,
        })
    }
}

/// Format a path with forward slashes for consistent cross-platform JSON/MCP replies.
pub fn path_display_slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// True when `path` looks like a JSON studio project / graph / style / spec / case metadata file.
pub fn is_studio_json_path(path: &str) -> bool {
    let lower = path.trim().to_ascii_lowercase();
    lower.ends_with(".json") || lower.ends_with(".pcui") || lower.ends_with(".pcmat")
}

/// Locate the workspace `cases/` Case Library folder at runtime without hardcoding paths.
///
/// Search order:
/// 1. `PHOTOCRAFT_CASES_DIR` environment variable (if set and existing),
/// 2. Up to 5 ancestor directories of `std::env::current_dir()`,
/// 3. Up to 5 ancestor directories of `std::env::current_exe()`.
#[cfg(not(target_arch = "wasm32"))]
pub fn discover_cases_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("PHOTOCRAFT_CASES_DIR") {
        let p = PathBuf::from(env_dir.trim());
        if p.is_dir() {
            return Some(p);
        }
    }

    let mut seeds: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        seeds.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        seeds.push(parent.to_path_buf());
    }

    // First pass: prefer a `cases/` folder containing `index.json` or at least one `*/case_meta.json`.
    let mut fallback: Option<PathBuf> = None;
    for seed in &seeds {
        let mut cur: Option<&Path> = Some(seed.as_path());
        for _ in 0..=6 {
            let Some(dir) = cur else { break };
            let cand = dir.join("cases");
            if cand.is_dir() {
                if cand.join("index.json").is_file() || has_any_case_meta(&cand) {
                    return Some(cand);
                }
                if fallback.is_none() {
                    fallback = Some(cand);
                }
            }
            cur = dir.parent();
        }
    }
    fallback
}

#[cfg(target_arch = "wasm32")]
pub fn discover_cases_dir() -> Option<PathBuf> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn has_any_case_meta(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| e.path().is_dir() && e.path().join("case_meta.json").is_file())
}

/// Dynamically scan the Case Library directory (`cases/`) on disk. Zero hardcoded case lists.
#[cfg(not(target_arch = "wasm32"))]
pub fn scan_case_library(root_override: Option<&Path>) -> (Option<PathBuf>, Vec<CaseEntry>) {
    let root = match root_override {
        Some(p) if p.is_dir() => Some(p.to_path_buf()),
        _ => discover_cases_dir(),
    };
    let Some(root_dir) = root else {
        return (None, Vec::new());
    };

    let mut subdirs: Vec<PathBuf> = Vec::new();
    let mut loose_jsons: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&root_dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if path.is_dir() {
                subdirs.push(path);
            } else if path.is_file() {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if name != "index.json" && is_studio_json_path(&name) {
                    loose_jsons.push(path);
                }
            }
        }
    }
    subdirs.sort();
    loose_jsons.sort();

    let mut cases: Vec<CaseEntry> = Vec::new();
    for dir in subdirs {
        if let Some(case) = inspect_case_folder(&dir) {
            cases.push(case);
        }
    }
    for json_path in loose_jsons {
        if let Some(case) = inspect_loose_json_case(&json_path) {
            cases.push(case);
        }
    }
    (Some(root_dir), cases)
}

#[cfg(target_arch = "wasm32")]
pub fn scan_case_library(_root_override: Option<&Path>) -> (Option<PathBuf>, Vec<CaseEntry>) {
    (None, Vec::new())
}

#[cfg(not(target_arch = "wasm32"))]
fn inspect_case_folder(dir: &Path) -> Option<CaseEntry> {
    let folder_id = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if folder_id.is_empty() || folder_id.starts_with('.') {
        return None;
    }

    let meta_path = dir.join("case_meta.json");
    if meta_path.is_file()
        && let Ok(raw) = std::fs::read_to_string(&meta_path)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
        && let Some(entry) = parse_case_meta_value(dir, Some(meta_path.clone()), &val)
    {
        return Some(entry);
    }

    // Heuristic discovery for custom folders dropped into `cases/` without a `case_meta.json`.
    let mut style_path: Option<PathBuf> = None;
    let mut brief_path: Option<PathBuf> = None;
    let mut graph_path: Option<PathBuf> = None;
    let mut screens: Vec<CaseScreenEntry> = Vec::new();

    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files {
            if !p.is_file() {
                continue;
            }
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if !is_studio_json_path(&name) || name == "case_meta.json" {
                continue;
            }
            if let Ok(raw) = std::fs::read_to_string(&p)
                && let Ok(v) = serde_json::from_str::<Value>(&raw)
            {
                if looks_like_material_graph(&v) && graph_path.is_none() {
                    graph_path = Some(p);
                } else if looks_like_style_dna(&v) && style_path.is_none() {
                    style_path = Some(p);
                } else if looks_like_ui_brief(&v) && brief_path.is_none() {
                    brief_path = Some(p);
                } else if looks_like_ui_spec(&v) {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "screen".to_owned());
                    screens.push(CaseScreenEntry {
                        id: stem.clone(),
                        title: stem,
                        spec_path: p,
                    });
                }
            }
        }
    }

    if let Some(gp) = graph_path {
        return Some(CaseEntry {
            id: folder_id.clone(),
            title: folder_id,
            category: CaseCategory::PbrMaterial,
            dir: dir.to_path_buf(),
            meta_path: None,
            style_path: None,
            brief_path: None,
            graph_path: Some(gp),
            screens: Vec::new(),
        });
    }
    if style_path.is_some() || brief_path.is_some() || !screens.is_empty() {
        return Some(CaseEntry {
            id: folder_id.clone(),
            title: folder_id,
            category: CaseCategory::GameUi,
            dir: dir.to_path_buf(),
            meta_path: None,
            style_path,
            brief_path,
            graph_path: None,
            screens,
        });
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn inspect_loose_json_case(path: &Path) -> Option<CaseEntry> {
    let raw = std::fs::read_to_string(path).ok()?;
    let val = serde_json::from_str::<Value>(&raw).ok()?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".to_owned());
    let dir = path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();

    if looks_like_material_graph(&val) {
        let title = val
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&stem)
            .to_owned();
        return Some(CaseEntry {
            id: stem,
            title,
            category: CaseCategory::PbrMaterial,
            dir,
            meta_path: None,
            style_path: None,
            brief_path: None,
            graph_path: Some(path.to_path_buf()),
            screens: Vec::new(),
        });
    }
    if looks_like_portable_ui_project(&val) || looks_like_style_dna(&val) || looks_like_ui_spec(&val) {
        let title = val
            .get("name")
            .and_then(Value::as_str)
            .or_else(|| val.pointer("/style/name").and_then(Value::as_str))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&stem)
            .to_owned();
        let is_spec = looks_like_ui_spec(&val);
        return Some(CaseEntry {
            id: stem.clone(),
            title: title.clone(),
            category: CaseCategory::GameUi,
            dir,
            meta_path: None,
            style_path: if is_spec { None } else { Some(path.to_path_buf()) },
            brief_path: None,
            graph_path: None,
            screens: if is_spec {
                vec![CaseScreenEntry {
                    id: stem,
                    title,
                    spec_path: path.to_path_buf(),
                }]
            } else {
                Vec::new()
            },
        });
    }
    None
}

fn parse_case_meta_value(dir: &Path, meta_path: Option<PathBuf>, val: &Value) -> Option<CaseEntry> {
    let folder_id = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let id = val
        .get("case_id")
        .or_else(|| val.get("id"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or(folder_id);
    let title = val
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| id.clone());

    let graph_rel = val
        .pointer("/deliverables/material_graph")
        .or_else(|| val.get("material_graph"))
        .or_else(|| val.get("graph"))
        .and_then(Value::as_str);
    let graph_path = graph_rel
        .map(|r| resolve_rel_path(dir, r))
        .filter(|p| p.is_file());

    let style_rel = val
        .pointer("/style_dna/file")
        .or_else(|| val.pointer("/deliverables/style_dna"))
        .or_else(|| val.get("style_dna_file"))
        .and_then(Value::as_str);
    let style_path = style_rel
        .map(|r| resolve_rel_path(dir, r))
        .filter(|p| p.is_file());

    let brief_rel = val
        .pointer("/stage1_design_director/brief_file")
        .or_else(|| val.get("brief_file"))
        .and_then(Value::as_str);
    let brief_path = brief_rel
        .map(|r| resolve_rel_path(dir, r))
        .filter(|p| p.is_file());

    let mut screens: Vec<CaseScreenEntry> = Vec::new();
    if let Some(arr) = val.get("screens").and_then(Value::as_array) {
        for item in arr {
            let Some(spec_rel) = item.get("spec").and_then(Value::as_str) else {
                continue;
            };
            let spec_path = resolve_rel_path(dir, spec_rel);
            if !spec_path.is_file() {
                continue;
            }
            let sid = item
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    spec_path
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "screen".to_owned())
                });
            let stitle = item
                .get("title_zh")
                .or_else(|| item.get("title"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| sid.clone());
            screens.push(CaseScreenEntry {
                id: sid,
                title: stitle,
                spec_path,
            });
        }
    }

    let cat_str = val
        .get("category")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let category = if graph_path.is_some()
        || cat_str.contains("material")
        || cat_str.contains("pbr")
    {
        CaseCategory::PbrMaterial
    } else if style_path.is_some()
        || !screens.is_empty()
        || brief_path.is_some()
        || cat_str.contains("ui")
    {
        CaseCategory::GameUi
    } else {
        return None;
    };

    Some(CaseEntry {
        id,
        title,
        category,
        dir: dir.to_path_buf(),
        meta_path,
        style_path,
        brief_path,
        graph_path,
        screens,
    })
}

fn resolve_rel_path(base_dir: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else {
        base_dir.join(p)
    }
}

/// Resolve any relative or moved `AssetKit` PNG stamp paths against `base_dir` so portable
/// UI kits work regardless of current working directory or machine folder location.
pub fn resolve_style_asset_kit_paths(style: &mut StyleDNA, base_dir: &Path) {
    let fix = |opt: &mut Option<SpriteStampSpec>| {
        if let Some(stamp) = opt.as_mut() {
            resolve_stamp_path(stamp, base_dir);
        }
    };
    fix(&mut style.asset_kit.hero_crown);
    fix(&mut style.asset_kit.corner_tl);
    fix(&mut style.asset_kit.corner_tr);
    fix(&mut style.asset_kit.corner_bl);
    fix(&mut style.asset_kit.corner_br);
    fix(&mut style.asset_kit.close_badge);
    fix(&mut style.asset_kit.footer_crest);
    for stamp in style.asset_kit.icon_stamps.values_mut() {
        resolve_stamp_path(stamp, base_dir);
    }
}

fn resolve_stamp_path(stamp: &mut SpriteStampSpec, base_dir: &Path) {
    let Some(raw) = stamp.path.as_deref() else {
        return;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let p = Path::new(trimmed);
    if p.is_absolute() && p.is_file() {
        return;
    }
    let direct = base_dir.join(p);
    if direct.is_file() {
        stamp.path = Some(direct.to_string_lossy().into_owned());
        return;
    }
    if let Some(file_name) = p.file_name() {
        let in_kit = base_dir.join("asset_kit").join(file_name);
        if in_kit.is_file() {
            stamp.path = Some(in_kit.to_string_lossy().into_owned());
            return;
        }
        if let Some(parent) = base_dir.parent() {
            let parent_kit = parent.join("asset_kit").join(file_name);
            if parent_kit.is_file() {
                stamp.path = Some(parent_kit.to_string_lossy().into_owned());
            }
        }
    }
}

/// Resolve any relative `NodeOp::BitmapInput` paths against `base_dir`.
pub fn resolve_graph_bitmap_paths(graph: &mut MaterialGraph, base_dir: &Path) {
    for node in &mut graph.nodes {
        if let NodeOp::BitmapInput { path } = &mut node.op {
            let trimmed = path.trim();
            if trimmed.is_empty() {
                continue;
            }
            let p = Path::new(trimmed);
            if p.is_absolute() && p.is_file() {
                continue;
            }
            let cand = base_dir.join(p);
            if cand.is_file() {
                *path = cand.to_string_lossy().into_owned();
            }
        }
    }
}

fn looks_like_case_meta(v: &Value) -> bool {
    (v.get("case_id").is_some() || v.get("deliverables").is_some())
        && (v.get("style_dna").is_some()
            || v.get("screens").is_some()
            || v.pointer("/deliverables/material_graph").is_some())
}

fn looks_like_portable_ui_project(v: &Value) -> bool {
    v.get("format").and_then(Value::as_str) == Some("photocraft_ui_project")
        || (v.get("style").is_some_and(looks_like_style_dna)
            && (v.get("spec").is_some() || v.get("brief").is_some()))
}

fn looks_like_material_graph(v: &Value) -> bool {
    v.get("nodes").is_some_and(Value::is_array) && v.get("outputs").is_some_and(Value::is_object)
}

fn looks_like_style_dna(v: &Value) -> bool {
    v.get("palette").is_some_and(Value::is_object)
        && v.get("geometry").is_some_and(Value::is_object)
        && v.get("lighting").is_some_and(Value::is_object)
}

fn looks_like_ui_spec(v: &Value) -> bool {
    v.get("canvas_width").is_some()
        && v.get("canvas_height").is_some()
        && v.get("root").is_some_and(Value::is_object)
}

fn looks_like_ui_brief(v: &Value) -> bool {
    v.get("archetype").is_some()
        && v.get("title").is_some_and(Value::is_string)
        && v.get("root").is_none()
        && v.get("palette").is_none()
}

/// Find a companion `*_style.json` in the same or ancestor folder (up to 2 levels, e.g. `screens/03_event_notice/spec.json` -> `../../tropical_island_chibi_style.json`).
#[cfg(not(target_arch = "wasm32"))]
fn find_companion_style_path(spec_dir: &Path) -> Option<PathBuf> {
    let mut cur: Option<&Path> = Some(spec_dir);
    for _ in 0..=2 {
        let Some(dir) = cur else { break };
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut candidates: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.file_name()
                            .map(|n| n.to_string_lossy().to_ascii_lowercase())
                            .is_some_and(|n| n.contains("style") && n.ends_with(".json"))
                })
                .collect();
            candidates.sort();
            for cand in candidates {
                if let Ok(raw) = std::fs::read_to_string(&cand)
                    && let Ok(v) = serde_json::from_str::<Value>(&raw)
                    && looks_like_style_dna(&v)
                {
                    return Some(cand);
                }
            }
        }
        cur = dir.parent();
    }
    None
}

/// Open a discovered `CaseEntry` directly into the live Material Studio or Game UI Studio.
pub fn open_case(
    app: &mut PhotocraftApp,
    ctx: Option<&egui::Context>,
    case: &CaseEntry,
    screen_id: Option<&str>,
) -> Result<StudioLoadOutcome, String> {
    match case.category {
        CaseCategory::PbrMaterial => {
            let Some(graph_path) = case.graph_path.as_deref() else {
                return Err(format!("案例 `{}` 未找到材质图 JSON", case.id));
            };
            let outcome = open_studio_json_path(app, ctx, graph_path, None)?;
            Ok(StudioLoadOutcome {
                kind: "material_case",
                label: case.title.clone(),
                ..outcome
            })
        }
        CaseCategory::GameUi => {
            let mut loaded_style_name: Option<String> = None;
            if let Some(sp) = case.style_path.as_deref() {
                let raw = std::fs::read_to_string(sp)
                    .map_err(|e| format!("读取风格 JSON 失败 ({}): {e}", sp.display()))?;
                let val: Value = serde_json::from_str(&raw)
                    .map_err(|e| format!("解析风格 JSON 失败 ({}): {e}", sp.display()))?;
                if looks_like_portable_ui_project(&val) {
                    return open_studio_json_path(app, ctx, sp, screen_id);
                }
                let mut style: StyleDNA = serde_json::from_value(val)
                    .map_err(|e| format!("风格 StyleDNA 格式无效: {e}"))?;
                style.validate().map_err(|e| format!("风格校验失败: {e}"))?;
                if let Some(parent) = sp.parent() {
                    resolve_style_asset_kit_paths(&mut style, parent);
                }
                loaded_style_name = Some(style.name.clone());
                app.ui_studio.load_custom_style(style, Some(case.title.clone()));
            }

            let chosen_screen = if let Some(req_id) = screen_id.filter(|s| !s.trim().is_empty()) {
                case.screens
                    .iter()
                    .find(|s| s.id.eq_ignore_ascii_case(req_id) || s.title == req_id)
                    .or_else(|| case.screens.iter().find(|s| s.id.contains(req_id)))
            } else {
                // Prefer the richest primary screen (usually the last/largest entry like `03_event_notice`).
                case.screens.last()
            };

            let mut active_screen_label = String::new();
            if let Some(scr) = chosen_screen {
                let raw = std::fs::read_to_string(&scr.spec_path)
                    .map_err(|e| format!("读取界面 UISpec 失败 ({}): {e}", scr.spec_path.display()))?;
                let spec: UISpec = serde_json::from_str(&raw)
                    .map_err(|e| format!("解析界面 UISpec 失败 ({}): {e}", scr.spec_path.display()))?;
                active_screen_label = format!("{} · {}", case.title, scr.title);
                app.ui_studio.load_custom_spec(spec, Some(active_screen_label.clone()));
            } else if let Some(bp) = case.brief_path.as_deref() {
                let raw = std::fs::read_to_string(bp)
                    .map_err(|e| format!("读取语义 Brief 失败 ({}): {e}", bp.display()))?;
                let brief: UIBrief = serde_json::from_str(&raw)
                    .map_err(|e| format!("解析语义 Brief 失败 ({}): {e}", bp.display()))?;
                active_screen_label = format!("{} · {}", case.title, brief.title);
                app.ui_studio.load_custom_brief(brief, 0, Some(active_screen_label.clone()));
            }

            app.studio_mode = StudioMode::UiStudio;
            if let Some(c) = ctx {
                app.ui_studio.sync_bake_now(c);
                c.request_repaint();
            }

            let label = if active_screen_label.is_empty() {
                case.title.clone()
            } else {
                active_screen_label
            };
            post_load_toast(app, "已载入案例库 UI 工程", &label, Tone::Neutral);
            Ok(StudioLoadOutcome {
                kind: "ui_case",
                studio_mode: "ui",
                label,
                path: Some(path_display_slash(&case.dir)),
                details: json!({
                    "caseId": case.id,
                    "style": loaded_style_name,
                    "screen": chosen_screen.map(|s| s.id.as_str()),
                    "availableScreens": case.screens.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
                    "canvas": [app.ui_studio.spec().canvas_width, app.ui_studio.spec().canvas_height],
                    "assetKitStamps": app.ui_studio.style().asset_kit.configured_stamp_count(),
                    "lintScore": app.ui_studio.lint().map(|l| l.overall_score),
                }),
            })
        }
    }
}

/// Open a case by ID (exact or prefix, e.g. `"001_tropical_island_ui"` or `"001"`) or by direct disk path.
pub fn open_case_by_id_or_path(
    app: &mut PhotocraftApp,
    ctx: Option<&egui::Context>,
    id: Option<&str>,
    path: Option<&str>,
    screen_id: Option<&str>,
    cases_root: Option<&Path>,
) -> Result<StudioLoadOutcome, String> {
    if let Some(raw_path) = path.filter(|s| !s.trim().is_empty()) {
        let p = PathBuf::from(raw_path);
        if p.is_dir() {
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(entry) = inspect_case_folder(&p) {
                return open_case(app, ctx, &entry, screen_id);
            }
            return Err(format!("目录 `{}` 中未找到可识别的材质图或 UI 案例文件", p.display()));
        }
        return open_studio_json_path(app, ctx, &p, screen_id);
    }

    let Some(target_id) = id.filter(|s| !s.trim().is_empty()) else {
        return Err("请提供 `id`（案例编号）或 `path`（案例目录 / JSON 文件路径）".to_owned());
    };
    let (_, cases) = scan_case_library(cases_root);
    let needle = target_id.trim().to_ascii_lowercase();
    let found = cases
        .iter()
        .find(|c| c.id.to_ascii_lowercase() == needle)
        .or_else(|| cases.iter().find(|c| c.id.to_ascii_lowercase().starts_with(&needle)))
        .or_else(|| cases.iter().find(|c| c.title.to_ascii_lowercase().contains(&needle)));
    let Some(entry) = found else {
        let avail: Vec<&str> = cases.iter().map(|c| c.id.as_str()).collect();
        return Err(format!("案例库中未找到 `{target_id}`（当前可用案例：{avail:?}）"));
    };
    open_case(app, ctx, entry, screen_id)
}

/// Open any studio JSON file from disk (`MaterialGraph`, `StyleDNA`, `UISpec`, `UIBrief`,
/// `.pcui.json`, or `case_meta.json`), auto-routing to the right Studio without recompilation.
pub fn open_studio_json_path(
    app: &mut PhotocraftApp,
    ctx: Option<&egui::Context>,
    path: &Path,
    screen_override: Option<&str>,
) -> Result<StudioLoadOutcome, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("读取工程文件失败 ({}): {e}", path.display()))?;
    let val: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("解析 JSON 失败 ({}): {e}", path.display()))?;
    let base_dir = path.parent();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project.json".to_owned());
    let mut outcome = open_studio_json_value(app, ctx, val, base_dir, &name, screen_override)?;
    outcome.path = Some(path_display_slash(path));
    Ok(outcome)
}

/// Open studio JSON bytes (used by file dialogs, drag-and-drop, and web/bytes opens).
pub fn open_studio_json_bytes(
    app: &mut PhotocraftApp,
    ctx: Option<&egui::Context>,
    path_or_name: &str,
    bytes: &[u8],
) -> Result<StudioLoadOutcome, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| format!("JSON 文件编码无效（非 UTF-8）({path_or_name}): {e}"))?;
    let stripped = text.trim_start_matches('\u{feff}');
    let val: Value = serde_json::from_str(stripped)
        .map_err(|e| format!("解析 JSON 失败 ({path_or_name}): {e}"))?;
    let p = Path::new(path_or_name);
    let base_dir = if p.is_file() || p.parent().is_some_and(|d| d.is_dir()) {
        p.parent()
    } else {
        None
    };
    let mut outcome = open_studio_json_value(app, ctx, val, base_dir, path_or_name, None)?;
    if outcome.path.is_none() {
        outcome.path = Some(path_or_name.replace('\\', "/"));
    }
    Ok(outcome)
}

/// Auto-detect and inject any studio JSON payload directly into the live `PhotocraftApp`.
pub fn open_studio_json_value(
    app: &mut PhotocraftApp,
    ctx: Option<&egui::Context>,
    val: Value,
    base_dir: Option<&Path>,
    source_name: &str,
    screen_override: Option<&str>,
) -> Result<StudioLoadOutcome, String> {
    // 1. `case_meta.json`
    if looks_like_case_meta(&val)
        && let Some(dir) = base_dir
        && let Some(case) = parse_case_meta_value(dir, Some(dir.join("case_meta.json")), &val)
    {
        return open_case(app, ctx, &case, screen_override);
    }

    // 2. Unified `.pcui.json` bundle (`style` + `spec` / `brief`)
    if looks_like_portable_ui_project(&val) {
        let mut proj: PortableUiProject = serde_json::from_value(val)
            .map_err(|e| format!("UI 工程包 (.pcui.json) 解析失败: {e}"))?;
        proj.style
            .validate()
            .map_err(|e| format!("StyleDNA 校验失败: {e}"))?;
        if let Some(dir) = base_dir {
            resolve_style_asset_kit_paths(&mut proj.style, dir);
        }
        let label = proj
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| proj.style.name.clone());
        app.ui_studio.load_custom_style(proj.style, Some(label.clone()));
        if let Some(spec) = proj.spec {
            app.ui_studio.load_custom_spec(spec, Some(label.clone()));
        } else if let Some(brief) = proj.brief {
            app.ui_studio
                .load_custom_brief(brief, proj.variant.unwrap_or(0), Some(label.clone()));
        }
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            app.ui_studio.sync_bake_now(c);
            c.request_repaint();
        }
        post_load_toast(app, "已导入游戏 UI 工程", &label, Tone::Neutral);
        return Ok(StudioLoadOutcome {
            kind: "ui_project",
            studio_mode: "ui",
            label,
            path: None,
            details: json!({
                "style": app.ui_studio.style().name,
                "canvas": [app.ui_studio.spec().canvas_width, app.ui_studio.spec().canvas_height],
                "assetKitStamps": app.ui_studio.style().asset_kit.configured_stamp_count(),
                "lintScore": app.ui_studio.lint().map(|l| l.overall_score),
            }),
        });
    }

    // 3. Procedural Substance `MaterialGraph` JSON
    if looks_like_material_graph(&val) {
        let mut graph: MaterialGraph = serde_json::from_value(val)
            .map_err(|e| format!("材质节点图 JSON 解析失败: {e}"))?;
        if let Some(dir) = base_dir {
            resolve_graph_bitmap_paths(&mut graph, dir);
        }
        let node_count = graph.nodes.len();
        let label = if graph.name.trim().is_empty() {
            source_name.to_owned()
        } else {
            graph.name.clone()
        };
        // Cap interactive preview resolution at 512 on import for snappy node-graph framing
        // unless the caller already requested smaller; user/MCP can switch to 1024 at any time.
        let orig_res = graph.resolution;
        if graph.resolution > 512 {
            graph.resolution = 512;
        }
        app.material_studio.load_graph(graph, label.clone());
        app.studio_mode = StudioMode::MaterialGraph;
        app.material_studio
            .evaluate_if_dirty_with_assets(Some(&app.studio_bridge.assets));
        if let Some(c) = ctx {
            c.request_repaint();
        }
        let seam = app.material_studio.report.as_ref().map(|r| {
            r.base_color_seam
                .overall_seam_score
                .max(r.height_seam.overall_seam_score)
        });
        post_load_toast(
            app,
            "已载入材质节点图",
            &format!("{label}（{node_count} 节点，交互预览 {}px）", app.material_studio.graph.resolution),
            Tone::Neutral,
        );
        return Ok(StudioLoadOutcome {
            kind: "material_graph",
            studio_mode: "material",
            label,
            path: None,
            details: json!({
                "nodeCount": node_count,
                "sourceResolution": orig_res,
                "previewResolution": app.material_studio.graph.resolution,
                "exposedParams": app.material_studio.graph.exposed_params.keys().cloned().collect::<Vec<_>>(),
                "seamScore": seam,
                "error": app.material_studio.last_error,
            }),
        });
    }

    // 4. `StyleDNA` JSON
    if looks_like_style_dna(&val) {
        let mut style: StyleDNA = serde_json::from_value(val)
            .map_err(|e| format!("StyleDNA JSON 解析失败: {e}"))?;
        style
            .validate()
            .map_err(|e| format!("StyleDNA 校验失败: {e}"))?;
        if let Some(dir) = base_dir {
            resolve_style_asset_kit_paths(&mut style, dir);
        }
        let label = style.name.clone();
        app.ui_studio.load_custom_style(style, Some(label.clone()));
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            app.ui_studio.sync_bake_now(c);
            c.request_repaint();
        }
        post_load_toast(app, "已载入 UI 风格 DNA", &label, Tone::Neutral);
        return Ok(StudioLoadOutcome {
            kind: "ui_style",
            studio_mode: "ui",
            label,
            path: None,
            details: json!({
                "assetKitStamps": app.ui_studio.style().asset_kit.configured_stamp_count(),
                "lintScore": app.ui_studio.lint().map(|l| l.overall_score),
            }),
        });
    }

    // 5. `UISpec` JSON (auto-loads companion `*_style.json` if present in same/ancestor case folder)
    if looks_like_ui_spec(&val) {
        let spec: UISpec = serde_json::from_value(val)
            .map_err(|e| format!("界面 UISpec JSON 解析失败: {e}"))?;
        let mut companion_style: Option<String> = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = base_dir
            && let Some(style_path) = find_companion_style_path(dir)
            && let Ok(raw) = std::fs::read_to_string(&style_path)
            && let Ok(mut style) = serde_json::from_str::<StyleDNA>(&raw)
            && style.validate().is_ok()
        {
            if let Some(sp_dir) = style_path.parent() {
                resolve_style_asset_kit_paths(&mut style, sp_dir);
            }
            companion_style = Some(style.name.clone());
            app.ui_studio.load_custom_style(style, None);
        }
        let label = source_name.to_owned();
        app.ui_studio.load_custom_spec(spec, Some(label.clone()));
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            app.ui_studio.sync_bake_now(c);
            c.request_repaint();
        }
        post_load_toast(app, "已载入游戏 UI 界面", &label, Tone::Neutral);
        return Ok(StudioLoadOutcome {
            kind: "ui_spec",
            studio_mode: "ui",
            label,
            path: None,
            details: json!({
                "companionStyleLoaded": companion_style,
                "canvas": [app.ui_studio.spec().canvas_width, app.ui_studio.spec().canvas_height],
                "lintScore": app.ui_studio.lint().map(|l| l.overall_score),
            }),
        });
    }

    // 6. Semantic `UIBrief` JSON (Route C Design Director)
    if looks_like_ui_brief(&val) {
        let brief: UIBrief = serde_json::from_value(val)
            .map_err(|e| format!("语义 UIBrief JSON 解析失败: {e}"))?;
        let label = brief.title.clone();
        let candidates = compose_candidates(&brief, app.ui_studio.style());
        let count = candidates.len();
        app.ui_studio.load_custom_brief(brief, 0, Some(label.clone()));
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            app.ui_studio.sync_bake_now(c);
            c.request_repaint();
        }
        post_load_toast(app, "已通过 UI 设计总监编译语义 Brief", &label, Tone::Neutral);
        return Ok(StudioLoadOutcome {
            kind: "ui_brief",
            studio_mode: "ui",
            label,
            path: None,
            details: json!({
                "candidates": count,
                "lintScore": app.ui_studio.lint().map(|l| l.overall_score),
            }),
        });
    }

    Err(format!(
        "无法识别的 JSON 工程格式 `{source_name}`（支持 MaterialGraph、StyleDNA、UISpec、UIBrief、.pcui.json 与 case_meta.json）"
    ))
}

/// Save the active Game UI Studio style + spec as a single portable `.pcui.json` project bundle.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_ui_project_bundle(app: &mut PhotocraftApp) -> Result<PathBuf, String> {
    let dir = discover_cases_dir()
        .map(|d| d.join("saved_projects"))
        .unwrap_or_else(|| PathBuf::from("outputs").join("ui_projects"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建工程保存目录失败: {e}"))?;

    let stem: String = app
        .ui_studio
        .style()
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let stem = if stem.is_empty() { "ui_project".to_owned() } else { stem };
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("{stem}_{ts}.pcui.json"));

    let bundle = PortableUiProject {
        format: default_ui_project_format(),
        version: default_ui_project_version(),
        name: Some(app.ui_studio.style().name.clone()),
        style: app.ui_studio.style().clone(),
        spec: Some(app.ui_studio.spec().clone()),
        brief: None,
        variant: Some(app.ui_studio.layout_variant()),
    };
    let json = serde_json::to_string_pretty(&bundle)
        .map_err(|e| format!("序列化 UI 工程失败: {e}"))?;
    std::fs::write(&path, json).map_err(|e| format!("写入 UI 工程失败: {e}"))?;
    post_load_toast(
        app,
        "已保存便携 UI 工程 (.pcui.json)",
        &format!("拖入或打开即可还原：{}", path.display()),
        Tone::Neutral,
    );
    Ok(path)
}

#[cfg(target_arch = "wasm32")]
pub fn save_ui_project_bundle(_app: &mut PhotocraftApp) -> Result<PathBuf, String> {
    Err("Web 端暂不支持直接写入本地工程文件".to_owned())
}

fn post_load_toast(app: &mut PhotocraftApp, title: &str, detail: &str, tone: Tone) {
    app.ui.status = format!("{title} — {detail}");
    app.ui.status_error = matches!(tone, Tone::Bad);
    crate::notices::post(app, title.to_owned(), vec![detail.to_owned()], tone, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use photocraft_engine::Session;

    #[test]
    fn scans_and_loads_real_workspace_cases_without_recompilation() {
        let cases_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("cases");
        if !cases_root.is_dir() {
            return;
        }
        let (found_root, cases) = scan_case_library(Some(&cases_root));
        assert!(found_root.is_some());
        assert!(
            cases.iter().any(|c| c.id == "001_tropical_island_ui" && c.category == CaseCategory::GameUi),
            "expected 001_tropical_island_ui in {cases:?}"
        );
        assert!(
            cases.iter().any(|c| c.id == "002_stylized_flagstone_path" && c.category == CaseCategory::PbrMaterial),
            "expected 002_stylized_flagstone_path in {cases:?}"
        );

        // Live-load BOTH real cases into PhotocraftApp with zero Rust hardcoding!
        let mut app = PhotocraftApp::new(Session::new(), crate::Services::default());

        let ui_res = open_case_by_id_or_path(
            &mut app,
            None,
            Some("001_tropical_island_ui"),
            None,
            Some("03_event_notice"),
            Some(&cases_root),
        );
        assert!(ui_res.is_ok(), "UI case load failed: {ui_res:?}");
        assert_eq!(app.studio_mode, StudioMode::UiStudio);
        assert_eq!(app.ui_studio.style().name, "tropical_island_chibi");
        assert_eq!(app.ui_studio.style().asset_kit.configured_stamp_count(), 8);
        assert_eq!(app.ui_studio.spec().canvas_width, 960);

        let mat_res = open_case_by_id_or_path(
            &mut app,
            None,
            Some("002_stylized_flagstone_path"),
            None,
            None,
            Some(&cases_root),
        );
        assert!(mat_res.is_ok(), "Material case load failed: {mat_res:?}");
        assert_eq!(app.studio_mode, StudioMode::MaterialGraph);
        assert!(app.material_studio.graph.nodes.len() >= 150);
        assert!(app.material_studio.last_error.is_none());
    }

    #[test]
    fn portable_ui_project_roundtrip_auto_detects_and_loads() {
        let mut app = PhotocraftApp::new(Session::new(), crate::Services::default());
        let style = craft_ui_composer::xianxia_chibi();
        let spec = craft_ui_composer::compose_screen(
            craft_ui_composer::ScreenArchetype::Inventory,
            &style,
            1,
        );
        let bundle = PortableUiProject {
            format: default_ui_project_format(),
            version: 1,
            name: Some("test_portable_ui".to_owned()),
            style,
            spec: Some(spec),
            brief: None,
            variant: Some(1),
        };
        let Ok(val) = serde_json::to_value(&bundle) else {
            assert!(false, "serialize bundle");
            return;
        };
        let res = open_studio_json_value(&mut app, None, val, None, "test.pcui.json", None);
        assert!(res.is_ok(), "load portable bundle failed: {res:?}");
        assert_eq!(app.studio_mode, StudioMode::UiStudio);
        assert_eq!(app.ui_studio.style().name, "xianxia_chibi");
    }
}
