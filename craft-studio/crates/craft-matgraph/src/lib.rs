//! `craft-matgraph`: Substance-Designer-class native-torus 32-bit procedural PBR material DAG
//! engine with human/AI-readable JSON IR, content-hash node caching, and game-engine channel packing.

pub mod buffer;
pub mod error;
pub mod eval;
pub mod graph;
pub mod math;
pub mod ops;
pub mod presets;

pub use buffer::{ColorBuf, GrayBuf, NodeOutput, Value};
pub use error::{MatGraphError, Result};
pub use eval::{
    EnginePack, EvalCache, EvalStats, ExternalAssetMap, ExternalImageAsset, MaterialEvalReport,
    MaterialExportManifest, PbrMaterialSet, evaluate_graph, evaluate_graph_with_assets,
    evaluate_graph_with_nodes,
};
pub use graph::{
    BevelCornerMode, BlendMode, ExposedParam, GradientKind, InputRef, MaterialGraph, MultiWarpMode,
    NodeDef, NodeOp, NormalFormat, ParamBinding, ParamValue, PbrOutputMap, ScatterBlendMode,
    ShapeKind, SlopeBlurMode, TileShape,
};
pub use presets::{
    aged_wood_planks, builtin_presets, get_preset, preset_names, scifi_brushed_metal_panel,
    stylized_cobblestone, stylized_painted_tiles, weathered_mossy_bricks,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_presets_evaluate_deterministically_and_tile_seamlessly() {
        assert_eq!(builtin_presets().len(), 5);
        assert!(preset_names().contains(&"stylized_painted_tiles"));
        for preset in builtin_presets() {
            let mut g = preset;
            g.resolution = 256;

            let (mat_a, rep_a) =
                evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("eval failed: {e}"));
            let (mat_b, _rep_b) =
                evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("eval failed: {e}"));

            // Bitwise deterministic evaluation across parallel rayon threads
            assert_eq!(mat_a.base_color.data, mat_b.base_color.data);
            assert_eq!(mat_a.height.data, mat_b.height.data);
            assert_eq!(mat_a.normal.data, mat_b.normal.data);
            assert_eq!(mat_a.roughness.data, mat_b.roughness.data);
            assert_eq!(mat_a.ao.data, mat_b.ao.data);

            // Mathematically 4-way seamless (< 0.12)
            assert!(
                rep_a.base_color_seam.overall_seam_score < 0.12,
                "preset `{}` base_color seam score too high: {}",
                g.name,
                rep_a.base_color_seam.overall_seam_score
            );
            assert!(
                rep_a.height_seam.overall_seam_score < 0.12,
                "preset `{}` height seam score too high: {}",
                g.name,
                rep_a.height_seam.overall_seam_score
            );
        }
    }

    #[test]
    fn stylized_painted_tiles_preset_params_and_strict_seamless_scores() {
        let mut g = get_preset("stylized_painted_tiles", 256)
            .unwrap_or_else(|| unreachable!("stylized_painted_tiles preset missing"));
        for key in [
            "grout_width",
            "edge_highlight",
            "vein_intensity",
            "normal_strength",
            "roughness_base",
        ] {
            assert!(
                g.exposed_params.contains_key(key),
                "missing exposed param `{key}`"
            );
        }

        let mut cache = EvalCache::new();
        let (mat, rep) = evaluate_graph(&g, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("eval failed: {e}"));
        assert_eq!(mat.resolution, 256);
        assert!(
            rep.base_color_seam.overall_seam_score < 0.05,
            "stylized_painted_tiles base_color seam score >= 0.05: {}",
            rep.base_color_seam.overall_seam_score
        );
        assert!(
            rep.height_seam.overall_seam_score < 0.05,
            "stylized_painted_tiles height seam score >= 0.05: {}",
            rep.height_seam.overall_seam_score
        );

        // Verify downstream exposed params re-evaluate cleanly with EvalCache hits
        g.set_param("edge_highlight", ParamValue::Float { value: 0.72 })
            .unwrap_or_else(|e| unreachable!("set_param edge_highlight: {e}"));
        g.set_param("vein_intensity", ParamValue::Float { value: 0.65 })
            .unwrap_or_else(|e| unreachable!("set_param vein_intensity: {e}"));
        g.set_param("normal_strength", ParamValue::Float { value: 3.1 })
            .unwrap_or_else(|e| unreachable!("set_param normal_strength: {e}"));
        g.set_param("roughness_base", ParamValue::Float { value: 0.70 })
            .unwrap_or_else(|e| unreachable!("set_param roughness_base: {e}"));
        let (_, rep2) = evaluate_graph(&g, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("re-eval failed: {e}"));
        assert!(rep2.stats.cache_hits > rep2.stats.cache_misses);

        // Verify multi-bound grout_width updates both gap_x and gap_y cleanly
        g.set_param("grout_width", ParamValue::Float { value: 0.020 })
            .unwrap_or_else(|e| unreachable!("set_param grout_width: {e}"));
        let (_, rep3) = evaluate_graph(&g, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("grout re-eval failed: {e}"));
        assert!(rep3.height_seam.overall_seam_score < 0.05);
    }

    #[test]
    fn json_roundtrip_preserves_graph_and_evaluation() {
        let mut g = weathered_mossy_bricks(128);
        let json = g
            .to_json_pretty()
            .unwrap_or_else(|e| unreachable!("serialize failed: {e}"));
        let parsed = MaterialGraph::from_json(&json)
            .unwrap_or_else(|e| unreachable!("deserialize failed: {e}"));
        g.resolution = 128;

        let (m1, _) = evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("eval1: {e}"));
        let (m2, _) = evaluate_graph(&parsed, None).unwrap_or_else(|e| unreachable!("eval2: {e}"));
        assert_eq!(m1.base_color.data, m2.base_color.data);
        assert_eq!(m1.height.data, m2.height.data);
    }

    #[test]
    fn eval_cache_reuses_upstream_nodes_when_downstream_param_changes() {
        let mut g = weathered_mossy_bricks(128);
        let mut cache = EvalCache::new();

        // Run 1: cold cache -> all misses
        let (_, rep1) = evaluate_graph(&g, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("run1 failed: {e}"));
        assert_eq!(rep1.stats.cache_hits, 0);
        assert_eq!(rep1.stats.cache_misses, rep1.stats.total_nodes_evaluated);

        // Run 2: identical graph -> 100% cache hits
        let (_, rep2) = evaluate_graph(&g, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("run2 failed: {e}"));
        assert_eq!(rep2.stats.cache_hits, rep2.stats.total_nodes_evaluated);
        assert_eq!(rep2.stats.cache_misses, 0);

        // Run 3: tweak ONLY downstream normal_strength exposed_param ->
        // every upstream node (tile, flood_fill, slope_blur, height_blend, ao, base_color, roughness)
        // must be a cache HIT, and only `normal` is recomputed!
        g.set_param("normal_strength", ParamValue::Float { value: 4.5 })
            .unwrap_or_else(|e| unreachable!("set_param failed: {e}"));
        let (_, rep3) = evaluate_graph(&g, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("run3 failed: {e}"));
        assert_eq!(rep3.stats.cache_misses, 1);
        assert_eq!(rep3.stats.cache_hits, rep3.stats.total_nodes_evaluated - 1);
    }

    #[test]
    fn engine_packing_channels_match_unity_and_unreal_specs() {
        let g = scifi_brushed_metal_panel(64);
        let (mat, _) = evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("eval: {e}"));

        let unity = mat.pack_unity_mask_map();
        let orm = mat.pack_orm();

        for y in 0..64 {
            for x in 0..64 {
                let i = (y as usize) * 64 + (x as usize);
                let u_px = unity.get_pixel(x, y).0;
                let o_px = orm.get_pixel(x, y).0;

                let exp_m = (mat.metallic.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                let exp_ao = (mat.ao.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                let exp_r = (mat.roughness.data[i].clamp(0.0, 1.0) * 255.0).round() as u8;
                let exp_smooth =
                    ((1.0 - mat.roughness.data[i].clamp(0.0, 1.0)) * 255.0).round() as u8;

                assert_eq!(u_px, [exp_m, exp_ao, 255, exp_smooth]);
                assert_eq!(o_px, [exp_ao, exp_r, exp_m, 255]);
            }
        }
    }

    #[test]
    fn cycle_detection_rejects_cyclic_graphs() {
        let g = MaterialGraph {
            name: "cyclic".to_string(),
            seed: 1,
            resolution: 64,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new("a", NodeOp::Invert).with_input("input", "b"),
                NodeDef::new("b", NodeOp::Invert).with_input("input", "a"),
            ],
            outputs: PbrOutputMap {
                height: Some(InputRef::node("a")),
                ..Default::default()
            },
        };
        let err = evaluate_graph(&g, None);
        assert!(matches!(err, Err(MatGraphError::CycleDetected(_))));
    }

    #[test]
    fn all_remaining_ops_execute_cleanly() {
        // Exercise WhiteNoise, Shape, SplatterCircular, MultiDirectionalWarp, EdgeDetect,
        // Transform2D, HistogramRange, HslAdjust, Sharpen, Blur
        let g = MaterialGraph {
            name: "op_smoke".to_string(),
            seed: 7,
            resolution: 64,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new("wn", NodeOp::WhiteNoise { seed: 1 }),
                NodeDef::new(
                    "sh",
                    NodeOp::Shape {
                        kind: ShapeKind::Star,
                        scale: 0.7,
                        sides: 5,
                        rounding: 0.1,
                        bevel: 0.2,
                    },
                ),
                NodeDef::new(
                    "splat",
                    NodeOp::SplatterCircular {
                        count: 6,
                        radius: 0.28,
                        scale: 0.25,
                        rot_align: true,
                        rot_random_deg: 10.0,
                        size_random: 0.1,
                        luma_random: 0.2,
                        rings: 2,
                        seed: 3,
                    },
                )
                .with_input("pattern", "sh"),
                NodeDef::new(
                    "mwarp",
                    NodeOp::MultiDirectionalWarp {
                        intensity: 0.03,
                        directions: 4,
                        mode: MultiWarpMode::Average,
                        angle_offset_deg: 15.0,
                    },
                )
                .with_input("source", "splat")
                .with_input("warp", "wn"),
                NodeDef::new(
                    "edge",
                    NodeOp::EdgeDetect {
                        width: 0.02,
                        roundness: 0.2,
                        tolerance: 0.1,
                    },
                )
                .with_input("input", "mwarp"),
                NodeDef::new(
                    "xform",
                    NodeOp::Transform2D {
                        scale_x: 1.0,
                        scale_y: 1.0,
                        rotate_deg: 30.0,
                        offset_x: 0.1,
                        offset_y: -0.1,
                    },
                )
                .with_input("input", "edge"),
                NodeDef::new("blur", NodeOp::Blur { radius: 0.015 }).with_input("input", "xform"),
                NodeDef::new("sharp", NodeOp::Sharpen { intensity: 0.8 }).with_input("input", "blur"),
                NodeDef::new(
                    "hrange",
                    NodeOp::HistogramRange {
                        range: 0.6,
                        position: 0.5,
                    },
                )
                .with_input("input", "sharp"),
                NodeDef::new(
                    "gmap",
                    NodeOp::GradientMap {
                        stops: vec![(0.0, [0.1, 0.2, 0.3, 1.0]), (1.0, [0.9, 0.8, 0.7, 1.0])],
                    },
                )
                .with_input("input", "hrange"),
                NodeDef::new(
                    "hsl",
                    NodeOp::HslAdjust {
                        hue_deg: 25.0,
                        saturation: 0.15,
                        lightness: 0.05,
                    },
                )
                .with_input("input", "gmap"),
            ],
            outputs: PbrOutputMap {
                base_color: Some(InputRef::node("hsl")),
                height: Some(InputRef::node("hrange")),
                ..Default::default()
            },
        };
        let (mat, rep) = evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("smoke: {e}"));
        assert_eq!(mat.resolution, 64);
        assert!(rep.height_seam.overall_seam_score < 0.12);
    }

    #[test]
    fn save_to_dir_and_bitmap_input_roundtrip() {
        let dir = std::env::temp_dir().join("craft_matgraph_test_export");
        let _ = std::fs::remove_dir_all(&dir);

        let g = scifi_brushed_metal_panel(64);
        let (mat, _) = evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("eval: {e}"));
        let manifest = mat
            .save_to_dir(&dir, EnginePack::All)
            .unwrap_or_else(|e| unreachable!("save_to_dir: {e}"));

        // 6 base maps + emissive + mask_map + orm = 9 files
        assert_eq!(manifest.files.len(), 9);
        assert!(dir.join("base_color.png").exists());
        assert!(dir.join("mask_map.png").exists());
        assert!(dir.join("orm.png").exists());
        assert!(dir.join("emissive.png").exists());

        // Reload base_color.png via BitmapInput node
        let bmp_graph = MaterialGraph {
            name: "bitmap_reload".to_string(),
            seed: 1,
            resolution: 64,
            exposed_params: Default::default(),
            nodes: vec![NodeDef::new(
                "bmp",
                NodeOp::BitmapInput {
                    path: dir.join("base_color.png").display().to_string(),
                },
            )],
            outputs: PbrOutputMap {
                base_color: Some(InputRef::node("bmp")),
                ..Default::default()
            },
        };
        let (reloaded, _) =
            evaluate_graph(&bmp_graph, None).unwrap_or_else(|e| unreachable!("reload: {e}"));
        assert_eq!(reloaded.base_color.width, 64);
        assert_eq!(reloaded.base_color.height, 64);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn live_image_revision_invalidates_only_downstream_in_eval_cache() {
        let mut g = MaterialGraph {
            name: "live_bridge_test".to_string(),
            seed: 7,
            resolution: 64,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new(
                    "proc_noise",
                    NodeOp::PerlinNoise {
                        scale_x: 4.0,
                        scale_y: 4.0,
                        octaves: 3,
                        persistence: 0.5,
                        lacunarity: 2.0,
                        seed: 11,
                        ridged: false,
                    },
                ),
                NodeDef::new(
                    "ps_live",
                    NodeOp::LiveImage {
                        asset_id: "doc_42".to_string(),
                        label: "PS 精修".to_string(),
                        fallback_path: None,
                    },
                ),
                NodeDef::new(
                    "mix",
                    NodeOp::Blend {
                        mode: BlendMode::Copy,
                        opacity: 0.5,
                    },
                )
                .with_input("bg", InputRef::node("proc_noise"))
                .with_input("fg", InputRef::node("ps_live")),
            ],
            outputs: PbrOutputMap {
                base_color: Some(InputRef::node("mix")),
                ..Default::default()
            },
        };

        let mut cache = EvalCache::new();
        let mut assets = ExternalAssetMap::new();
        assets.insert(
            "doc_42".to_string(),
            ExternalImageAsset {
                revision: 1,
                image: std::sync::Arc::new(ColorBuf::new(32, 32, [1.0, 0.0, 0.0, 1.0])),
            },
        );
        let (m1, r1, outs1) =
            evaluate_graph_with_assets(&g, Some(&mut cache), true, Some(&assets))
                .unwrap_or_else(|e| unreachable!("eval1: {e}"));
        assert_eq!(r1.stats.cache_misses, 3);
        assert!(outs1.contains_key("ps_live"));
        assert!(m1.base_color.data[0][0] > 0.45);

        // Update only LiveImage revision -> proc_noise MUST remain a cache hit!
        assets.insert(
            "doc_42".to_string(),
            ExternalImageAsset {
                revision: 2,
                image: std::sync::Arc::new(ColorBuf::new(64, 64, [0.0, 0.0, 1.0, 1.0])),
            },
        );
        let (m2, r2, _) = evaluate_graph_with_assets(&g, Some(&mut cache), true, Some(&assets))
            .unwrap_or_else(|e| unreachable!("eval2: {e}"));
        assert_eq!(r2.stats.cache_hits, 1, "proc_noise should stay cached");
        assert_eq!(r2.stats.cache_misses, 2, "only ps_live + mix should recompute");
        assert!(m2.base_color.data[0][2] > m1.base_color.data[0][2] + 0.3);

        // JSON roundtrip preserves LiveImage cleanly
        let json = g.to_json_pretty().unwrap_or_else(|e| unreachable!("ser: {e}"));
        g = MaterialGraph::from_json(&json).unwrap_or_else(|e| unreachable!("de: {e}"));
        assert_eq!(g.nodes.len(), 3);
    }
}
