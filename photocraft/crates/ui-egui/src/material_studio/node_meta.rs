//! Static Chinese metadata, port definitions, category colors, and factory helpers
//! for all 42 catalog / 43 total `craft_matgraph::NodeOp` variants and the 6 PBR output sink channels.

use craft_matgraph::{
    BevelCornerMode, BlendMode, GradientKind, InputRef, MultiWarpMode, NodeOp, NormalFormat,
    PbrOutputMap, ScatterBlendMode, ShapeKind, SlopeBlurMode, SmoothCombineMode, TileShape,
};
use egui::Color32;

/// Built-in procedural PBR material preset entry for the top toolbar selector.
#[derive(Clone, Copy, Debug)]
pub struct PresetInfo {
    pub slug: &'static str,
    pub label: &'static str,
}

/// Default preset loaded when opening the Material Studio for the first time.
pub const DEFAULT_PRESET: &str = "stylized_painted_tiles";

/// All 5 built-in showcase presets in display order.
pub const PRESETS: &[PresetInfo] = &[
    PresetInfo {
        slug: "stylized_painted_tiles",
        label: "手绘青灰砖块 (stylized_painted_tiles)",
    },
    PresetInfo {
        slug: "weathered_mossy_bricks",
        label: "风化苔藓砖墙 (weathered_mossy_bricks)",
    },
    PresetInfo {
        slug: "scifi_brushed_metal_panel",
        label: "科幻拉丝金属 (scifi_brushed_metal_panel)",
    },
    PresetInfo {
        slug: "stylized_cobblestone",
        label: "风格化石板路 (stylized_cobblestone)",
    },
    PresetInfo {
        slug: "aged_wood_planks",
        label: "做旧木板 (aged_wood_planks)",
    },
];

/// Look up the Chinese label for a preset slug.
pub fn preset_label(slug: &str) -> &'static str {
    if slug == "custom_ps_pbr" {
        return "PS 实时联动 PBR 材质";
    }
    PRESETS
        .iter()
        .find(|p| p.slug == slug)
        .map(|p| p.label)
        .unwrap_or("自定义材质图")
}

/// Visual Substance-Designer-style category for color-coding node headers and "+ 添加节点" submenus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeCategory {
    Generator,
    Pattern,
    Sculpt,
    Tone,
    Pbr,
    /// Bidirectional live image source linked from PhotoCraft PS (`NodeOp::LiveImage`).
    LiveBridge,
}

impl NodeCategory {
    pub const ALL: [NodeCategory; 5] = [
        NodeCategory::Generator,
        NodeCategory::Pattern,
        NodeCategory::Sculpt,
        NodeCategory::Tone,
        NodeCategory::Pbr,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NodeCategory::Generator => "生成器",
            NodeCategory::Pattern => "阵列与散布",
            NodeCategory::Sculpt => "雕刻与变形",
            NodeCategory::Tone => "调色与混合",
            NodeCategory::Pbr => "PBR 派生",
            NodeCategory::LiveBridge => "PS 联动源",
        }
    }

    pub fn header_color(self) -> Color32 {
        match self {
            NodeCategory::Generator => Color32::from_rgb(0x8C, 0x2D, 0x2D),
            NodeCategory::Pattern => Color32::from_rgb(0x8E, 0x62, 0x20),
            NodeCategory::Sculpt => Color32::from_rgb(0x26, 0x64, 0x73),
            NodeCategory::Tone => Color32::from_rgb(0x4E, 0x52, 0x58),
            NodeCategory::Pbr => Color32::from_rgb(0x33, 0x55, 0x8F),
            NodeCategory::LiveBridge => Color32::from_rgb(0x5E, 0x3E, 0x94),
        }
    }
}

/// Header color used for the rightmost PBR Output Sink cards.
pub const PBR_SINK_HEADER_COLOR: Color32 = Color32::from_rgb(0x23, 0x6E, 0x58);

/// Input slot descriptor for a node card.
#[derive(Clone, Copy, Debug)]
pub struct SlotMeta {
    pub key: &'static str,
    pub label: &'static str,
    pub required: bool,
    pub color_hint: bool,
}

/// Output port descriptor for a node card.
#[derive(Clone, Copy, Debug)]
pub struct PortMeta {
    pub key: &'static str,
    pub label: &'static str,
    pub is_default: bool,
    pub color_hint: bool,
}

