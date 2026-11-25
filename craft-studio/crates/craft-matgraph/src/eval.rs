use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use craft_seamless::{SeamReport, TileAxis, analyze_seams};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::buffer::{ColorBuf, GrayBuf, NodeOutput, Value};
use crate::error::{MatGraphError, Result};
use crate::graph::{ExposedParam, InputRef, MaterialGraph, NodeDef, NodeOp, ParamValue};
use crate::math::FnvHasher64;
use crate::ops::evaluate_node;

/// Target game engine channel-packing preset for exported PBR maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EnginePack {
    #[default]
    None,
    /// Unity HDRP/URP MaskMap (`R=Metallic, G=AO, B=DetailMask(1.0), A=Smoothness(1.0-Roughness)`).
    UnityMaskMap,
    /// Unreal Engine ORM (`R=AO, G=Roughness, B=Metallic`).
    UnrealOrm,
    /// Godot 4 ORM (`R=AO, G=Roughness, B=Metallic`).
    GodotOrm,
    /// Export both `mask_map.png` (Unity) and `orm.png` (Unreal/Godot).
    All,
}

/// Complete evaluated 32-bit PBR material channel set.
#[derive(Debug, Clone)]
pub struct PbrMaterialSet {
    pub name: String,
    pub resolution: u32,
    pub seed: u64,
    pub base_color: Arc<ColorBuf>,
    pub height: Arc<GrayBuf>,
    pub normal: Arc<ColorBuf>,
    pub roughness: Arc<GrayBuf>,
    pub metallic: Arc<GrayBuf>,
    pub ao: Arc<GrayBuf>,
    pub emissive: Option<Arc<ColorBuf>>,
}

/// Manifest of files written by [`PbrMaterialSet::save_to_dir`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialExportManifest {
    pub directory: String,
    pub files: Vec<String>,
    pub pack: EnginePack,
}

impl PbrMaterialSet {
    /// Save all individual PBR maps plus optional packed engine maps (`mask_map.png`, `orm.png`).
    pub fn save_to_dir(
        &self,
        dir: impl AsRef<Path>,
        pack: EnginePack,
    ) -> Result<MaterialExportManifest> {
        let dir_path = dir.as_ref();
        std::fs::create_dir_all(dir_path)?;

        let mut files: Vec<PathBuf> = Vec::new();

        let save_color = |name: &str, buf: &ColorBuf, out: &mut Vec<PathBuf>| -> Result<()> {
            let p = dir_path.join(name);
            buf.save_png(&p)?;
            out.push(p);
            Ok(())
        };
        let save_gray = |name: &str, buf: &GrayBuf, out: &mut Vec<PathBuf>| -> Result<()> {
            let p = dir_path.join(name);
            buf.save_png(&p)?;
            out.push(p);
            Ok(())
        };

        save_color("base_color.png", &self.base_color, &mut files)?;
        save_gray("height.png", &self.height, &mut files)?;
        save_color("normal.png", &self.normal, &mut files)?;
        save_gray("roughness.png", &self.roughness, &mut files)?;
        save_gray("metallic.png", &self.metallic, &mut files)?;
        save_gray("ao.png", &self.ao, &mut files)?;

        if let Some(em) = &self.emissive {
            save_color("emissive.png", em, &mut files)?;
        }

        if matches!(pack, EnginePack::UnityMaskMap | EnginePack::All) {
            let p = dir_path.join("mask_map.png");
            self.pack_unity_mask_map().save(&p)?;
            files.push(p);
        }

        if matches!(
            pack,
            EnginePack::UnrealOrm | EnginePack::GodotOrm | EnginePack::All
        ) {
            let p = dir_path.join("orm.png");
            self.pack_orm().save(&p)?;
            files.push(p);
        }

        Ok(MaterialExportManifest {
            directory: dir_path.display().to_string(),
            files: files.into_iter().map(|p| p.display().to_string()).collect(),
            pack,
        })
    }

