pub mod drift;
pub mod generators;
pub mod masonry;
pub mod pattern;
pub mod pbr;
pub mod sculpt;
pub mod tone;

use std::collections::BTreeMap;

use crate::buffer::{NodeOutput, Value};
use crate::error::{MatGraphError, Result};
use crate::graph::NodeOp;
use crate::math::hash_u64;

/// Evaluate a single node given its resolved input slots, graph resolution, and graph seed.
pub fn evaluate_node(
    node_id: &str,
    op: &NodeOp,
    inputs: &BTreeMap<String, Value>,
    resolution: u32,
    graph_seed: u64,
) -> Result<NodeOutput> {
    let req = |slot: &'static str| -> Result<&Value> {
        inputs.get(slot).ok_or_else(|| MatGraphError::MissingInput {
            node: node_id.to_string(),
            input: slot,
        })
    };

    let mix_seed = |local: u64| -> u64 { hash_u64(graph_seed ^ local.wrapping_mul(0x9E37_79B9_7F4A_7C15)) };

    match op {
        // ===== Generators =====
        NodeOp::PerlinNoise {
            scale_x,
            scale_y,
            octaves,
            persistence,
            lacunarity,
            seed,
            ridged,
        } => Ok(generators::eval_perlin_noise(
            resolution,
            *scale_x,
            *scale_y,
            *octaves,
            *persistence,
            *lacunarity,
            mix_seed(*seed),
            *ridged,
        )),
        NodeOp::VoronoiCells {
            scale_x,
            scale_y,
            jitter,
            seed,
        } => Ok(generators::eval_voronoi_cells(
            resolution,
            *scale_x,
            *scale_y,
            *jitter,
            mix_seed(*seed),
        )),
        NodeOp::WhiteNoise { seed } => Ok(generators::eval_white_noise(resolution, mix_seed(*seed))),
        NodeOp::Shape {
            kind,
            scale,
            sides,
            rounding,
            bevel,
        } => Ok(generators::eval_shape(
            resolution, *kind, *scale, *sides, *rounding, *bevel,
        )),
        NodeOp::Gradient {
            kind,
            angle_deg,
            tiling,
        } => Ok(generators::eval_gradient(
            resolution, *kind, *angle_deg, *tiling,
        )),
        NodeOp::ConstantGray { value } => Ok(generators::eval_constant_gray(resolution, *value)),
        NodeOp::ConstantColor { rgba } => Ok(generators::eval_constant_color(resolution, *rgba)),
        NodeOp::BitmapInput { path } => generators::eval_bitmap_input(resolution, path),
        NodeOp::LiveImage { fallback_path, .. } => {
            generators::eval_live_image(resolution, None, fallback_path.as_deref())
        }

        // ===== Pattern & Scatter =====
        NodeOp::TileGenerator {
            count_x,
            count_y,
            offset_stagger,
            gap_x,
            gap_y,
            bevel,
            size_random,
            pos_random,
            rot_random_deg,
            luma_random,
            shape,
            seed,
        } => Ok(pattern::eval_tile_generator(
            resolution,
            *count_x,
            *count_y,
            *offset_stagger,
            *gap_x,
            *gap_y,
            *bevel,
            *size_random,
            *pos_random,
            *rot_random_deg,
            *luma_random,
            *shape,
            mix_seed(*seed),
        )),
        NodeOp::TileSampler {
            count_x,
            count_y,
            offset_stagger,
            scale,
            size_random,
            pos_random,
            rot_random_deg,
            luma_random,
            scale_map_strength,
            rot_map_strength,
            mask_threshold,
            blend_mode,
            seed,
        } => {
            let pat = req("pattern")?.as_gray();
            let sm = inputs.get("scale_map").map(Value::as_gray);
            let rm = inputs.get("rot_map").map(Value::as_gray);
            let mm = inputs.get("mask_map").map(Value::as_gray);
            Ok(pattern::eval_tile_sampler(
                resolution,
                &pat,
                sm.as_deref(),
                rm.as_deref(),
                mm.as_deref(),
                *count_x,
                *count_y,
                *offset_stagger,
                *scale,
                *size_random,
                *pos_random,
                *rot_random_deg,
                *luma_random,
                *scale_map_strength,
                *rot_map_strength,
                *mask_threshold,
                *blend_mode,
                mix_seed(*seed),
            ))
        }
        NodeOp::SplatterCircular {
            count,
            radius,
            scale,
            rot_align,
            rot_random_deg,
            size_random,
            luma_random,
            rings,
            seed,
        } => {
            let pat = req("pattern")?.as_gray();
            Ok(pattern::eval_splatter_circular(
                resolution,
                &pat,
                *count,
                *radius,
                *scale,
                *rot_align,
                *rot_random_deg,
                *size_random,
                *luma_random,
                *rings,
                mix_seed(*seed),
            ))
        }

        NodeOp::TileContactLayout {
            count_x,
            count_y,
            offset_stagger,
            shared_edge_wobble,
            shared_edge_freq,
            contact_gap,
            retreat_depth,
            retreat_density,
            bevel_width,
            corner_round,
            tilt_strength,
            height_random,
            grout_height,
            offset_x,
            offset_y,
            seed,
        } => Ok(masonry::eval_tile_contact_layout(
            resolution,
            *count_x,
            *count_y,
            *offset_stagger,
            *shared_edge_wobble,
            *shared_edge_freq,
            *contact_gap,
            *retreat_depth,
            *retreat_density,
            *bevel_width,
            *corner_round,
            *tilt_strength,
            *height_random,
            *grout_height,
            *offset_x,
            *offset_y,
            mix_seed(*seed),
        )),
        NodeOp::PlanarChiselBevel {
            chip_density,
            max_corner_chips,
            max_edge_chips,
            chip_width,
            chip_depth,
            asymmetry,
            ridge_softness,
            irregularity,
            compound_prob,
            seed,
        } => {
            let layout_val = req("layout")?;
            let layout = layout_val.as_layout().ok_or_else(|| MatGraphError::InvalidInputType {
                node: node_id.to_string(),
                input: "layout",
                expected: "TileLayoutBuf (from TileContactLayout.layout)",
            })?;
            let height = req("height")?.as_gray();
            Ok(masonry::eval_planar_chisel_bevel(
                &layout,
                &height,
                *chip_density,
                *max_corner_chips,
                *max_edge_chips,
                *chip_width,
                *chip_depth,
                *asymmetry,
                *ridge_softness,
                *irregularity,
                *compound_prob,
                mix_seed(*seed),
            ))
        }
        NodeOp::EdgeSeededFracture {
            crack_density,
            crack_width,
            crack_depth,
            crack_length,
            mouth_flare,
            shard_density,
            shard_size,
            shard_sink,
            shard_tilt,
            seed,
        } => {
            let layout_val = req("layout")?;
            let layout = layout_val.as_layout().ok_or_else(|| MatGraphError::InvalidInputType {
                node: node_id.to_string(),
                input: "layout",
                expected: "TileLayoutBuf (from TileContactLayout.layout)",
            })?;
            let height = req("height")?.as_gray();
            let damage_w = inputs.get("damage_weight").map(Value::as_gray);
            Ok(masonry::eval_edge_seeded_fracture(
                &layout,
                &height,
                damage_w.as_deref(),
                *crack_density,
                *crack_width,
                *crack_depth,
                *crack_length,
                *mouth_flare,
                *shard_density,
                *shard_size,
                *shard_sink,
                *shard_tilt,
                mix_seed(*seed),
            ))
        }
        NodeOp::WindDriftBlend {
            wind_angle_deg,
            max_distance,
            sand_elevation,
            source_threshold,
            decay_per_uv,
            occlusion_block,
            lateral_spread,
            coverage_scale,
            edge_crispness,
            detail_strength,
        } => {
            let stone_h = req("stone_height")?.as_gray();
            let sand_src = req("sand_source")?.as_gray();
            let detail = inputs.get("sand_detail").map(Value::as_gray);
            Ok(drift::eval_wind_drift_blend(
                &stone_h,
                &sand_src,
                detail.as_deref(),
                *wind_angle_deg,
                *max_distance,
                *sand_elevation,
                *source_threshold,
                *decay_per_uv,
                *occlusion_block,
                *lateral_spread,
                *coverage_scale,
                *edge_crispness,
                *detail_strength,
            ))
        }

        // ===== Sculpt & Deform =====
        NodeOp::DirectionalWarp {
            intensity,
            angle_deg,
        } => {
            let src = req("source")?;
            let warp = req("warp")?.as_gray();
            Ok(sculpt::eval_directional_warp(src, &warp, *intensity, *angle_deg))
        }
        NodeOp::MultiDirectionalWarp {
            intensity,
            directions,
            mode,
            angle_offset_deg,
        } => {
            let src = req("source")?;
            let warp = req("warp")?.as_gray();
            Ok(sculpt::eval_multi_directional_warp(
                src,
                &warp,
                *intensity,
                *directions,
                *mode,
                *angle_offset_deg,
            ))
        }
        NodeOp::SlopeBlur {
            intensity,
            samples,
            mode,
        } => {
            let src = req("source")?;
            let slope = req("slope")?.as_gray();
            Ok(sculpt::eval_slope_blur(src, &slope, *intensity, *samples, *mode))
        }
        NodeOp::Blur { radius } => {
            let src = req("input")?;
            Ok(sculpt::eval_blur(src, *radius))
        }
        NodeOp::Bevel {
            distance,
            smoothing,
            corner_mode,
            threshold,
        } => {
            let src = req("input")?.as_gray();
            Ok(sculpt::eval_bevel(&src, *distance, *smoothing, *corner_mode, *threshold))
        }
        NodeOp::EdgeDetect {
            width,
            roundness,
            tolerance,
        } => {
            let src = req("input")?.as_gray();
            Ok(sculpt::eval_edge_detect(&src, *width, *roundness, *tolerance))
        }
        NodeOp::FloodFill { threshold, seed } => {
            let src = req("input")?.as_gray();
            Ok(sculpt::eval_flood_fill(&src, *threshold, mix_seed(*seed)))
        }
        NodeOp::Transform2D {
            scale_x,
            scale_y,
            rotate_deg,
            offset_x,
            offset_y,
        } => {
            let src = req("input")?;
            Ok(sculpt::eval_transform_2d(
                src,
                *scale_x,
                *scale_y,
                *rotate_deg,
                *offset_x,
                *offset_y,
            ))
        }

        // ===== Tone, Blend & Color =====
        NodeOp::Levels {
            in_low,
            in_high,
            gamma,
            out_low,
            out_high,
        } => {
            let src = req("input")?;
            Ok(tone::eval_levels(src, *in_low, *in_high, *gamma, *out_low, *out_high))
        }
        NodeOp::HistogramScan {
            position,
            contrast,
            invert_position,
        } => {
            let src = req("input")?.as_gray();
            Ok(tone::eval_histogram_scan(&src, *position, *contrast, *invert_position))
        }
        NodeOp::HistogramRange { range, position } => {
            let src = req("input")?.as_gray();
            Ok(tone::eval_histogram_range(&src, *range, *position))
        }
        NodeOp::Invert => {
            let src = req("input")?;
            Ok(tone::eval_invert(src))
        }
        NodeOp::Blend { mode, opacity } => {
            let bg = req("bg")?;
            let fg = req("fg")?;
            let mask = inputs.get("mask").map(Value::as_gray);
            Ok(tone::eval_blend(bg, fg, mask.as_deref(), *mode, *opacity))
        }
        NodeOp::HeightBlend {
            height_offset,
            contrast,
        } => {
            let ha = req("height_a")?.as_gray();
            let hb = req("height_b")?.as_gray();
            let ca = inputs.get("color_a");
            let cb = inputs.get("color_b");
            Ok(tone::eval_height_blend(&ha, &hb, ca, cb, *height_offset, *contrast))
        }
        NodeOp::GradientMap { stops } => {
            let src = req("input")?.as_gray();
            Ok(tone::eval_gradient_map(&src, stops))
        }
        NodeOp::HslAdjust {
            hue_deg,
            saturation,
            lightness,
        } => {
            let src = req("input")?;
            Ok(tone::eval_hsl_adjust(src, *hue_deg, *saturation, *lightness))
        }
        NodeOp::Sharpen { intensity } => {
            let src = req("input")?;
            Ok(tone::eval_sharpen(src, *intensity))
        }

        // ===== PBR Derivation =====
        NodeOp::HeightToNormal {
            strength,
            format,
            detail_weight,
        } => {
            let src = req("input")?.as_gray();
            Ok(pbr::eval_height_to_normal(&src, *strength, *format, *detail_weight))
        }
        NodeOp::HeightToAo {
            radius,
            strength,
            directions,
            steps,
        } => {
            let src = req("input")?.as_gray();
            Ok(pbr::eval_height_to_ao(&src, *radius, *strength, *directions, *steps))
        }
        NodeOp::HeightToCurvature { strength, radius } => {
            let src = req("input")?.as_gray();
            Ok(pbr::eval_height_to_curvature(&src, *strength, *radius))
        }
        NodeOp::RoughnessFromHeight {
            base_roughness,
            variation,
            invert,
            min_roughness,
            max_roughness,
        } => {
            let src = req("input")?.as_gray();
            Ok(pbr::eval_roughness_from_height(
                &src,
                *base_roughness,
                *variation,
                *invert,
                *min_roughness,
                *max_roughness,
            ))
        }
    }
}
