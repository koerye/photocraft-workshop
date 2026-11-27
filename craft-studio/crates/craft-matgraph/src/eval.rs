use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};

use craft_seamless::{SeamReport, TileAxis, analyze_seams};
use image::RgbaImage;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::buffer::{ColorBuf, GrayBuf, NodeOutput, Value};
use crate::error::{MatGraphError, Result};
use crate::graph::{
    ExposedParam, InputRef, MaterialGraph, NodeDef, NodeOp, NormalFormat, ParamValue,
};
use crate::math::FnvHasher64;
use crate::ops::evaluate_node;

/// Default memory budget for [`EvalCache`] (`512 MiB`).
pub const DEFAULT_EVAL_CACHE_MAX_BYTES: usize = 512 * 1024 * 1024;

const MAX_SEAM_CACHE_ENTRIES: usize = 256;

/// Target game engine channel-packing preset for exported PBR maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EnginePack {
    #[default]
    None,
    /// Unity HDRP/URP MaskMap (`R=Metallic, G=AO, B=DetailMask(1.0), A=Smoothness(1.0-Roughness)`).
    UnityMaskMap,
    /// Unreal Engine ORM (`R=AO, G=Roughness, B=Metallic`) + DirectX `-Y` normal map.
    UnrealOrm,
    /// Godot 4 ORM (`R=AO, G=Roughness, B=Metallic`).
    GodotOrm,
    /// Export both `mask_map.png` (Unity) and `orm.png` (Unreal/Godot) plus companion normal convention (`normal_dx.png` / `normal_gl.png`).
    All,
}

/// Complete evaluated 32-bit PBR material channel set.
#[derive(Debug, Clone)]
pub struct PbrMaterialSet {
    pub name: String,
    pub resolution: u32,
    pub seed: u64,
    pub normal_format: NormalFormat,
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
    #[serde(default)]
    pub normal_format: NormalFormat,
}

impl PbrMaterialSet {
    /// Save all individual PBR maps (`height.png` as 16-bit grayscale PNG) plus optional packed
    /// engine maps (`mask_map.png`, `orm.png`) and engine-appropriate normal-map conventions.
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

        // Save height map as lossless 16-bit grayscale PNG to eliminate 8-bit terracing.
        let height_path = dir_path.join("height.png");
        self.height.save_png_16(&height_path)?;
        files.push(height_path);