    /// Pack Unity MaskMap: `R = Metallic, G = AO, B = DetailMask (1.0), A = 1.0 - Roughness`.
    pub fn pack_unity_mask_map(&self) -> RgbaImage {
        let w = self.resolution;
        let h = self.resolution;
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y as usize) * (w as usize) + (x as usize);
                let r = (self.metallic.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                let g = (self.ao.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                let b = 255u8; // Detail mask = 1.0
                let a = ((1.0 - self.roughness.data[i].clamp(0.0, 1.0)) * 255.0).round() as u8;
                img.put_pixel(x, y, Rgba([r, g, b, a]));
            }
        }
        img
    }

    /// Pack Unreal/Godot ORM map: `R = AO, G = Roughness, B = Metallic, A = 1.0`.
    pub fn pack_orm(&self) -> RgbaImage {
        let w = self.resolution;
        let h = self.resolution;
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y as usize) * (w as usize) + (x as usize);
                let r = (self.ao.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                let g = (self.roughness.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                let b = (self.metallic.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                img.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
        img
    }
}

/// Content-hash node evaluation cache.
/// Keyed by `(canonical_op_json, graph_seed, resolution, upstream_hashes)` so tweaking downstream
/// color/roughness/normal nodes reuses cached upstream height/noise nodes with zero recomputation.
#[derive(Debug, Default)]
pub struct EvalCache {
    entries: HashMap<u64, NodeOutput>,
}

impl EvalCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn contains_hash(&self, hash: u64) -> bool {
        self.entries.contains_key(&hash)
    }
}

/// Evaluation cache & performance metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalStats {
    pub total_nodes_evaluated: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub eval_ms: f64,
}

/// Machine-readable report returned to AI Agents after evaluating a `MaterialGraph`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialEvalReport {
    pub name: String,
    pub resolution: u32,
    pub seed: u64,
    pub stats: EvalStats,
    pub has_emissive: bool,
    pub base_color_seam: SeamReport,
    pub height_seam: SeamReport,
}

/// One live external RGBA image supplied to [`NodeOp::LiveImage`] nodes during evaluation.
/// Its monotonic `revision` is folded directly into the node's content hash so [`EvalCache`]
/// invalidates only the edited live image and its downstream subgraph.
#[derive(Debug, Clone)]
pub struct ExternalImageAsset {
    pub revision: u64,
    pub image: Arc<ColorBuf>,
}

/// Registry of live external textures keyed by `asset_id`.
pub type ExternalAssetMap = HashMap<String, ExternalImageAsset>;

/// Evaluate a `MaterialGraph` DAG into a `PbrMaterialSet` + quantitative `MaterialEvalReport`.
/// Pass an optional persistent `EvalCache` to skip recomputation of unchanged upstream subgraphs.
pub fn evaluate_graph(
    graph: &MaterialGraph,
    cache: Option<&mut EvalCache>,
) -> Result<(PbrMaterialSet, MaterialEvalReport)> {
    let (mat, report, _) = evaluate_graph_with_assets(graph, cache, false, None)?;
    Ok((mat, report))
}

/// Evaluate a `MaterialGraph` DAG and also return every evaluated node's [`NodeOutput`] map
/// (for interactive node-graph thumbnail previews and 2D inspection).
///
/// When `include_disconnected` is `true`, nodes not currently connected to a PBR output are also
/// evaluated best-effort (nodes missing required inputs are skipped rather than failing the graph).
pub fn evaluate_graph_with_nodes(
    graph: &MaterialGraph,
    cache: Option<&mut EvalCache>,
    include_disconnected: bool,
) -> Result<(PbrMaterialSet, MaterialEvalReport, HashMap<String, NodeOutput>)> {
    evaluate_graph_with_assets(graph, cache, include_disconnected, None)
}

