use std::collections::BTreeMap;

use crate::graph::{
    BevelCornerMode, BlendMode, ExposedParam, GradientKind, InputRef, MaterialGraph, NodeDef,
    NodeOp, NormalFormat, ParamBinding, ParamValue, PbrOutputMap, ScatterBlendMode, ShapeKind,
    SlopeBlurMode, TileShape,
};

/// Return all 5 built-in studio-grade showcase PBR material presets.
pub fn builtin_presets() -> Vec<MaterialGraph> {
    vec![
        weathered_mossy_bricks(512),
        scifi_brushed_metal_panel(512),
        stylized_cobblestone(512),
        aged_wood_planks(512),
        stylized_painted_tiles(512),
    ]
}

/// Look up a built-in preset by name (`weathered_mossy_bricks`, `scifi_brushed_metal_panel`,
/// `stylized_cobblestone`, `aged_wood_planks`, `stylized_painted_tiles`).
pub fn get_preset(name: &str, resolution: u32) -> Option<MaterialGraph> {
    match name {
        "weathered_mossy_bricks" => Some(weathered_mossy_bricks(resolution)),
        "scifi_brushed_metal_panel" => Some(scifi_brushed_metal_panel(resolution)),
        "stylized_cobblestone" => Some(stylized_cobblestone(resolution)),
        "aged_wood_planks" => Some(aged_wood_planks(resolution)),
        "stylized_painted_tiles" => Some(stylized_painted_tiles(resolution)),
        _ => None,
    }
}

/// List names of all built-in showcase presets.
pub fn preset_names() -> &'static [&'static str] {
    &[
        "weathered_mossy_bricks",
        "scifi_brushed_metal_panel",
        "stylized_cobblestone",
        "aged_wood_planks",
        "stylized_painted_tiles",
    ]
}

fn float_param(
    desc: &str,
    value: f32,
    min: f32,
    max: f32,
    node_id: &str,
    field: &str,
) -> ExposedParam {
    ExposedParam {
        description: desc.to_string(),
        value: ParamValue::Float { value },
        min: Some(min),
        max: Some(max),
        bindings: vec![ParamBinding {
            node_id: node_id.to_string(),
            field: field.to_string(),
            scale: 1.0,
            bias: 0.0,
        }],
    }
}

/// Weathered Mossy Bricks preset:
/// Staggered weathered clay/stone bricks (`TileGenerator`) -> `FloodFill` random brick tilt & color ->
/// `SlopeBlur` chipped stone edges -> sandy mortar + organic clustered moss (`HeightBlend`) ->
/// `HeightToNormal/AO/Curvature` edge wear -> rich earthy `GradientMap`.
pub fn weathered_mossy_bricks(resolution: u32) -> MaterialGraph {
    let mut exposed_params = BTreeMap::new();
    exposed_params.insert(
        "moss_amount".to_string(),
        float_param(
            "Height offset controlling how far mossy mortar creeps over brick crevices",
            -0.06,
            -0.30,
            0.25,
            "height_blend",
            "height_offset",
        ),
    );
    exposed_params.insert(
        "chip_wear".to_string(),
        float_param(
            "SlopeBlur stone-edge chipping intensity",
            0.008,
            0.0,
            0.025,
            "chipped_bricks",
            "intensity",
        ),
    );
    exposed_params.insert(
        "normal_strength".to_string(),
        float_param(
            "Tangent-space normal relief strength",
            3.2,
            0.5,
            6.0,
            "normal",
            "strength",
        ),
    );
    exposed_params.insert(
        "brick_roughness".to_string(),
        float_param(
            "Base roughness of clay/stone brick faces",
            0.78,
            0.35,
            0.95,
            "brick_rough",
            "base_roughness",
        ),
    );

    let nodes = vec![
        NodeDef::new(
            "bricks_tile",
            NodeOp::TileGenerator {
                count_x: 4,
                count_y: 8,
                offset_stagger: 0.5,
                gap_x: 0.022,
                gap_y: 0.040,
                bevel: 0.11,
                size_random: 0.035,
                pos_random: 0.028,
                rot_random_deg: 1.4,
                luma_random: 0.20,
                shape: TileShape::Brick,
                seed: 101,
            },
        ),
        NodeDef::new(
            "bricks_ff",
            NodeOp::FloodFill {
                threshold: 0.4,
                seed: 202,
            },
        )
        .with_input("input", "bricks_tile.mask"),
        NodeDef::new(
            "brick_tilt",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.26,
            },
        )
        .with_input("bg", "bricks_tile.height")
        .with_input("fg", "bricks_ff.random_slope")
        .with_input("mask", "bricks_tile.mask"),
        NodeDef::new(
            "brick_depth",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.20,
            },
        )
        .with_input("bg", "brick_tilt")
        .with_input("fg", "bricks_ff.random_gray")
        .with_input("mask", "bricks_tile.mask"),
        NodeDef::new(
            "chip_noise",
            NodeOp::PerlinNoise {
                scale_x: 12.0,
                scale_y: 12.0,
                octaves: 5,
                persistence: 0.56,
                lacunarity: 2.0,
                seed: 303,
                ridged: false,
            },
        ),
        NodeDef::new(
            "chipped_bricks",
            NodeOp::SlopeBlur {
                intensity: 0.008,
                samples: 12,
                mode: SlopeBlurMode::Min,
            },
        )
        .with_input("source", "brick_depth")
        .with_input("slope", "chip_noise"),
        // Authentic multi-scale clay/sandstone micro-granulation (non-wormy, crisp tactile grit)
        NodeDef::new(
            "stone_med",
            NodeOp::PerlinNoise {
                scale_x: 16.0,
                scale_y: 16.0,
                octaves: 4,
                persistence: 0.54,
                lacunarity: 2.0,
                seed: 404,
                ridged: false,
            },
        ),
        NodeDef::new(
            "stone_fine",
            NodeOp::PerlinNoise {
                scale_x: 48.0,
                scale_y: 48.0,
                octaves: 4,
                persistence: 0.58,
                lacunarity: 2.0,
                seed: 405,
                ridged: false,
            },
        ),
        NodeDef::new(
            "stone_grain",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.50,
            },
        )
        .with_input("bg", "stone_med")
        .with_input("fg", "stone_fine"),
        NodeDef::new(
            "bricks_height",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.16,
            },
        )
        .with_input("bg", "chipped_bricks")
        .with_input("fg", "stone_grain")
        .with_input("mask", "bricks_tile.mask"),
        // Sandy mortar base + organic low-frequency damp moss clusters
        NodeDef::new(
            "mortar_grit",
            NodeOp::PerlinNoise {
                scale_x: 32.0,
                scale_y: 32.0,
                octaves: 4,
                persistence: 0.62,
                lacunarity: 2.0,
                seed: 505,
                ridged: false,
            },
        ),
        NodeDef::new(
            "moss_clumps",
            NodeOp::PerlinNoise {
                scale_x: 3.0,
                scale_y: 3.0,
                octaves: 5,
                persistence: 0.56,
                lacunarity: 2.0,
                seed: 606,
                ridged: false,
            },
        ),
        NodeDef::new(
            "moss_detail",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.42,
            },
        )
        .with_input("bg", "moss_clumps")
        .with_input("fg", "mortar_grit"),
        NodeDef::new(
            "moss_height",
            NodeOp::Levels {
                in_low: 0.08,
                in_high: 0.88,
                gamma: 1.0,
                out_low: 0.14,
                out_high: 0.58,
            },
        )
        .with_input("input", "moss_detail"),
        NodeDef::new(
            "brick_color_driver",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.28,
            },
        )
        .with_input("bg", "bricks_ff.random_gray")
        .with_input("fg", "stone_grain"),
        NodeDef::new(
            "brick_base_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.24, 0.15, 0.12, 1.0]),
                    (0.26, [0.38, 0.22, 0.16, 1.0]),
                    (0.52, [0.49, 0.30, 0.21, 1.0]),
                    (0.76, [0.54, 0.37, 0.26, 1.0]),
                    (1.00, [0.59, 0.46, 0.35, 1.0]),
                ],
            },
        )
        .with_input("input", "brick_color_driver"),
        // Realistic weathered taupe/grey mortar with clustered damp olive-green moss patches
        NodeDef::new(
            "mortar_moss_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.18, 0.16, 0.14, 1.0]),
                    (0.42, [0.31, 0.29, 0.25, 1.0]),
                    (0.54, [0.26, 0.27, 0.19, 1.0]),
                    (0.68, [0.20, 0.29, 0.11, 1.0]),
                    (0.84, [0.27, 0.39, 0.14, 1.0]),
                    (1.00, [0.37, 0.48, 0.18, 1.0]),
                ],
            },
        )
        .with_input("input", "moss_detail"),
        NodeDef::new(
            "height_blend",
            NodeOp::HeightBlend {
                height_offset: -0.06,
                contrast: 0.78,
            },
        )
        .with_input("height_a", "bricks_height")
        .with_input("height_b", "moss_height")
        .with_input("color_a", "brick_base_color")
        .with_input("color_b", "mortar_moss_color"),
        NodeDef::new(
            "normal",
            NodeOp::HeightToNormal {
                strength: 3.2,
                format: NormalFormat::Opengl,
                detail_weight: 0.60,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "ao",
            NodeOp::HeightToAo {
                radius: 0.042,
                strength: 1.25,
                directions: 14,
                steps: 8,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "curvature",
            NodeOp::HeightToCurvature {
                strength: 1.4,
                radius: 0.010,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "edge_wear_mask",
            NodeOp::HistogramScan {
                position: 0.34,
                contrast: 0.82,
                invert_position: false,
            },
        )
        .with_input("input", "curvature"),
        NodeDef::new(
            "color_with_ao",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.42,
            },
        )
        .with_input("bg", "height_blend.color")
        .with_input("fg", "ao"),
        NodeDef::new(
            "dust_color",
            NodeOp::ConstantColor {
                rgba: [0.68, 0.61, 0.51, 1.0],
            },
        ),
        NodeDef::new(
            "base_color",
            NodeOp::Blend {
                mode: BlendMode::Screen,
                opacity: 0.14,
            },
        )
        .with_input("bg", "color_with_ao")
        .with_input("fg", "dust_color")
        .with_input("mask", "edge_wear_mask"),
        NodeDef::new(
            "brick_rough",
            NodeOp::RoughnessFromHeight {
                base_roughness: 0.78,
                variation: 0.11,
                invert: true,
                min_roughness: 0.60,
                max_roughness: 0.92,
            },
        )
        .with_input("input", "stone_grain"),
        NodeDef::new("moss_rough", NodeOp::ConstantGray { value: 0.92 }),
        NodeDef::new(
            "roughness",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
        )
        .with_input("bg", "brick_rough")
        .with_input("fg", "moss_rough")
        .with_input("mask", "height_blend.mask"),
        NodeDef::new("metallic", NodeOp::ConstantGray { value: 0.0 }),
    ];

    MaterialGraph {
        name: "weathered_mossy_bricks".to_string(),
        seed: 42,
        resolution,
        exposed_params,
        nodes,
        outputs: PbrOutputMap {
            base_color: Some(InputRef::node("base_color")),
            height: Some(InputRef::port("height_blend", "height")),
            normal: Some(InputRef::node("normal")),
            roughness: Some(InputRef::node("roughness")),
            metallic: Some(InputRef::node("metallic")),
            ao: Some(InputRef::node("ao")),
            emissive: None,
        },
    }
}

