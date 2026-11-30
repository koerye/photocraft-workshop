use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{MatGraphError, Result};

/// Reference to an upstream node output, formatted in JSON as `"node_id"` or `"node_id.port"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InputRef {
    pub node: String,
    pub port: Option<String>,
}

impl InputRef {
    pub fn node(id: impl Into<String>) -> Self {
        Self {
            node: id.into(),
            port: None,
        }
    }

    pub fn port(id: impl Into<String>, port: impl Into<String>) -> Self {
        Self {
            node: id.into(),
            port: Some(port.into()),
        }
    }

    pub fn parse(s: &str) -> Self {
        if let Some((node, port)) = s.split_once('.') {
            Self {
                node: node.to_string(),
                port: Some(port.to_string()),
            }
        } else {
            Self {
                node: s.to_string(),
                port: None,
            }
        }
    }
}

impl From<&str> for InputRef {
    fn from(s: &str) -> Self {
        Self::parse(s)
    }
}

impl fmt::Display for InputRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.port {
            Some(p) => write!(f, "{}.{}", self.node, p),
            None => write!(f, "{}", self.node),
        }
    }
}

impl Serialize for InputRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for InputRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Ok(Self::parse(&s))
    }
}

/// Typed value for an exposed graph parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamValue {
    Float { value: f32 },
    Int { value: i64 },
    Bool { value: bool },
    Color { value: [f32; 4] },
}

/// Binds an exposed parameter to a specific node op field (dot-separated JSON path).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamBinding {
    pub node_id: String,
    /// Dot-separated field path inside the node's `op`, e.g. `"intensity"`, `"position"`, `"rgba"`.
    pub field: String,
    #[serde(default = "default_one")]
    pub scale: f32,
    #[serde(default)]
    pub bias: f32,
}

/// High-level parameter exposed by a material graph so an AI Agent or artist can tweak mood/wear/scale in 1 call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExposedParam {
    #[serde(default)]
    pub description: String,
    #[serde(flatten)]
    pub value: ParamValue,
    #[serde(default)]
    pub min: Option<f32>,
    #[serde(default)]
    pub max: Option<f32>,
    #[serde(default)]
    pub bindings: Vec<ParamBinding>,
}

/// Top-level Substance-Designer-class procedural PBR material DAG IR (human & AI-readable JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialGraph {
    pub name: String,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_resolution")]
    pub resolution: u32,
    #[serde(default)]
    pub exposed_params: BTreeMap<String, ExposedParam>,
    pub nodes: Vec<NodeDef>,
    pub outputs: PbrOutputMap,
}

impl MaterialGraph {
    pub fn from_json(json: &str) -> Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Update an exposed parameter value (validating type match and clamping numeric `min`/`max`).
    pub fn set_param(&mut self, name: &str, value: ParamValue) -> Result<()> {
        let param = self
            .exposed_params
            .get_mut(name)
            .ok_or_else(|| MatGraphError::UnknownParam(name.to_string()))?;
        let clamped = match (&param.value, value) {
            (ParamValue::Float { .. }, ParamValue::Float { value: mut v }) => {
                if let Some(lo) = param.min {
                    v = v.max(lo);
                }
                if let Some(hi) = param.max {
                    v = v.min(hi);
                }
                ParamValue::Float { value: v }
            }
            (ParamValue::Int { .. }, ParamValue::Int { value: mut v }) => {
                if let Some(lo) = param.min {
                    v = v.max(lo.ceil() as i64);
                }
                if let Some(hi) = param.max {
                    v = v.min(hi.floor() as i64);
                }
                ParamValue::Int { value: v }
            }
            (ParamValue::Bool { .. }, ParamValue::Bool { value: b }) => {
                ParamValue::Bool { value: b }
            }
            (ParamValue::Color { .. }, ParamValue::Color { value: c }) => {
                ParamValue::Color { value: c }
            }
            (expected, got) => {
                let kind = |pv: &ParamValue| match pv {
                    ParamValue::Float { .. } => "float",
                    ParamValue::Int { .. } => "int",
                    ParamValue::Bool { .. } => "bool",
                    ParamValue::Color { .. } => "color",
                };
                return Err(MatGraphError::InvalidParameter {
                    name: name.to_string(),
                    reason: format!("expected {} value, got {}", kind(expected), kind(&got)),
                });
            }
        };
        param.value = clamped;
        Ok(())
    }
}

/// Node definition inside `MaterialGraph`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeDef {
    pub id: String,
    pub op: NodeOp,
    #[serde(default)]
    pub inputs: BTreeMap<String, InputRef>,
}