const SLOTS_EMPTY: &[SlotMeta] = &[];
const SLOTS_INPUT: &[SlotMeta] = &[SlotMeta {
    key: "input",
    label: "输入",
    required: true,
    color_hint: false,
}];
const SLOTS_HEIGHT_INPUT: &[SlotMeta] = &[SlotMeta {
    key: "input",
    label: "高度输入",
    required: true,
    color_hint: false,
}];
const SLOTS_MASK_INPUT: &[SlotMeta] = &[SlotMeta {
    key: "input",
    label: "遮罩输入",
    required: true,
    color_hint: false,
}];
const SLOTS_PATTERN_ONLY: &[SlotMeta] = &[SlotMeta {
    key: "pattern",
    label: "图案",
    required: true,
    color_hint: false,
}];
const SLOTS_TILE_SAMPLER: &[SlotMeta] = &[
    SlotMeta { key: "pattern", label: "图案", required: true, color_hint: false },
    SlotMeta { key: "scale_map", label: "缩放图", required: false, color_hint: false },
    SlotMeta { key: "rot_map", label: "旋转图", required: false, color_hint: false },
    SlotMeta { key: "mask_map", label: "遮罩图", required: false, color_hint: false },
];
const SLOTS_WARP: &[SlotMeta] = &[
    SlotMeta { key: "source", label: "源图", required: true, color_hint: false },
    SlotMeta { key: "warp", label: "扭曲图", required: true, color_hint: false },
];
const SLOTS_SLOPE_BLUR: &[SlotMeta] = &[
    SlotMeta { key: "source", label: "源图", required: true, color_hint: false },
    SlotMeta { key: "slope", label: "斜率图", required: true, color_hint: false },
];
const SLOTS_BLEND: &[SlotMeta] = &[
    SlotMeta { key: "bg", label: "背景", required: true, color_hint: false },
    SlotMeta { key: "fg", label: "前景", required: true, color_hint: false },
    SlotMeta { key: "mask", label: "遮罩", required: false, color_hint: false },
];
const SLOTS_HEIGHT_BLEND: &[SlotMeta] = &[
    SlotMeta { key: "height_a", label: "高度 A", required: true, color_hint: false },
    SlotMeta { key: "height_b", label: "高度 B", required: true, color_hint: false },
    SlotMeta { key: "color_a", label: "色彩 A", required: false, color_hint: true },
    SlotMeta { key: "color_b", label: "色彩 B", required: false, color_hint: true },
];
const SLOTS_PLANAR_CHISEL: &[SlotMeta] = &[
    SlotMeta { key: "layout", label: "砖块拓扑", required: true, color_hint: false },
    SlotMeta { key: "height", label: "石面高度", required: true, color_hint: false },
];
const SLOTS_EDGE_FRACTURE: &[SlotMeta] = &[
    SlotMeta { key: "layout", label: "砖块拓扑", required: true, color_hint: false },
    SlotMeta { key: "height", label: "雕刻高度", required: true, color_hint: false },
    SlotMeta { key: "damage_weight", label: "破损权重", required: false, color_hint: false },
];
const SLOTS_WIND_DRIFT: &[SlotMeta] = &[
    SlotMeta { key: "stone_height", label: "石面高度", required: true, color_hint: false },
    SlotMeta { key: "sand_source", label: "供沙图", required: true, color_hint: false },
    SlotMeta { key: "sand_detail", label: "沙纹细节", required: false, color_hint: false },
];
const SLOTS_PLANAR_STRATA: &[SlotMeta] = &[
    SlotMeta { key: "elevation_prior", label: "高程先验", required: false, color_hint: false },
    SlotMeta { key: "warp_x", label: "X 扭曲", required: false, color_hint: false },
    SlotMeta { key: "warp_y", label: "Y 扭曲", required: false, color_hint: false },
];
const SLOTS_SMOOTH_MIN_MAX: &[SlotMeta] = &[
    SlotMeta { key: "a", label: "高度 A", required: true, color_hint: false },
    SlotMeta { key: "b", label: "高度 B", required: true, color_hint: false },
];
const SLOTS_NORMAL_INPUT: &[SlotMeta] = &[SlotMeta {
    key: "input",
    label: "法线输入",
    required: true,
    color_hint: true,
}];
const SLOTS_RIDGE_CHISEL: &[SlotMeta] = &[
    SlotMeta { key: "height", label: "高度输入", required: true, color_hint: false },
    SlotMeta { key: "lip_dist", label: "崖唇距离", required: true, color_hint: false },
    SlotMeta { key: "lip_drop", label: "崖唇落差", required: true, color_hint: false },
];
const SLOTS_STRESS_FRACTURE: &[SlotMeta] = &[
    SlotMeta { key: "height", label: "高度输入", required: true, color_hint: false },
    SlotMeta { key: "lip_dist", label: "崖唇距离", required: true, color_hint: false },
    SlotMeta { key: "lip_drop", label: "崖唇落差", required: true, color_hint: false },
    SlotMeta { key: "lip_dir_x", label: "崖唇方向 X", required: true, color_hint: false },
    SlotMeta { key: "lip_dir_y", label: "崖唇方向 Y", required: true, color_hint: false },
];

const PORTS_SINGLE_GRAY: &[PortMeta] = &[PortMeta {
    key: "out",
    label: "输出",
    is_default: true,
    color_hint: false,
}];
const PORTS_SINGLE_COLOR: &[PortMeta] = &[PortMeta {
    key: "out",
    label: "色彩输出",
    is_default: true,
    color_hint: true,
}];
const PORTS_NORMAL: &[PortMeta] = &[PortMeta {
    key: "out",
    label: "法线",
    is_default: true,
    color_hint: true,
}];
const PORTS_VORONOI: &[PortMeta] = &[
    PortMeta { key: "f1", label: "F1 距离", is_default: true, color_hint: false },
    PortMeta { key: "f2_minus_f1", label: "F2-F1", is_default: false, color_hint: false },
    PortMeta { key: "edge_distance", label: "边距", is_default: false, color_hint: false },
    PortMeta { key: "cell_id", label: "细胞 ID", is_default: false, color_hint: false },
];
const PORTS_TILE_GEN: &[PortMeta] = &[
    PortMeta { key: "height", label: "高度", is_default: true, color_hint: false },
    PortMeta { key: "cell_id", label: "单元 ID", is_default: false, color_hint: false },
    PortMeta { key: "mask", label: "遮罩", is_default: false, color_hint: false },
];
const PORTS_TILE_CONTACT: &[PortMeta] = &[
    PortMeta { key: "height", label: "高度", is_default: true, color_hint: false },
    PortMeta { key: "mask", label: "砖面遮罩", is_default: false, color_hint: false },
    PortMeta { key: "dist_to_edge", label: "边距", is_default: false, color_hint: false },
    PortMeta { key: "random_gray", label: "砖随机灰", is_default: false, color_hint: false },
    PortMeta { key: "random_slope", label: "砖斜面", is_default: false, color_hint: false },
    PortMeta { key: "layout", label: "砖块拓扑", is_default: false, color_hint: false },
];
const PORTS_PLANAR_CHISEL: &[PortMeta] = &[
    PortMeta { key: "height", label: "雕刻高度", is_default: true, color_hint: false },
    PortMeta { key: "facet_mask", label: "削面遮罩", is_default: false, color_hint: false },
    PortMeta { key: "ridge_mask", label: "折棱高光", is_default: false, color_hint: false },
];
const PORTS_EDGE_FRACTURE: &[PortMeta] = &[
    PortMeta { key: "height", label: "断口高度", is_default: true, color_hint: false },
    PortMeta { key: "crack_mask", label: "裂纹遮罩", is_default: false, color_hint: false },
    PortMeta { key: "shard_mask", label: "碎角遮罩", is_default: false, color_hint: false },
    PortMeta { key: "lip_mask", label: "断口亮棱", is_default: false, color_hint: false },
];
const PORTS_WIND_DRIFT: &[PortMeta] = &[
    PortMeta { key: "height", label: "最终高度", is_default: true, color_hint: false },
    PortMeta { key: "sand_thickness", label: "沙厚", is_default: false, color_hint: false },
    PortMeta { key: "sand_coverage", label: "沙覆盖率", is_default: false, color_hint: false },
];
const PORTS_FLOOD_FILL: &[PortMeta] = &[
    PortMeta { key: "random_gray", label: "随机灰度", is_default: true, color_hint: false },
    PortMeta { key: "gradient_x", label: "X 渐变", is_default: false, color_hint: false },
    PortMeta { key: "gradient_y", label: "Y 渐变", is_default: false, color_hint: false },
    PortMeta { key: "random_slope", label: "随机斜面", is_default: false, color_hint: false },
    PortMeta { key: "bbox_size", label: "包围尺寸", is_default: false, color_hint: false },
    PortMeta { key: "distance_to_edge", label: "边距", is_default: false, color_hint: false },
];
const PORTS_HEIGHT_BLEND: &[PortMeta] = &[
    PortMeta { key: "height", label: "混合高度", is_default: true, color_hint: false },
    PortMeta { key: "mask", label: "混合遮罩", is_default: false, color_hint: false },
    PortMeta { key: "color", label: "混合色彩", is_default: false, color_hint: true },
];
const PORTS_PLANAR_STRATA: &[PortMeta] = &[
    PortMeta { key: "height", label: "岩层高度", is_default: true, color_hint: false },
    PortMeta { key: "plate_id", label: "岩板 ID", is_default: false, color_hint: false },
    PortMeta { key: "cliff_wall", label: "陡壁遮罩", is_default: false, color_hint: false },
    PortMeta { key: "lip_dist", label: "崖唇距离", is_default: false, color_hint: false },
    PortMeta { key: "lip_drop", label: "崖唇落差", is_default: false, color_hint: false },
    PortMeta { key: "lip_dir_x", label: "崖唇方向 X", is_default: false, color_hint: false },
    PortMeta { key: "lip_dir_y", label: "崖唇方向 Y", is_default: false, color_hint: false },
];
const PORTS_SMOOTH_MIN_MAX: &[PortMeta] = &[
    PortMeta { key: "height", label: "平滑高度", is_default: true, color_hint: false },
    PortMeta { key: "dominant_mask", label: "占优层遮罩", is_default: false, color_hint: false },
];
const PORTS_RIDGE_CHISEL: &[PortMeta] = &[
    PortMeta { key: "height", label: "削切高度", is_default: true, color_hint: false },
    PortMeta { key: "facet_mask", label: "切面遮罩", is_default: false, color_hint: false },
];
const PORTS_STRESS_FRACTURE: &[PortMeta] = &[
    PortMeta { key: "height", label: "裂纹高度", is_default: true, color_hint: false },
    PortMeta { key: "crack_mask", label: "裂纹遮罩", is_default: false, color_hint: false },
    PortMeta { key: "sand_fill", label: "积沙肩带", is_default: false, color_hint: false },
];