/// Sci-Fi Brushed Metal Panel preset:
/// Armored hull plating (`TileGenerator` + angular `Bevel`) + countersunk rivets (`TileSampler`) +
/// anisotropic brushed micro-grain + razor-sharp `Curvature` metallic edge wear + cyan emissive strip.
pub fn scifi_brushed_metal_panel(resolution: u32) -> MaterialGraph {
    let mut exposed_params = BTreeMap::new();
    exposed_params.insert(
        "edge_wear".to_string(),
        float_param(
            "Intensity of raw-metal edge scratch wear along panel chamfers",
            0.82,
            0.0,
            1.0,
            "base_color",
            "opacity",
        ),
    );
    exposed_params.insert(
        "brush_roughness".to_string(),
        float_param(
            "Base roughness of brushed titanium hull armor",
            0.30,
            0.12,
            0.70,
            "rough_body",
            "base_roughness",
        ),
    );
    exposed_params.insert(
        "emissive_intensity".to_string(),
        float_param(
            "Brightness of the recessed cyan energy trim strip",
            0.95,
            0.0,
            1.0,
            "emissive",
            "opacity",
        ),
    );
    exposed_params.insert(
        "normal_strength".to_string(),
        float_param(
            "Normal relief depth for seams, bevels, and rivets",
            2.9,
            0.5,
            6.0,
            "normal",
            "strength",
        ),
    );

    let nodes = vec![
        NodeDef::new(
            "major_plates",
            NodeOp::TileGenerator {
                count_x: 2,
                count_y: 2,
                offset_stagger: 0.0,
                gap_x: 0.020,
                gap_y: 0.020,
                bevel: 0.03,
                size_random: 0.0,
                pos_random: 0.0,
                rot_random_deg: 0.0,
                luma_random: 0.0,
                shape: TileShape::Square,
                seed: 11,
            },
        ),
        NodeDef::new(
            "sub_plates",
            NodeOp::TileGenerator {
                count_x: 4,
                count_y: 4,
                offset_stagger: 0.5,
                gap_x: 0.015,
                gap_y: 0.015,
                bevel: 0.02,
                size_random: 0.0,
                pos_random: 0.0,
                rot_random_deg: 0.0,
                luma_random: 0.0,
                shape: TileShape::Square,
                seed: 12,
            },
        ),
        NodeDef::new(
            "plates_combined",
            NodeOp::Blend {
                mode: BlendMode::Min,
                opacity: 0.72,
            },
        )
        .with_input("bg", "major_plates.mask")
        .with_input("fg", "sub_plates.mask"),
        NodeDef::new(
            "plates_bevel",
            NodeOp::Bevel {
                distance: 0.022,
                smoothing: 0.002,
                corner_mode: BevelCornerMode::Angular,
                threshold: 0.45,
            },
        )
        .with_input("input", "plates_combined"),
        NodeDef::new(
            "plates_ff",
            NodeOp::FloodFill {
                threshold: 0.45,
                seed: 22,
            },
        )
        .with_input("input", "plates_combined"),
        NodeDef::new(
            "bolt_shape",
            NodeOp::Shape {
                kind: ShapeKind::Disc,
                scale: 0.24,
                sides: 6,
                rounding: 0.0,
                bevel: 0.38,
            },
        ),
        NodeDef::new(
            "bolts",
            NodeOp::TileSampler {
                count_x: 8,
                count_y: 8,
                offset_stagger: 0.0,
                scale: 0.52,
                size_random: 0.0,
                pos_random: 0.0,
                rot_random_deg: 0.0,
                luma_random: 0.0,
                scale_map_strength: 0.0,
                rot_map_strength: 0.0,
                mask_threshold: 0.85,
                blend_mode: ScatterBlendMode::Max,
                seed: 33,
            },
        )
        .with_input("pattern", "bolt_shape")
        .with_input("mask_map", "plates_bevel"),
        NodeDef::new(
            "plate_height_1",
            NodeOp::Levels {
                in_low: 0.0,
                in_high: 1.0,
                gamma: 0.85,
                out_low: 0.14,
                out_high: 0.84,
            },
        )
        .with_input("input", "plates_bevel"),
        NodeDef::new(
            "plate_with_bolts",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 0.20,
            },
        )
        .with_input("bg", "plate_height_1")
        .with_input("fg", "bolts"),
        NodeDef::new(
            "brush_grain",
            NodeOp::PerlinNoise {
                scale_x: 4.0,
                scale_y: 68.0,
                octaves: 4,
                persistence: 0.55,
                lacunarity: 2.0,
                seed: 44,
                ridged: false,
            },
        ),
        NodeDef::new(
            "panel_height_var",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.14,
            },
        )
        .with_input("bg", "plate_with_bolts")
        .with_input("fg", "plates_ff.random_gray")
        .with_input("mask", "plates_combined"),
        NodeDef::new(
            "final_height",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.07,
            },
        )
        .with_input("bg", "panel_height_var")
        .with_input("fg", "brush_grain")
        .with_input("mask", "plates_combined"),
        NodeDef::new(
            "normal",
            NodeOp::HeightToNormal {
                strength: 2.9,
                format: NormalFormat::Opengl,
                detail_weight: 0.72,
            },
        )
        .with_input("input", "final_height"),
        NodeDef::new(
            "ao",
            NodeOp::HeightToAo {
                radius: 0.032,
                strength: 1.35,
                directions: 12,
                steps: 8,
            },
        )
        .with_input("input", "final_height"),
        NodeDef::new(
            "curvature",
            NodeOp::HeightToCurvature {
                strength: 2.2,
                radius: 0.0055,
            },
        )
        .with_input("input", "final_height"),
        NodeDef::new(
            "scratch_noise",
            NodeOp::PerlinNoise {
                scale_x: 18.0,
                scale_y: 18.0,
                octaves: 5,
                persistence: 0.62,
                lacunarity: 2.0,
                seed: 55,
                ridged: true,
            },
        ),
        NodeDef::new(
            "edge_mask_raw",
            NodeOp::HistogramScan {
                position: 0.34,
                contrast: 0.90,
                invert_position: false,
            },
        )
        .with_input("input", "curvature"),
        NodeDef::new(
            "edge_wear",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "edge_mask_raw")
        .with_input("fg", "scratch_noise"),
        NodeDef::new(
            "hull_tone_driver",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.25,
            },
        )
        .with_input("bg", "plates_ff.random_gray")
        .with_input("fg", "brush_grain"),
        NodeDef::new(
            "hull_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.18, 0.21, 0.26, 1.0]),
                    (0.42, [0.30, 0.35, 0.41, 1.0]),
                    (0.80, [0.43, 0.47, 0.53, 1.0]),
                    (1.00, [0.56, 0.60, 0.65, 1.0]),
                ],
            },
        )
        .with_input("input", "hull_tone_driver"),
        NodeDef::new(
            "grime_color",
            NodeOp::ConstantColor {
                rgba: [0.06, 0.07, 0.09, 1.0],
            },
        ),
        NodeDef::new("seam_mask", NodeOp::Invert).with_input("input", "plates_combined"),
        NodeDef::new(
            "hull_with_seams",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.92,
            },
        )
        .with_input("bg", "hull_color")
        .with_input("fg", "grime_color")
        .with_input("mask", "seam_mask"),
        NodeDef::new(
            "raw_silver",
            NodeOp::ConstantColor {
                rgba: [0.82, 0.86, 0.90, 1.0],
            },
        ),
        NodeDef::new(
            "base_color",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.82,
            },
        )
        .with_input("bg", "hull_with_seams")
        .with_input("fg", "raw_silver")
        .with_input("mask", "edge_wear"),
        NodeDef::new(
            "rough_body",
            NodeOp::RoughnessFromHeight {
                base_roughness: 0.30,
                variation: 0.12,
                invert: false,
                min_roughness: 0.16,
                max_roughness: 0.54,
            },
        )
        .with_input("input", "brush_grain"),
        NodeDef::new("rough_grime", NodeOp::ConstantGray { value: 0.84 }),
        NodeDef::new(
            "rough_with_seams",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
        )
        .with_input("bg", "rough_body")
        .with_input("fg", "rough_grime")
        .with_input("mask", "seam_mask"),
        NodeDef::new("rough_scratch", NodeOp::ConstantGray { value: 0.16 }),
        NodeDef::new(
            "roughness",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.92,
            },
        )
        .with_input("bg", "rough_with_seams")
        .with_input("fg", "rough_scratch")
        .with_input("mask", "edge_wear"),
        NodeDef::new("metal_body", NodeOp::ConstantGray { value: 0.86 }),
        NodeDef::new("metal_seams", NodeOp::ConstantGray { value: 0.18 }),
        NodeDef::new(
            "metal_1",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
        )
        .with_input("bg", "metal_body")
        .with_input("fg", "metal_seams")
        .with_input("mask", "seam_mask"),
        NodeDef::new("metal_edge", NodeOp::ConstantGray { value: 0.98 }),
        NodeDef::new(
            "metallic",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
        )
        .with_input("bg", "metal_1")
        .with_input("fg", "metal_edge")
        .with_input("mask", "edge_wear"),
        // Recessed glowing cyan tech conduit strips along major horizontal seams
        NodeDef::new(
            "strip_grad_y",
            NodeOp::Gradient {
                kind: GradientKind::Axial,
                angle_deg: 90.0,
                tiling: 2.0,
            },
        ),
        NodeDef::new("strip_grad_y_inv", NodeOp::Invert).with_input("input", "strip_grad_y"),
        NodeDef::new(
            "strip_band_y",
            NodeOp::HistogramScan {
                position: 0.045,
                contrast: 0.97,
                invert_position: false,
            },
        )
        .with_input("input", "strip_grad_y_inv"),
        NodeDef::new(
            "strip_grad_x",
            NodeOp::Gradient {
                kind: GradientKind::Axial,
                angle_deg: 0.0,
                tiling: 2.0,
            },
        ),
        NodeDef::new(
            "strip_dash_x",
            NodeOp::HistogramScan {
                position: 0.52,
                contrast: 0.96,
                invert_position: false,
            },
        )
        .with_input("input", "strip_grad_x"),
        NodeDef::new(
            "emissive_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "strip_band_y")
        .with_input("fg", "strip_dash_x"),
        NodeDef::new(
            "emissive_cyan",
            NodeOp::ConstantColor {
                rgba: [0.12, 0.84, 1.0, 1.0],
            },
        ),
        NodeDef::new(
            "emissive_black",
            NodeOp::ConstantColor {
                rgba: [0.0, 0.0, 0.0, 1.0],
            },
        ),
        NodeDef::new(
            "emissive",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.95,
            },
        )
        .with_input("bg", "emissive_black")
        .with_input("fg", "emissive_cyan")
        .with_input("mask", "emissive_mask"),
    ];

    MaterialGraph {
        name: "scifi_brushed_metal_panel".to_string(),
        seed: 77,
        resolution,
        exposed_params,
        nodes,
        outputs: PbrOutputMap {
            base_color: Some(InputRef::node("base_color")),
            height: Some(InputRef::node("final_height")),
            normal: Some(InputRef::node("normal")),
            roughness: Some(InputRef::node("roughness")),
            metallic: Some(InputRef::node("metallic")),
            ao: Some(InputRef::node("ao")),
            emissive: Some(InputRef::node("emissive")),
        },
    }
}

