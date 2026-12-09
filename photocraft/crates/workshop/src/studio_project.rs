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

use photocraft_ui_egui::{PhotocraftApp, StudioMode};
use crate::WorkshopPlugin;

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
    pub preview_path: Option<PathBuf>,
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
    pub preview_path: Option<PathBuf>,
    pub extra_previews: Vec<(String, PathBuf)>,
    pub created_at: Option<String>,
    pub summary_badge: Option<String>,
    pub loose_file: Option<PathBuf>,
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
            "previewPath": self.preview_path.as_deref().map(path_display_slash),
            "createdAt": self.created_at,
            "summaryBadge": self.summary_badge,
            "extraPreviews": self.extra_previews.iter().map(|(label, path)| json!({
                "label": label,
                "path": path_display_slash(path),
            })).collect::<Vec<_>>(),
            "screens": self.screens.iter().map(|s| json!({
                "id": s.id,
                "title": s.title,
                "specPath": path_display_slash(&s.spec_path),
                "previewPath": s.preview_path.as_deref().map(path_display_slash),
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
                if !matches!(name.as_str(), "index.json" | "design_memory.json") && is_studio_json_path(&name) {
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
            if !is_studio_json_path(&name)
                || matches!(name.as_str(), "case_meta.json" | "index.json" | "design_memory.json")
            {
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
                    let preview_path = discover_screen_preview(&p, None);
                    screens.push(CaseScreenEntry {
                        id: stem.clone(),
                        title: stem,
                        spec_path: p,
                        preview_path,
                    });
                }
            }
        }
    }

    if let Some(gp) = graph_path {
        let (preview_path, extra_previews) =
            discover_case_previews(dir, CaseCategory::PbrMaterial, None, &[]);
        return Some(CaseEntry {
            id: folder_id.clone(),
            title: folder_id,
            category: CaseCategory::PbrMaterial,
            dir: dir.to_path_buf(),
            meta_path: None,
            style_path: None,
            brief_path: None,
            graph_path: Some(gp),
            preview_path,
            extra_previews,
            created_at: None,
            summary_badge: Some("PBR 材质图".to_owned()),
            loose_file: None,
            screens: Vec::new(),
        });
    }
    if style_path.is_some() || brief_path.is_some() || !screens.is_empty() {
        let (preview_path, extra_previews) =
            discover_case_previews(dir, CaseCategory::GameUi, None, &screens);
        let summary_badge = if screens.is_empty() {
            Some("游戏 UI 风格".to_owned())
        } else {
            Some(format!("{} 屏 UI", screens.len()))
        };
        return Some(CaseEntry {
            id: folder_id.clone(),
            title: folder_id,
            category: CaseCategory::GameUi,
            dir: dir.to_path_buf(),
            meta_path: None,
            style_path,
            brief_path,
            graph_path: None,
            preview_path,
            extra_previews,
            created_at: None,
            summary_badge,
            loose_file: None,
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
    let companion_preview = find_stem_companion_image(&dir, &stem);

    if looks_like_material_graph(&val) {
        let title = val
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&stem)
            .to_owned();
        let nodes = val.get("nodes").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        let res = val.get("resolution").and_then(Value::as_u64);
        let summary_badge = match res {
            Some(r) if nodes > 0 => Some(format!("{r}px · {nodes} 节点")),
            _ if nodes > 0 => Some(format!("{nodes} 节点")),
            _ => Some("材质图 JSON".to_owned()),
        };
        return Some(CaseEntry {
            id: stem,
            title,
            category: CaseCategory::PbrMaterial,
            dir,
            meta_path: None,
            style_path: None,
            brief_path: None,
            graph_path: Some(path.to_path_buf()),
            preview_path: companion_preview,
            extra_previews: Vec::new(),
            created_at: None,
            summary_badge,
            loose_file: Some(path.to_path_buf()),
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
            preview_path: companion_preview.clone(),
            extra_previews: Vec::new(),
            created_at: None,
            summary_badge: Some("单文件 UI 工程".to_owned()),
            loose_file: Some(path.to_path_buf()),
            screens: if is_spec {
                vec![CaseScreenEntry {
                    id: stem,
                    title,
                    spec_path: path.to_path_buf(),
                    preview_path: companion_preview,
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
    let created_at = val
        .get("created_at")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.chars().take(10).collect::<String>());

    let graph_rel = val
        .pointer("/deliverables/material_graph")
        .or_else(|| val.get("material_graph"))
        .or_else(|| val.get("graph"))
        .and_then(Value::as_str);
    let graph_path = graph_rel
        .and_then(|r| resolve_rel_path(dir, r))
        .filter(|p| p.is_file());

    let style_rel = val
        .pointer("/style_dna/file")
        .or_else(|| val.get("style_dna"))
        .or_else(|| val.pointer("/deliverables/style_dna"))
        .or_else(|| val.get("style_dna_file"))
        .and_then(Value::as_str);
    let style_path = style_rel
        .and_then(|r| resolve_rel_path(dir, r))
        .filter(|p| p.is_file());

    let brief_rel = val
        .pointer("/stage1_design_director/brief_file")
        .or_else(|| val.get("brief_file"))
        .and_then(Value::as_str);
    let brief_path = brief_rel
        .and_then(|r| resolve_rel_path(dir, r))
        .filter(|p| p.is_file());

    let mut screens: Vec<CaseScreenEntry> = Vec::new();
    if let Some(arr) = val.get("screens").and_then(Value::as_array) {
        for item in arr {
            let Some(spec_rel) = item.get("spec").and_then(Value::as_str) else {
                continue;
            };
            let Some(spec_path) = resolve_rel_path(dir, spec_rel).filter(|p| p.is_file()) else {
                continue;
            };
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
                .or_else(|| item.get("label"))
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| sid.clone());
            let explicit_comp = item
                .get("composite")
                .or_else(|| item.get("preview"))
                .and_then(Value::as_str)
                .and_then(|r| resolve_rel_path(dir, r))
                .filter(|p| p.is_file());
            let preview_path = discover_screen_preview(&spec_path, explicit_comp);
            screens.push(CaseScreenEntry {
                id: sid,
                title: stitle,
                spec_path,
                preview_path,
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

    let (preview_path, extra_previews) = discover_case_previews(dir, category, Some(val), &screens);
    let summary_badge = build_summary_badge(category, val, &screens);

    Some(CaseEntry {
        id,
        title,
        category,
        dir: dir.to_path_buf(),
        meta_path,
        style_path,
        brief_path,
        graph_path,
        preview_path,
        extra_previews,
        created_at,
        summary_badge,
        loose_file: None,
        screens,
    })
}

fn build_summary_badge(
    category: CaseCategory,
    val: &Value,
    screens: &[CaseScreenEntry],
) -> Option<String> {
    match category {
        CaseCategory::PbrMaterial => {
            let res = val.get("resolution").and_then(|r| {
                r.as_u64()
                    .or_else(|| r.as_array().and_then(|a| a.first()).and_then(Value::as_u64))
            });
            let nodes = val.get("node_count").and_then(Value::as_u64);
            match (res, nodes) {
                (Some(r), Some(n)) => Some(format!("{r}px · {n} 节点")),
                (Some(r), None) => Some(format!("{r}×{r} PBR")),
                (None, Some(n)) => Some(format!("{n} 节点")),
                (None, None) => Some("PBR 材质".to_owned()),
            }
        }
        CaseCategory::GameUi => {
            let min_score = val
                .pointer("/metrics/screens_scores")
                .and_then(Value::as_object)
                .and_then(|m| m.values().filter_map(Value::as_u64).min());
            match (screens.len(), min_score) {
                (0, _) => Some("游戏 UI 套件".to_owned()),
                (n, Some(sc)) => Some(format!("{n} 屏 · {sc} 分")),
                (n, None) => Some(format!("{n} 屏 UI")),
            }
        }
    }
}

fn is_image_file(p: &Path) -> bool {
    p.is_file()
        && p.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .is_some_and(|ext| matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp"))
}

#[cfg(not(target_arch = "wasm32"))]
fn find_stem_companion_image(dir: &Path, stem: &str) -> Option<PathBuf> {
    for ext in ["png", "jpg", "jpeg", "webp"] {
        let cand = dir.join(format!("{stem}.{ext}"));
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn discover_screen_preview(spec_path: &Path, explicit: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(p) = explicit.filter(|p| p.is_file()) {
        return Some(p);
    }
    let parent = spec_path.parent()?;
    let Ok(rd) = std::fs::read_dir(parent) else {
        return None;
    };
    let mut imgs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| is_image_file(p)).collect();
    imgs.sort();
    imgs.iter()
        .find(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .is_some_and(|n| n.contains("composite") && !n.contains("transparent"))
        })
        .or_else(|| imgs.first())
        .cloned()
}

fn discover_case_previews(
    dir: &Path,
    category: CaseCategory,
    meta_val: Option<&Value>,
    screens: &[CaseScreenEntry],
) -> (Option<PathBuf>, Vec<(String, PathBuf)>) {
    let mut extras: Vec<(String, PathBuf)> = Vec::new();
    let mut push_extra = |label: &str, p: PathBuf| {
        if p.is_file() && !extras.iter().any(|(_, existing)| existing == &p) {
            extras.push((label.to_owned(), p));
        }
    };

    if category == CaseCategory::PbrMaterial {
        let meta_pick = |ptr: &str| {
            meta_val
                .and_then(|v| v.pointer(ptr))
                .and_then(Value::as_str)
                .and_then(|r| resolve_rel_path(dir, r))
                .filter(|p| p.is_file())
        };
        let pbr_sheet = meta_pick("/deliverables/pbr_preview_sheet")
            .or_else(|| Some(dir.join("pbr_preview_sheet.png")).filter(|p| p.is_file()));
        let base_color = meta_pick("/deliverables/base_color")
            .or_else(|| Some(dir.join("base_color.png")).filter(|p| p.is_file()));
        let normal = meta_pick("/deliverables/normal")
            .or_else(|| Some(dir.join("normal.png")).filter(|p| p.is_file()));
        let height = meta_pick("/deliverables/height")
            .or_else(|| Some(dir.join("height.png")).filter(|p| p.is_file()));
        let seamless = meta_pick("/deliverables/seamless_check_sheet")
            .or_else(|| meta_pick("/deliverables/seamless_check"))
            .or_else(|| Some(dir.join("seamless_check_sheet.png")).filter(|p| p.is_file()));
        let compare = meta_pick("/deliverables/reference_compare")
            .or_else(|| Some(dir.join("reference_vs_generated_compare.png")).filter(|p| p.is_file()));

        if let Some(p) = pbr_sheet.clone() {
            push_extra("3D预览", p);
        }
        if let Some(p) = base_color.clone() {
            push_extra("BaseColor", p);
        }
        if let Some(p) = normal {
            push_extra("Normal", p);
        }
        if let Some(p) = height {
            push_extra("Height", p);
        }
        if let Some(p) = seamless {
            push_extra("无缝检查", p);
        }
        if let Some(p) = compare {
            push_extra("参考对比", p);
        }

        let primary = pbr_sheet
            .or(base_color)
            .or_else(|| extras.first().map(|(_, p)| p.clone()))
            .or_else(|| find_best_root_image(dir, category));
        return (primary, extras);
    }

    // Game UI: prefer explicit showcase / primary preview, then root showcase, then first screen composite.
    let meta_primary = meta_val.and_then(|v| {
        for ptr in [
            "/showcase_board",
            "/primary_preview",
            "/deliverables/showcase_board",
            "/deliverables/primary_preview",
            "/comparison_board",
        ] {
            if let Some(rel) = v.pointer(ptr).and_then(Value::as_str)
                && let Some(p) = resolve_rel_path(dir, rel)
                && p.is_file()
            {
                return Some(p);
            }
        }
        None
    });

    let root_best = find_best_root_image(dir, category);
    let first_screen = screens.iter().find_map(|s| s.preview_path.clone());
    let primary = meta_primary
        .or_else(|| {
            // If root image is a true showcase/composite (not stress_sheet/qa_), prefer it;
            // otherwise prefer a crisp screen composite over a technical stress/QA sheet.
            root_best.as_ref().and_then(|p| {
                let lower = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if lower.contains("showcase") || lower.contains("composite") {
                    Some(p.clone())
                } else {
                    None
                }
            })
        })
        .or(first_screen)
        .or(root_best);

    if let Some(ref p) = primary {
        push_extra("总览", p.clone());
    }
    (primary, extras)
}

fn find_best_root_image(dir: &Path, category: CaseCategory) -> Option<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return None;
    };
    let mut imgs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| is_image_file(p)).collect();
    imgs.sort();
    if imgs.is_empty() {
        return None;
    }
    let score = |p: &Path| -> i32 {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        match category {
            CaseCategory::PbrMaterial => {
                if name == "pbr_preview_sheet.png" {
                    100
                } else if name == "base_color.png" {
                    90
                } else if name.contains("preview") {
                    80
                } else if name.contains("seamless") {
                    70
                } else {
                    20
                }
            }
            CaseCategory::GameUi => {
                if name.contains("6screens") && name.contains("showcase") {
                    120
                } else if name.contains("showcase") {
                    110
                } else if name.contains("composite") && !name.contains("transparent") {
                    95
                } else if name.contains("live_photocraft") {
                    80
                } else if name.contains("compare") {
                    60
                } else if name.contains("stress_sheet") || name.starts_with("qa_") {
                    10
                } else if name.contains("transparent") {
                    15
                } else {
                    40
                }
            }
        }
    };
    imgs.into_iter().max_by_key(|p| score(p))
}

/// Resolve a JSON-supplied path against `base_dir` while preventing relative `..` traversal
/// (or symlink escapes) outside `base_dir`. Existing absolute paths are returned directly for
/// caller-level authorization checks.
fn resolve_rel_path(base_dir: &Path, raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized_raw = trimmed.replace('\\', "/");
    let p = Path::new(&normalized_raw);
    if p.is_absolute() {
        return Some(PathBuf::from(trimmed));
    }
    let mut stack: Vec<&std::ffi::OsStr> = Vec::new();
    for comp in p.components() {
        match comp {
            std::path::Component::Normal(seg) => stack.push(seg),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                stack.pop()?;
            }
            std::path::Component::RootDir | std::path::Component::Prefix(_) => return None,
        }
    }
    let mut candidate = base_dir.to_path_buf();
    for seg in stack {
        candidate.push(seg);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let (Ok(canon_base), Ok(canon_cand)) =
        (std::fs::canonicalize(base_dir), std::fs::canonicalize(&candidate))
        && !canon_cand.starts_with(&canon_base)
    {
        return None;
    }
    Some(candidate)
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
    if !p.is_absolute() {
        let Some(direct) = resolve_rel_path(base_dir, trimmed) else {
            // Block relative `..` escape outside `base_dir` so downstream loaders cannot read outside.
            stamp.path = None;
            return;
        };
        if direct.is_file() {
            stamp.path = Some(direct.to_string_lossy().into_owned());
            return;
        }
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
            if !p.is_absolute() {
                let Some(cand) = resolve_rel_path(base_dir, trimmed) else {
                    // Block relative `..` escape outside `base_dir`.
                    path.clear();
                    continue;
                };
                if cand.is_file() {
                    *path = cand.to_string_lossy().into_owned();
                }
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
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
    ctx: Option<&egui::Context>,
    case: &CaseEntry,
    screen_id: Option<&str>,
) -> Result<StudioLoadOutcome, String> {
    match case.category {
        CaseCategory::PbrMaterial => {
            let Some(graph_path) = case.graph_path.as_deref() else {
                return Err(format!("案例 `{}` 未找到材质图 JSON", case.id));
            };
            let outcome = open_studio_json_path(ws, app, ctx, graph_path, None)?;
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
                    return open_studio_json_path(ws, app, ctx, sp, screen_id);
                }
                let mut style: StyleDNA = serde_json::from_value(val)
                    .map_err(|e| format!("风格 StyleDNA 格式无效: {e}"))?;
                style.validate().map_err(|e| format!("风格校验失败: {e}"))?;
                if let Some(parent) = sp.parent() {
                    resolve_style_asset_kit_paths(&mut style, parent);
                }
                loaded_style_name = Some(style.name.clone());
                ws.ui_studio.load_custom_style(style, Some(case.title.clone()));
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
                ws.ui_studio.load_custom_spec(spec, Some(active_screen_label.clone()));
            } else if let Some(bp) = case.brief_path.as_deref() {
                let raw = std::fs::read_to_string(bp)
                    .map_err(|e| format!("读取语义 Brief 失败 ({}): {e}", bp.display()))?;
                let brief: UIBrief = serde_json::from_str(&raw)
                    .map_err(|e| format!("解析语义 Brief 失败 ({}): {e}", bp.display()))?;
                active_screen_label = format!("{} · {}", case.title, brief.title);
                ws.ui_studio.load_custom_brief(brief, 0, Some(active_screen_label.clone()));
            }

            ws.ui_studio.set_active_case_screen(
                Some(case.id.clone()),
                chosen_screen.map(|s| s.id.clone()),
            );
            app.studio_mode = StudioMode::UiStudio;
            if let Some(c) = ctx {
                ws.ui_studio.sync_bake_now(c);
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
                    "canvas": [ws.ui_studio.spec().canvas_width, ws.ui_studio.spec().canvas_height],
                    "assetKitStamps": ws.ui_studio.style().asset_kit.configured_stamp_count(),
                    "lintScore": ws.ui_studio.lint().map(|l| l.overall_score),
                }),
            })
        }
    }
}

/// Open a case by ID (exact or prefix, e.g. `"001_tropical_island_ui"` or `"001"`) or by direct disk path.
pub fn open_case_by_id_or_path(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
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
                return open_case(ws, app, ctx, &entry, screen_id);
            }
            return Err(format!("目录 `{}` 中未找到可识别的材质图或 UI 案例文件", p.display()));
        }
        return open_studio_json_path(ws, app, ctx, &p, screen_id);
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
    open_case(ws, app, ctx, entry, screen_id)
}

/// Open any studio JSON file from disk (`MaterialGraph`, `StyleDNA`, `UISpec`, `UIBrief`,
/// `.pcui.json`, or `case_meta.json`), auto-routing to the right Studio without recompilation.
pub fn open_studio_json_path(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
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
    let mut outcome = open_studio_json_value(ws, app, ctx, val, base_dir, &name, screen_override)?;
    outcome.path = Some(path_display_slash(path));
    Ok(outcome)
}

/// Open studio JSON bytes (used by file dialogs, drag-and-drop, and web/bytes opens).
pub fn open_studio_json_bytes(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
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
    let mut outcome = open_studio_json_value(ws, app, ctx, val, base_dir, path_or_name, None)?;
    if outcome.path.is_none() {
        outcome.path = Some(path_or_name.replace('\\', "/"));
    }
    Ok(outcome)
}

/// Auto-detect and inject any studio JSON payload directly into the live `PhotocraftApp`.
pub fn open_studio_json_value(
    ws: &mut WorkshopPlugin, app: &mut PhotocraftApp,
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
        return open_case(ws, app, ctx, &case, screen_override);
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
        ws.ui_studio.load_custom_style(proj.style, Some(label.clone()));
        if let Some(spec) = proj.spec {
            ws.ui_studio.load_custom_spec(spec, Some(label.clone()));
        } else if let Some(brief) = proj.brief {
            ws.ui_studio
                .load_custom_brief(brief, proj.variant.unwrap_or(0), Some(label.clone()));
        }
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            ws.ui_studio.sync_bake_now(c);
            c.request_repaint();
        }
        post_load_toast(app, "已导入游戏 UI 工程", &label, Tone::Neutral);
        return Ok(StudioLoadOutcome {
            kind: "ui_project",
            studio_mode: "ui",
            label,
            path: None,
            details: json!({
                "style": ws.ui_studio.style().name,
                "canvas": [ws.ui_studio.spec().canvas_width, ws.ui_studio.spec().canvas_height],
                "assetKitStamps": ws.ui_studio.style().asset_kit.configured_stamp_count(),
                "lintScore": ws.ui_studio.lint().map(|l| l.overall_score),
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
        ws.material_studio.load_graph(graph, label.clone());
        app.studio_mode = StudioMode::MaterialGraph;
        ws.material_studio
            .evaluate_if_dirty_with_assets(Some(&ws.studio_bridge.assets));
        if let Some(c) = ctx {
            c.request_repaint();
        }
        let seam = ws.material_studio.report.as_ref().map(|r| {
            r.base_color_seam
                .overall_seam_score
                .max(r.height_seam.overall_seam_score)
        });
        post_load_toast(
            app,
            "已载入材质节点图",
            &format!("{label}（{node_count} 节点，交互预览 {}px）", ws.material_studio.graph.resolution),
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
                "previewResolution": ws.material_studio.graph.resolution,
                "exposedParams": ws.material_studio.graph.exposed_params.keys().cloned().collect::<Vec<_>>(),
                "seamScore": seam,
                "error": ws.material_studio.last_error,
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
        ws.ui_studio.load_custom_style(style, Some(label.clone()));
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            ws.ui_studio.sync_bake_now(c);
            c.request_repaint();
        }
        post_load_toast(app, "已载入 UI 风格 DNA", &label, Tone::Neutral);
        return Ok(StudioLoadOutcome {
            kind: "ui_style",
            studio_mode: "ui",
            label,
            path: None,
            details: json!({
                "assetKitStamps": ws.ui_studio.style().asset_kit.configured_stamp_count(),
                "lintScore": ws.ui_studio.lint().map(|l| l.overall_score),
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
            ws.ui_studio.load_custom_style(style, None);
        }
        let label = source_name.to_owned();
        ws.ui_studio.load_custom_spec(spec, Some(label.clone()));
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            ws.ui_studio.sync_bake_now(c);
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
                "canvas": [ws.ui_studio.spec().canvas_width, ws.ui_studio.spec().canvas_height],
                "lintScore": ws.ui_studio.lint().map(|l| l.overall_score),
            }),
        });
    }

    // 6. Semantic `UIBrief` JSON (Route C Design Director)
    if looks_like_ui_brief(&val) {
        let brief: UIBrief = serde_json::from_value(val)
            .map_err(|e| format!("语义 UIBrief JSON 解析失败: {e}"))?;
        let label = brief.title.clone();
        let candidates = compose_candidates(&brief, ws.ui_studio.style());
        let count = candidates.len();
        ws.ui_studio.load_custom_brief(brief, 0, Some(label.clone()));
        app.studio_mode = StudioMode::UiStudio;
        if let Some(c) = ctx {
            ws.ui_studio.sync_bake_now(c);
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
                "lintScore": ws.ui_studio.lint().map(|l| l.overall_score),
            }),
        });
    }

    Err(format!(
        "无法识别的 JSON 工程格式 `{source_name}`（支持 MaterialGraph、StyleDNA、UISpec、UIBrief、.pcui.json 与 case_meta.json）"
    ))
}

/// Save the active Game UI Studio style + spec as a single portable `.pcui.json` project bundle.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_ui_project_bundle(ws: &mut WorkshopPlugin, app: &mut PhotocraftApp) -> Result<PathBuf, String> {
    let dir = discover_cases_dir()
        .map(|d| d.join("saved_projects"))
        .unwrap_or_else(|| PathBuf::from("outputs").join("ui_projects"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建工程保存目录失败: {e}"))?;

    let stem: String = ws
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
        name: Some(ws.ui_studio.style().name.clone()),
        style: ws.ui_studio.style().clone(),
        spec: Some(ws.ui_studio.spec().clone()),
        brief: None,
        variant: Some(ws.ui_studio.layout_variant()),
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
pub fn save_ui_project_bundle(_ws: &mut WorkshopPlugin, _app: &mut PhotocraftApp) -> Result<PathBuf, String> {
    Err("Web 端暂不支持直接写入本地工程文件".to_owned())
}

fn post_load_toast(app: &mut PhotocraftApp, title: &str, detail: &str, tone: Tone) {
    app.ui.status = format!("{title} — {detail}");
    app.ui.status_error = matches!(tone, Tone::Bad);
    photocraft_ui_egui::notices::post(app, title.to_owned(), vec![detail.to_owned()], tone, None);
}

#[cfg(not(target_arch = "wasm32"))]
fn is_symlink_or_reparse(meta: &std::fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn write_text_atomic(path: &Path, content: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("无法确定目标父目录 ({})", path.display()))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_owned());
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, content.as_bytes())
        .map_err(|e| format!("写入临时文件失败 ({}): {e}", tmp.display()))?;
    if let Err(first_err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        photocraft_format::atomic_write(path, content.as_bytes()).map_err(|e| {
            format!("原子替换文件失败 ({}): {first_err}; fallback: {e}", path.display())
        })?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(rest) = raw.strip_prefix(r"\\?\") {
            let bytes = rest.as_bytes();
            if bytes.len() >= 3
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && bytes[2] == b'\\'
            {
                return PathBuf::from(rest);
            }
        }
    }
    path.to_path_buf()
}

/// Safely delete a discovered case (folder or loose JSON file) strictly inside `cases_root`,
/// and synchronously prune its metadata entry from `cases/index.json` and `cases/README.md`.
#[cfg(not(target_arch = "wasm32"))]
pub fn delete_case_entry(cases_root: &Path, entry: &CaseEntry) -> Result<(), String> {
    let canon_root = std::fs::canonicalize(cases_root)
        .map_err(|e| format!("无法定位案例库根目录 ({}): {e}", cases_root.display()))?;
    if !canon_root.is_dir() {
        return Err(format!("案例库根目录无效：{}", canon_root.display()));
    }

    let folder_name = if let Some(loose) = entry.loose_file.as_deref() {
        loose
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| entry.id.clone())
    } else {
        entry
            .dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| entry.id.clone())
    };

    if let Some(loose) = entry.loose_file.as_deref() {
        let sym_meta = std::fs::symlink_metadata(loose)
            .map_err(|e| format!("无法检查待删除案例文件 ({}): {e}", loose.display()))?;
        if is_symlink_or_reparse(&sym_meta) {
            return Err(format!(
                "安全拦截：拒绝删除符号链接案例文件 `{}`",
                loose.display()
            ));
        }
        let canon_file = std::fs::canonicalize(loose)
            .map_err(|e| format!("无法定位待删除案例文件 ({}): {e}", loose.display()))?;
        if !canon_file.is_file() || canon_file.parent() != Some(canon_root.as_path()) {
            return Err(format!(
                "安全拦截：拒绝删除案例库根目录之外的文件 `{}`",
                canon_file.display()
            ));
        }
        std::fs::remove_file(&canon_file)
            .map_err(|e| format!("删除案例文件失败 ({}): {e}", canon_file.display()))?;
    } else {
        let sym_meta = std::fs::symlink_metadata(&entry.dir)
            .map_err(|e| format!("无法检查待删除案例目录 ({}): {e}", entry.dir.display()))?;
        if is_symlink_or_reparse(&sym_meta) {
            return Err(format!(
                "安全拦截：拒绝删除符号链接或联接点案例目录 `{}`",
                entry.dir.display()
            ));
        }
        let canon_target = std::fs::canonicalize(&entry.dir)
            .map_err(|e| format!("无法定位待删除案例目录 ({}): {e}", entry.dir.display()))?;
        if !canon_target.is_dir()
            || canon_target == canon_root
            || canon_target.parent() != Some(canon_root.as_path())
        {
            return Err(format!(
                "安全拦截：拒绝删除非直接子案例目录 `{}`",
                canon_target.display()
            ));
        }
        std::fs::remove_dir_all(&canon_target)
            .map_err(|e| format!("删除案例目录失败 ({}): {e}", canon_target.display()))?;
    }

    // Best-effort sync of cases/index.json & cases/README.md (never fail the deletion if absent).
    let _ = prune_case_from_index_json(&canon_root, &entry.id, &folder_name);
    let _ = prune_case_from_readme(&canon_root, &entry.id, &folder_name);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn delete_case_entry(_cases_root: &Path, _entry: &CaseEntry) -> Result<(), String> {
    Err("Web 端暂不支持删除本地案例库文件".to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn prune_case_from_index_json(cases_root: &Path, case_id: &str, folder_name: &str) -> Result<(), String> {
    let index_path = cases_root.join("index.json");
    if !index_path.is_file() {
        return Ok(());
    }
    let raw = std::fs::read_to_string(&index_path)
        .map_err(|e| format!("读取 index.json 失败: {e}"))?;
    let mut val: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("解析 index.json 失败: {e}"))?;
    let suffix = format!("/{folder_name}");
    let mut changed = false;
    if let Some(arr) = val.get_mut("cases").and_then(Value::as_array_mut) {
        let before = arr.len();
        arr.retain(|item| {
            let id_match = item
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|s| s == case_id || s == folder_name);
            let dir_match = item
                .get("dir")
                .and_then(Value::as_str)
                .is_some_and(|d| d == folder_name || d.replace('\\', "/").ends_with(&suffix));
            !(id_match || dir_match)
        });
        changed = arr.len() != before;
    }
    if changed {
        if let Some(obj) = val.as_object_mut() {
            let now = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
            obj.insert("updated_at".to_owned(), Value::String(now));
        }
        let pretty = serde_json::to_string_pretty(&val)
            .map_err(|e| format!("序列化 index.json 失败: {e}"))?;
        write_text_atomic(&index_path, &format!("{pretty}\n"))
            .map_err(|e| format!("写入 index.json 失败: {e}"))?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn prune_case_from_readme(cases_root: &Path, case_id: &str, folder_name: &str) -> Result<(), String> {
    let readme_path = cases_root.join("README.md");
    if !readme_path.is_file() {
        return Ok(());
    }
    let raw = std::fs::read_to_string(&readme_path)
        .map_err(|e| format!("读取 README.md 失败: {e}"))?;
    let needles = [
        format!("cases/{folder_name}/"),
        format!("({folder_name}/"),
        format!("./{folder_name}/"),
        format!("`{case_id}`"),
        format!("`{folder_name}`"),
    ];
    let mut changed = false;
    let mut kept: Vec<&str> = Vec::new();
    for line in raw.lines() {
        let is_table_row = line.trim_start().starts_with('|');
        let matches_case = is_table_row && needles.iter().any(|n| line.contains(n.as_str()));
        if matches_case {
            changed = true;
        } else {
            kept.push(line);
        }
    }
    if changed {
        let mut out = kept.join("\n");
        if raw.ends_with('\n') {
            out.push('\n');
        }
        write_text_atomic(&readme_path, &out)
            .map_err(|e| format!("写入 README.md 失败: {e}"))?;
    }
    Ok(())
}

/// Reveal a case folder (or `cases/` root) in the OS file explorer.
#[cfg(not(target_arch = "wasm32"))]
pub fn open_folder_in_file_manager(path: &Path) -> Result<(), String> {
    let target = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    if !target.exists() {
        return Err(format!("目录不存在：{}", target.display()));
    }
    let clean_target = strip_verbatim_prefix(target);
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer");
        c.arg(&clean_target);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(&clean_target);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg("--").arg(&clean_target);
        c
    };
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("打开文件管理器失败 ({}): {e}", clean_target.display()))
}