/// Input slots accepted by a given `NodeOp`.
pub fn input_slots(op: &NodeOp) -> &'static [SlotMeta] {
    match op {
        NodeOp::PerlinNoise { .. }
        | NodeOp::VoronoiCells { .. }
        | NodeOp::WhiteNoise { .. }
        | NodeOp::Shape { .. }
        | NodeOp::Gradient { .. }
        | NodeOp::ConstantGray { .. }
        | NodeOp::ConstantColor { .. }
        | NodeOp::BitmapInput { .. }
        | NodeOp::LiveImage { .. }
        | NodeOp::TileGenerator { .. }
        | NodeOp::TileContactLayout { .. } => SLOTS_EMPTY,
        NodeOp::PlanarVoronoiStrata { .. } => SLOTS_PLANAR_STRATA,
        NodeOp::PlanarChiselBevel { .. } => SLOTS_PLANAR_CHISEL,
        NodeOp::EdgeSeededFracture { .. } => SLOTS_EDGE_FRACTURE,
        NodeOp::WindDriftBlend { .. } => SLOTS_WIND_DRIFT,
        NodeOp::RidgeChiselBevel { .. } => SLOTS_RIDGE_CHISEL,
        NodeOp::StressFractureTrace { .. } => SLOTS_STRESS_FRACTURE,
        NodeOp::TileSampler { .. } => SLOTS_TILE_SAMPLER,
        NodeOp::SplatterCircular { .. } => SLOTS_PATTERN_ONLY,
        NodeOp::DirectionalWarp { .. } | NodeOp::MultiDirectionalWarp { .. } => SLOTS_WARP,
        NodeOp::SlopeBlur { .. } => SLOTS_SLOPE_BLUR,
        NodeOp::FloodFill { .. } => SLOTS_MASK_INPUT,
        NodeOp::Blend { .. } => SLOTS_BLEND,
        NodeOp::SmoothMinMax { .. } => SLOTS_SMOOTH_MIN_MAX,
        NodeOp::HeightBlend { .. } => SLOTS_HEIGHT_BLEND,
        NodeOp::NormalToSlope { .. } => SLOTS_NORMAL_INPUT,
        NodeOp::HeightToNormal { .. }
        | NodeOp::HeightToAo { .. }
        | NodeOp::HeightToCurvature { .. }
        | NodeOp::RoughnessFromHeight { .. } => SLOTS_HEIGHT_INPUT,
        NodeOp::Blur { .. }
        | NodeOp::Bevel { .. }
        | NodeOp::EdgeDetect { .. }
        | NodeOp::Transform2D { .. }
        | NodeOp::Levels { .. }
        | NodeOp::Curve { .. }
        | NodeOp::HistogramScan { .. }
        | NodeOp::HistogramRange { .. }
        | NodeOp::Invert
        | NodeOp::GradientMap { .. }
        | NodeOp::HslAdjust { .. }
        | NodeOp::Sharpen { .. } => SLOTS_INPUT,
    }
}