/// Stylized Cobblestone preset:
/// Hand-painted RPG plaza cobblestone (`VoronoiCells` warped cracks + `FloodFill` broad flat-topped
/// crowned stone domes, tilts & color tints + `SlopeBlur` painterly facets + warm crevice AO dirt).
pub fn stylized_cobblestone(resolution: u32) -> MaterialGraph {
    let mut exposed_params = BTreeMap::new();
    exposed_params.insert(
        "dirt_level".to_string(),
        float_param(
            "Crevice dirt fill height offset",
            -0.02,
            -0.25,
            0.25,
            "height_blend",
            "height_offset",
        ),
    );
    exposed_params.insert(
        "painterly_bevel".to_string(),
        float_param(
            "SlopeBlur painterly stone faceting intensity",
            0.012,
            0.0,
            0.030,
            "stone_sculpted",
            "intensity",
        ),
    );
    exposed_params.insert(
        "stone_roughness".to_string(),
        float_param(
            "Base roughness of foot-worn cobblestone tops",
            0.52,
            0.25,
            0.85,
            "stone_rough",
            "base_roughness",
        ),
    );
    exposed_params.insert(
        "normal_strength".to_string(),
        float_param(
            "Normal map bump relief strength",
            3.3,
            0.5,
            6.0,
            "normal",
            "strength",
        ),
    );

    let nodes = vec![
        NodeDef::new(
            "voronoi",
            NodeOp::VoronoiCells {
                scale_x: 6.0,
                scale_y: 6.0,
                jitter: 0.78,
                seed: 701,
            },
        ),
        // Subtle organic warp breaks rigid straight Voronoi line segments into natural hand-cut cobbles
        NodeDef::new(
            "crack_warp_noise",
            NodeOp::PerlinNoise {
                scale_x: 10.0,
                scale_y: 10.0,
                octaves: 3,
                persistence: 0.5,
                lacunarity: 2.0,
                seed: 708,
                ridged: false,
            },
        ),
        NodeDef::new(
            "voronoi_shifted",
            NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: 0.0833,
                offset_y: 0.0833,
            },
        )
        .with_input("input", "voronoi.edge_distance"),
        NodeDef::new(
            "voronoi_warped",
            NodeOp::DirectionalWarp {
                intensity: 0.018,
                angle_deg: 37.0,
            },
        )
        .with_input("source", "voronoi_shifted")
        .with_input("warp", "crack_warp_noise"),
        NodeDef::new(
            "stone_mask_raw",
            NodeOp::HistogramScan {
                position: 0.87,
                contrast: 0.94,
                invert_position: false,
            },
        )
        .with_input("input", "voronoi_warped"),
        // Round sharp polygonal corners via subtle blur + re-threshold
        NodeDef::new("stone_mask_blur", NodeOp::Blur { radius: 0.008 })
            .with_input("input", "stone_mask_raw"),
        NodeDef::new(
            "stone_mask",
            NodeOp::HistogramScan {
                position: 0.52,
                contrast: 0.94,
                invert_position: false,
            },
        )
        .with_input("input", "stone_mask_blur"),
        NodeDef::new(
            "stone_ff",
            NodeOp::FloodFill {
                threshold: 0.5,
                seed: 702,
            },
        )
        .with_input("input", "stone_mask"),
        // Plateaued rounded bevel (reaches flat walkable top at 42% inward -> NO pointy pyramids!)
        NodeDef::new(
            "stone_plateau",
            NodeOp::Levels {
                in_low: 0.0,
                in_high: 0.42,
                gamma: 1.65,
                out_low: 0.0,
                out_high: 0.94,
            },
        )
        .with_input("input", "stone_ff.distance_to_edge"),
        // Add a very gentle pillow crown on top of the plateau
        NodeDef::new(
            "stone_dome",
            NodeOp::Blend {
                mode: BlendMode::Add,
                opacity: 0.09,
            },
        )
        .with_input("bg", "stone_plateau")
        .with_input("fg", "stone_ff.distance_to_edge")
        .with_input("mask", "stone_mask"),
        NodeDef::new(
            "stone_tilted",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.22,
            },
        )
        .with_input("bg", "stone_dome")
        .with_input("fg", "stone_ff.random_slope")
        .with_input("mask", "stone_mask"),
        NodeDef::new(
            "stone_varied",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.22,
            },
        )
        .with_input("bg", "stone_tilted")
        .with_input("fg", "stone_ff.random_gray")
        .with_input("mask", "stone_mask"),
        NodeDef::new(
            "facet_noise",
            NodeOp::PerlinNoise {
                scale_x: 11.0,
                scale_y: 11.0,
                octaves: 4,
                persistence: 0.52,
                lacunarity: 2.0,
                seed: 703,
                ridged: false,
            },
        ),
        NodeDef::new(
            "stone_sculpted",
            NodeOp::SlopeBlur {
                intensity: 0.012,
                samples: 14,
                mode: SlopeBlurMode::Min,
            },
        )
        .with_input("source", "stone_varied")
        .with_input("slope", "facet_noise"),
        NodeDef::new(
            "stone_fine",
            NodeOp::PerlinNoise {
                scale_x: 24.0,
                scale_y: 24.0,
                octaves: 4,
                persistence: 0.52,
                lacunarity: 2.0,
                seed: 704,
                ridged: false,
            },
        ),
        NodeDef::new(
            "stone_height",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.14,
            },
        )
        .with_input("bg", "stone_sculpted")
        .with_input("fg", "stone_fine")
        .with_input("mask", "stone_mask"),
        NodeDef::new(
            "dirt_noise",
            NodeOp::PerlinNoise {
                scale_x: 20.0,
                scale_y: 20.0,
                octaves: 5,
                persistence: 0.62,
                lacunarity: 2.0,
                seed: 705,
                ridged: false,
            },
        ),
        NodeDef::new(
            "dirt_height",
            NodeOp::Levels {
                in_low: 0.0,
                in_high: 1.0,
                gamma: 1.0,
                out_low: 0.10,
                out_high: 0.34,
            },
        )
        .with_input("input", "dirt_noise"),
        NodeDef::new(
            "stone_color_driver",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.24,
            },
        )
        .with_input("bg", "stone_ff.random_gray")
        .with_input("fg", "stone_fine"),
        NodeDef::new(
            "stone_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.27, 0.30, 0.35, 1.0]),
                    (0.28, [0.39, 0.41, 0.44, 1.0]),
                    (0.56, [0.51, 0.48, 0.43, 1.0]),
                    (0.80, [0.58, 0.52, 0.43, 1.0]),
                    (1.00, [0.46, 0.49, 0.41, 1.0]),
                ],
            },
        )
        .with_input("input", "stone_color_driver"),
        NodeDef::new(
            "dirt_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.12, 0.10, 0.08, 1.0]),
                    (0.55, [0.21, 0.17, 0.12, 1.0]),
                    (1.00, [0.28, 0.23, 0.16, 1.0]),
                ],
            },
        )
        .with_input("input", "dirt_noise"),
        NodeDef::new(
            "height_blend",
            NodeOp::HeightBlend {
                height_offset: -0.02,
                contrast: 0.78,
            },
        )
        .with_input("height_a", "stone_height")
        .with_input("height_b", "dirt_height")
        .with_input("color_a", "stone_color")
        .with_input("color_b", "dirt_color"),
        NodeDef::new(
            "normal",
            NodeOp::HeightToNormal {
                strength: 3.3,
                format: NormalFormat::Opengl,
                detail_weight: 0.58,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "ao",
            NodeOp::HeightToAo {
                radius: 0.045,
                strength: 1.30,
                directions: 14,
                steps: 8,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "curvature",
            NodeOp::HeightToCurvature {
                strength: 1.6,
                radius: 0.011,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "edge_hl_mask",
            NodeOp::HistogramScan {
                position: 0.36,
                contrast: 0.80,
                invert_position: false,
            },
        )
        .with_input("input", "curvature"),
        NodeDef::new(
            "color_ao",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.45,
            },
        )
        .with_input("bg", "height_blend.color")
        .with_input("fg", "ao"),
        NodeDef::new(
            "hl_tint",
            NodeOp::ConstantColor {
                rgba: [0.80, 0.77, 0.71, 1.0],
            },
        ),
        NodeDef::new(
            "base_color",
            NodeOp::Blend {
                mode: BlendMode::Screen,
                opacity: 0.20,
            },
        )
        .with_input("bg", "color_ao")
        .with_input("fg", "hl_tint")
        .with_input("mask", "edge_hl_mask"),
        NodeDef::new(
            "stone_rough",
            NodeOp::RoughnessFromHeight {
                base_roughness: 0.52,
                variation: 0.14,
                invert: true,
                min_roughness: 0.36,
                max_roughness: 0.76,
            },
        )
        .with_input("input", "stone_height"),
        NodeDef::new("dirt_rough", NodeOp::ConstantGray { value: 0.92 }),
        NodeDef::new(
            "roughness",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
        )
        .with_input("bg", "stone_rough")
        .with_input("fg", "dirt_rough")
        .with_input("mask", "height_blend.mask"),
        NodeDef::new("metallic", NodeOp::ConstantGray { value: 0.0 }),
    ];

    MaterialGraph {
        name: "stylized_cobblestone".to_string(),
        seed: 99,
        resolution,
        exposed_params,
        nodes,
        outputs: PbrOutputMap {
            base_color: Some(InputRef::node("base_color")),
            height: Some(InputRef::port("height_blend", "height")),
            normal: Some(InputRef::node("normal")),
            roughness: Some(InputRef::node("roughness")),
            metallic: Some(InputRef::node("metallic")),
            ao: Some(InputRef::node("ao")),
            emissive: None,
        },
    }
}