/// Full evaluator supporting both per-node output inspection and live external textures
/// (`NodeOp::LiveImage`) bridged from an interactive image editor such as PhotoCraft.
pub fn evaluate_graph_with_assets(
    graph: &MaterialGraph,
    mut cache: Option<&mut EvalCache>,
    include_disconnected: bool,
    external_assets: Option<&ExternalAssetMap>,
) -> Result<(PbrMaterialSet, MaterialEvalReport, HashMap<String, NodeOutput>)> {
    let t0 = Instant::now();
    let res = graph.resolution;
    if !(16..=4096).contains(&res) || !res.is_power_of_two() {
        return Err(MatGraphError::InvalidResolution(res));
    }

    // Build node lookup and check duplicate IDs
    let mut node_map: HashMap<&str, &NodeDef> = HashMap::with_capacity(graph.nodes.len());
    for node in &graph.nodes {
        if node_map.insert(node.id.as_str(), node).is_some() {
            return Err(MatGraphError::DuplicateNodeId(node.id.clone()));
        }
    }

    // Collect root targets from PbrOutputMap
    let mut roots: Vec<&str> = Vec::new();
    let output_refs: [Option<&InputRef>; 7] = [
        graph.outputs.base_color.as_ref(),
        graph.outputs.height.as_ref(),
        graph.outputs.normal.as_ref(),
        graph.outputs.roughness.as_ref(),
        graph.outputs.metallic.as_ref(),
        graph.outputs.ao.as_ref(),
        graph.outputs.emissive.as_ref(),
    ];
    for r in output_refs.into_iter().flatten() {
        if !node_map.contains_key(r.node.as_str()) {
            return Err(MatGraphError::UnknownNode(
                r.node.clone(),
                "outputs".to_string(),
            ));
        }
        roots.push(r.node.as_str());
    }

    // Topological sort of all nodes reachable from PBR outputs (with cycle detection)
    let order = topo_sort_reachable(&roots, &node_map)?;
    let reachable_set: HashSet<&str> = order.iter().map(String::as_str).collect();
    let all_order = if include_disconnected {
        let all_roots: Vec<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
        topo_sort_reachable(&all_roots, &node_map).unwrap_or_else(|_| order.clone())
    } else {
        order.clone()
    };

    let mut resolved_outputs: HashMap<String, NodeOutput> = HashMap::with_capacity(all_order.len());
    let mut node_hashes: HashMap<String, u64> = HashMap::with_capacity(all_order.len());
    let mut cache_hits = 0usize;
    let mut cache_misses = 0usize;

    for node_id in &all_order {
        let is_reachable = reachable_set.contains(node_id.as_str());
        let Some(&node_def) = node_map.get(node_id.as_str()) else {
            return Err(MatGraphError::UnknownNode(
                node_id.clone(),
                "topo_order".to_string(),
            ));
        };

        // Apply exposed_params overrides to this node's op (returns effective NodeOp + canonical JSON)
        let (effective_op, op_json) =
            resolve_node_op_with_params(node_def, &graph.exposed_params)?;

        // Compute deterministic content hash
        let mut hasher = FnvHasher64::new();
        hasher.write_str(&op_json);
        hasher.write_u64(graph.seed);
        hasher.write_u32(res);
        if let NodeOp::LiveImage { asset_id, .. } = &effective_op {
            if let Some(ext) = external_assets.and_then(|m| m.get(asset_id)) {
                hasher.write_u64(0x4C49_5645_0000_0001);
                hasher.write_u64(ext.revision);
                hasher.write_u32(ext.image.width);
                hasher.write_u32(ext.image.height);
            } else {
                hasher.write_u64(0);
            }
        }
        for (slot, input_ref) in &node_def.inputs {
            hasher.write_str(slot);
            let up_hash = node_hashes.get(&input_ref.node).copied().unwrap_or(0);
            hasher.write_u64(up_hash);
            hasher.write_str(input_ref.port.as_deref().unwrap_or(""));
        }
        let content_hash = hasher.finish();
        node_hashes.insert(node_id.clone(), content_hash);

        // Check persistent content-hash cache first
        if let Some(c) = cache.as_deref()
            && let Some(cached) = c.entries.get(&content_hash)
        {
            resolved_outputs.insert(node_id.clone(), cached.clone());
            cache_hits += 1;
            continue;
        }

        // Gather input slot Values from already-evaluated upstream nodes
        let mut slot_values: BTreeMap<String, Value> = BTreeMap::new();
        let mut missing_up = false;
        for (slot, input_ref) in &node_def.inputs {
            let Some(up_out) = resolved_outputs.get(&input_ref.node) else {
                if is_reachable {
                    return Err(MatGraphError::UnknownNode(
                        input_ref.node.clone(),
                        node_id.clone(),
                    ));
                }
                missing_up = true;
                break;
            };
            match up_out.resolve(&input_ref.node, input_ref.port.as_deref()) {
                Ok(val) => {
                    slot_values.insert(slot.clone(), val.clone());
                }
                Err(e) => {
                    if is_reachable {
                        return Err(e);
                    }
                    missing_up = true;
                    break;
                }
            }
        }
        if missing_up {
            continue;
        }

        let eval_res = if let NodeOp::LiveImage {
            asset_id,
            fallback_path,
            ..
        } = &effective_op
        {
            let live = external_assets
                .and_then(|m| m.get(asset_id))
                .map(|a| a.image.as_ref());
            crate::ops::generators::eval_live_image(res, live, fallback_path.as_deref())
        } else {
            evaluate_node(node_id, &effective_op, &slot_values, res, graph.seed)
        };
        match eval_res {
            Ok(output) => {
                if let Some(c) = cache.as_deref_mut() {
                    c.entries.insert(content_hash, output.clone());
                }
                resolved_outputs.insert(node_id.clone(), output);
                cache_misses += 1;
            }
            Err(e) => {
                if is_reachable {
                    return Err(e);
                }
            }
        }
    }

    // Resolve final PBR channel buffers with sensible physical defaults
    let resolve_ref = |opt: Option<&InputRef>| -> Result<Option<Value>> {
        match opt {
            None => Ok(None),
            Some(r) => {
                let out = resolved_outputs
                    .get(&r.node)
                    .ok_or_else(|| MatGraphError::UnknownNode(r.node.clone(), "outputs".to_string()))?;
                Ok(Some(out.resolve(&r.node, r.port.as_deref())?.clone()))
            }
        }
    };

    let base_color = match resolve_ref(graph.outputs.base_color.as_ref())? {
        Some(v) => v.as_color(),
        None => Arc::new(ColorBuf::new(res, res, [0.5, 0.5, 0.5, 1.0])),
    };
    let height = match resolve_ref(graph.outputs.height.as_ref())? {
        Some(v) => v.as_gray(),
        None => Arc::new(GrayBuf::new(res, res, 0.5)),
    };
    let normal = match resolve_ref(graph.outputs.normal.as_ref())? {
        Some(v) => v.as_color(),
        None => Arc::new(ColorBuf::new(res, res, [0.5, 0.5, 1.0, 1.0])),
    };
    let roughness = match resolve_ref(graph.outputs.roughness.as_ref())? {
        Some(v) => v.as_gray(),
        None => Arc::new(GrayBuf::new(res, res, 0.5)),
    };
    let metallic = match resolve_ref(graph.outputs.metallic.as_ref())? {
        Some(v) => v.as_gray(),
        None => Arc::new(GrayBuf::new(res, res, 0.0)),
    };
    let ao = match resolve_ref(graph.outputs.ao.as_ref())? {
        Some(v) => v.as_gray(),
        None => Arc::new(GrayBuf::new(res, res, 1.0)),
    };
    let emissive = resolve_ref(graph.outputs.emissive.as_ref())?.map(|v| v.as_color());

    // Run quantitative torus seamlessness verification via craft-seamless
    let bc_img = base_color.to_image_f32()?;
    let h_img = height.to_image_f32()?;
    let base_color_seam = analyze_seams(&bc_img, TileAxis::Both, false);
    let height_seam = analyze_seams(&h_img, TileAxis::Both, false);

    let eval_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let has_emissive = emissive.is_some();

    let mat = PbrMaterialSet {
        name: graph.name.clone(),
        resolution: res,
        seed: graph.seed,
        base_color,
        height,
        normal,
        roughness,
        metallic,
        ao,
        emissive,
    };

    let report = MaterialEvalReport {
        name: graph.name.clone(),
        resolution: res,
        seed: graph.seed,
        stats: EvalStats {
            total_nodes_evaluated: order.len(),
            cache_hits,
            cache_misses,
            eval_ms: (eval_ms * 100.0).round() / 100.0,
        },
        has_emissive,
        base_color_seam,
        height_seam,
    };

    Ok((mat, report, resolved_outputs))
}