/// Output ports produced by a given `NodeOp` (exhaustive over all 43 `NodeOp` variants).
pub fn output_ports(op: &NodeOp) -> &'static [PortMeta] {
    match op {
        NodeOp::VoronoiCells { .. } => PORTS_VORONOI,
        NodeOp::PlanarVoronoiStrata { .. } => PORTS_PLANAR_STRATA,
        NodeOp::TileGenerator { .. } => PORTS_TILE_GEN,
        NodeOp::TileContactLayout { .. } => PORTS_TILE_CONTACT,
        NodeOp::PlanarChiselBevel { .. } => PORTS_PLANAR_CHISEL,
        NodeOp::EdgeSeededFracture { .. } => PORTS_EDGE_FRACTURE,
        NodeOp::WindDriftBlend { .. } => PORTS_WIND_DRIFT,
        NodeOp::RidgeChiselBevel { .. } => PORTS_RIDGE_CHISEL,
        NodeOp::StressFractureTrace { .. } => PORTS_STRESS_FRACTURE,
        NodeOp::FloodFill { .. } => PORTS_FLOOD_FILL,
        NodeOp::HeightBlend { .. } => PORTS_HEIGHT_BLEND,
        NodeOp::SmoothMinMax { .. } => PORTS_SMOOTH_MIN_MAX,
        NodeOp::ConstantColor { .. }
        | NodeOp::BitmapInput { .. }
        | NodeOp::LiveImage { .. }
        | NodeOp::GradientMap { .. } => PORTS_SINGLE_COLOR,
        NodeOp::HeightToNormal { .. } => PORTS_NORMAL,
        NodeOp::PerlinNoise { .. }
        | NodeOp::WhiteNoise { .. }
        | NodeOp::Shape { .. }
        | NodeOp::Gradient { .. }
        | NodeOp::ConstantGray { .. }
        | NodeOp::TileSampler { .. }
        | NodeOp::SplatterCircular { .. }
        | NodeOp::DirectionalWarp { .. }
        | NodeOp::MultiDirectionalWarp { .. }
        | NodeOp::SlopeBlur { .. }
        | NodeOp::Blur { .. }
        | NodeOp::Bevel { .. }
        | NodeOp::EdgeDetect { .. }
        | NodeOp::Transform2D { .. }
        | NodeOp::Levels { .. }
        | NodeOp::Curve { .. }
        | NodeOp::HistogramScan { .. }
        | NodeOp::HistogramRange { .. }
        | NodeOp::Invert
        | NodeOp::Blend { .. }
        | NodeOp::HslAdjust { .. }
        | NodeOp::Sharpen { .. }
        | NodeOp::HeightToAo { .. }
        | NodeOp::HeightToCurvature { .. }
        | NodeOp::NormalToSlope { .. }
        | NodeOp::RoughnessFromHeight { .. } => PORTS_SINGLE_GRAY,
    }
}

/// Default output port name for `op`.
pub fn default_output_port(op: &NodeOp) -> &'static str {
    output_ports(op)
        .iter()
        .find(|p| p.is_default)
        .map(|p| p.key)
        .unwrap_or("out")
}

/// Category of `op`.
pub fn category_of(op: &NodeOp) -> NodeCategory {
    match op {
        NodeOp::PerlinNoise { .. }
        | NodeOp::VoronoiCells { .. }
        | NodeOp::PlanarVoronoiStrata { .. }
        | NodeOp::WhiteNoise { .. }
        | NodeOp::Shape { .. }
        | NodeOp::Gradient { .. }
        | NodeOp::ConstantGray { .. }
        | NodeOp::ConstantColor { .. }
        | NodeOp::BitmapInput { .. } => NodeCategory::Generator,
        NodeOp::TileGenerator { .. }
        | NodeOp::TileContactLayout { .. }
        | NodeOp::TileSampler { .. }
        | NodeOp::SplatterCircular { .. } => NodeCategory::Pattern,
        NodeOp::PlanarChiselBevel { .. }
        | NodeOp::EdgeSeededFracture { .. }
        | NodeOp::WindDriftBlend { .. }
        | NodeOp::RidgeChiselBevel { .. }
        | NodeOp::StressFractureTrace { .. }
        | NodeOp::DirectionalWarp { .. }
        | NodeOp::MultiDirectionalWarp { .. }
        | NodeOp::SlopeBlur { .. }
        | NodeOp::Blur { .. }
        | NodeOp::Bevel { .. }
        | NodeOp::EdgeDetect { .. }
        | NodeOp::FloodFill { .. }
        | NodeOp::Transform2D { .. } => NodeCategory::Sculpt,
        NodeOp::Levels { .. }
        | NodeOp::Curve { .. }
        | NodeOp::HistogramScan { .. }
        | NodeOp::HistogramRange { .. }
        | NodeOp::Invert
        | NodeOp::Blend { .. }
        | NodeOp::SmoothMinMax { .. }
        | NodeOp::HeightBlend { .. }
        | NodeOp::GradientMap { .. }
        | NodeOp::HslAdjust { .. }
        | NodeOp::Sharpen { .. } => NodeCategory::Tone,
        NodeOp::HeightToNormal { .. }
        | NodeOp::HeightToAo { .. }
        | NodeOp::HeightToCurvature { .. }
        | NodeOp::NormalToSlope { .. }
        | NodeOp::RoughnessFromHeight { .. } => NodeCategory::Pbr,
        NodeOp::LiveImage { .. } => NodeCategory::LiveBridge,
    }
}

/// Concise Chinese display title for `op`.
pub fn op_title(op: &NodeOp) -> &'static str {
    match op {
        NodeOp::PerlinNoise { .. } => "柏林噪声",
        NodeOp::VoronoiCells { .. } => "泰森多边形",
        NodeOp::PlanarVoronoiStrata { .. } => "平面断层岩板",
        NodeOp::WhiteNoise { .. } => "白噪声",
        NodeOp::Shape { .. } => "基础形状",
        NodeOp::Gradient { .. } => "渐变",
        NodeOp::ConstantGray { .. } => "单色灰度",
        NodeOp::ConstantColor { .. } => "单色色彩",
        NodeOp::BitmapInput { .. } => "位图输入",
        NodeOp::LiveImage { .. } => "PS 图像源",
        NodeOp::TileGenerator { .. } => "平铺生成器",
        NodeOp::TileContactLayout { .. } => "共享边砖布局",
        NodeOp::TileSampler { .. } => "平铺采样器",
        NodeOp::SplatterCircular { .. } => "环形散布",
        NodeOp::PlanarChiselBevel { .. } => "平面凿角",
        NodeOp::EdgeSeededFracture { .. } => "边缘裂纹与碎角",
        NodeOp::WindDriftBlend { .. } => "风吹积沙传播",
        NodeOp::RidgeChiselBevel { .. } => "山脊楔面平切",
        NodeOp::StressFractureTrace { .. } => "崖唇应力裂纹",
        NodeOp::DirectionalWarp { .. } => "方向扭曲",
        NodeOp::MultiDirectionalWarp { .. } => "多向扭曲",
        NodeOp::SlopeBlur { .. } => "斜坡模糊",
        NodeOp::Blur { .. } => "高斯模糊",
        NodeOp::Bevel { .. } => "倒角",
        NodeOp::EdgeDetect { .. } => "边缘检测",
        NodeOp::FloodFill { .. } => "区域填充",
        NodeOp::Transform2D { .. } => "2D 变换",
        NodeOp::Levels { .. } => "色阶",
        NodeOp::Curve { .. } => "曲线 Curve",
        NodeOp::HistogramScan { .. } => "直方图扫描",
        NodeOp::HistogramRange { .. } => "直方图范围",
        NodeOp::Invert => "反相",
        NodeOp::Blend { .. } => "混合 Blend",
        NodeOp::SmoothMinMax { .. } => "平滑极值合成",
        NodeOp::HeightBlend { .. } => "高度混合",
        NodeOp::GradientMap { .. } => "渐变映射",
        NodeOp::HslAdjust { .. } => "HSL 调整",
        NodeOp::Sharpen { .. } => "锐化",
        NodeOp::HeightToNormal { .. } => "高度转法线",
        NodeOp::HeightToAo { .. } => "高度转 AO",
        NodeOp::HeightToCurvature { .. } => "高度转曲率",
        NodeOp::NormalToSlope { .. } => "法线定向坡面",
        NodeOp::RoughnessFromHeight { .. } => "高度转粗糙度",
    }
}