        // Export normal map adhering to engine convention:
        // - UnrealOrm writes DirectX (-Y) to `normal.png` (flipping G if graph is OpenGL).
        // - All keeps `normal.png` in graph format AND also exports companion `normal_dx.png` or `normal_gl.png`.
        let manifest_normal_format = match pack {
            EnginePack::UnrealOrm => {
                if self.normal_format == NormalFormat::Opengl {
                    let dx_normal = flip_normal_green(&self.normal);
                    save_color("normal.png", &dx_normal, &mut files)?;
                } else {
                    save_color("normal.png", &self.normal, &mut files)?;
                }
                NormalFormat::Directx
            }
            EnginePack::All => {
                save_color("normal.png", &self.normal, &mut files)?;
                let flipped = flip_normal_green(&self.normal);
                let companion_name = match self.normal_format {
                    NormalFormat::Opengl => "normal_dx.png",
                    NormalFormat::Directx => "normal_gl.png",
                };
                save_color(companion_name, &flipped, &mut files)?;
                self.normal_format
            }
            EnginePack::None | EnginePack::UnityMaskMap | EnginePack::GodotOrm => {
                save_color("normal.png", &self.normal, &mut files)?;
                self.normal_format
            }
        };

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
            normal_format: manifest_normal_format,
        })
    }

    /// Pack Unity MaskMap: `R = Metallic, G = AO, B = DetailMask (1.0), A = 1.0 - Roughness`.
    pub fn pack_unity_mask_map(&self) -> RgbaImage {
        let w = self.resolution;
        let h = self.resolution;
        let len = (w as usize) * (h as usize);
        let mut raw = Vec::with_capacity(len * 4);
        for i in 0..len {
            let r = (self.metallic.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (self.ao.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = 255u8; // Detail mask = 1.0
            let a = ((1.0 - self.roughness.data[i].clamp(0.0, 1.0)) * 255.0).round() as u8;
            raw.push(r);
            raw.push(g);
            raw.push(b);
            raw.push(a);
        }
        RgbaImage::from_raw(w, h, raw).unwrap_or_else(|| RgbaImage::new(w, h))
    }

    /// Pack Unreal/Godot ORM map: `R = AO, G = Roughness, B = Metallic, A = 1.0`.
    pub fn pack_orm(&self) -> RgbaImage {
        let w = self.resolution;
        let h = self.resolution;
        let len = (w as usize) * (h as usize);
        let mut raw = Vec::with_capacity(len * 4);
        for i in 0..len {
            let r = (self.ao.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (self.roughness.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = (self.metallic.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
            raw.push(r);
            raw.push(g);
            raw.push(b);
            raw.push(255u8);
        }
        RgbaImage::from_raw(w, h, raw).unwrap_or_else(|| RgbaImage::new(w, h))
    }
}

/// Flip the tangent-space normal green channel (`1.0 - G`) to convert between OpenGL (`+Y`) and DirectX (`-Y`).
fn flip_normal_green(normal: &ColorBuf) -> ColorBuf {
    let data = normal
        .data
        .par_iter()
        .map(|p| [p[0], (1.0 - p[1]).clamp(0.0, 1.0), p[2], p[3]])
        .collect();
    ColorBuf {
        width: normal.width,
        height: normal.height,
        data,
    }
}

#[derive(Debug, Clone)]
struct CacheEntry {
    output: NodeOutput,
    bytes: usize,
    last_used: u64,
}

#[derive(Debug, Clone)]
struct SeamCacheEntry {
    base_color_seam: SeamReport,
    height_seam: SeamReport,
    last_used: u64,
}

/// Byte-bounded LRU content-hash node evaluation cache (plus seam-report memoization).
/// Keyed by `(canonical_op_json, graph_seed, resolution, upstream_hashes)` so tweaking downstream
/// color/roughness/normal nodes reuses cached upstream height/noise nodes with zero recomputation
/// and skips redundant `analyze_seams` checks when `base_color` and `height` are unchanged.
#[derive(Debug)]
pub struct EvalCache {
    entries: HashMap<u64, CacheEntry>,
    seam_entries: HashMap<(u64, u64), SeamCacheEntry>,
    current_bytes: usize,
    max_bytes: usize,
    tick: u64,
}

impl Default for EvalCache {
    fn default() -> Self {
        Self::new()
    }
}

impl EvalCache {
    pub fn new() -> Self {
        Self::with_max_bytes(DEFAULT_EVAL_CACHE_MAX_BYTES)
    }

    pub fn with_max_bytes(max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            seam_entries: HashMap::new(),
            current_bytes: 0,
            max_bytes,
            tick: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn current_bytes(&self) -> usize {
        self.current_bytes
    }

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    pub fn seam_cache_len(&self) -> usize {
        self.seam_entries.len()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.seam_entries.clear();
        self.current_bytes = 0;
    }

    pub fn contains_hash(&self, hash: u64) -> bool {
        self.entries.contains_key(&hash)
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    fn get_node(&mut self, hash: u64) -> Option<NodeOutput> {
        let tick = self.next_tick();
        let entry = self.entries.get_mut(&hash)?;
        entry.last_used = tick;
        Some(entry.output.clone())
    }

    fn insert_node(&mut self, hash: u64, output: NodeOutput) {
        let bytes = output.byte_size();
        if self.max_bytes == 0 || bytes > self.max_bytes {
            return;
        }
        if let Some(old) = self.entries.remove(&hash) {
            self.current_bytes = self.current_bytes.saturating_sub(old.bytes);
        }
        while self.current_bytes.saturating_add(bytes) > self.max_bytes {
            let Some((&victim_key, _)) = self.entries.iter().min_by_key(|(_, e)| e.last_used)
            else {
                break;
            };
            if let Some(removed) = self.entries.remove(&victim_key) {
                self.current_bytes = self.current_bytes.saturating_sub(removed.bytes);
            }
        }
        let tick = self.next_tick();
        self.current_bytes = self.current_bytes.saturating_add(bytes);
        self.entries.insert(
            hash,
            CacheEntry {
                output,
                bytes,
                last_used: tick,
            },
        );
    }

    fn get_seams(&mut self, key: (u64, u64)) -> Option<(SeamReport, SeamReport)> {
        let tick = self.next_tick();
        let entry = self.seam_entries.get_mut(&key)?;
        entry.last_used = tick;
        Some((entry.base_color_seam.clone(), entry.height_seam.clone()))
    }

    fn insert_seams(&mut self, key: (u64, u64), base_color_seam: SeamReport, height_seam: SeamReport) {
        if self.seam_entries.len() >= MAX_SEAM_CACHE_ENTRIES
            && !self.seam_entries.contains_key(&key)
            && let Some((&victim_key, _)) =
                self.seam_entries.iter().min_by_key(|(_, e)| e.last_used)
        {
            self.seam_entries.remove(&victim_key);
        }
        let tick = self.next_tick();
        self.seam_entries.insert(
            key,
            SeamCacheEntry {
                base_color_seam,
                height_seam,
                last_used: tick,
            },
        );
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
/// evaluated best-effort (nodes missing required inputs or in disconnected cycles are skipped
/// independently without discarding other valid disconnected nodes).
pub fn evaluate_graph_with_nodes(
    graph: &MaterialGraph,
    cache: Option<&mut EvalCache>,
    include_disconnected: bool,
) -> Result<(PbrMaterialSet, MaterialEvalReport, HashMap<String, NodeOutput>)> {
    evaluate_graph_with_assets(graph, cache, include_disconnected, None)
}

/// Canonicalize `InputRef::port` so implicit default (`None`) and explicit single-port (`Some("out")`)
/// produce identical content hashes.
#[inline]
fn canonical_port(port: Option<&str>) -> &str {
    match port {
        None | Some("out") => "",
        Some(p) => p,
    }
}

fn hash_file_metadata(hasher: &mut FnvHasher64, path: &str) {
    if let Ok(meta) = std::fs::metadata(path) {
        hasher.write_u64(0x4649_4C45_0000_0001);
        hasher.write_u64(meta.len());
        if let Ok(mtime) = meta.modified()
            && let Ok(dur) = mtime.duration_since(UNIX_EPOCH)
        {
            hasher.write_u64(dur.as_secs());
            hasher.write_u32(dur.subsec_nanos());
        } else {
            hasher.write_u64(0);
            hasher.write_u32(0);
        }
    } else {
        hasher.write_u64(0);
    }
}

fn detect_normal_format(
    normal_ref: Option<&InputRef>,
    effective_ops: &HashMap<String, NodeOp>,
    node_map: &HashMap<&str, &NodeDef>,
) -> NormalFormat {
    let Some(root) = normal_ref else {
        return NormalFormat::Opengl;
    };
    let mut stack = vec![root.node.as_str()];
    let mut visited = HashSet::new();
    while let Some(id) = stack.pop() {
        if !visited.insert(id) {
            continue;
        }
        if let Some(NodeOp::HeightToNormal { format, .. }) = effective_ops.get(id) {
            return *format;
        }
        if let Some(def) = node_map.get(id) {
            for input in def.inputs.values() {
                stack.push(input.node.as_str());
            }
        }
    }
    NormalFormat::Opengl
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

    // Topological sort of all nodes reachable from PBR outputs (with strict cycle detection)
    let order = topo_sort_reachable(&roots, &node_map)?;
    let reachable_set: HashSet<&str> = order.iter().map(String::as_str).collect();

    // When `include_disconnected` is true, resolve each disconnected subgraph independently
    // best-effort so one invalid/cyclic disconnected island never suppresses valid ones.
    let all_order = if include_disconnected {
        let mut combined = order.clone();
        let mut added: HashSet<String> = order.iter().cloned().collect();
        for node in &graph.nodes {
            if added.contains(&node.id) {
                continue;
            }
            if let Ok(sub_order) = topo_sort_reachable(&[node.id.as_str()], &node_map) {
                for id in sub_order {
                    if added.insert(id.clone()) {
                        combined.push(id);
                    }
                }
            }
        }
        combined
    } else {
        order.clone()
    };

    let mut resolved_outputs: HashMap<String, NodeOutput> = HashMap::with_capacity(all_order.len());
    let mut effective_ops: HashMap<String, NodeOp> = HashMap::with_capacity(all_order.len());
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
            match resolve_node_op_with_params(node_def, &graph.exposed_params) {
                Ok(pair) => pair,
                Err(e) => {
                    if is_reachable {
                        return Err(e);
                    }
                    continue;
                }
            };

        // Compute deterministic content hash (folding external asset revisions & file mtime/len)
        let mut hasher = FnvHasher64::new();
        hasher.write_str(&op_json);
        hasher.write_u64(graph.seed);
        hasher.write_u32(res);
        match &effective_op {
            NodeOp::LiveImage {
                asset_id,
                fallback_path,
                ..
            } => {
                if let Some(ext) = external_assets.and_then(|m| m.get(asset_id)) {
                    hasher.write_u64(0x4C49_5645_0000_0001);
                    hasher.write_u64(ext.revision);
                    hasher.write_u32(ext.image.width);
                    hasher.write_u32(ext.image.height);
                } else if let Some(path) = fallback_path
                    && !path.is_empty()
                {
                    hash_file_metadata(&mut hasher, path);
                } else {
                    hasher.write_u64(0);
                }
            }
            NodeOp::BitmapInput { path } => {
                hash_file_metadata(&mut hasher, path);
            }
            _ => {}
        }
        for (slot, input_ref) in &node_def.inputs {
            hasher.write_str(slot);
            let up_hash = node_hashes.get(&input_ref.node).copied().unwrap_or(0);
            hasher.write_u64(up_hash);
            hasher.write_str(canonical_port(input_ref.port.as_deref()));
        }
        let content_hash = hasher.finish();
        node_hashes.insert(node_id.clone(), content_hash);
        effective_ops.insert(node_id.clone(), effective_op.clone());

        // Check persistent byte-bounded LRU content-hash cache first
        if let Some(c) = cache.as_deref_mut()
            && let Some(cached) = c.get_node(content_hash)
        {
            resolved_outputs.insert(node_id.clone(), cached);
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
                    c.insert_node(content_hash, output.clone());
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

    let normal_format =
        detect_normal_format(graph.outputs.normal.as_ref(), &effective_ops, &node_map);

    // Memoize quantitative torus seamlessness verification by `(base_color_hash, height_hash)`
    // inside `EvalCache` so tweaking downstream normal/roughness/ao skips `analyze_seams` (0 ms!).
    let output_channel_hash = |opt: Option<&InputRef>, default_tag: &str| -> u64 {
        let mut h = FnvHasher64::new();
        h.write_u32(res);
        match opt {
            Some(r) => {
                h.write_u64(1);
                h.write_u64(node_hashes.get(&r.node).copied().unwrap_or(0));
                h.write_str(canonical_port(r.port.as_deref()));
            }
            None => {
                h.write_u64(0);
                h.write_str(default_tag);
            }
        }
        h.finish()
    };
    let seam_key = (
        output_channel_hash(graph.outputs.base_color.as_ref(), "__default_bc__"),
        output_channel_hash(graph.outputs.height.as_ref(), "__default_h__"),
    );

    let (base_color_seam, height_seam) = if let Some(c) = cache.as_deref_mut()
        && let Some(cached_seams) = c.get_seams(seam_key)
    {
        cached_seams
    } else {
        let bc_img = base_color.to_image_f32()?;
        let h_img = height.to_image_f32()?;
        let (bc_rep, h_rep) = rayon::join(
            || analyze_seams(&bc_img, TileAxis::Both, false),
            || analyze_seams(&h_img, TileAxis::Both, false),
        );
        if let Some(c) = cache {
            c.insert_seams(seam_key, bc_rep.clone(), h_rep.clone());
        }
        (bc_rep, h_rep)
    };

    let eval_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let has_emissive = emissive.is_some();

    let mat = PbrMaterialSet {
        name: graph.name.clone(),
        resolution: res,
        seed: graph.seed,
        normal_format,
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
            total_nodes_evaluated: cache_hits + cache_misses,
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