fn topo_sort_reachable(
    roots: &[&str],
    node_map: &HashMap<&str, &NodeDef>,
) -> Result<Vec<String>> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mark {
        Visiting,
        Done,
    }

    let mut marks: HashMap<String, Mark> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    fn dfs(
        id: &str,
        node_map: &HashMap<&str, &NodeDef>,
        marks: &mut HashMap<String, Mark>,
        order: &mut Vec<String>,
    ) -> Result<()> {
        if let Some(&m) = marks.get(id) {
            return match m {
                Mark::Done => Ok(()),
                Mark::Visiting => Err(MatGraphError::CycleDetected(id.to_string())),
            };
        }
        let Some(&node) = node_map.get(id) else {
            return Err(MatGraphError::UnknownNode(
                id.to_string(),
                "graph".to_string(),
            ));
        };
        marks.insert(id.to_string(), Mark::Visiting);
        for input_ref in node.inputs.values() {
            if !node_map.contains_key(input_ref.node.as_str()) {
                return Err(MatGraphError::UnknownNode(
                    input_ref.node.clone(),
                    id.to_string(),
                ));
            }
            dfs(&input_ref.node, node_map, marks, order)?;
        }
        marks.insert(id.to_string(), Mark::Done);
        order.push(id.to_string());
        Ok(())
    }

    // Deduplicate roots preserving order
    let mut seen_roots = HashSet::new();
    for &r in roots {
        if seen_roots.insert(r) {
            dfs(r, node_map, &mut marks, &mut order)?;
        }
    }

    Ok(order)
}