/// Effective card/inspector title for `op` (uses custom `label` on `NodeOp::LiveImage`).
pub fn node_display_title(op: &NodeOp) -> &str {
    if let NodeOp::LiveImage { label, .. } = op
        && !label.is_empty()
    {
        return label.as_str();
    }
    op_title(op)
}

/// Catalog enum of all 42 user-creatable node types (43 total with `LiveImage`) for the "+ 添加节点 ▾" menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpKind {
    // Generator (9)
    PerlinNoise,
    VoronoiCells,
    PlanarVoronoiStrata,
    WhiteNoise,
    Shape,
    Gradient,
    ConstantGray,
    ConstantColor,
    BitmapInput,
    // Pattern (4)
    TileGenerator,
    TileContactLayout,
    TileSampler,
    SplatterCircular,
    // Sculpt (13)
    PlanarChiselBevel,
    EdgeSeededFracture,
    WindDriftBlend,
    RidgeChiselBevel,
    StressFractureTrace,
    DirectionalWarp,
    MultiDirectionalWarp,
    SlopeBlur,
    Blur,
    Bevel,
    EdgeDetect,
    FloodFill,
    Transform2D,
    // Tone (11)
    Levels,
    Curve,
    HistogramScan,
    HistogramRange,
    Invert,
    Blend,
    SmoothMinMax,
    HeightBlend,
    GradientMap,
    HslAdjust,
    Sharpen,
    // PBR (5)
    HeightToNormal,
    HeightToAo,
    HeightToCurvature,
    NormalToSlope,
    RoughnessFromHeight,
}

impl OpKind {
    /// All 42 node kinds in catalog order.
    pub const ALL: [OpKind; 42] = [
        OpKind::PerlinNoise,
        OpKind::VoronoiCells,
        OpKind::PlanarVoronoiStrata,
        OpKind::WhiteNoise,
        OpKind::Shape,
        OpKind::Gradient,
        OpKind::ConstantGray,
        OpKind::ConstantColor,
        OpKind::BitmapInput,
        OpKind::TileGenerator,
        OpKind::TileContactLayout,
        OpKind::TileSampler,
        OpKind::SplatterCircular,
        OpKind::PlanarChiselBevel,
        OpKind::EdgeSeededFracture,
        OpKind::WindDriftBlend,
        OpKind::RidgeChiselBevel,
        OpKind::StressFractureTrace,
        OpKind::DirectionalWarp,
        OpKind::MultiDirectionalWarp,
        OpKind::SlopeBlur,
        OpKind::Blur,
        OpKind::Bevel,
        OpKind::EdgeDetect,
        OpKind::FloodFill,
        OpKind::Transform2D,
        OpKind::Levels,
        OpKind::Curve,
        OpKind::HistogramScan,
        OpKind::HistogramRange,
        OpKind::Invert,
        OpKind::Blend,
        OpKind::SmoothMinMax,
        OpKind::HeightBlend,
        OpKind::GradientMap,
        OpKind::HslAdjust,
        OpKind::Sharpen,
        OpKind::HeightToNormal,
        OpKind::HeightToAo,
        OpKind::HeightToCurvature,
        OpKind::NormalToSlope,
        OpKind::RoughnessFromHeight,
    ];