#[cfg(target_arch = "wasm32")]
pub fn open_folder_in_file_manager(_path: &Path) -> Result<(), String> {
    Err("Web 端暂不支持打开本地文件夹".to_owned())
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

        // Verify preview thumbnail discovery across real UI and PBR cases!
        for c in &cases {
            assert!(
                c.preview_path.as_deref().is_some_and(Path::is_file),
                "expected valid preview thumbnail for case `{}` ({:?})",
                c.id,
                c.preview_path
            );
            if c.category == CaseCategory::PbrMaterial {
                assert!(
                    !c.extra_previews.is_empty(),
                    "expected PBR channel previews for `{}`",
                    c.id
                );
            }
        }
        // Verify Case 011 string `style_dna` and Case 009 `label` screen titles resolve cleanly.
        if let Some(c011) = cases.iter().find(|c| c.id == "011_peach_island_sunlit_full_ui") {
            assert!(c011.style_path.as_deref().is_some_and(Path::is_file));
            assert!(c011.screens.len() >= 6);
        }
        if let Some(c009) = cases.iter().find(|c| c.id == "009_peach_island_storybook_ui") {
            assert!(c009.screens.iter().all(|s| s.preview_path.as_deref().is_some_and(Path::is_file)));
            assert!(c009.screens.iter().any(|s| s.title.contains("晴日手账")));
        }

        // Live-load BOTH real cases into PhotocraftApp with zero Rust hardcoding!
        let mut app = PhotocraftApp::new(Session::new(), photocraft_ui_egui::Services::default());
        let mut ws = WorkshopPlugin::default();

        let ui_res = open_case_by_id_or_path(
            &mut ws,
            &mut app,
            None,
            Some("001_tropical_island_ui"),
            None,
            Some("03_event_notice"),
            Some(&cases_root),
        );
        assert!(ui_res.is_ok(), "UI case load failed: {ui_res:?}");
        assert_eq!(app.studio_mode, StudioMode::UiStudio);
        assert_eq!(ws.ui_studio.style().name, "tropical_island_chibi");
        assert_eq!(ws.ui_studio.style().asset_kit.configured_stamp_count(), 8);
        assert_eq!(ws.ui_studio.spec().canvas_width, 960);

        let mat_res = open_case_by_id_or_path(
            &mut ws,
            &mut app,
            None,
            Some("002_stylized_flagstone_path"),
            None,
            None,
            Some(&cases_root),
        );
        assert!(mat_res.is_ok(), "Material case load failed: {mat_res:?}");
        assert_eq!(app.studio_mode, StudioMode::MaterialGraph);
        assert!(ws.material_studio.graph.nodes.len() >= 150);
        assert!(ws.material_studio.last_error.is_none());
    }

    #[test]
    fn delete_case_entry_removes_folder_prunes_metadata_and_blocks_escape() {
        let Ok(tmp) = tempfile::tempdir() else {
            assert!(false, "create temp dir");
            return;
        };
        let cases_root = tmp.path().join("cases");
        let outside = tmp.path().join("outside_secret");
        let c1_dir = cases_root.join("901_temp_ui_case");
        let c2_dir = cases_root.join("902_keep_pbr_case");
        assert!(std::fs::create_dir_all(&c1_dir).is_ok());
        assert!(std::fs::create_dir_all(&c2_dir).is_ok());
        assert!(std::fs::create_dir_all(&outside).is_ok());

        assert!(
            std::fs::write(
                c1_dir.join("case_meta.json"),
                r#"{"case_id":"901_temp_ui_case","title":"临时 UI 案例","category":"game_ui"}"#,
            )
            .is_ok()
        );
        assert!(
            std::fs::write(
                c2_dir.join("case_meta.json"),
                r#"{"case_id":"902_keep_pbr_case","title":"保留材质案例","category":"pbr_material"}"#,
            )
            .is_ok()
        );
        assert!(
            std::fs::write(
                cases_root.join("index.json"),
                r#"{"schema_version":1,"cases":[{"id":"901_temp_ui_case","dir":"cases/901_temp_ui_case"},{"id":"902_keep_pbr_case","dir":"cases/902_keep_pbr_case"}]}"#,
            )
            .is_ok()
        );
        assert!(
            std::fs::write(
                cases_root.join("README.md"),
                "| 编号 | 名称 |\n|---|---|\n| `901` | [临时](cases/901_temp_ui_case/case_meta.json) |\n| `902` | [保留](cases/902_keep_pbr_case/case_meta.json) |\n",
            )
            .is_ok()
        );

        let (_, cases) = scan_case_library(Some(&cases_root));
        assert_eq!(cases.len(), 2);
        let Some(c1) = cases.iter().find(|c| c.id == "901_temp_ui_case") else {
            assert!(false, "expected 901_temp_ui_case");
            return;
        };

        // Security check: must refuse deleting cases_root itself or any outside folder!
        let mut bad_root = c1.clone();
        bad_root.dir = cases_root.clone();
        assert!(delete_case_entry(&cases_root, &bad_root).is_err());
        assert!(cases_root.is_dir());

        let mut bad_outside = c1.clone();
        bad_outside.dir = outside.clone();
        assert!(delete_case_entry(&cases_root, &bad_outside).is_err());
        assert!(outside.is_dir());

        // Legitimate delete removes folder + prunes index.json & README.md while keeping 902 intact.
        assert!(delete_case_entry(&cases_root, c1).is_ok());
        assert!(!c1_dir.exists());
        assert!(c2_dir.is_dir());

        let idx_raw = std::fs::read_to_string(cases_root.join("index.json")).unwrap_or_default();
        assert!(!idx_raw.contains("901_temp_ui_case"));
        assert!(idx_raw.contains("902_keep_pbr_case"));

        let readme_raw = std::fs::read_to_string(cases_root.join("README.md")).unwrap_or_default();
        assert!(!readme_raw.contains("901_temp_ui_case"));
        assert!(readme_raw.contains("902_keep_pbr_case"));
    }

    #[test]
    fn portable_ui_project_roundtrip_auto_detects_and_loads() {
        let mut app = PhotocraftApp::new(Session::new(), photocraft_ui_egui::Services::default());
        let mut ws = WorkshopPlugin::default();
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
        let res = open_studio_json_value(&mut ws, &mut app, None, val, None, "test.pcui.json", None);
        assert!(res.is_ok(), "load portable bundle failed: {res:?}");
        assert_eq!(app.studio_mode, StudioMode::UiStudio);
        assert_eq!(ws.ui_studio.style().name, "xianxia_chibi");
    }

    #[test]
    fn resolve_rel_path_blocks_parent_traversal_in_meta_bitmap_and_stamps() {
        let Ok(tmp) = tempfile::tempdir() else {
            assert!(false, "create temp dir");
            return;
        };
        let base = tmp.path().join("case_001");
        let sub = base.join("sub");
        let secret = tmp.path().join("secret.png");
        assert!(std::fs::create_dir_all(&sub).is_ok());
        assert!(std::fs::write(&secret, b"png").is_ok());
        assert!(std::fs::write(base.join("good.png"), b"png").is_ok());

        // Safe relative paths (including internal `sub/../good.png`) resolve inside base_dir.
        assert_eq!(resolve_rel_path(&base, "good.png"), Some(base.join("good.png")));
        assert_eq!(resolve_rel_path(&base, "sub/../good.png"), Some(base.join("good.png")));
        // Escaping relative paths (both POSIX and Windows separators) are rejected.
        assert_eq!(resolve_rel_path(&base, "../secret.png"), None);
        assert_eq!(resolve_rel_path(&base, r"..\secret.png"), None);
        assert_eq!(resolve_rel_path(&base, "sub/../../secret.png"), None);

        // BitmapInput escape is cleared rather than left pointing outside base_dir.
        let mut graph = MaterialGraph {
            name: "escape_test".to_owned(),
            seed: 1,
            resolution: 64,
            exposed_params: Default::default(),
            nodes: vec![
                craft_matgraph::NodeDef::new(
                    "bad_bmp",
                    NodeOp::BitmapInput {
                        path: "../secret.png".to_owned(),
                    },
                ),
                craft_matgraph::NodeDef::new(
                    "good_bmp",
                    NodeOp::BitmapInput {
                        path: "good.png".to_owned(),
                    },
                ),
            ],
            outputs: Default::default(),
        };
        resolve_graph_bitmap_paths(&mut graph, &base);
        assert!(matches!(&graph.nodes[0].op, NodeOp::BitmapInput { path } if path.is_empty()));
        assert!(matches!(&graph.nodes[1].op, NodeOp::BitmapInput { path } if path.ends_with("good.png")));

        // SpriteStampSpec escape is cleared rather than left pointing outside base_dir.
        let mut style = craft_ui_composer::xianxia_chibi();
        style.asset_kit.hero_crown = Some(SpriteStampSpec::from_path(
            "../secret.png",
            craft_ui_composer::AssetAnchor::TopStraddle,
        ));
        resolve_style_asset_kit_paths(&mut style, &base);
        assert!(style.asset_kit.hero_crown.as_ref().and_then(|s| s.path.as_deref()).is_none());
    }

    #[test]
    fn scan_case_library_skips_design_memory_json() {
        let Ok(tmp) = tempfile::tempdir() else {
            assert!(false, "create temp dir");
            return;
        };
        let cases_root = tmp.path().join("cases");
        assert!(std::fs::create_dir_all(&cases_root).is_ok());
        // Even if design_memory.json had a valid MaterialGraph shape, it must never be parsed or listed.
        assert!(
            std::fs::write(
                cases_root.join("design_memory.json"),
                r#"{"name":"memory","nodes":[],"outputs":{}}"#,
            )
            .is_ok()
        );
        assert!(
            std::fs::write(
                cases_root.join("loose_mat.json"),
                r#"{"name":"Loose Mat","nodes":[],"outputs":{}}"#,
            )
            .is_ok()
        );
        let (_, cases) = scan_case_library(Some(&cases_root));
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].id, "loose_mat");
    }

    #[test]
    fn delete_loose_file_prunes_only_itself_not_other_cases_in_index() {
        let Ok(tmp) = tempfile::tempdir() else {
            assert!(false, "create temp dir");
            return;
        };
        let cases_root = tmp.path().join("cases");
        let keep_dir = cases_root.join("001_keep_case");
        assert!(std::fs::create_dir_all(&keep_dir).is_ok());
        assert!(
            std::fs::write(
                keep_dir.join("case_meta.json"),
                r#"{"case_id":"001_keep_case","title":"Keep","category":"game_ui"}"#,
            )
            .is_ok()
        );
        let loose_path = cases_root.join("scratch_mat.json");
        assert!(
            std::fs::write(&loose_path, r#"{"name":"Scratch","nodes":[],"outputs":{}}"#).is_ok()
        );
        assert!(
            std::fs::write(
                cases_root.join("index.json"),
                r#"{"cases":[{"id":"001_keep_case","dir":"cases/001_keep_case"},{"id":"scratch_mat","dir":"cases/scratch_mat.json"}]}"#,
            )
            .is_ok()
        );
        assert!(
            std::fs::write(
                cases_root.join("README.md"),
                "| id | link |\n|---|---|\n| `001_keep_case` | [keep](cases/001_keep_case/case_meta.json) |\n| `scratch_mat` | [scratch](cases/scratch_mat.json) |\n",
            )
            .is_ok()
        );

        let (_, cases) = scan_case_library(Some(&cases_root));
        let Some(loose_entry) = cases.iter().find(|c| c.id == "scratch_mat") else {
            assert!(false, "expected scratch_mat loose case");
            return;
        };
        assert!(delete_case_entry(&cases_root, loose_entry).is_ok());
        assert!(!loose_path.exists());
        assert!(keep_dir.is_dir());

        let idx = std::fs::read_to_string(cases_root.join("index.json")).unwrap_or_default();
        assert!(!idx.contains("scratch_mat"));
        assert!(idx.contains("001_keep_case"), "keep case must survive loose-file prune: {idx}");

        let readme = std::fs::read_to_string(cases_root.join("README.md")).unwrap_or_default();
        assert!(!readme.contains("scratch_mat"));
        assert!(readme.contains("001_keep_case"), "keep case README row must survive: {readme}");
    }

    #[test]
    fn delete_case_entry_blocks_symlink_or_junction_target_deletion() {
        let Ok(tmp) = tempfile::tempdir() else {
            assert!(false, "create temp dir");
            return;
        };
        let cases_root = tmp.path().join("cases");
        let sibling_target = cases_root.join("001_real_sibling");
        assert!(std::fs::create_dir_all(&sibling_target).is_ok());
        assert!(
            std::fs::write(
                sibling_target.join("case_meta.json"),
                r#"{"case_id":"001_real_sibling","title":"Real","category":"game_ui"}"#,
            )
            .is_ok()
        );

        let link_dir = cases_root.join("999_evil_link");
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&sibling_target, &link_dir).is_ok();
        #[cfg(windows)]
        let linked = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &link_dir.to_string_lossy(),
                &sibling_target.to_string_lossy(),
            ])
            .output()
            .is_ok_and(|o| o.status.success());

        if !linked {
            return;
        }

        let fake_entry = CaseEntry {
            id: "999_evil_link".to_owned(),
            title: "Evil".to_owned(),
            category: CaseCategory::GameUi,
            dir: link_dir.clone(),
            meta_path: None,
            style_path: None,
            brief_path: None,
            graph_path: None,
            preview_path: None,
            extra_previews: Vec::new(),
            created_at: None,
            summary_badge: None,
            loose_file: None,
            screens: Vec::new(),
        };
        let res = delete_case_entry(&cases_root, &fake_entry);
        assert!(res.is_err(), "symlink/junction case deletion must be rejected");
        assert!(
            sibling_target.join("case_meta.json").is_file(),
            "sibling target directory must remain intact!"
        );
        let _ = std::fs::remove_dir(&link_dir);
    }

    #[cfg(windows)]
    #[test]
    fn strip_verbatim_prefix_normalizes_drive_and_unc_paths() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\E:\YYeGame\cases")),
            PathBuf::from(r"E:\YYeGame\cases")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\UNC\server\share\cases")),
            PathBuf::from(r"\\server\share\cases")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"E:\YYeGame\cases")),
            PathBuf::from(r"E:\YYeGame\cases")
        );
    }
}