/// Apply any matching `exposed_params` bindings to `node.op`, returning the effective `NodeOp`
/// and its deterministic canonical JSON string.
fn resolve_node_op_with_params(
    node: &NodeDef,
    exposed_params: &BTreeMap<String, ExposedParam>,
) -> Result<(NodeOp, String)> {
    let mut val = serde_json::to_value(&node.op)?;
    let mut patched = false;

    for (param_name, param) in exposed_params {
        for binding in &param.bindings {
            if binding.node_id != node.id {
                continue;
            }
            let target = navigate_json_mut(&mut val, &binding.field).ok_or_else(|| {
                MatGraphError::InvalidParameter {
                    name: param_name.clone(),
                    reason: format!(
                        "binding field `{}` not found on node `{}`",
                        binding.field, node.id
                    ),
                }
            })?;
            match &param.value {
                ParamValue::Float { value } => {
                    let v = (*value) * binding.scale + binding.bias;
                    *target = serde_json::json!(v);
                }
                ParamValue::Int { value } => {
                    *target = serde_json::json!(*value);
                }
                ParamValue::Bool { value } => {
                    *target = serde_json::json!(*value);
                }
                ParamValue::Color { value } => {
                    *target = serde_json::json!(*value);
                }
            }
            patched = true;
        }
    }

    let op = if patched {
        serde_json::from_value(val.clone())?
    } else {
        node.op.clone()
    };
    let canonical = serde_json::to_string(&val)?;
    Ok((op, canonical))
}

fn navigate_json_mut<'a>(
    root: &'a mut serde_json::Value,
    field_path: &str,
) -> Option<&'a mut serde_json::Value> {
    let mut cur = root;
    for seg in field_path.split('.') {
        match cur {
            serde_json::Value::Object(map) => {
                cur = map.get_mut(seg)?;
            }
            serde_json::Value::Array(arr) => {
                let idx: usize = seg.parse().ok()?;
                cur = arr.get_mut(idx)?;
            }
            _ => return None,
        }
    }
    Some(cur)
}