    pub fn category(self) -> NodeCategory {
        match self {
            OpKind::PerlinNoise
            | OpKind::VoronoiCells
            | OpKind::PlanarVoronoiStrata
            | OpKind::WhiteNoise
            | OpKind::Shape
            | OpKind::Gradient
            | OpKind::ConstantGray
            | OpKind::ConstantColor
            | OpKind::BitmapInput => NodeCategory::Generator,
            OpKind::TileGenerator
            | OpKind::TileContactLayout
            | OpKind::TileSampler
            | OpKind::SplatterCircular => {
                NodeCategory::Pattern
            }
            OpKind::PlanarChiselBevel
            | OpKind::EdgeSeededFracture
            | OpKind::WindDriftBlend
            | OpKind::RidgeChiselBevel
            | OpKind::StressFractureTrace
            | OpKind::DirectionalWarp
            | OpKind::MultiDirectionalWarp
            | OpKind::SlopeBlur
            | OpKind::Blur
            | OpKind::Bevel
            | OpKind::EdgeDetect
            | OpKind::FloodFill
            | OpKind::Transform2D => NodeCategory::Sculpt,
            OpKind::Levels
            | OpKind::Curve
            | OpKind::HistogramScan
            | OpKind::HistogramRange
            | OpKind::Invert
            | OpKind::Blend
            | OpKind::SmoothMinMax
            | OpKind::HeightBlend
            | OpKind::GradientMap
            | OpKind::HslAdjust
            | OpKind::Sharpen => NodeCategory::Tone,
            OpKind::HeightToNormal
            | OpKind::HeightToAo
            | OpKind::HeightToCurvature
            | OpKind::NormalToSlope
            | OpKind::RoughnessFromHeight => NodeCategory::Pbr,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OpKind::PerlinNoise => "柏林噪声 (PerlinNoise)",
            OpKind::VoronoiCells => "泰森多边形 (VoronoiCells)",
            OpKind::PlanarVoronoiStrata => "平面断层岩板 (PlanarVoronoiStrata)",
            OpKind::WhiteNoise => "白噪声 (WhiteNoise)",
            OpKind::Shape => "基础形状 (Shape)",
            OpKind::Gradient => "渐变 (Gradient)",
            OpKind::ConstantGray => "单色灰度 (ConstantGray)",
            OpKind::ConstantColor => "单色色彩 (ConstantColor)",
            OpKind::BitmapInput => "位图输入 (BitmapInput)",
            OpKind::TileGenerator => "平铺生成器 (TileGenerator)",
            OpKind::TileContactLayout => "共享边砖布局 (TileContactLayout)",
            OpKind::TileSampler => "平铺采样器 (TileSampler)",
            OpKind::SplatterCircular => "环形散布 (SplatterCircular)",
            OpKind::PlanarChiselBevel => "平面凿角 (PlanarChiselBevel)",
            OpKind::EdgeSeededFracture => "边缘裂纹与碎角 (EdgeSeededFracture)",
            OpKind::WindDriftBlend => "风吹积沙传播 (WindDriftBlend)",
            OpKind::RidgeChiselBevel => "山脊楔面平切 (RidgeChiselBevel)",
            OpKind::StressFractureTrace => "崖唇应力裂纹 (StressFractureTrace)",
            OpKind::DirectionalWarp => "方向扭曲 (DirectionalWarp)",
            OpKind::MultiDirectionalWarp => "多向扭曲 (MultiDirectionalWarp)",
            OpKind::SlopeBlur => "斜坡模糊 (SlopeBlur)",
            OpKind::Blur => "模糊 (Blur)",
            OpKind::Bevel => "倒角 (Bevel)",
            OpKind::EdgeDetect => "边缘检测 (EdgeDetect)",
            OpKind::FloodFill => "区域填充 (FloodFill)",
            OpKind::Transform2D => "2D 变换 (Transform2D)",
            OpKind::Levels => "色阶 (Levels)",
            OpKind::Curve => "曲线 (Curve)",
            OpKind::HistogramScan => "直方图扫描 (HistogramScan)",
            OpKind::HistogramRange => "直方图范围 (HistogramRange)",
            OpKind::Invert => "反相 (Invert)",
            OpKind::Blend => "混合 (Blend)",
            OpKind::SmoothMinMax => "平滑极值合成 (SmoothMinMax)",
            OpKind::HeightBlend => "高度混合 (HeightBlend)",
            OpKind::GradientMap => "渐变映射 (GradientMap)",
            OpKind::HslAdjust => "HSL 调整 (HslAdjust)",
            OpKind::Sharpen => "锐化 (Sharpen)",
            OpKind::HeightToNormal => "高度转法线 (HeightToNormal)",
            OpKind::HeightToAo => "高度转 AO (HeightToAo)",
            OpKind::HeightToCurvature => "高度转曲率 (HeightToCurvature)",
            OpKind::NormalToSlope => "法线定向坡面 (NormalToSlope)",
            OpKind::RoughnessFromHeight => "高度转粗糙度 (RoughnessFromHeight)",
        }
    }