/// Aged Wood Planks preset:
/// Flat staggered oak/walnut floorboards with crisp narrow V-grooves, realistic elongated warped
/// timber fibers & knots, per-plank decoupled UV grain via `FloodFill`, subtle bevel wear, and
/// authentic satin-matte oiled timber roughness contrast.
pub fn aged_wood_planks(resolution: u32) -> MaterialGraph {
    let mut exposed_params = BTreeMap::new();
    exposed_params.insert(
        "grain_depth".to_string(),
        float_param(
            "Blend opacity of wood fiber grain relief into plank height",
            0.22,
            0.05,
            0.50,
            "height",
            "opacity",
        ),
    );
    exposed_params.insert(
        "wood_roughness".to_string(),
        float_param(
            "Base satin-matte roughness of aged oak/walnut timber",
            0.62,
            0.30,
            0.90,
            "wood_rough",
            "base_roughness",
        ),
    );
    exposed_params.insert(
        "knot_warp".to_string(),
        float_param(
            "Organic growth-ring knot warp intensity",
            0.055,
            0.01,
            0.18,
            "warped_rings",
            "intensity",
        ),
    );
    exposed_params.insert(
        "normal_strength".to_string(),
        float_param(
            "Normal relief strength for plank V-grooves and fiber pores",
            2.4,
            0.5,
            5.0,
            "normal",
            "strength",
        ),
    );

    let nodes = vec![
        // Authentic flat narrow wooden planks with tight crisp V-groove seams (not thick pillowed bars!)
        NodeDef::new(
            "planks",
            NodeOp::TileGenerator {
                count_x: 2,
                count_y: 8,
                offset_stagger: 0.375,
                gap_x: 0.004,
                gap_y: 0.016,
                bevel: 0.045,
                size_random: 0.0,
                pos_random: 0.0,
                rot_random_deg: 0.0,
                luma_random: 0.10,
                shape: TileShape::Square,
                seed: 801,
            },
        ),
        NodeDef::new(
            "plank_ff",
            NodeOp::FloodFill {
                threshold: 0.45,
                seed: 802,
            },
        )
        .with_input("input", "planks.mask"),
        NodeDef::new(
            "knot_warp_map",
            NodeOp::PerlinNoise {
                scale_x: 3.0,
                scale_y: 5.0,
                octaves: 3,
                persistence: 0.48,
                lacunarity: 2.0,
                seed: 803,
                ridged: false,
            },
        ),
        // Fine elongated wood growth-ring bands + ultra-crisp micro timber fibers
        NodeDef::new(
            "raw_rings",
            NodeOp::PerlinNoise {
                scale_x: 2.0,
                scale_y: 34.0,
                octaves: 4,
                persistence: 0.52,
                lacunarity: 2.0,
                seed: 804,
                ridged: false,
            },
        ),
        NodeDef::new(
            "warped_rings",
            NodeOp::DirectionalWarp {
                intensity: 0.055,
                angle_deg: 90.0,
            },
        )
        .with_input("source", "raw_rings")
        .with_input("warp", "knot_warp_map"),
        NodeDef::new(
            "fine_fibers",
            NodeOp::PerlinNoise {
                scale_x: 3.0,
                scale_y: 120.0,
                octaves: 4,
                persistence: 0.58,
                lacunarity: 2.0,
                seed: 805,
                ridged: false,
            },
        ),
        NodeDef::new(
            "wood_grain_base",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.52,
            },
        )
        .with_input("bg", "warped_rings")
        .with_input("fg", "fine_fibers"),
        // Per-plank grain offset so adjacent boards never share continuous grain lines
        NodeDef::new(
            "grain_per_plank_x",
            NodeOp::DirectionalWarp {
                intensity: 0.55,
                angle_deg: 0.0,
            },
        )
        .with_input("source", "wood_grain_base")
        .with_input("warp", "plank_ff.random_gray"),
        NodeDef::new(
            "grain_per_plank",
            NodeOp::DirectionalWarp {
                intensity: 0.35,
                angle_deg: 90.0,
            },
        )
        .with_input("source", "grain_per_plank_x")
        .with_input("warp", "plank_ff.random_gray"),
        // Very subtle physical board height variation + micro-cupping
        NodeDef::new(
            "plank_base_h",
            NodeOp::Levels {
                in_low: 0.0,
                in_high: 1.0,
                gamma: 0.80,
                out_low: 0.12,
                out_high: 0.86,
            },
        )
        .with_input("input", "planks.height"),
        NodeDef::new(
            "plank_cupping",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.08,
            },
        )
        .with_input("bg", "plank_base_h")
        .with_input("fg", "plank_ff.random_slope")
        .with_input("mask", "planks.mask"),
        NodeDef::new(
            "height",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.22,
            },
        )
        .with_input("bg", "plank_cupping")
        .with_input("fg", "grain_per_plank")
        .with_input("mask", "planks.mask"),
        NodeDef::new(
            "normal",
            NodeOp::HeightToNormal {
                strength: 2.4,
                format: NormalFormat::Opengl,
                detail_weight: 0.72,
            },
        )
        .with_input("input", "height"),
        NodeDef::new(
            "ao",
            NodeOp::HeightToAo {
                radius: 0.032,
                strength: 1.20,
                directions: 12,
                steps: 8,
            },
        )
        .with_input("input", "height"),
        NodeDef::new(
            "curvature",
            NodeOp::HeightToCurvature {
                strength: 1.4,
                radius: 0.008,
            },
        )
        .with_input("input", "height"),
        NodeDef::new(
            "wood_tone",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.36,
            },
        )
        .with_input("bg", "grain_per_plank")
        .with_input("fg", "plank_ff.random_gray"),
        // Authentic aged weathered oak/walnut timber palette (desaturated natural browns, zero candy orange)
        NodeDef::new(
            "wood_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.14, 0.09, 0.06, 1.0]),
                    (0.25, [0.25, 0.16, 0.10, 1.0]),
                    (0.52, [0.38, 0.25, 0.15, 1.0]),
                    (0.78, [0.49, 0.35, 0.22, 1.0]),
                    (1.00, [0.58, 0.44, 0.30, 1.0]),
                ],
            },
        )
        .with_input("input", "wood_tone"),
        NodeDef::new(
            "seam_dark",
            NodeOp::ConstantColor {
                rgba: [0.05, 0.035, 0.025, 1.0],
            },
        ),
        NodeDef::new("seam_mask", NodeOp::Invert).with_input("input", "planks.mask"),
        NodeDef::new(
            "wood_with_seams",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.94,
            },
        )
        .with_input("bg", "wood_color")
        .with_input("fg", "seam_dark")
        .with_input("mask", "seam_mask"),
        NodeDef::new(
            "color_ao",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.38,
            },
        )
        .with_input("bg", "wood_with_seams")
        .with_input("fg", "ao"),
        NodeDef::new(
            "edge_wear_mask",
            NodeOp::HistogramScan {
                position: 0.34,
                contrast: 0.82,
                invert_position: false,
            },
        )
        .with_input("input", "curvature"),
        NodeDef::new(
            "wear_tint",
            NodeOp::ConstantColor {
                rgba: [0.66, 0.55, 0.43, 1.0],
            },
        ),
        NodeDef::new(
            "base_color",
            NodeOp::Blend {
                mode: BlendMode::Screen,
                opacity: 0.14,
            },
        )
        .with_input("bg", "color_ao")
        .with_input("fg", "wear_tint")
        .with_input("mask", "edge_wear_mask"),
        // Authentic satin-matte oiled timber roughness (pores rougher, raised grain subtly satin)
        NodeDef::new(
            "wood_rough",
            NodeOp::RoughnessFromHeight {
                base_roughness: 0.62,
                variation: 0.14,
                invert: true,
                min_roughness: 0.46,
                max_roughness: 0.86,
            },
        )
        .with_input("input", "grain_per_plank"),
        NodeDef::new("seam_rough", NodeOp::ConstantGray { value: 0.94 }),
        NodeDef::new(
            "roughness",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
        )
        .with_input("bg", "wood_rough")
        .with_input("fg", "seam_rough")
        .with_input("mask", "seam_mask"),
        NodeDef::new("metallic", NodeOp::ConstantGray { value: 0.0 }),
    ];

    MaterialGraph {
        name: "aged_wood_planks".to_string(),
        seed: 123,
        resolution,
        exposed_params,
        nodes,
        outputs: PbrOutputMap {
            base_color: Some(InputRef::node("base_color")),
            height: Some(InputRef::node("height")),
            normal: Some(InputRef::node("normal")),
            roughness: Some(InputRef::node("roughness")),
            metallic: Some(InputRef::node("metallic")),
            ao: Some(InputRef::node("ao")),
            emissive: None,
        },
    }
}