impl NodeDef {
    pub fn new(id: impl Into<String>, op: NodeOp) -> Self {
        Self {
            id: id.into(),
            op,
            inputs: BTreeMap::new(),
        }
    }

    pub fn with_input(mut self, slot: impl Into<String>, src: impl Into<InputRef>) -> Self {
        self.inputs.insert(slot.into(), src.into());
        self
    }
}

/// PBR output slot bindings for a `MaterialGraph`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PbrOutputMap {
    pub base_color: Option<InputRef>,
    pub height: Option<InputRef>,
    pub normal: Option<InputRef>,
    pub roughness: Option<InputRef>,
    pub metallic: Option<InputRef>,
    pub ao: Option<InputRef>,
    pub emissive: Option<InputRef>,
}

// ---------- Node Option Enums ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    #[default]
    Disc,
    Square,
    Paraboloid,
    Bell,
    Capsule,
    Polygon,
    Star,
    Brick,
    Wave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GradientKind {
    #[default]
    Linear,
    Radial,
    Axial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TileShape {
    #[default]
    Brick,
    Square,
    Disc,
    Paraboloid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScatterBlendMode {
    #[default]
    Max,
    Add,
    Alpha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MultiWarpMode {
    #[default]
    Average,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SlopeBlurMode {
    #[default]
    Blur,
    Min,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BevelCornerMode {
    #[default]
    Round,
    Angular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Copy,
    Add,
    Subtract,
    Multiply,
    Screen,
    Overlay,
    Max,
    Min,
    SoftLight,
    Divide,
    SmoothMin,
    SmoothMax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SmoothCombineMode {
    #[default]
    Max,
    Min,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NormalFormat {
    #[default]
    Opengl,
    Directx,
}

// ---------- Defaults ----------

const fn default_seed() -> u64 {
    42
}
const fn default_resolution() -> u32 {
    512
}
const fn default_one() -> f32 {
    1.0
}
const fn default_half() -> f32 {
    0.5
}
const fn default_scale_4() -> f32 {
    4.0
}
const fn default_octaves() -> u32 {
    5
}
const fn default_lacunarity() -> f32 {
    2.0
}
const fn default_jitter() -> f32 {
    0.85
}
const fn default_shape_scale() -> f32 {
    0.8
}
const fn default_sides() -> u32 {
    6
}
const fn default_tile_count() -> u32 {
    4
}
const fn default_gap() -> f32 {
    0.06
}
const fn default_bevel_tile() -> f32 {
    0.12
}
const fn default_splatter_count() -> u32 {
    12
}
const fn default_splatter_radius() -> f32 {
    0.3
}
const fn default_warp_intensity() -> f32 {
    0.04
}
const fn default_multi_dirs() -> u32 {
    4
}
const fn default_slope_samples() -> u32 {
    12
}
const fn default_blur_radius() -> f32 {
    0.01
}
const fn default_bevel_distance() -> f32 {
    0.03
}
const fn default_edge_width() -> f32 {
    0.015
}
const fn default_edge_tol() -> f32 {
    0.08
}
const fn default_normal_strength() -> f32 {
    2.5
}
const fn default_ao_radius() -> f32 {
    0.04
}
const fn default_ao_directions() -> u32 {
    12
}
const fn default_ao_steps() -> u32 {
    8
}
const fn default_curv_radius() -> f32 {
    0.012
}
const fn default_roughness_base() -> f32 {
    0.55
}
const fn default_roughness_var() -> f32 {
    0.25
}
const fn default_roughness_min() -> f32 {
    0.08
}
const fn default_roughness_max() -> f32 {
    0.96
}
const fn default_contrast_hb() -> f32 {
    0.7
}
const fn default_detail_weight() -> f32 {
    0.65
}
const fn default_shared_wobble() -> f32 {
    0.025
}
const fn default_contact_gap() -> f32 {
    0.0025
}
const fn default_retreat_depth() -> f32 {
    0.018
}
const fn default_retreat_density() -> f32 {
    0.38
}
const fn default_contact_bevel() -> f32 {
    0.022
}
const fn default_corner_round() -> f32 {
    0.010
}
const fn default_tile_tilt() -> f32 {
    0.045
}
const fn default_height_random() -> f32 {
    0.06
}
const fn default_grout_height() -> f32 {
    0.10
}
const fn default_chisel_density() -> f32 {
    0.68
}
const fn default_corner_chips() -> u32 {
    2
}
const fn default_edge_chips() -> u32 {
    2
}
const fn default_chisel_width() -> f32 {
    0.16
}
const fn default_chisel_depth() -> f32 {
    0.24
}
const fn default_chisel_asym() -> f32 {
    0.72
}
const fn default_ridge_softness() -> f32 {
    0.009
}
const fn default_facet_irregularity() -> f32 {
    0.008
}
const fn default_compound_prob() -> f32 {
    0.40
}
const fn default_crack_density() -> f32 {
    0.36
}
const fn default_crack_width() -> f32 {
    0.011
}
const fn default_crack_depth() -> f32 {
    0.20
}
const fn default_crack_length() -> f32 {
    0.58
}
const fn default_mouth_flare() -> f32 {
    1.8
}
const fn default_shard_density() -> f32 {
    0.26
}
const fn default_shard_size() -> f32 {
    0.36
}
const fn default_shard_sink() -> f32 {
    0.055
}
const fn default_shard_tilt() -> f32 {
    0.085
}
const fn default_wind_angle() -> f32 {
    35.0
}
const fn default_drift_dist() -> f32 {
    0.18
}
const fn default_sand_elev() -> f32 {
    0.87
}
const fn default_source_thresh() -> f32 {
    0.34
}
const fn default_drift_decay() -> f32 {
    1.45
}
const fn default_occlusion_block() -> f32 {
    0.92
}
const fn default_lateral_spread() -> f32 {
    0.30
}
const fn default_cov_scale() -> f32 {
    0.055
}
const fn default_edge_crisp() -> f32 {
    0.68
}

/// Complete catalog of 32 Substance-Designer-class procedural nodes (all 100% periodic on Torus).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum NodeOp {
    // ===== Generators =====
    /// Periodic gradient-lattice FBM / ridged multifractal noise.
    PerlinNoise {
        #[serde(default = "default_scale_4")]
        scale_x: f32,
        #[serde(default = "default_scale_4")]
        scale_y: f32,
        #[serde(default = "default_octaves")]
        octaves: u32,
        #[serde(default = "default_half")]
        persistence: f32,
        #[serde(default = "default_lacunarity")]
        lacunarity: f32,
        #[serde(default)]
        seed: u64,
        #[serde(default)]
        ridged: bool,
    },
    /// Periodic Torus Voronoi cellular generator.
    /// Multi-port outputs: `f1` (default), `f2_minus_f1`, `edge_distance`, `cell_id`.
    VoronoiCells {
        #[serde(default = "default_scale_4")]
        scale_x: f32,
        #[serde(default = "default_scale_4")]
        scale_y: f32,
        #[serde(default = "default_jitter")]
        jitter: f32,
        #[serde(default)]
        seed: u64,
    },
    /// Deterministic high-frequency uniform white noise.
    WhiteNoise {
        #[serde(default)]
        seed: u64,
    },
    /// Parametric geometric shape generator.
    Shape {
        #[serde(default)]
        kind: ShapeKind,
        #[serde(default = "default_shape_scale")]
        scale: f32,
        #[serde(default = "default_sides")]
        sides: u32,
        #[serde(default)]
        rounding: f32,
        #[serde(default)]
        bevel: f32,
    },
    /// Periodic linear, radial, or axial gradient.
    Gradient {
        #[serde(default)]
        kind: GradientKind,
        #[serde(default)]
        angle_deg: f32,
        #[serde(default = "default_one")]
        tiling: f32,
    },
    /// Uniform scalar grayscale buffer.
    ConstantGray {
        #[serde(default = "default_half")]
        value: f32,
    },
    /// Uniform RGBA color buffer.
    ConstantColor {
        rgba: [f32; 4],
    },
    /// Load an external image file as a ColorBuf (resized to graph resolution).
    BitmapInput {
        path: String,
    },
    /// Live in-memory image linked from an interactive editor (e.g. PhotoCraft PS workspace),
    /// with an optional `fallback_path` PNG for portable headless CLI / JSON evaluation.
    LiveImage {
        asset_id: String,
        #[serde(default)]
        label: String,
        #[serde(default)]
        fallback_path: Option<String>,
    },

    // ===== Pattern & Scatter =====
    /// Procedural periodic brick/tile grid generator.
    /// Multi-port outputs: `height` (default), `cell_id`, `mask`.
    TileGenerator {
        #[serde(default = "default_tile_count")]
        count_x: u32,
        #[serde(default = "default_tile_count")]
        count_y: u32,
        #[serde(default)]
        offset_stagger: f32,
        #[serde(default = "default_gap")]
        gap_x: f32,
        #[serde(default = "default_gap")]
        gap_y: f32,
        #[serde(default = "default_bevel_tile")]
        bevel: f32,
        #[serde(default)]
        size_random: f32,
        #[serde(default)]
        pos_random: f32,
        #[serde(default)]
        rot_random_deg: f32,
        #[serde(default)]
        luma_random: f32,
        #[serde(default)]
        shape: TileShape,
        #[serde(default)]
        seed: u64,
    },
    /// Scatter an input `pattern` across a periodic `count_x × count_y` grid with optional
    /// `scale_map`, `rot_map`, and `mask_map` inputs.
    TileSampler {
        #[serde(default = "default_tile_count")]
        count_x: u32,
        #[serde(default = "default_tile_count")]
        count_y: u32,
        #[serde(default)]
        offset_stagger: f32,
        #[serde(default = "default_one")]
        scale: f32,
        #[serde(default)]
        size_random: f32,
        #[serde(default)]
        pos_random: f32,
        #[serde(default)]
        rot_random_deg: f32,
        #[serde(default)]
        luma_random: f32,
        #[serde(default = "default_half")]
        scale_map_strength: f32,
        #[serde(default = "default_one")]
        rot_map_strength: f32,
        #[serde(default = "default_half")]
        mask_threshold: f32,
        #[serde(default)]
        blend_mode: ScatterBlendMode,
        #[serde(default)]
        seed: u64,
    },
    /// Scatter an input `pattern` along circular rings (wraps periodically on Torus).
    SplatterCircular {
        #[serde(default = "default_splatter_count")]
        count: u32,
        #[serde(default = "default_splatter_radius")]
        radius: f32,
        #[serde(default = "default_shape_scale")]
        scale: f32,
        #[serde(default = "default_true")]
        rot_align: bool,
        #[serde(default)]
        rot_random_deg: f32,
        #[serde(default)]
        size_random: f32,
        #[serde(default)]
        luma_random: f32,
        #[serde(default = "default_rings")]
        rings: u32,
        #[serde(default)]
        seed: u64,
    },

    /// Analytic periodic shared-edge masonry layout generator with stable integer tile IDs
    /// (completely decoupled from height/luma competition), shared-edge smooth deformation,
    /// razor-tight contact stretches with sparse asymmetric local retreats, and per-tile planar tilt.
    ///
    /// Multi-port outputs: `height` (default), `mask`, `dist_to_edge`, `random_gray`,
    /// `random_slope`, `layout` (lossless `TileLayoutBuf`).
    TileContactLayout {
        #[serde(default = "default_tile_count")]
        count_x: u32,
        #[serde(default = "default_tile_count")]
        count_y: u32,
        #[serde(default)]
        offset_stagger: f32,
        #[serde(default = "default_shared_wobble")]
        shared_edge_wobble: f32,
        #[serde(default = "default_one")]
        shared_edge_freq: f32,
        #[serde(default = "default_contact_gap")]
        contact_gap: f32,
        #[serde(default = "default_retreat_depth")]
        retreat_depth: f32,
        #[serde(default = "default_retreat_density")]
        retreat_density: f32,
        #[serde(default = "default_contact_bevel")]
        bevel_width: f32,
        #[serde(default = "default_corner_round")]
        corner_round: f32,
        #[serde(default = "default_tile_tilt")]
        tilt_strength: f32,
        #[serde(default = "default_height_random")]
        height_random: f32,
        #[serde(default = "default_grout_height")]
        grout_height: f32,
        #[serde(default)]
        offset_x: f32,
        #[serde(default)]
        offset_y: f32,
        #[serde(default)]
        seed: u64,
    },
    /// ZBrush `TrimDynamic`-class asymmetric planar chisel bevels and corner wedge facets.
    /// Consumes `layout` (`TileLayoutBuf`) + `height` (`Gray`), constructing inclined chisel planes
    /// in unwrapped tile-local coordinates via anti-aliased `min(H, plane)` whose cheek planes exit
    /// naturally above `H` (zero clip-mask height steps!).
    ///
    /// Multi-port outputs: `height` (default), `facet_mask`, `ridge_mask`.
    PlanarChiselBevel {
        #[serde(default = "default_chisel_density")]
        chip_density: f32,
        #[serde(default = "default_corner_chips")]
        max_corner_chips: u32,
        #[serde(default = "default_edge_chips")]
        max_edge_chips: u32,
        #[serde(default = "default_chisel_width")]
        chip_width: f32,
        #[serde(default = "default_chisel_depth")]
        chip_depth: f32,
        #[serde(default = "default_chisel_asym")]
        asymmetry: f32,
        #[serde(default = "default_ridge_softness")]
        ridge_softness: f32,
        #[serde(default = "default_facet_irregularity")]
        irregularity: f32,
        #[serde(default = "default_compound_prob")]
        compound_prob: f32,
        #[serde(default)]
        seed: u64,
    },
    /// Edge-seeded local stone fractures (1–2 segment polylines starting at tile boundaries with
    /// widened entry V-mouth and tapered zero-width tip, max 1 primary crack per damaged brick)
    /// plus independent detached corner shards (secant cut with independent sink, tilt, and lips).
    ///
    /// Inputs: `layout` (`TileLayoutBuf`), `height` (`Gray`), optional `damage_weight` (`Gray`).
    /// Multi-port outputs: `height` (default), `crack_mask`, `shard_mask`, `lip_mask`.
    EdgeSeededFracture {
        #[serde(default = "default_crack_density")]
        crack_density: f32,
        #[serde(default = "default_crack_width")]
        crack_width: f32,
        #[serde(default = "default_crack_depth")]
        crack_depth: f32,
        #[serde(default = "default_crack_length")]
        crack_length: f32,
        #[serde(default = "default_mouth_flare")]
        mouth_flare: f32,
        #[serde(default = "default_shard_density")]
        shard_density: f32,
        #[serde(default = "default_shard_size")]
        shard_size: f32,
        #[serde(default = "default_shard_sink")]
        shard_sink: f32,
        #[serde(default = "default_shard_tilt")]
        shard_tilt: f32,
        #[serde(default)]
        seed: u64,
    },
    /// Physically directional downwind-occluded sand/snow/dust drift propagation on periodic Torus.
    /// Propagates candidate sand elevation `S` from macro upwind `sand_source` along `wind_angle_deg`,
    /// blocking incoming rays against taller `stone_height` barriers (forming crisp upwind hard edges)
    /// and decaying smoothly downwind (forming soft feathered tails). Un-supplied low crevices remain clean.
    ///
    /// Inputs: `stone_height` (`Gray`), `sand_source` (`Gray`), optional `sand_detail` (`Gray`).
    /// Multi-port outputs: `height` (default, `H_stone + T`), `sand_thickness`, `sand_coverage`.
    WindDriftBlend {
        #[serde(default = "default_wind_angle")]
        wind_angle_deg: f32,
        #[serde(default = "default_drift_dist")]
        max_distance: f32,
        #[serde(default = "default_sand_elev")]
        sand_elevation: f32,
        #[serde(default = "default_source_thresh")]
        source_threshold: f32,
        #[serde(default = "default_drift_decay")]
        decay_per_uv: f32,
        #[serde(default = "default_occlusion_block")]
        occlusion_block: f32,
        #[serde(default = "default_lateral_spread")]
        lateral_spread: f32,
        #[serde(default = "default_cov_scale")]
        coverage_scale: f32,
        #[serde(default = "default_edge_crisp")]
        edge_crispness: f32,
        #[serde(default)]
        detail_strength: f32,
    },

    // ===== Sculpt & Deform =====
    /// Displace `source` along `angle_deg` driven by `warp` grayscale height.
    DirectionalWarp {
        #[serde(default = "default_warp_intensity")]
        intensity: f32,
        #[serde(default)]
        angle_deg: f32,
    },
    /// Warp `source` along 2, 4, or 8 symmetric directions driven by `warp` map.
    MultiDirectionalWarp {
        #[serde(default = "default_warp_intensity")]
        intensity: f32,
        #[serde(default = "default_multi_dirs")]
        directions: u32,
        #[serde(default)]
        mode: MultiWarpMode,
        #[serde(default)]
        angle_offset_deg: f32,
    },
    /// Advect `source` along the gradient of `slope` height map (stone chipping, rock erosion).
    SlopeBlur {
        #[serde(default = "default_warp_intensity")]
        intensity: f32,
        #[serde(default = "default_slope_samples")]
        samples: u32,
        #[serde(default)]
        mode: SlopeBlurMode,
    },
    /// Separable periodic Torus Gaussian blur (`radius` in normalized UV units).
    Blur {
        #[serde(default = "default_blur_radius")]
        radius: f32,
    },
    /// Periodic Torus distance-field bevel (`distance` in normalized UV units).
    Bevel {
        #[serde(default = "default_bevel_distance")]
        distance: f32,
        #[serde(default)]
        smoothing: f32,
        #[serde(default)]
        corner_mode: BevelCornerMode,
        #[serde(default = "default_half")]
        threshold: f32,
    },
    /// Periodic Torus edge/outline extractor (`width` in normalized UV units).
    EdgeDetect {
        #[serde(default = "default_edge_width")]
        width: f32,
        #[serde(default)]
        roundness: f32,
        #[serde(default = "default_edge_tol")]
        tolerance: f32,
    },
    /// Periodic Torus connected-component analyzer on a thresholded mask.
    /// Multi-port outputs: `random_gray` (default), `gradient_x`, `gradient_y`, `random_slope`,
    /// `bbox_size`, `distance_to_edge`.
    FloodFill {
        #[serde(default = "default_half")]
        threshold: f32,
        #[serde(default)]
        seed: u64,
    },
    /// 2D affine UV transform with periodic Torus wrap.
    #[serde(rename = "transform_2d")]
    Transform2D {
        #[serde(default = "default_one")]
        scale_x: f32,
        #[serde(default = "default_one")]
        scale_y: f32,
        #[serde(default)]
        rotate_deg: f32,
        #[serde(default)]
        offset_x: f32,
        #[serde(default)]
        offset_y: f32,
    },

    // ===== Tone, Blend & Color =====
    /// Input/output remapping with gamma curve (operates on Gray or Color).
    Levels {
        #[serde(default)]
        in_low: f32,
        #[serde(default = "default_one")]
        in_high: f32,
        #[serde(default = "default_one")]
        gamma: f32,
        #[serde(default)]
        out_low: f32,
        #[serde(default = "default_one")]
        out_high: f32,
    },
    /// Substance Designer's #1 mask isolation operator (`position` & `contrast` in `[0..1]`).
    HistogramScan {
        #[serde(default = "default_half")]
        position: f32,
        #[serde(default = "default_half")]
        contrast: f32,
        #[serde(default)]
        invert_position: bool,
    },
    /// Remap values into a narrow window around `position` of total width `range`.
    HistogramRange {
        #[serde(default = "default_half")]
        range: f32,
        #[serde(default = "default_half")]
        position: f32,
    },
    /// Invert grayscale or RGB values (`1.0 - v`).
    Invert,
    /// Composite `fg` over `bg` using `mode`, `opacity`, and optional `mask`.
    Blend {
        #[serde(default)]
        mode: BlendMode,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Physically natural height-based blending of two layers (`height_a`, `height_b`, optional `color_a`, `color_b`).
    /// Multi-port outputs: `height` (default), `mask`, `color`.
    HeightBlend {
        #[serde(default)]
        height_offset: f32,
        #[serde(default = "default_contrast_hb")]
        contrast: f32,
    },
    /// Colorize grayscale input through perceptual multi-stop RGBA gradient.
    GradientMap {
        stops: Vec<(f32, [f32; 4])>,
    },
    /// Adjust hue (degrees), saturation delta (`-1..1`), and lightness delta (`-1..1`).
    HslAdjust {
        #[serde(default)]
        hue_deg: f32,
        #[serde(default)]
        saturation: f32,
        #[serde(default)]
        lightness: f32,
    },
    /// Unsharp mask sharpening on periodic Torus.
    Sharpen {
        #[serde(default = "default_half")]
        intensity: f32,
    },

    // ===== PBR Derivation =====
    /// Multi-scale Scharr tangent-space normal map generator.
    HeightToNormal {
        #[serde(default = "default_normal_strength")]
        strength: f32,
        #[serde(default)]
        format: NormalFormat,
        #[serde(default = "default_detail_weight")]
        detail_weight: f32,
    },
    /// Periodic Torus Horizon-Based Ambient Occlusion (HBAO).
    HeightToAo {
        #[serde(default = "default_ao_radius")]
        radius: f32,
        #[serde(default = "default_one")]
        strength: f32,
        #[serde(default = "default_ao_directions")]
        directions: u32,
        #[serde(default = "default_ao_steps")]
        steps: u32,
    },
    /// Multi-scale periodic surface curvature (`0.5` neutral, `>0.5` convex worn edge, `<0.5` concave crevice).
    HeightToCurvature {
        #[serde(default = "default_one")]
        strength: f32,
        #[serde(default = "default_curv_radius")]
        radius: f32,
    },
    /// Derive physically plausible PBR roughness map from height/wear map.
    RoughnessFromHeight {
        #[serde(default = "default_roughness_base")]
        base_roughness: f32,
        #[serde(default = "default_roughness_var")]
        variation: f32,
        #[serde(default)]
        invert: bool,
        #[serde(default = "default_roughness_min")]
        min_roughness: f32,
        #[serde(default = "default_roughness_max")]
        max_roughness: f32,
    },

    // ===== Pure-A Sculpted Strata, Curve, Directional Normal & Chisel/Fracture Ops =====
    /// Periodic rotated-anisotropic Laguerre-Voronoi affine-plane strata generator with exact
    /// sub-pixel analytic bisector one-sided steep cliff drops on the low-plate side.
    ///
    /// Optional inputs: `elevation_prior` (`Gray`), `warp_x` (`Gray`), `warp_y` (`Gray`).
    /// Multi-port outputs: `height` (default), `plate_id`, `cliff_wall`, `lip_dist`, `lip_drop`,
    /// `lip_dir_x`, `lip_dir_y` (where `lip_dir_x/y` encode `0.5 + 0.5 * unit_vec` pointing high -> low).
    PlanarVoronoiStrata {
        #[serde(default = "default_strata_count_x")]
        count_x: u32,
        #[serde(default = "default_strata_count_y")]
        count_y: u32,
        #[serde(default = "default_strata_stagger")]
        stagger: f32,
        #[serde(default = "default_strata_jitter")]
        jitter: f32,
        #[serde(default = "default_strata_angle")]
        angle_deg: f32,
        #[serde(default = "default_strata_elong")]
        elong_y: f32,
        #[serde(default = "default_strata_weight")]
        weight_random: f32,
        #[serde(default = "default_strata_warp")]
        warp_intensity: f32,
        #[serde(default = "default_strata_tier")]
        tier_snap: f32,
        #[serde(default = "default_strata_tier_steps")]
        tier_steps: f32,
        #[serde(default = "default_strata_h_rand")]
        height_random: f32,
        #[serde(default = "default_strata_tilt")]
        tilt_strength: f32,
        #[serde(default = "default_strata_wall_scale")]
        wall_scale: f32,
        #[serde(default = "default_strata_min_wall")]
        min_wall: f32,
        #[serde(default = "default_strata_max_wall")]
        max_wall: f32,
        #[serde(default = "default_strata_wall_gamma")]
        wall_gamma: f32,
        #[serde(default = "default_strata_lip_thresh")]
        lip_threshold: f32,
        #[serde(default = "default_strata_lip_round")]
        lip_rounding: f32,
        #[serde(default)]
        seed: u64,
    },
    /// Monotone piecewise spline / linear LUT curve remapping (operates on Gray or Color).
    Curve {
        #[serde(default = "default_curve_points")]
        points: Vec<[f32; 2]>,
        #[serde(default)]
        linear: bool,
    },
    /// Zero-drift C1 scalar SmoothMin / SmoothMax height combiner with exact coherent binary
    /// dominant-layer selection mask (`0.0 = a wins`, `1.0 = b wins`) so dual-layer geometry
    /// metadata (`plate_id`, `lip_dist`, `lip_drop`, `lip_dir_x/y`) can be selected without bleeding.
    ///
    /// Inputs: `a` (`Gray`), `b` (`Gray`).
    /// Multi-port outputs: `height` (default), `dominant_mask`.
    SmoothMinMax {
        #[serde(default)]
        mode: SmoothCombineMode,
        #[serde(default = "default_smooth_k")]
        smoothness: f32,
        #[serde(default)]
        b_offset: f32,
    },
    /// Directional projection `dot(N, L(azimuth_deg, elevation_deg))` from a tangent-space Normal map.
    /// Convention matches `HeightToNormal`: `+X` right, `+Y` up (OpenGL), `+Z` out; `azimuth_deg = 0` is `+X`,
    /// `90` is `+Y`, `145` is upper-left sun.
    NormalToSlope {
        #[serde(default = "default_slope_azimuth")]
        azimuth_deg: f32,
        #[serde(default = "default_slope_elevation")]
        elevation_deg: f32,
        #[serde(default)]
        format: NormalFormat,
        #[serde(default = "default_slope_low")]
        low: f32,
        #[serde(default = "default_slope_high")]
        high: f32,
        #[serde(default = "default_one")]
        gamma: f32,
    },
    /// Independent local analytical ZBrush TrimDynamic ridge & shoulder wedge bevels using
    /// zero-drift C1 positive-hinge subtraction (bit-for-bit identity at `strength == 0` and outside support).
    ///
    /// Strictly 3 inputs: `height` (`Gray`), `lip_dist` (`Gray`), `lip_drop` (`Gray`).
    /// Multi-port outputs: `height` (default), `facet_mask`.
    RidgeChiselBevel {
        #[serde(default = "default_one")]
        strength: f32,
        #[serde(default = "default_chisel_lip_w")]
        lip_bevel_width: f32,
        #[serde(default = "default_chisel_lip_slope")]
        lip_bevel_slope: f32,
        #[serde(default = "default_chisel_wedges")]
        wedge_count: u32,
        #[serde(default = "default_chisel_w_depth")]
        wedge_depth: f32,
        #[serde(default = "default_chisel_w_width")]
        wedge_width: f32,
        #[serde(default = "default_chisel_w_len")]
        wedge_length: f32,
        #[serde(default = "default_chisel_w_ang")]
        angle_deg: f32,
        #[serde(default = "default_chisel_w_ang_rnd")]
        angle_random_deg: f32,
        #[serde(default = "default_chisel_smooth")]
        smoothness: f32,
        #[serde(default = "default_chisel_seed")]
        seed: u64,
    },
    /// Independent high-stress cliff-lip-seeded branching fracture tracer with tapered groove width,
    /// endpoint-tapered asymmetric micro-step, and creamy sand-fill shoulder mask.
    ///
    /// Strictly 5 inputs: `height`, `lip_dist`, `lip_drop`, `lip_dir_x`, `lip_dir_y` (all `Gray`).
    /// Multi-port outputs: `height` (default), `crack_mask`, `sand_fill`.
    StressFractureTrace {
        #[serde(default = "default_one")]
        strength: f32,
        #[serde(default = "default_fracture_count")]
        crack_count: u32,
        #[serde(default = "default_fracture_min_drop")]
        min_lip_drop: f32,
        #[serde(default = "default_fracture_len")]
        crack_length: f32,
        #[serde(default = "default_fracture_w")]
        crack_width: f32,
        #[serde(default = "default_fracture_d")]
        crack_depth: f32,
        #[serde(default = "default_fracture_step")]
        step_amplitude: f32,
        #[serde(default = "default_fracture_branch")]
        branch_prob: f32,
        #[serde(default = "default_fracture_sand_w")]
        sand_width_scale: f32,
        #[serde(default = "default_fracture_seed")]
        seed: u64,
    },
}

const fn default_true() -> bool {
    true
}

const fn default_rings() -> u32 {
    1
}

const fn default_strata_count_x() -> u32 { 3 }
const fn default_strata_count_y() -> u32 { 2 }
const fn default_strata_stagger() -> f32 { 0.5 }
const fn default_strata_jitter() -> f32 { 0.76 }
const fn default_strata_angle() -> f32 { -15.0 }
const fn default_strata_elong() -> f32 { 0.38 }
const fn default_strata_weight() -> f32 { 0.032 }
const fn default_strata_warp() -> f32 { 0.036 }
const fn default_strata_tier() -> f32 { 0.42 }
const fn default_strata_tier_steps() -> f32 { 2.2 }
const fn default_strata_h_rand() -> f32 { 0.06 }
const fn default_strata_tilt() -> f32 { 0.22 }
const fn default_strata_wall_scale() -> f32 { 0.24 }
const fn default_strata_min_wall() -> f32 { 0.014 }
const fn default_strata_max_wall() -> f32 { 0.095 }
const fn default_strata_wall_gamma() -> f32 { 1.85 }
const fn default_strata_lip_thresh() -> f32 { 0.065 }
const fn default_strata_lip_round() -> f32 { 0.0065 }

fn default_curve_points() -> Vec<[f32; 2]> {
    vec![[0.0, 0.0], [1.0, 1.0]]
}

const fn default_smooth_k() -> f32 { 0.010 }

const fn default_slope_azimuth() -> f32 { 146.0 }
const fn default_slope_elevation() -> f32 { 30.0 }
const fn default_slope_low() -> f32 { 0.48 }
const fn default_slope_high() -> f32 { 0.80 }

const fn default_chisel_lip_w() -> f32 { 0.054 }
const fn default_chisel_lip_slope() -> f32 { 1.45 }
const fn default_chisel_wedges() -> u32 { 18 }
const fn default_chisel_w_depth() -> f32 { 0.042 }
const fn default_chisel_w_width() -> f32 { 0.042 }
const fn default_chisel_w_len() -> f32 { 0.105 }
const fn default_chisel_w_ang() -> f32 { -52.0 }
const fn default_chisel_w_ang_rnd() -> f32 { 24.0 }
const fn default_chisel_smooth() -> f32 { 0.0035 }
const fn default_chisel_seed() -> u64 { 420 }

const fn default_fracture_count() -> u32 { 9 }
const fn default_fracture_min_drop() -> f32 { 0.08 }
const fn default_fracture_len() -> f32 { 0.26 }
const fn default_fracture_w() -> f32 { 0.0032 }
const fn default_fracture_d() -> f32 { 0.026 }
const fn default_fracture_step() -> f32 { 0.014 }
const fn default_fracture_branch() -> f32 { 0.72 }
const fn default_fracture_sand_w() -> f32 { 2.4 }
const fn default_fracture_seed() -> u64 { 888 }