    pub fn id_prefix(self) -> &'static str {
        match self {
            OpKind::PerlinNoise => "perlin",
            OpKind::VoronoiCells => "voronoi",
            OpKind::PlanarVoronoiStrata => "strata",
            OpKind::WhiteNoise => "white_noise",
            OpKind::Shape => "shape",
            OpKind::Gradient => "gradient",
            OpKind::ConstantGray => "const_gray",
            OpKind::ConstantColor => "const_color",
            OpKind::BitmapInput => "bitmap",
            OpKind::TileGenerator => "tile_gen",
            OpKind::TileContactLayout => "tile_contact",
            OpKind::TileSampler => "tile_sampler",
            OpKind::SplatterCircular => "splatter",
            OpKind::PlanarChiselBevel => "planar_chisel",
            OpKind::EdgeSeededFracture => "edge_fracture",
            OpKind::WindDriftBlend => "wind_drift",
            OpKind::RidgeChiselBevel => "ridge_chisel",
            OpKind::StressFractureTrace => "stress_fracture",
            OpKind::DirectionalWarp => "dir_warp",
            OpKind::MultiDirectionalWarp => "multi_warp",
            OpKind::SlopeBlur => "slope_blur",
            OpKind::Blur => "blur",
            OpKind::Bevel => "bevel",
            OpKind::EdgeDetect => "edge_detect",
            OpKind::FloodFill => "flood_fill",
            OpKind::Transform2D => "transform_2d",
            OpKind::Levels => "levels",
            OpKind::Curve => "curve",
            OpKind::HistogramScan => "hist_scan",
            OpKind::HistogramRange => "hist_range",
            OpKind::Invert => "invert",
            OpKind::Blend => "blend",
            OpKind::SmoothMinMax => "smooth_minmax",
            OpKind::HeightBlend => "height_blend",
            OpKind::GradientMap => "grad_map",
            OpKind::HslAdjust => "hsl",
            OpKind::Sharpen => "sharpen",
            OpKind::HeightToNormal => "normal",
            OpKind::HeightToAo => "ao",
            OpKind::HeightToCurvature => "curvature",
            OpKind::NormalToSlope => "normal_slope",
            OpKind::RoughnessFromHeight => "roughness",
        }
    }

    pub fn default_op(self) -> NodeOp {
        match self {
            OpKind::PerlinNoise => NodeOp::PerlinNoise {
                scale_x: 4.0,
                scale_y: 4.0,
                octaves: 5,
                persistence: 0.5,
                lacunarity: 2.0,
                seed: 1,
                ridged: false,
            },
            OpKind::VoronoiCells => NodeOp::VoronoiCells {
                scale_x: 4.0,
                scale_y: 4.0,
                jitter: 0.85,
                seed: 1,
            },
            OpKind::PlanarVoronoiStrata => NodeOp::PlanarVoronoiStrata {
                count_x: 3,
                count_y: 2,
                stagger: 0.5,
                jitter: 0.76,
                angle_deg: -15.0,
                elong_y: 0.38,
                weight_random: 0.032,
                warp_intensity: 0.036,
                tier_snap: 0.42,
                tier_steps: 2.2,
                height_random: 0.06,
                tilt_strength: 0.22,
                wall_scale: 0.24,
                min_wall: 0.014,
                max_wall: 0.095,
                wall_gamma: 1.85,
                lip_threshold: 0.065,
                lip_rounding: 0.0065,
                seed: 101,
            },
            OpKind::WhiteNoise => NodeOp::WhiteNoise { seed: 1 },
            OpKind::Shape => NodeOp::Shape {
                kind: ShapeKind::Disc,
                scale: 0.8,
                sides: 6,
                rounding: 0.0,
                bevel: 0.0,
            },
            OpKind::Gradient => NodeOp::Gradient {
                kind: GradientKind::Linear,
                angle_deg: 0.0,
                tiling: 1.0,
            },
            OpKind::ConstantGray => NodeOp::ConstantGray { value: 0.5 },
            OpKind::ConstantColor => NodeOp::ConstantColor {
                rgba: [0.55, 0.62, 0.68, 1.0],
            },
            OpKind::BitmapInput => NodeOp::BitmapInput {
                path: String::new(),
            },
            OpKind::TileGenerator => NodeOp::TileGenerator {
                count_x: 4,
                count_y: 4,
                offset_stagger: 0.5,
                gap_x: 0.05,
                gap_y: 0.05,
                bevel: 0.12,
                size_random: 0.0,
                pos_random: 0.0,
                rot_random_deg: 0.0,
                luma_random: 0.15,
                shape: TileShape::Brick,
                seed: 1,
            },
            OpKind::TileContactLayout => NodeOp::TileContactLayout {
                count_x: 6,
                count_y: 6,
                offset_stagger: 0.0,
                shared_edge_wobble: 0.025,
                shared_edge_freq: 1.0,
                contact_gap: 0.0025,
                retreat_depth: 0.018,
                retreat_density: 0.38,
                bevel_width: 0.022,
                corner_round: 0.010,
                tilt_strength: 0.045,
                height_random: 0.06,
                grout_height: 0.10,
                offset_x: 0.0,
                offset_y: 0.0,
                seed: 1,
            },
            OpKind::TileSampler => NodeOp::TileSampler {
                count_x: 4,
                count_y: 4,
                offset_stagger: 0.5,
                scale: 1.0,
                size_random: 0.1,
                pos_random: 0.1,
                rot_random_deg: 15.0,
                luma_random: 0.15,
                scale_map_strength: 0.5,
                rot_map_strength: 1.0,
                mask_threshold: 0.5,
                blend_mode: ScatterBlendMode::Max,
                seed: 1,
            },
            OpKind::SplatterCircular => NodeOp::SplatterCircular {
                count: 12,
                radius: 0.3,
                scale: 0.25,
                rot_align: true,
                rot_random_deg: 0.0,
                size_random: 0.1,
                luma_random: 0.1,
                rings: 1,
                seed: 1,
            },
            OpKind::PlanarChiselBevel => NodeOp::PlanarChiselBevel {
                chip_density: 0.68,
                max_corner_chips: 2,
                max_edge_chips: 2,
                chip_width: 0.16,
                chip_depth: 0.24,
                asymmetry: 0.72,
                ridge_softness: 0.009,
                irregularity: 0.008,
                compound_prob: 0.40,
                seed: 1,
            },
            OpKind::EdgeSeededFracture => NodeOp::EdgeSeededFracture {
                crack_density: 0.36,
                crack_width: 0.011,
                crack_depth: 0.20,
                crack_length: 0.58,
                mouth_flare: 1.8,
                shard_density: 0.26,
                shard_size: 0.36,
                shard_sink: 0.055,
                shard_tilt: 0.085,
                seed: 1,
            },
            OpKind::WindDriftBlend => NodeOp::WindDriftBlend {
                wind_angle_deg: 35.0,
                max_distance: 0.18,
                sand_elevation: 0.87,
                source_threshold: 0.34,
                decay_per_uv: 1.45,
                occlusion_block: 0.92,
                lateral_spread: 0.30,
                coverage_scale: 0.055,
                edge_crispness: 0.68,
                detail_strength: 0.025,
            },
            OpKind::RidgeChiselBevel => NodeOp::RidgeChiselBevel {
                strength: 1.0,
                lip_bevel_width: 0.045,
                lip_bevel_slope: 1.45,
                wedge_count: 14,
                wedge_depth: 0.042,
                wedge_width: 0.040,
                wedge_length: 0.105,
                angle_deg: -50.0,
                angle_random_deg: 22.0,
                smoothness: 0.0035,
                seed: 420,
            },
            OpKind::StressFractureTrace => NodeOp::StressFractureTrace {
                strength: 1.0,
                crack_count: 6,
                min_lip_drop: 0.065,
                crack_length: 0.24,
                crack_width: 0.0040,
                crack_depth: 0.026,
                step_amplitude: 0.012,
                branch_prob: 0.70,
                sand_width_scale: 2.4,
                seed: 888,
            },
            OpKind::DirectionalWarp => NodeOp::DirectionalWarp {
                intensity: 0.04,
                angle_deg: 0.0,
            },
            OpKind::MultiDirectionalWarp => NodeOp::MultiDirectionalWarp {
                intensity: 0.04,
                directions: 4,
                mode: MultiWarpMode::Average,
                angle_offset_deg: 0.0,
            },
            OpKind::SlopeBlur => NodeOp::SlopeBlur {
                intensity: 0.02,
                samples: 12,
                mode: SlopeBlurMode::Min,
            },
            OpKind::Blur => NodeOp::Blur { radius: 0.01 },
            OpKind::Bevel => NodeOp::Bevel {
                distance: 0.03,
                smoothing: 0.0,
                corner_mode: BevelCornerMode::Round,
                threshold: 0.5,
            },
            OpKind::EdgeDetect => NodeOp::EdgeDetect {
                width: 0.015,
                roundness: 0.0,
                tolerance: 0.08,
            },
            OpKind::FloodFill => NodeOp::FloodFill {
                threshold: 0.5,
                seed: 1,
            },
            OpKind::Transform2D => NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: 0.0,
                offset_y: 0.0,
            },
            OpKind::Levels => NodeOp::Levels {
                in_low: 0.0,
                in_high: 1.0,
                gamma: 1.0,
                out_low: 0.0,
                out_high: 1.0,
            },
            OpKind::Curve => NodeOp::Curve {
                points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]],
                linear: false,
            },
            OpKind::HistogramScan => NodeOp::HistogramScan {
                position: 0.5,
                contrast: 0.5,
                invert_position: false,
            },
            OpKind::HistogramRange => NodeOp::HistogramRange {
                range: 0.5,
                position: 0.5,
            },
            OpKind::Invert => NodeOp::Invert,
            OpKind::Blend => NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
            OpKind::SmoothMinMax => NodeOp::SmoothMinMax {
                mode: SmoothCombineMode::Max,
                smoothness: 0.012,
                b_offset: 0.0,
            },
            OpKind::HeightBlend => NodeOp::HeightBlend {
                height_offset: 0.0,
                contrast: 0.7,
            },
            OpKind::GradientMap => NodeOp::GradientMap {
                stops: vec![
                    (0.0, [0.12, 0.14, 0.17, 1.0]),
                    (0.5, [0.42, 0.49, 0.54, 1.0]),
                    (1.0, [0.85, 0.88, 0.90, 1.0]),
                ],
            },
            OpKind::HslAdjust => NodeOp::HslAdjust {
                hue_deg: 0.0,
                saturation: 0.0,
                lightness: 0.0,
            },
            OpKind::Sharpen => NodeOp::Sharpen { intensity: 0.5 },
            OpKind::HeightToNormal => NodeOp::HeightToNormal {
                strength: 2.5,
                format: NormalFormat::Opengl,
                detail_weight: 0.65,
            },
            OpKind::HeightToAo => NodeOp::HeightToAo {
                radius: 0.04,
                strength: 1.0,
                directions: 12,
                steps: 8,
            },
            OpKind::HeightToCurvature => NodeOp::HeightToCurvature {
                strength: 1.0,
                radius: 0.012,
            },
            OpKind::NormalToSlope => NodeOp::NormalToSlope {
                azimuth_deg: 145.0,
                elevation_deg: 32.0,
                format: NormalFormat::Opengl,
                low: 0.45,
                high: 0.85,
                gamma: 1.0,
            },
            OpKind::RoughnessFromHeight => NodeOp::RoughnessFromHeight {
                base_roughness: 0.55,
                variation: 0.25,
                invert: false,
                min_roughness: 0.08,
                max_roughness: 0.96,
            },
        }
    }
}