/// Stylized Hand-Painted 3×3 Stone Tiles preset:
/// Cool dusty lavender-gray hand-painted 3×3 square stone tiles with crisp dark charcoal grout,
/// gouache painterly tonal washes, organic concave stone dimples, meandering chalky marble veins
/// with hairline crack cores, and signature creamy-white top-left directional bevel highlights.
pub fn stylized_painted_tiles(resolution: u32) -> MaterialGraph {
    let mut exposed_params = BTreeMap::new();
    exposed_params.insert(
        "grout_width".to_string(),
        ExposedParam {
            description: "Half-gap width of dark charcoal grout crevices between 3x3 square tiles"
                .to_string(),
            value: ParamValue::Float { value: 0.024 },
            min: Some(0.010),
            max: Some(0.044),
            bindings: vec![
                ParamBinding {
                    node_id: "tiles".to_string(),
                    field: "gap_x".to_string(),
                    scale: 1.0,
                    bias: 0.0,
                },
                ParamBinding {
                    node_id: "tiles".to_string(),
                    field: "gap_y".to_string(),
                    scale: 1.0,
                    bias: 0.0,
                },
            ],
        },
    );
    exposed_params.insert(
        "edge_highlight".to_string(),
        ExposedParam {
            description: "Intensity of signature creamy-white painterly top-left bevel highlights"
                .to_string(),
            value: ParamValue::Float { value: 0.86 },
            min: Some(0.0),
            max: Some(1.0),
            bindings: vec![
                ParamBinding {
                    node_id: "base_color".to_string(),
                    field: "opacity".to_string(),
                    scale: 1.0,
                    bias: 0.0,
                },
                ParamBinding {
                    node_id: "color_edge_hl_soft".to_string(),
                    field: "opacity".to_string(),
                    scale: 0.68,
                    bias: 0.0,
                },
            ],
        },
    );
    exposed_params.insert(
        "vein_intensity".to_string(),
        ExposedParam {
            description: "Opacity of meandering pale marble/plaster veins across stone tiles"
                .to_string(),
            value: ParamValue::Float { value: 0.85 },
            min: Some(0.0),
            max: Some(1.0),
            bindings: vec![
                ParamBinding {
                    node_id: "color_veins_core".to_string(),
                    field: "opacity".to_string(),
                    scale: 1.0,
                    bias: 0.0,
                },
                ParamBinding {
                    node_id: "color_veins_wash".to_string(),
                    field: "opacity".to_string(),
                    scale: 0.54,
                    bias: 0.0,
                },
            ],
        },
    );
    exposed_params.insert(
        "normal_strength".to_string(),
        float_param(
            "Tangent-space normal relief depth for beveled tiles, dimples, and veins",
            2.6,
            0.5,
            5.5,
            "normal",
            "strength",
        ),
    );
    exposed_params.insert(
        "roughness_base".to_string(),
        float_param(
            "Base matte-to-satin roughness of hand-painted stone tile faces",
            0.66,
            0.35,
            0.90,
            "stone_rough",
            "base_roughness",
        ),
    );

    let nodes = vec![
        // ===== 1. Exact 3x3 square tile layout with organic hand-painted edge wobble =====
        NodeDef::new(
            "tiles",
            NodeOp::TileGenerator {
                count_x: 3,
                count_y: 3,
                offset_stagger: 0.0,
                gap_x: 0.024,
                gap_y: 0.024,
                bevel: 0.12,
                size_random: 0.005,
                pos_random: 0.003,
                rot_random_deg: 0.25,
                luma_random: 0.04,
                shape: TileShape::Square,
                seed: 901,
            },
        ),
        NodeDef::new(
            "edge_wobble_x",
            NodeOp::PerlinNoise {
                scale_x: 9.0,
                scale_y: 9.0,
                octaves: 3,
                persistence: 0.50,
                lacunarity: 2.0,
                seed: 902,
                ridged: false,
            },
        ),
        NodeDef::new(
            "edge_wobble_y",
            NodeOp::PerlinNoise {
                scale_x: 9.0,
                scale_y: 9.0,
                octaves: 3,
                persistence: 0.50,
                lacunarity: 2.0,
                seed: 903,
                ridged: false,
            },
        ),
        NodeDef::new(
            "tile_mask_w1",
            NodeOp::DirectionalWarp {
                intensity: 0.0036,
                angle_deg: 28.0,
            },
        )
        .with_input("source", "tiles.mask")
        .with_input("warp", "edge_wobble_x"),
        NodeDef::new(
            "tile_mask_w2",
            NodeOp::DirectionalWarp {
                intensity: 0.0036,
                angle_deg: 118.0,
            },
        )
        .with_input("source", "tile_mask_w1")
        .with_input("warp", "edge_wobble_y"),
        NodeDef::new(
            "tile_mask_clean",
            NodeOp::HistogramScan {
                position: 0.50,
                contrast: 0.90,
                invert_position: false,
            },
        )
        .with_input("input", "tile_mask_w2"),
        NodeDef::new(
            "tile_ff",
            NodeOp::FloodFill {
                threshold: 0.50,
                seed: 904,
            },
        )
        .with_input("input", "tile_mask_clean"),
        // Crisp flat-topped hand-cut stone slab bevel (NOT puffy cushion tiles!)
        NodeDef::new(
            "tile_bevel_raw",
            NodeOp::Bevel {
                distance: 0.016,
                smoothing: 0.0022,
                corner_mode: BevelCornerMode::Round,
                threshold: 0.50,
            },
        )
        .with_input("input", "tile_mask_clean"),
        NodeDef::new(
            "chip_slope_noise",
            NodeOp::PerlinNoise {
                scale_x: 15.0,
                scale_y: 15.0,
                octaves: 4,
                persistence: 0.52,
                lacunarity: 2.0,
                seed: 905,
                ridged: false,
            },
        ),
        NodeDef::new(
            "tile_bevel_chipped",
            NodeOp::SlopeBlur {
                intensity: 0.0042,
                samples: 10,
                mode: SlopeBlurMode::Min,
            },
        )
        .with_input("source", "tile_bevel_raw")
        .with_input("slope", "chip_slope_noise"),
        NodeDef::new(
            "tile_plateau",
            NodeOp::Levels {
                in_low: 0.0,
                in_high: 1.0,
                gamma: 1.85,
                out_low: 0.0,
                out_high: 0.87,
            },
        )
        .with_input("input", "tile_bevel_chipped"),
        NodeDef::new(
            "tile_crown",
            NodeOp::Blend {
                mode: BlendMode::Add,
                opacity: 0.05,
            },
        )
        .with_input("bg", "tile_plateau")
        .with_input("fg", "tile_ff.distance_to_edge")
        .with_input("mask", "tile_mask_clean"),
        NodeDef::new(
            "tile_tilted",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.08,
            },
        )
        .with_input("bg", "tile_crown")
        .with_input("fg", "tile_ff.random_slope")
        .with_input("mask", "tile_mask_clean"),
        NodeDef::new(
            "tile_varied",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.06,
            },
        )
        .with_input("bg", "tile_tilted")
        .with_input("fg", "tile_ff.random_gray")
        .with_input("mask", "tile_mask_clean"),
        // ===== 2. Luscious Hand-Painted Gouache Brushwork (Soft-Edged Overlapping Paint Blotches) =====
        NodeDef::new(
            "gouache_cells_a",
            NodeOp::VoronoiCells {
                scale_x: 7.0,
                scale_y: 7.0,
                jitter: 0.90,
                seed: 910,
            },
        ),
        NodeDef::new(
            "gouache_warp_1",
            NodeOp::PerlinNoise {
                scale_x: 5.0,
                scale_y: 5.0,
                octaves: 3,
                persistence: 0.50,
                lacunarity: 2.0,
                seed: 911,
                ridged: false,
            },
        ),
        NodeDef::new(
            "gouache_warp_2",
            NodeOp::PerlinNoise {
                scale_x: 5.0,
                scale_y: 5.0,
                octaves: 3,
                persistence: 0.50,
                lacunarity: 2.0,
                seed: 912,
                ridged: false,
            },
        ),
        NodeDef::new(
            "gouache_a_w1",
            NodeOp::DirectionalWarp {
                intensity: 0.072,
                angle_deg: 22.0,
            },
        )
        .with_input("source", "gouache_cells_a.cell_id")
        .with_input("warp", "gouache_warp_1"),
        NodeDef::new(
            "gouache_a_w2",
            NodeOp::DirectionalWarp {
                intensity: 0.072,
                angle_deg: 112.0,
            },
        )
        .with_input("source", "gouache_a_w1")
        .with_input("warp", "gouache_warp_2"),
        // Sweet-spot gouache softening: visible hand-painted washes without hard Voronoi camo
        NodeDef::new("gouache_a_soft", NodeOp::Blur { radius: 0.0046 })
            .with_input("input", "gouache_a_w2"),
        NodeDef::new(
            "gouache_broad",
            NodeOp::SlopeBlur {
                intensity: 0.019,
                samples: 12,
                mode: SlopeBlurMode::Blur,
            },
        )
        .with_input("source", "gouache_a_soft")
        .with_input("slope", "gouache_warp_1"),
        // Secondary medium gouache paint dabs
        NodeDef::new(
            "gouache_cells_b",
            NodeOp::VoronoiCells {
                scale_x: 13.0,
                scale_y: 13.0,
                jitter: 0.92,
                seed: 915,
            },
        ),
        NodeDef::new(
            "gouache_b_w1",
            NodeOp::DirectionalWarp {
                intensity: 0.048,
                angle_deg: 58.0,
            },
        )
        .with_input("source", "gouache_cells_b.cell_id")
        .with_input("warp", "gouache_warp_2"),
        NodeDef::new("gouache_b_soft", NodeOp::Blur { radius: 0.0032 })
            .with_input("input", "gouache_b_w1"),
        NodeDef::new(
            "gouache_med",
            NodeOp::SlopeBlur {
                intensity: 0.012,
                samples: 8,
                mode: SlopeBlurMode::Blur,
            },
        )
        .with_input("source", "gouache_b_soft")
        .with_input("slope", "gouache_warp_1"),
        // Smooth organic watercolor stone washes
        NodeDef::new(
            "wash_base_lo",
            NodeOp::PerlinNoise {
                scale_x: 4.0,
                scale_y: 4.0,
                octaves: 3,
                persistence: 0.50,
                lacunarity: 2.0,
                seed: 913,
                ridged: false,
            },
        ),
        NodeDef::new(
            "brush_sweep_raw",
            NodeOp::PerlinNoise {
                scale_x: 5.0,
                scale_y: 15.0,
                octaves: 3,
                persistence: 0.46,
                lacunarity: 2.0,
                seed: 916,
                ridged: false,
            },
        ),
        NodeDef::new(
            "brush_sweep",
            NodeOp::DirectionalWarp {
                intensity: 0.055,
                angle_deg: 18.0,
            },
        )
        .with_input("source", "brush_sweep_raw")
        .with_input("warp", "gouache_warp_1"),
        NodeDef::new(
            "paint_ab",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.52,
            },
        )
        .with_input("bg", "wash_base_lo")
        .with_input("fg", "gouache_broad"),
        NodeDef::new(
            "paint_abc",
            NodeOp::Blend {
                mode: BlendMode::SoftLight,
                opacity: 0.44,
            },
        )
        .with_input("bg", "paint_ab")
        .with_input("fg", "gouache_med"),
        NodeDef::new(
            "paint_final_raw",
            NodeOp::Blend {
                mode: BlendMode::SoftLight,
                opacity: 0.30,
            },
        )
        .with_input("bg", "paint_abc")
        .with_input("fg", "brush_sweep"),
        NodeDef::new(
            "paint_stretched",
            NodeOp::Levels {
                in_low: 0.16,
                in_high: 0.84,
                gamma: 1.0,
                out_low: 0.04,
                out_high: 0.96,
            },
        )
        .with_input("input", "paint_final_raw"),
        // Decouple brushwork per tile so each tile reads as individually hand-painted
        NodeDef::new(
            "painterly_per_tile",
            NodeOp::DirectionalWarp {
                intensity: 0.45,
                angle_deg: 35.0,
            },
        )
        .with_input("source", "paint_stretched")
        .with_input("warp", "tile_ff.random_gray"),
        NodeDef::new(
            "tile_faceted",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.075,
            },
        )
        .with_input("bg", "tile_varied")
        .with_input("fg", "painterly_per_tile")
        .with_input("mask", "tile_mask_clean"),
        // ===== 3. Shallow Asymmetrical Sculpted Stone Dimples / Scooped Chips (2-4 per tile) =====
        NodeDef::new(
            "dimple_shape",
            NodeOp::Shape {
                kind: ShapeKind::Bell,
                scale: 0.84,
                sides: 6,
                rounding: 0.0,
                bevel: 0.25,
            },
        ),
        NodeDef::new(
            "dimple_cluster",
            NodeOp::PerlinNoise {
                scale_x: 4.0,
                scale_y: 4.0,
                octaves: 3,
                persistence: 0.50,
                lacunarity: 2.0,
                seed: 920,
                ridged: false,
            },
        ),
        NodeDef::new(
            "dimple_inner_mask",
            NodeOp::Levels {
                in_low: 0.24,
                in_high: 0.46,
                gamma: 1.0,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "tile_ff.distance_to_edge"),
        NodeDef::new(
            "dimple_valid_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "dimple_inner_mask")
        .with_input("fg", "dimple_cluster"),
        NodeDef::new(
            "dimples_scatter",
            NodeOp::TileSampler {
                count_x: 8,
                count_y: 8,
                offset_stagger: 0.40,
                scale: 0.42,
                size_random: 0.58,
                pos_random: 0.84,
                rot_random_deg: 180.0,
                luma_random: 0.52,
                scale_map_strength: 0.0,
                rot_map_strength: 0.0,
                mask_threshold: 0.35,
                blend_mode: ScatterBlendMode::Max,
                seed: 921,
            },
        )
        .with_input("pattern", "dimple_shape")
        .with_input("mask_map", "dimple_valid_mask"),
        NodeDef::new(
            "dimples_warped_1",
            NodeOp::DirectionalWarp {
                intensity: 0.026,
                angle_deg: 38.0,
            },
        )
        .with_input("source", "dimples_scatter")
        .with_input("warp", "gouache_warp_1"),
        NodeDef::new(
            "dimples_warped",
            NodeOp::DirectionalWarp {
                intensity: 0.018,
                angle_deg: 128.0,
            },
        )
        .with_input("source", "dimples_warped_1")
        .with_input("warp", "gouache_warp_2"),
        NodeDef::new(
            "dimples_organic",
            NodeOp::SlopeBlur {
                intensity: 0.0075,
                samples: 8,
                mode: SlopeBlurMode::Min,
            },
        )
        .with_input("source", "dimples_warped")
        .with_input("slope", "chip_slope_noise"),
        // Dedicated shallow concave shading crescents (top-left cool shadow, bottom-right pale lip)
        NodeDef::new(
            "dimple_shift",
            NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: 0.0055,
                offset_y: 0.0055,
            },
        )
        .with_input("input", "dimples_organic"),
        NodeDef::new(
            "dimple_hl_raw",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 1.0,
            },
        )
        .with_input("bg", "dimple_shift")
        .with_input("fg", "dimples_organic"),
        NodeDef::new(
            "dimple_hl_mask",
            NodeOp::Levels {
                in_low: 0.04,
                in_high: 0.40,
                gamma: 1.1,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "dimple_hl_raw"),
        NodeDef::new(
            "dimple_sh_raw",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 1.0,
            },
        )
        .with_input("bg", "dimples_organic")
        .with_input("fg", "dimple_shift"),
        NodeDef::new(
            "dimple_sh_mask",
            NodeOp::Levels {
                in_low: 0.05,
                in_high: 0.44,
                gamma: 1.1,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "dimple_sh_raw"),
        NodeDef::new(
            "tile_dimpled",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 0.045,
            },
        )
        .with_input("bg", "tile_faceted")
        .with_input("fg", "dimples_organic")
        .with_input("mask", "tile_mask_clean"),
        // ===== 4. Bold Fluid Meandering Chalk / Marble Veins & Sparse Offset Hairline Cracks =====
        NodeDef::new(
            "vein_voronoi",
            NodeOp::VoronoiCells {
                scale_x: 3.0,
                scale_y: 3.0,
                jitter: 0.92,
                seed: 930,
            },
        ),
        NodeDef::new(
            "vein_warp_a",
            NodeOp::PerlinNoise {
                scale_x: 3.0,
                scale_y: 3.0,
                octaves: 3,
                persistence: 0.52,
                lacunarity: 2.0,
                seed: 931,
                ridged: false,
            },
        ),
        NodeDef::new(
            "vein_warp_b",
            NodeOp::PerlinNoise {
                scale_x: 3.0,
                scale_y: 3.0,
                octaves: 3,
                persistence: 0.52,
                lacunarity: 2.0,
                seed: 932,
                ridged: false,
            },
        ),
        NodeDef::new(
            "vein_warp_fine",
            NodeOp::PerlinNoise {
                scale_x: 12.0,
                scale_y: 12.0,
                octaves: 3,
                persistence: 0.50,
                lacunarity: 2.0,
                seed: 933,
                ridged: false,
            },
        ),
        NodeDef::new(
            "vein_w1",
            NodeOp::DirectionalWarp {
                intensity: 0.17,
                angle_deg: 24.0,
            },
        )
        .with_input("source", "vein_voronoi.edge_distance")
        .with_input("warp", "vein_warp_a"),
        NodeDef::new(
            "vein_w2",
            NodeOp::DirectionalWarp {
                intensity: 0.17,
                angle_deg: 114.0,
            },
        )
        .with_input("source", "vein_w1")
        .with_input("warp", "vein_warp_b"),
        NodeDef::new(
            "vein_dist",
            NodeOp::DirectionalWarp {
                intensity: 0.020,
                angle_deg: 65.0,
            },
        )
        .with_input("source", "vein_w2")
        .with_input("warp", "vein_warp_fine"),
        NodeDef::new("vein_inv_raw", NodeOp::Invert).with_input("input", "vein_dist"),
        // Organic pinch-and-flare width modulation before thresholding
        NodeDef::new(
            "vein_inv",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 0.055,
            },
        )
        .with_input("bg", "vein_inv_raw")
        .with_input("fg", "gouache_warp_2"),
        NodeDef::new(
            "vein_sparse_noise",
            NodeOp::PerlinNoise {
                scale_x: 2.0,
                scale_y: 2.0,
                octaves: 3,
                persistence: 0.55,
                lacunarity: 2.0,
                seed: 934,
                ridged: false,
            },
        ),
        NodeDef::new(
            "vein_sparse_mask",
            NodeOp::Levels {
                in_low: 0.32,
                in_high: 0.68,
                gamma: 1.0,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "vein_sparse_noise"),
        NodeDef::new(
            "vein_crack_sparse",
            NodeOp::Levels {
                in_low: 0.58,
                in_high: 0.82,
                gamma: 1.0,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "vein_sparse_noise"),
        // Broad smoky chalky plaster smear around veins
        NodeDef::new(
            "vein_wash_raw",
            NodeOp::HistogramScan {
                position: 0.105,
                contrast: 0.68,
                invert_position: false,
            },
        )
        .with_input("input", "vein_inv"),
        NodeDef::new(
            "vein_wash_sloped",
            NodeOp::SlopeBlur {
                intensity: 0.017,
                samples: 10,
                mode: SlopeBlurMode::Blur,
            },
        )
        .with_input("source", "vein_wash_raw")
        .with_input("slope", "gouache_warp_1"),
        NodeDef::new(
            "vein_wash_pre",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_wash_sloped")
        .with_input("fg", "vein_sparse_mask"),
        // Bold organic pale marble vein filament (flares at forks, pinches thin along stretches)
        NodeDef::new(
            "vein_core_raw",
            NodeOp::HistogramScan {
                position: 0.032,
                contrast: 0.88,
                invert_position: false,
            },
        )
        .with_input("input", "vein_inv"),
        NodeDef::new(
            "vein_core_sloped",
            NodeOp::SlopeBlur {
                intensity: 0.0075,
                samples: 8,
                mode: SlopeBlurMode::Max,
            },
        )
        .with_input("source", "vein_core_raw")
        .with_input("slope", "gouache_warp_1"),
        NodeDef::new(
            "vein_core_pre",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_core_sloped")
        .with_input("fg", "vein_sparse_mask"),
        // Offset dark hairline crack tucked along one edge of strongest veins
        NodeDef::new(
            "vein_crack_raw",
            NodeOp::HistogramScan {
                position: 0.011,
                contrast: 0.94,
                invert_position: false,
            },
        )
        .with_input("input", "vein_inv"),
        NodeDef::new(
            "vein_crack_shift",
            NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: -0.0032,
                offset_y: -0.0032,
            },
        )
        .with_input("input", "vein_crack_raw"),
        NodeDef::new(
            "vein_crack_pre",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_crack_shift")
        .with_input("fg", "vein_crack_sparse"),
        // Subtle 3D vein relief inside tile height
        NodeDef::new(
            "vein_core_tile_h",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_core_pre")
        .with_input("fg", "tile_mask_clean"),
        NodeDef::new(
            "vein_crack_tile_h",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_crack_pre")
        .with_input("fg", "tile_mask_clean"),
        NodeDef::new(
            "tile_h_vein_ridge",
            NodeOp::Blend {
                mode: BlendMode::Add,
                opacity: 0.018,
            },
        )
        .with_input("bg", "tile_dimpled")
        .with_input("fg", "vein_core_tile_h"),
        NodeDef::new(
            "tile_height_full",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 0.036,
            },
        )
        .with_input("bg", "tile_h_vein_ridge")
        .with_input("fg", "vein_crack_tile_h"),
        // ===== 5. Crisp Dark Charcoal Grout Bed & HeightBlend =====
        NodeDef::new(
            "mortar_noise",
            NodeOp::PerlinNoise {
                scale_x: 18.0,
                scale_y: 18.0,
                octaves: 4,
                persistence: 0.56,
                lacunarity: 2.0,
                seed: 940,
                ridged: false,
            },
        ),
        NodeDef::new(
            "mortar_height",
            NodeOp::Levels {
                in_low: 0.0,
                in_high: 1.0,
                gamma: 1.0,
                out_low: 0.09,
                out_high: 0.18,
            },
        )
        .with_input("input", "mortar_noise"),
        // Cohesive cool dusty lavender-gray hand-painted stone palette with rich gouache washes
        NodeDef::new(
            "tile_tint_subtle",
            NodeOp::Levels {
                in_low: 0.0,
                in_high: 1.0,
                gamma: 1.0,
                out_low: 0.30,
                out_high: 0.70,
            },
        )
        .with_input("input", "tile_ff.random_gray"),
        NodeDef::new(
            "stone_tone_driver",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.76,
            },
        )
        .with_input("bg", "tile_tint_subtle")
        .with_input("fg", "painterly_per_tile"),
        NodeDef::new(
            "stone_base_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.580, 0.562, 0.596, 1.0]),
                    (0.26, [0.632, 0.618, 0.646, 1.0]),
                    (0.52, [0.674, 0.662, 0.686, 1.0]),
                    (0.78, [0.716, 0.706, 0.722, 1.0]),
                    (1.00, [0.758, 0.750, 0.760, 1.0]),
                ],
            },
        )
        .with_input("input", "stone_tone_driver"),
        NodeDef::new(
            "grout_color",
            NodeOp::GradientMap {
                stops: vec![
                    (0.00, [0.165, 0.155, 0.172, 1.0]),
                    (0.50, [0.245, 0.232, 0.252, 1.0]),
                    (1.00, [0.345, 0.332, 0.348, 1.0]),
                ],
            },
        )
        .with_input("input", "mortar_noise"),
        NodeDef::new(
            "height_blend",
            NodeOp::HeightBlend {
                height_offset: 0.0,
                contrast: 0.86,
            },
        )
        .with_input("height_a", "tile_height_full")
        .with_input("height_b", "mortar_height")
        .with_input("color_a", "stone_base_color")
        .with_input("color_b", "grout_color"),
        NodeDef::new("stone_face_mask", NodeOp::Invert).with_input("input", "height_blend.mask"),
        // Raised bevel-shoulder mask so creamy edge highlights sit cleanly ON the stone lip, never in grout
        NodeDef::new(
            "stone_shoulder_mask",
            NodeOp::Levels {
                in_low: 0.22,
                in_high: 0.46,
                gamma: 1.0,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "tile_bevel_chipped"),
        // Cleanly clip veins strictly inside stone faces (zero bleed across dark charcoal grout!)
        NodeDef::new(
            "vein_wash_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_wash_pre")
        .with_input("fg", "stone_face_mask"),
        NodeDef::new(
            "vein_core_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_core_pre")
        .with_input("fg", "stone_face_mask"),
        NodeDef::new(
            "vein_crack_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "vein_crack_pre")
        .with_input("fg", "stone_face_mask"),
        // ===== 6. PBR Geometric Derivatives (Normal, AO, Curvature) =====
        NodeDef::new(
            "normal",
            NodeOp::HeightToNormal {
                strength: 2.6,
                format: NormalFormat::Opengl,
                detail_weight: 0.48,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "ao",
            NodeOp::HeightToAo {
                radius: 0.032,
                strength: 1.22,
                directions: 14,
                steps: 8,
            },
        )
        .with_input("input", "height_blend.height"),
        NodeDef::new(
            "curvature",
            NodeOp::HeightToCurvature {
                strength: 1.4,
                radius: 0.010,
            },
        )
        .with_input("input", "height_blend.height"),
        // ===== 7. Expressive Hand-Painted Asymmetric Creamy-White Top-Left Rim Strokes =====
        NodeDef::new(
            "bevel_shift_wide",
            NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: 0.024,
                offset_y: 0.024,
            },
        )
        .with_input("input", "tile_bevel_chipped"),
        NodeDef::new(
            "bevel_shift_tight",
            NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: 0.014,
                offset_y: 0.014,
            },
        )
        .with_input("input", "tile_bevel_chipped"),
        // Crisp narrow bottom-right shadow rim (flat stone slabs, NOT puffy cushions!)
        NodeDef::new(
            "bevel_shift_br",
            NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: 0.0065,
                offset_y: 0.0065,
            },
        )
        .with_input("input", "tile_bevel_chipped"),
        NodeDef::new(
            "tl_diff_wide",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 1.0,
            },
        )
        .with_input("bg", "tile_bevel_chipped")
        .with_input("fg", "bevel_shift_wide"),
        NodeDef::new(
            "tl_diff_tight",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 1.0,
            },
        )
        .with_input("bg", "tile_bevel_chipped")
        .with_input("fg", "bevel_shift_tight"),
        NodeDef::new(
            "br_diff",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 1.0,
            },
        )
        .with_input("bg", "bevel_shift_br")
        .with_input("fg", "tile_bevel_chipped"),
        NodeDef::new(
            "br_shadow_raw",
            NodeOp::Levels {
                in_low: 0.05,
                in_high: 0.42,
                gamma: 1.15,
                out_low: 0.0,
                out_high: 1.0,
            },
        )
        .with_input("input", "br_diff"),
        NodeDef::new(
            "br_shadow_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "br_shadow_raw")
        .with_input("fg", "stone_face_mask"),
        // Multi-scale painterly brush variation (flares wide at corners, breaks & chips along edges!)
        NodeDef::new(
            "rim_brush_noise",
            NodeOp::PerlinNoise {
                scale_x: 4.0,
                scale_y: 4.0,
                octaves: 3,
                persistence: 0.54,
                lacunarity: 2.0,
                seed: 950,
                ridged: false,
            },
        ),
        NodeDef::new(
            "rim_notch_noise",
            NodeOp::PerlinNoise {
                scale_x: 11.0,
                scale_y: 11.0,
                octaves: 3,
                persistence: 0.52,
                lacunarity: 2.0,
                seed: 951,
                ridged: false,
            },
        ),
        NodeDef::new(
            "rim_breakup_mix",
            NodeOp::Blend {
                mode: BlendMode::Overlay,
                opacity: 0.54,
            },
        )
        .with_input("bg", "rim_brush_noise")
        .with_input("fg", "rim_notch_noise"),
        NodeDef::new(
            "rim_brush_var",
            NodeOp::Levels {
                in_low: 0.16,
                in_high: 0.84,
                gamma: 1.0,
                out_low: 0.34,
                out_high: 1.0,
            },
        )
        .with_input("input", "rim_breakup_mix"),
        NodeDef::new(
            "tl_wide_warped",
            NodeOp::DirectionalWarp {
                intensity: 0.020,
                angle_deg: 42.0,
            },
        )
        .with_input("source", "tl_diff_wide")
        .with_input("warp", "rim_brush_noise"),
        NodeDef::new(
            "tl_wide_sloped",
            NodeOp::SlopeBlur {
                intensity: 0.014,
                samples: 10,
                mode: SlopeBlurMode::Max,
            },
        )
        .with_input("source", "tl_wide_warped")
        .with_input("slope", "gouache_broad"),
        NodeDef::new(
            "tl_soft_mod",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "tl_wide_sloped")
        .with_input("fg", "rim_brush_var"),
        NodeDef::new(
            "tl_soft_scan",
            NodeOp::HistogramScan {
                position: 0.70,
                contrast: 0.62,
                invert_position: false,
            },
        )
        .with_input("input", "tl_soft_mod"),
        // Occasional right/bottom corner wear glints
        NodeDef::new(
            "curv_edge_raw",
            NodeOp::HistogramScan {
                position: 0.35,
                contrast: 0.78,
                invert_position: false,
            },
        )
        .with_input("input", "curvature"),
        NodeDef::new(
            "curv_edge_var",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "curv_edge_raw")
        .with_input("fg", "rim_brush_var"),
        NodeDef::new(
            "edge_hl_soft_comb",
            NodeOp::Blend {
                mode: BlendMode::Max,
                opacity: 0.32,
            },
        )
        .with_input("bg", "tl_soft_scan")
        .with_input("fg", "curv_edge_var"),
        NodeDef::new(
            "edge_hl_soft_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "edge_hl_soft_comb")
        .with_input("fg", "stone_shoulder_mask"),
        // Expressive creamy-chalky flat-brush core along top & left stone rims
        NodeDef::new(
            "tl_tight_warped",
            NodeOp::DirectionalWarp {
                intensity: 0.015,
                angle_deg: 42.0,
            },
        )
        .with_input("source", "tl_diff_tight")
        .with_input("warp", "rim_breakup_mix"),
        NodeDef::new(
            "tl_tight_sloped",
            NodeOp::SlopeBlur {
                intensity: 0.010,
                samples: 8,
                mode: SlopeBlurMode::Max,
            },
        )
        .with_input("source", "tl_tight_warped")
        .with_input("slope", "gouache_broad"),
        NodeDef::new(
            "tl_core_mod",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "tl_tight_sloped")
        .with_input("fg", "rim_brush_var"),
        NodeDef::new(
            "tl_core_scan",
            NodeOp::HistogramScan {
                position: 0.66,
                contrast: 0.72,
                invert_position: false,
            },
        )
        .with_input("input", "tl_core_mod"),
        NodeDef::new(
            "edge_hl_core_mask",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 1.0,
            },
        )
        .with_input("bg", "tl_core_scan")
        .with_input("fg", "stone_shoulder_mask"),
        // Subtle hand-painted dark contour notch along inner drop of bold white highlight
        NodeDef::new(
            "rim_inner_shift",
            NodeOp::Transform2D {
                scale_x: 1.0,
                scale_y: 1.0,
                rotate_deg: 0.0,
                offset_x: 0.0050,
                offset_y: 0.0050,
            },
        )
        .with_input("input", "edge_hl_core_mask"),
        NodeDef::new(
            "rim_inner_contour",
            NodeOp::Blend {
                mode: BlendMode::Subtract,
                opacity: 1.0,
            },
        )
        .with_input("bg", "rim_inner_shift")
        .with_input("fg", "edge_hl_core_mask"),
        // ===== 8. Final Hand-Painted BaseColor Compositing =====
        NodeDef::new(
            "color_ao",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.28,
            },
        )
        .with_input("bg", "height_blend.color")
        .with_input("fg", "ao"),
        // Soft concave stone dimple interior shadow + pale lower-right catchlight lip
        NodeDef::new(
            "dimple_sh_col",
            NodeOp::ConstantColor {
                rgba: [0.55, 0.53, 0.57, 1.0],
            },
        ),
        NodeDef::new(
            "color_dimple_sh",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.36,
            },
        )
        .with_input("bg", "color_ao")
        .with_input("fg", "dimple_sh_col")
        .with_input("mask", "dimple_sh_mask"),
        NodeDef::new(
            "dimple_hl_col",
            NodeOp::ConstantColor {
                rgba: [0.86, 0.85, 0.86, 1.0],
            },
        ),
        NodeDef::new(
            "color_dimple_hl",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.58,
            },
        )
        .with_input("bg", "color_dimple_sh")
        .with_input("fg", "dimple_hl_col")
        .with_input("mask", "dimple_hl_mask"),
        // Crisp narrow bottom-right bevel shadow meeting dark charcoal grout
        NodeDef::new(
            "shadow_tint",
            NodeOp::ConstantColor {
                rgba: [0.36, 0.34, 0.38, 1.0],
            },
        ),
        NodeDef::new(
            "color_br_shadow",
            NodeOp::Blend {
                mode: BlendMode::Multiply,
                opacity: 0.30,
            },
        )
        .with_input("bg", "color_dimple_hl")
        .with_input("fg", "shadow_tint")
        .with_input("mask", "br_shadow_mask"),
        // Subtle hand-painted inner bevel contour line
        NodeDef::new(
            "contour_col",
            NodeOp::ConstantColor {
                rgba: [0.48, 0.46, 0.50, 1.0],
            },
        ),
        NodeDef::new(
            "color_rim_contour",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.24,
            },
        )
        .with_input("bg", "color_br_shadow")
        .with_input("fg", "contour_col")
        .with_input("mask", "rim_inner_contour"),
        // Meandering chalky marble veins + subtle offset hairline crack
        NodeDef::new(
            "vein_wash_col",
            NodeOp::ConstantColor {
                rgba: [0.83, 0.82, 0.835, 1.0],
            },
        ),
        NodeDef::new(
            "color_veins_wash",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.50,
            },
        )
        .with_input("bg", "color_rim_contour")
        .with_input("fg", "vein_wash_col")
        .with_input("mask", "vein_wash_mask"),
        NodeDef::new(
            "crack_dark_col",
            NodeOp::ConstantColor {
                rgba: [0.36, 0.34, 0.38, 1.0],
            },
        ),
        NodeDef::new(
            "color_veins_crack",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.50,
            },
        )
        .with_input("bg", "color_veins_wash")
        .with_input("fg", "crack_dark_col")
        .with_input("mask", "vein_crack_mask"),
        NodeDef::new(
            "vein_core_col",
            NodeOp::ConstantColor {
                rgba: [0.92, 0.91, 0.918, 1.0],
            },
        ),
        NodeDef::new(
            "color_veins_core",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.85,
            },
        )
        .with_input("bg", "color_veins_crack")
        .with_input("fg", "vein_core_col")
        .with_input("mask", "vein_core_mask"),
        // Signature creamy-white chalky painterly top-left bevel highlights
        NodeDef::new(
            "hl_soft_col",
            NodeOp::ConstantColor {
                rgba: [0.83, 0.82, 0.83, 1.0],
            },
        ),
        NodeDef::new(
            "color_edge_hl_soft",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.58,
            },
        )
        .with_input("bg", "color_veins_core")
        .with_input("fg", "hl_soft_col")
        .with_input("mask", "edge_hl_soft_mask"),
        NodeDef::new(
            "hl_core_col",
            NodeOp::ConstantColor {
                rgba: [0.91, 0.90, 0.905, 1.0],
            },
        ),
        NodeDef::new(
            "base_color",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.86,
            },
        )
        .with_input("bg", "color_edge_hl_soft")
        .with_input("fg", "hl_core_col")
        .with_input("mask", "edge_hl_core_mask"),
        // ===== 9. PBR Roughness & Metallic =====
        NodeDef::new(
            "stone_rough",
            NodeOp::RoughnessFromHeight {
                base_roughness: 0.66,
                variation: 0.09,
                invert: true,
                min_roughness: 0.52,
                max_roughness: 0.80,
            },
        )
        .with_input("input", "painterly_per_tile"),
        NodeDef::new(
            "worn_smooth_mask",
            NodeOp::Blend {
                mode: BlendMode::Max,
                opacity: 1.0,
            },
        )
        .with_input("bg", "edge_hl_core_mask")
        .with_input("fg", "vein_core_mask"),
        NodeDef::new("worn_rough_val", NodeOp::ConstantGray { value: 0.50 }),
        NodeDef::new(
            "rough_worn",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.72,
            },
        )
        .with_input("bg", "stone_rough")
        .with_input("fg", "worn_rough_val")
        .with_input("mask", "worn_smooth_mask"),
        NodeDef::new("dimple_rough_val", NodeOp::ConstantGray { value: 0.82 }),
        NodeDef::new(
            "rough_dimpled",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 0.55,
            },
        )
        .with_input("bg", "rough_worn")
        .with_input("fg", "dimple_rough_val")
        .with_input("mask", "dimples_organic"),
        NodeDef::new("grout_rough_val", NodeOp::ConstantGray { value: 0.90 }),
        NodeDef::new(
            "roughness",
            NodeOp::Blend {
                mode: BlendMode::Copy,
                opacity: 1.0,
            },
        )
        .with_input("bg", "rough_dimpled")
        .with_input("fg", "grout_rough_val")
        .with_input("mask", "height_blend.mask"),
        NodeDef::new("metallic", NodeOp::ConstantGray { value: 0.0 }),
    ];

    MaterialGraph {
        name: "stylized_painted_tiles".to_string(),
        seed: 2026,
        resolution,
        exposed_params,
        nodes,
        outputs: PbrOutputMap {
            base_color: Some(InputRef::node("base_color")),
            height: Some(InputRef::port("height_blend", "height")),
            normal: Some(InputRef::node("normal")),
            roughness: Some(InputRef::node("roughness")),
            metallic: Some(InputRef::node("metallic")),
            ao: Some(InputRef::node("ao")),
            emissive: None,
        },
    }
}