/// The 6 primary PBR output sink cards shown on the rightmost column of the Node Graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PbrChannel {
    BaseColor,
    Normal,
    Roughness,
    Metallic,
    Ao,
    Height,
}

impl PbrChannel {
    pub const ALL: [PbrChannel; 6] = [
        PbrChannel::BaseColor,
        PbrChannel::Normal,
        PbrChannel::Roughness,
        PbrChannel::Metallic,
        PbrChannel::Ao,
        PbrChannel::Height,
    ];

    /// Unique synthetic node ID used in `node_positions` and thumbnail cache.
    pub fn sink_id(self) -> &'static str {
        match self {
            PbrChannel::BaseColor => "__out_base_color",
            PbrChannel::Normal => "__out_normal",
            PbrChannel::Roughness => "__out_roughness",
            PbrChannel::Metallic => "__out_metallic",
            PbrChannel::Ao => "__out_ao",
            PbrChannel::Height => "__out_height",
        }
    }

    pub fn title_zh(self) -> &'static str {
        match self {
            PbrChannel::BaseColor => "固有色",
            PbrChannel::Normal => "法线",
            PbrChannel::Roughness => "粗糙度",
            PbrChannel::Metallic => "金属度",
            PbrChannel::Ao => "环境光遮蔽",
            PbrChannel::Height => "高度",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            PbrChannel::BaseColor => "base_color",
            PbrChannel::Normal => "normal",
            PbrChannel::Roughness => "roughness",
            PbrChannel::Metallic => "metallic",
            PbrChannel::Ao => "ao",
            PbrChannel::Height => "height",
        }
    }

    pub fn short_en(self) -> &'static str {
        match self {
            PbrChannel::BaseColor => "BaseColor",
            PbrChannel::Normal => "Normal",
            PbrChannel::Roughness => "Roughness",
            PbrChannel::Metallic => "Metallic",
            PbrChannel::Ao => "AO",
            PbrChannel::Height => "Height",
        }
    }

    pub fn card_header(self) -> &'static str {
        match self {
            PbrChannel::BaseColor => "BaseColor 固有色",
            PbrChannel::Normal => "Normal 法线",
            PbrChannel::Roughness => "Roughness 粗糙度",
            PbrChannel::Metallic => "Metallic 金属度",
            PbrChannel::Ao => "AO 环境光遮蔽",
            PbrChannel::Height => "Height 高度",
        }
    }

    pub fn is_color(self) -> bool {
        matches!(self, PbrChannel::BaseColor | PbrChannel::Normal)
    }

    pub fn get_ref(self, outputs: &PbrOutputMap) -> Option<&InputRef> {
        match self {
            PbrChannel::BaseColor => outputs.base_color.as_ref(),
            PbrChannel::Normal => outputs.normal.as_ref(),
            PbrChannel::Roughness => outputs.roughness.as_ref(),
            PbrChannel::Metallic => outputs.metallic.as_ref(),
            PbrChannel::Ao => outputs.ao.as_ref(),
            PbrChannel::Height => outputs.height.as_ref(),
        }
    }

    pub fn get_mut(self, outputs: &mut PbrOutputMap) -> &mut Option<InputRef> {
        match self {
            PbrChannel::BaseColor => &mut outputs.base_color,
            PbrChannel::Normal => &mut outputs.normal,
            PbrChannel::Roughness => &mut outputs.roughness,
            PbrChannel::Metallic => &mut outputs.metallic,
            PbrChannel::Ao => &mut outputs.ao,
            PbrChannel::Height => &mut outputs.height,
        }
    }
}

/// Friendly Chinese labels for known `exposed_params` parameter names across built-in presets.
pub fn exposed_param_label(key: &str) -> &'static str {
    match key {
        "grout_width" => "砖缝宽度",
        "edge_highlight" => "边缘高光强度",
        "vein_intensity" => "石纹脉络强度",
        "normal_strength" => "法线凹凸强度",
        "roughness_base" => "基础粗糙度",
        "moss_amount" => "苔藓覆盖高度",
        "chip_wear" => "边缘剥落磨损",
        "brick_roughness" => "砖面粗糙度",
        "edge_wear" => "金属边缘磨损",
        "brush_roughness" => "拉丝粗糙度",
        "emissive_intensity" => "自发光强度",
        "dirt_level" => "缝隙泥土高度",
        "painterly_bevel" => "手绘倒角强度",
        "stone_roughness" => "石材粗糙度",
        "grain_depth" => "木纹凹凸深度",
        "wood_roughness" => "木材粗糙度",
        "knot_warp" => "木节扭曲强度",
        "chisel_strength" => "平切削面强度",
        "crack_strength" => "应力裂纹强度",
        "warm_sand_wash" => "暖沙受光晕染",
        "sand_drift_elevation" => "积沙高程基准",
        "cliff_wall_scale" => "陡壁坡宽比例",
        "strata_tilt" => "岩板倾斜幅度",
        _ => "",
    }
}
