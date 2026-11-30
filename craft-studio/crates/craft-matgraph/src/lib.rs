//! `craft-matgraph`: Substance-Designer-class native-torus 32-bit procedural PBR material DAG
//! engine with human/AI-readable JSON IR, content-hash node caching, and game-engine channel packing.

pub mod buffer;
pub mod error;
pub mod eval;
pub mod graph;
pub mod math;
pub mod ops;
pub mod presets;

pub use buffer::{ColorBuf, EMPTY_TILE_ID, GrayBuf, NodeOutput, TileLayoutBuf, TileLayoutSample, Value};
pub use error::{MatGraphError, Result};
pub use eval::{
    DEFAULT_EVAL_CACHE_MAX_BYTES, EnginePack, EvalCache, EvalStats, ExternalAssetMap,
    ExternalImageAsset, MaterialEvalReport, MaterialExportManifest, PbrMaterialSet, evaluate_graph,
    evaluate_graph_with_assets, evaluate_graph_with_nodes,
};
pub use graph::{
    BevelCornerMode, BlendMode, ExposedParam, GradientKind, InputRef, MaterialGraph, MultiWarpMode,
    NodeDef, NodeOp, NormalFormat, ParamBinding, ParamValue, PbrOutputMap, ScatterBlendMode,
    ShapeKind, SlopeBlurMode, SmoothCombineMode, TileShape,
};
pub use presets::{
    aged_wood_planks, builtin_presets, get_preset, preset_names, scifi_brushed_metal_panel,
    stylized_cobblestone, stylized_painted_tiles, weathered_mossy_bricks,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Arc;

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
            "stylized_painted_tiles base_color seam score >= 0.05: {} (h={:?}, v={:?})",
            rep.base_color_seam.overall_seam_score,
            rep.base_color_seam.horizontal,
            rep.base_color_seam.vertical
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
        assert_eq!(mat.normal_format, NormalFormat::Opengl);
        let manifest = mat
            .save_to_dir(&dir, EnginePack::All)
            .unwrap_or_else(|e| unreachable!("save_to_dir: {e}"));

        // 6 base maps + normal_dx + emissive + mask_map + orm = 10 files
        assert_eq!(manifest.files.len(), 10);
        assert_eq!(manifest.normal_format, NormalFormat::Opengl);
        assert!(dir.join("base_color.png").exists());
        assert!(dir.join("height.png").exists());
        assert!(dir.join("normal.png").exists());
        assert!(dir.join("normal_dx.png").exists());
        assert!(dir.join("mask_map.png").exists());
        assert!(dir.join("orm.png").exists());
        assert!(dir.join("emissive.png").exists());

        // Verify height.png is 16-bit grayscale PNG (`L16`)
        let h_dyn = image::open(dir.join("height.png"))
            .unwrap_or_else(|e| unreachable!("open height.png: {e}"));
        assert_eq!(h_dyn.color(), image::ColorType::L16);

        // Verify exact G-channel flip between normal.png (OpenGL) and normal_dx.png (DirectX)
        let n_gl = image::open(dir.join("normal.png"))
            .unwrap_or_else(|e| unreachable!("open normal.png: {e}"))
            .to_rgba8();
        let n_dx = image::open(dir.join("normal_dx.png"))
            .unwrap_or_else(|e| unreachable!("open normal_dx.png: {e}"))
            .to_rgba8();
        for (p_gl, p_dx) in n_gl.pixels().zip(n_dx.pixels()) {
            assert_eq!(p_gl.0[0], p_dx.0[0], "R channel must match");
            assert_eq!(p_gl.0[2], p_dx.0[2], "B channel must match");
            assert_eq!(p_gl.0[3], p_dx.0[3], "A channel must match");
            let g_sum = i32::from(p_gl.0[1]) + i32::from(p_dx.0[1]);
            assert!(
                (g_sum - 255).abs() <= 1,
                "expected G flip (sum ~255), got gl={} dx={}",
                p_gl.0[1],
                p_dx.0[1]
            );
        }

        // Verify EnginePack::UnrealOrm writes DirectX normal directly to normal.png
        let ue_dir = dir.join("unreal");
        let ue_manifest = mat
            .save_to_dir(&ue_dir, EnginePack::UnrealOrm)
            .unwrap_or_else(|e| unreachable!("save unreal: {e}"));
        assert_eq!(ue_manifest.normal_format, NormalFormat::Directx);
        let ue_n = image::open(ue_dir.join("normal.png"))
            .unwrap_or_else(|e| unreachable!("open unreal normal: {e}"))
            .to_rgba8();
        assert_eq!(ue_n.as_raw(), n_dx.as_raw());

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

    #[test]
    fn tile_contact_layout_zero_gap_preserves_distinct_ids_and_exact_torus_shift_restore() {
        let res = 128u32;
        let dx_px = 37i32;
        let dy_px = 61i32;
        let make_graph = |ox: f32, oy: f32, contact_gap: f32| MaterialGraph {
            name: "tile_contact_invariance".to_string(),
            seed: 7007,
            resolution: res,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new(
                    "tiles",
                    NodeOp::TileContactLayout {
                        count_x: 6,
                        count_y: 6,
                        offset_stagger: 0.0,
                        shared_edge_wobble: 0.028,
                        shared_edge_freq: 1.0,
                        contact_gap,
                        retreat_depth: 0.016,
                        retreat_density: 0.42,
                        bevel_width: 0.024,
                        corner_round: 0.010,
                        tilt_strength: 0.045,
                        height_random: 0.06,
                        grout_height: 0.10,
                        offset_x: ox,
                        offset_y: oy,
                        seed: 101,
                    },
                ),
                NodeDef::new(
                    "chisel",
                    NodeOp::PlanarChiselBevel {
                        chip_density: 0.72,
                        max_corner_chips: 2,
                        max_edge_chips: 2,
                        chip_width: 0.17,
                        chip_depth: 0.24,
                        asymmetry: 0.75,
                        ridge_softness: 0.008,
                        irregularity: 0.008,
                        compound_prob: 0.45,
                        seed: 202,
                    },
                )
                .with_input("layout", "tiles.layout")
                .with_input("height", "tiles.height"),
            ],
            outputs: PbrOutputMap {
                height: Some(InputRef::port("chisel", "height")),
                roughness: Some(InputRef::port("chisel", "facet_mask")),
                ao: Some(InputRef::port("chisel", "ridge_mask")),
                ..Default::default()
            },
        };

        // 1. Even with contact_gap == 0.0, all 36 integer tile IDs remain distinct & non-merged!
        let g_zero = make_graph(0.0, 0.0, 0.0);
        let (_, _, outs_zero) = evaluate_graph_with_nodes(&g_zero, None, false)
            .unwrap_or_else(|e| unreachable!("zero gap eval: {e}"));
        let lay_zero = outs_zero
            .get("tiles")
            .and_then(|o| o.resolve("tiles", Some("layout")).ok())
            .and_then(Value::as_layout)
            .unwrap_or_else(|| unreachable!("layout missing"));
        let mut seen = std::collections::HashSet::new();
        for s in &lay_zero.data {
            assert_ne!(s.tile_id, EMPTY_TILE_ID);
            seen.insert(s.tile_id);
        }
        assert_eq!(seen.len(), 36, "all 6x6 integer tile IDs must remain distinct at 0px gap");

        // 2. Exact Torus shift-and-restore invariance across shared seams AND chiseled tile corners!
        let g_base = make_graph(0.0, 0.0, 0.0025);
        let g_shift = make_graph(dx_px as f32 / res as f32, dy_px as f32 / res as f32, 0.0025);

        let (m_base, rep_base, outs_base) = evaluate_graph_with_nodes(&g_base, None, false)
            .unwrap_or_else(|e| unreachable!("base eval: {e}"));
        let (m_shift, rep_shift, outs_shift) = evaluate_graph_with_nodes(&g_shift, None, false)
            .unwrap_or_else(|e| unreachable!("shift eval: {e}"));

        // On `g_shift`, the canvas border cuts directly through chiseled tile interiors & across
        // shared joints — verify both strict Torus continuity (`rep_shift`) AND exact shift-and-restore!
        assert!(
            rep_shift.height_seam.overall_seam_score < 0.12,
            "shifted interior wrap seam score too high: {} (base joint-on-border score: {})",
            rep_shift.height_seam.overall_seam_score,
            rep_base.height_seam.overall_seam_score
        );

        let lay_base = outs_base["tiles"]
            .resolve("tiles", Some("layout"))
            .ok()
            .and_then(Value::as_layout)
            .unwrap_or_else(|| unreachable!("base layout"));
        let lay_shift = outs_shift["tiles"]
            .resolve("tiles", Some("layout"))
            .ok()
            .and_then(Value::as_layout)
            .unwrap_or_else(|| unreachable!("shift layout"));
        let pre_chisel = outs_base["tiles"]
            .resolve("tiles", Some("height"))
            .unwrap_or_else(|e| unreachable!("pre_chisel: {e}"))
            .as_gray();

        let mut max_h_err = 0.0f32;
        let mut max_f_err = 0.0f32;
        let mut id_mismatches = 0usize;
        let mut chiseled_px = 0usize;

        for y in 0..res {
            for x in 0..res {
                // Shifted pixel (x, y) evaluates at UV (u + dx/res, v + dy/res) = base pixel (x + dx, y + dy)
                let bx = (x as i32 + dx_px).rem_euclid(res as i32) as u32;
                let by = (y as i32 + dy_px).rem_euclid(res as i32) as u32;
                let i_shift = (y * res + x) as usize;
                let i_base = (by * res + bx) as usize;

                if lay_shift.data[i_shift].tile_id != lay_base.data[i_base].tile_id {
                    id_mismatches += 1;
                }
                max_h_err = max_h_err.max((m_shift.height.data[i_shift] - m_base.height.data[i_base]).abs());
                max_f_err = max_f_err.max((m_shift.roughness.data[i_shift] - m_base.roughness.data[i_base]).abs());

                // Chisel must only carve downward (never add positive bump above upstream stone height!)
                assert!(
                    m_base.height.data[i_base] <= pre_chisel.data[i_base] + 1e-4,
                    "chisel raised height above upstream stone"
                );
                if m_base.roughness.data[i_base] > 0.5 {
                    chiseled_px += 1;
                }
            }
        }
        assert_eq!(id_mismatches, 0, "tile_id must be bitwise invariant across Torus shift-and-restore");
        assert!(max_h_err < 1e-4, "chiseled height shift-and-restore error too high: {max_h_err}");
        assert!(max_f_err < 1e-4, "facet_mask shift-and-restore error too high: {max_f_err}");
        assert!(chiseled_px > 250 && chiseled_px < (res * res) as usize / 2, "expected sparse realistic chisel coverage, got {chiseled_px} px");
    }

    #[test]
    fn eval_cache_reuses_tile_contact_layout_when_chisel_param_changes() {
        let mut exposed = std::collections::BTreeMap::new();
        exposed.insert(
            "chisel_depth".to_string(),
            ExposedParam {
                description: "Chisel bevel depth".to_string(),
                value: ParamValue::Float { value: 0.22 },
                min: Some(0.05),
                max: Some(0.45),
                bindings: vec![ParamBinding {
                    node_id: "chisel".to_string(),
                    field: "chip_depth".to_string(),
                    scale: 1.0,
                    bias: 0.0,
                }],
            },
        );
        let mut g = MaterialGraph {
            name: "chisel_cache_test".to_string(),
            seed: 9,
            resolution: 64,
            exposed_params: exposed,
            nodes: vec![
                NodeDef::new(
                    "tiles",
                    NodeOp::TileContactLayout {
                        count_x: 6,
                        count_y: 6,
                        offset_stagger: 0.0,
                        shared_edge_wobble: 0.025,
                        shared_edge_freq: 1.0,
                        contact_gap: 0.0025,
                        retreat_depth: 0.016,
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
                ),
                NodeDef::new(
                    "chisel",
                    NodeOp::PlanarChiselBevel {
                        chip_density: 0.68,
                        max_corner_chips: 2,
                        max_edge_chips: 2,
                        chip_width: 0.16,
                        chip_depth: 0.22,
                        asymmetry: 0.72,
                        ridge_softness: 0.008,
                        irregularity: 0.008,
                        compound_prob: 0.40,
                        seed: 2,
                    },
                )
                .with_input("layout", "tiles.layout")
                .with_input("height", "tiles.height"),
            ],
            outputs: PbrOutputMap {
                height: Some(InputRef::node("chisel")),
                ..Default::default()
            },
        };

        let mut cache = EvalCache::new();
        let (_, r1) = evaluate_graph(&g, Some(&mut cache)).unwrap_or_else(|e| unreachable!("r1: {e}"));
        assert_eq!(r1.stats.cache_misses, 2);

        // Changing chisel_depth MUST hit cached TileContactLayout (`tiles`) and recompute ONLY `chisel`!
        g.set_param("chisel_depth", ParamValue::Float { value: 0.34 })
            .unwrap_or_else(|e| unreachable!("set_param: {e}"));
        let (_, r2) = evaluate_graph(&g, Some(&mut cache)).unwrap_or_else(|e| unreachable!("r2: {e}"));
        assert_eq!(r2.stats.cache_hits, 1, "TileContactLayout must remain cached");
        assert_eq!(r2.stats.cache_misses, 1, "only PlanarChiselBevel should recompute");
    }

    #[test]
    fn edge_seeded_fracture_torus_shift_restore_and_cache_reuse() {
        let res = 128u32;
        let dx_px = 41i32;
        let dy_px = 53i32;

        let make_g = |ox: f32, oy: f32, crack_depth: f32| {
            let mut exposed = std::collections::BTreeMap::new();
            exposed.insert(
                "crack_depth".to_string(),
                ExposedParam {
                    description: "Crack depth".to_string(),
                    value: ParamValue::Float { value: crack_depth },
                    min: Some(0.05),
                    max: Some(0.45),
                    bindings: vec![ParamBinding {
                        node_id: "fracture".to_string(),
                        field: "crack_depth".to_string(),
                        scale: 1.0,
                        bias: 0.0,
                    }],
                },
            );
            MaterialGraph {
                name: "fracture_invariance".to_string(),
                seed: 7007,
                resolution: res,
                exposed_params: exposed,
                nodes: vec![
                    NodeDef::new(
                        "tiles",
                        NodeOp::TileContactLayout {
                            count_x: 6,
                            count_y: 6,
                            offset_stagger: 0.0,
                            shared_edge_wobble: 0.026,
                            shared_edge_freq: 1.0,
                            contact_gap: 0.0020,
                            retreat_depth: 0.016,
                            retreat_density: 0.38,
                            bevel_width: 0.012,
                            corner_round: 0.006,
                            tilt_strength: 0.048,
                            height_random: 0.06,
                            grout_height: 0.10,
                            offset_x: ox,
                            offset_y: oy,
                            seed: 101,
                        },
                    ),
                    NodeDef::new(
                        "chisel",
                        NodeOp::PlanarChiselBevel {
                            chip_density: 0.70,
                            max_corner_chips: 2,
                            max_edge_chips: 2,
                            chip_width: 0.18,
                            chip_depth: 0.25,
                            asymmetry: 0.80,
                            ridge_softness: 0.007,
                            irregularity: 0.007,
                            compound_prob: 0.45,
                            seed: 202,
                        },
                    )
                    .with_input("layout", "tiles.layout")
                    .with_input("height", "tiles.height"),
                    NodeDef::new(
                        "fracture",
                        NodeOp::EdgeSeededFracture {
                            crack_density: 0.42,
                            crack_width: 0.012,
                            crack_depth,
                            crack_length: 0.60,
                            mouth_flare: 1.9,
                            shard_density: 0.30,
                            shard_size: 0.38,
                            shard_sink: 0.06,
                            shard_tilt: 0.09,
                            seed: 303,
                        },
                    )
                    .with_input("layout", "tiles.layout")
                    .with_input("height", "chisel.height"),
                ],
                outputs: PbrOutputMap {
                    height: Some(InputRef::port("fracture", "height")),
                    roughness: Some(InputRef::port("fracture", "crack_mask")),
                    metallic: Some(InputRef::port("fracture", "shard_mask")),
                    ao: Some(InputRef::port("fracture", "lip_mask")),
                    ..Default::default()
                },
            }
        };

        let mut g_base = make_g(0.0, 0.0, 0.22);
        let g_shift = make_g(dx_px as f32 / res as f32, dy_px as f32 / res as f32, 0.22);

        let mut cache = EvalCache::new();
        let (m_base, r1) = evaluate_graph(&g_base, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("base eval: {e}"));
        assert_eq!(r1.stats.cache_misses, 3);

        // Tweaking crack_depth MUST hit cached TileContactLayout AND PlanarChiselBevel!
        g_base
            .set_param("crack_depth", ParamValue::Float { value: 0.32 })
            .unwrap_or_else(|e| unreachable!("set_param: {e}"));
        let (_, r2) = evaluate_graph(&g_base, Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("hot eval: {e}"));
        assert_eq!(r2.stats.cache_hits, 2, "layout + chisel must stay cached");
        assert_eq!(r2.stats.cache_misses, 1, "only fracture should recompute");

        let (m_shift, _) =
            evaluate_graph(&g_shift, None).unwrap_or_else(|e| unreachable!("shift eval: {e}"));

        let mut max_h_err = 0.0f32;
        let mut max_c_err = 0.0f32;
        let mut max_s_err = 0.0f32;
        let mut crack_px = 0usize;
        let mut shard_px = 0usize;

        for y in 0..res {
            for x in 0..res {
                let bx = (x as i32 + dx_px).rem_euclid(res as i32) as u32;
                let by = (y as i32 + dy_px).rem_euclid(res as i32) as u32;
                let i_s = (y * res + x) as usize;
                let i_b = (by * res + bx) as usize;

                max_h_err = max_h_err.max((m_shift.height.data[i_s] - m_base.height.data[i_b]).abs());
                max_c_err = max_c_err.max((m_shift.roughness.data[i_s] - m_base.roughness.data[i_b]).abs());
                max_s_err = max_s_err.max((m_shift.metallic.data[i_s] - m_base.metallic.data[i_b]).abs());

                if m_base.roughness.data[i_b] > 0.35 {
                    crack_px += 1;
                }
                if m_base.metallic.data[i_b] > 0.5 {
                    shard_px += 1;
                }
            }
        }
        assert!(max_h_err < 1e-4, "fracture height shift-restore error: {max_h_err}");
        assert!(max_c_err < 1e-4, "crack_mask shift-restore error: {max_c_err}");
        assert!(max_s_err < 1e-4, "shard_mask shift-restore error: {max_s_err}");
        assert!(crack_px > 60 && crack_px < 4000, "expected sparse cracks, got {crack_px} px");
        assert!(shard_px > 200 && shard_px < 5000, "expected sparse corner shards, got {shard_px} px");
    }

    #[test]
    fn wind_drift_blend_occlusion_and_exact_torus_shift_restore() {
        let res = 64u32;
        // Build a synthetic stone terrain with:
        // - Low flat floor `h = 0.25`
        // - Tall vertical stone wall at `x in 24..30` (`h = 0.92`) blocking wind blowing +X (`0 deg`)
        // - Upwind sand source ONLY at `x in 8..14, y in 20..44` (`sand = 1.0`, `sand_elev = 0.65 < wall 0.92`)
        // - Un-supplied low trench at `y in 0..8` (far from sand source -> MUST remain 0.0 sand!)
        let mut h_data = vec![0.25f32; (res * res) as usize];
        let mut s_data = vec![0.0f32; (res * res) as usize];
        for y in 0..res {
            for x in 0..res {
                let i = (y * res + x) as usize;
                if (24..30).contains(&x) {
                    h_data[i] = 0.92;
                }
                if (8..14).contains(&x) && (22..42).contains(&y) {
                    s_data[i] = 1.0;
                }
            }
        }
        let stone = GrayBuf { width: res, height: res, data: h_data };
        let source = GrayBuf { width: res, height: res, data: s_data };

        let out = crate::ops::drift::eval_wind_drift_blend(
            &stone,
            &source,
            None,
            0.0,   // wind blowing strictly +X
            0.35,  // max distance ~22 px (enough to cross x=24..30 IF wall didn't block!)
            0.65,  // sand elevation 0.65 < wall 0.92 -> MUST be blocked by wall!
            0.30,
            0.60,
            0.98,  // strong barrier occlusion
            0.15,
            0.06,
            0.60,
            0.0,
        );
        let thick = out
            .resolve("drift", Some("sand_thickness"))
            .unwrap_or_else(|e| unreachable!("thick: {e}"))
            .as_gray();
        let cov = out
            .resolve("drift", Some("sand_coverage"))
            .unwrap_or_else(|e| unreachable!("cov: {e}"))
            .as_gray();

        // 1. Downwind BEFORE the wall (x=18, y=32) MUST receive drifted sand!
        assert!(
            cov.data[(32 * res + 18) as usize] > 0.5,
            "expected downwind sand drift before wall, got {}",
            cov.data[(32 * res + 18) as usize]
        );
        // 2. Sheltered behind the tall wall (x=34, y=32) MUST be blocked (`cov == 0`)!
        assert!(
            cov.data[(32 * res + 34) as usize] < 0.02,
            "tall wall should block low sand from crossing downwind, got {}",
            cov.data[(32 * res + 34) as usize]
        );
        // 3. Un-supplied low trench (x=18, y=4) MUST stay completely sand-free (`thick == 0`)!
        assert_eq!(
            thick.data[(4 * res + 18) as usize],
            0.0,
            "un-supplied low terrain must stay 100% sand-free"
        );

        // 4. Exact integer shift-and-restore Torus invariance test!
        let dx = 19i32;
        let dy = 27i32;
        let shift_buf = |b: &GrayBuf| GrayBuf {
            width: res,
            height: res,
            data: (0..res)
                .flat_map(|y| {
                    (0..res).map(move |x| {
                        let sx = (x as i32 + dx).rem_euclid(res as i32) as u32;
                        let sy = (y as i32 + dy).rem_euclid(res as i32) as u32;
                        b.data[(sy * res + sx) as usize]
                    })
                })
                .collect(),
        };
        let out_s = crate::ops::drift::eval_wind_drift_blend(
            &shift_buf(&stone),
            &shift_buf(&source),
            None,
            0.0,
            0.35,
            0.65,
            0.30,
            0.60,
            0.98,
            0.15,
            0.06,
            0.60,
            0.0,
        );
        let h_base = out
            .resolve("drift", Some("height"))
            .unwrap_or_else(|e| unreachable!("h: {e}"))
            .as_gray();
        let h_shift = out_s
            .resolve("drift", Some("height"))
            .unwrap_or_else(|e| unreachable!("hs: {e}"))
            .as_gray();

        let mut max_err = 0.0f32;
        for y in 0..res {
            for x in 0..res {
                let bx = (x as i32 + dx).rem_euclid(res as i32) as u32;
                let by = (y as i32 + dy).rem_euclid(res as i32) as u32;
                max_err = max_err.max(
                    (h_shift.data[(y * res + x) as usize] - h_base.data[(by * res + bx) as usize]).abs(),
                );
            }
        }
        assert!(max_err < 1e-6, "WindDriftBlend shift-restore error: {max_err}");
    }

    #[test]
    fn eval_cache_lru_bounds_memory_and_memoizes_seams() {
        let mut g = weathered_mossy_bricks(64);
        // Each 64x64 GrayBuf = 16 KiB, ColorBuf = 64 KiB -> cap at 192 KiB forces LRU eviction!
        let max_bytes = 192 * 1024;
        let mut cache = EvalCache::with_max_bytes(max_bytes);
        let (_, r1) = evaluate_graph(&g, Some(&mut cache)).unwrap_or_else(|e| unreachable!("{e}"));
        assert!(
            cache.current_bytes() <= max_bytes,
            "cache bytes {} exceeded max {}",
            cache.current_bytes(),
            max_bytes
        );
        assert_eq!(cache.seam_cache_len(), 1);
        assert!(cache.len() < r1.stats.total_nodes_evaluated);

        // Full budget cache: tweaking downstream normal_strength hits seam cache without adding entry
        let mut big_cache = EvalCache::new();
        assert_eq!(big_cache.max_bytes(), DEFAULT_EVAL_CACHE_MAX_BYTES);
        let (_, rep_a) =
            evaluate_graph(&g, Some(&mut big_cache)).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(big_cache.seam_cache_len(), 1);
        g.set_param("normal_strength", ParamValue::Float { value: 4.2 })
            .unwrap_or_else(|e| unreachable!("{e}"));
        let (_, rep_b) =
            evaluate_graph(&g, Some(&mut big_cache)).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(big_cache.seam_cache_len(), 1, "seam report must hit cache");
        assert_eq!(
            rep_a.base_color_seam.overall_seam_score,
            rep_b.base_color_seam.overall_seam_score
        );
        assert_eq!(
            rep_a.height_seam.overall_seam_score,
            rep_b.height_seam.overall_seam_score
        );
    }

    #[test]
    fn eval_cache_canonicalizes_out_port_and_tracks_bitmap_file_changes() {
        let dir = std::env::temp_dir().join("craft_matgraph_bitmap_hash_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| unreachable!("{e}"));
        let img_path = dir.join("tex.png");

        ColorBuf::new(16, 16, [0.9, 0.1, 0.1, 1.0])
            .save_png(&img_path)
            .unwrap_or_else(|e| unreachable!("{e}"));

        let make_g = |port_explicit: bool| MaterialGraph {
            name: "bmp_canon".to_string(),
            seed: 1,
            resolution: 32,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new(
                    "bmp",
                    NodeOp::BitmapInput {
                        path: img_path.display().to_string(),
                    },
                ),
                NodeDef::new("inv", NodeOp::Invert).with_input(
                    "input",
                    if port_explicit {
                        InputRef::port("bmp", "out")
                    } else {
                        InputRef::node("bmp")
                    },
                ),
            ],
            outputs: PbrOutputMap {
                base_color: Some(InputRef::node("inv")),
                ..Default::default()
            },
        };

        let mut cache = EvalCache::new();
        let (m1, r1) = evaluate_graph(&make_g(false), Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(r1.stats.cache_misses, 2);

        // Explicit `.out` port must hit exact same cache hash as implicit `None` port!
        let (_, r2) = evaluate_graph(&make_g(true), Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(r2.stats.cache_hits, 2);
        assert_eq!(r2.stats.cache_misses, 0);

        // Overwrite PNG with different content and different byte length -> cache must invalidate!
        ColorBuf::new(32, 32, [0.1, 0.2, 0.95, 1.0])
            .save_png(&img_path)
            .unwrap_or_else(|e| unreachable!("{e}"));
        let (m3, r3) = evaluate_graph(&make_g(false), Some(&mut cache))
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(r3.stats.cache_misses, 2, "modified bitmap on disk must invalidate cache");
        assert!(
            (m3.base_color.data[0][0] - m1.base_color.data[0][0]).abs() > 0.5,
            "reloaded bitmap content must reflect new file"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn disconnected_nodes_eval_independently_and_stats_are_consistent() {
        let g = MaterialGraph {
            name: "disc_test".to_string(),
            seed: 5,
            resolution: 32,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new("main_h", NodeOp::ConstantGray { value: 0.6 }),
                NodeDef::new("good_orphan", NodeOp::ConstantGray { value: 0.3 }),
                // Disconnected cycle must NOT suppress `good_orphan`!
                NodeDef::new("cyc_a", NodeOp::Invert).with_input("input", "cyc_b"),
                NodeDef::new("cyc_b", NodeOp::Invert).with_input("input", "cyc_a"),
            ],
            outputs: PbrOutputMap {
                height: Some(InputRef::node("main_h")),
                ..Default::default()
            },
        };

        let (_, rep, outs) = evaluate_graph_with_nodes(&g, None, true)
            .unwrap_or_else(|e| unreachable!("eval: {e}"));
        assert!(outs.contains_key("main_h"));
        assert!(
            outs.contains_key("good_orphan"),
            "valid disconnected node must still evaluate despite unrelated disconnected cycle"
        );
        assert!(!outs.contains_key("cyc_a"));
        assert_eq!(
            rep.stats.total_nodes_evaluated,
            rep.stats.cache_hits + rep.stats.cache_misses
        );
        assert_eq!(rep.stats.total_nodes_evaluated, 2);
    }

    #[test]
    fn voronoi_edge_distance_and_f2_minus_f1_are_continuous_across_cell_boundaries() {
        let res = 256u32;
        let out = crate::ops::generators::eval_voronoi_cells(res, 4.0, 4.0, 1.0, 1337);
        let edge = out
            .resolve("v", Some("edge_distance"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let f2f1 = out
            .resolve("v", Some("f2_minus_f1"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();

        // Cell step in Voronoi coordinates is scale/res = 4/256 = 0.015625.
        // `f2_minus_f1` is 2-Lipschitz (<= 2*sqrt(2)*step ~ 0.044) and `edge_distance` is scaled *2
        // (<= 2*sqrt(2)*step ~ 0.044). Any missing neighbor in Pass 2 causes huge jumps (> 0.15)!
        let mut max_edge_jump = 0.0f32;
        let mut max_f2f1_jump = 0.0f32;
        for y in 0..res {
            for x in 0..res {
                let x_next = (x + 1) % res;
                let y_next = (y + 1) % res;
                let i = (y * res + x) as usize;
                let ir = (y * res + x_next) as usize;
                let id = (y_next * res + x) as usize;
                max_edge_jump = max_edge_jump
                    .max((edge.data[i] - edge.data[ir]).abs())
                    .max((edge.data[i] - edge.data[id]).abs());
                max_f2f1_jump = max_f2f1_jump
                    .max((f2f1.data[i] - f2f1.data[ir]).abs())
                    .max((f2f1.data[i] - f2f1.data[id]).abs());
            }
        }
        assert!(
            max_edge_jump < 0.06,
            "Voronoi edge_distance discontinuity detected: max jump = {max_edge_jump}"
        );
        assert!(
            max_f2f1_jump < 0.06,
            "Voronoi f2_minus_f1 discontinuity detected: max jump = {max_f2f1_jump}"
        );
    }

    #[test]
    fn slope_blur_is_resolution_independent_between_128_and_512() {
        let run = |res: u32| {
            let src = crate::ops::generators::eval_perlin_noise(res, 4.0, 4.0, 2, 0.5, 2.0, 11, false)
                .resolve("s", None)
                .unwrap_or_else(|e| unreachable!("{e}"))
                .as_gray();
            let slope = crate::ops::generators::eval_perlin_noise(res, 3.0, 3.0, 1, 0.5, 2.0, 99, false)
                .resolve("sl", None)
                .unwrap_or_else(|e| unreachable!("{e}"))
                .as_gray();
            crate::ops::sculpt::eval_slope_blur(
                &Value::Gray(src),
                &slope,
                0.04,
                10,
                SlopeBlurMode::Min,
            )
            .resolve("sb", None)
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray()
        };

        let low = run(128);
        let high = run(512);
        let mut mae = 0.0f64;
        for y in 0..128 {
            let v = (y as f32 + 0.5) / 128.0;
            for x in 0..128 {
                let u = (x as f32 + 0.5) / 128.0;
                mae += (low.data[(y * 128 + x) as usize] - high.sample_uv(u, v)).abs() as f64;
            }
        }
        mae /= (128 * 128) as f64;
        assert!(
            mae < 0.03,
            "SlopeBlur should match closely across 128px vs 512px, got MAE={mae:.4}"
        );
    }

    #[test]
    fn blur_color_blends_in_linear_rgb_and_supports_large_sigma() {
        // 1. Alternating pure red & pure green columns -> large blur must average to linear 0.5
        //    (`linear_to_srgb(0.5) ~ 0.735`), NOT dark sRGB 0.5!
        let w = 256u32;
        let stripes = ColorBuf::from_fn(w, w, |x, _, _, _| {
            if x % 2 == 0 {
                [1.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, 1.0, 0.0, 1.0]
            }
        });
        let blurred_lin = crate::ops::sculpt::blur_color(&stripes, 0.04);
        let expected = crate::math::linear_to_srgb(0.5);
        assert!(
            (blurred_lin.data[0][0] - expected).abs() < 0.03
                && (blurred_lin.data[0][1] - expected).abs() < 0.03,
            "expected linear-RGB average ~{expected:.3}, got {:?}",
            blurred_lin.data[0]
        );

        // 2. Large sigma (`radius = 0.16` -> `sigma = 41 > 24`) must blur significantly further than `radius = 0.09` (`sigma = 23`)
        let half_split = ColorBuf::from_fn(w, w, |x, _, _, _| {
            if x < w / 2 {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.0, 0.0, 0.0, 1.0]
            }
        });
        let b23 = crate::ops::sculpt::blur_color(&half_split, 0.09);
        let b41 = crate::ops::sculpt::blur_color(&half_split, 0.18);
        // At center of white half (x = 64), larger sigma pulls down brightness noticeably more than sigma=23
        let c23 = b23.data[(w / 2 * w + w / 4) as usize][0];
        let c41 = b41.data[(w / 2 * w + w / 4) as usize][0];
        assert!(
            c41 < c23 - 0.03,
            "large sigma blur appears capped: sigma23={c23:.4}, sigma46={c41:.4}"
        );
    }

    #[test]
    fn periodic_edt_2d_exact_f64_and_all_inside_guard() {
        let w = 64u32;
        let h = 64u32;
        let mut mask = vec![true; (w * h) as usize];
        mask[0] = false; // single seed at (0, 0)
        let edt = crate::math::periodic_edt_2d_pixels(w, h, &mask);
        for y in 0..h {
            let dy = y.min(h - y) as f32;
            for x in 0..w {
                let dx = x.min(w - x) as f32;
                let expected = (dx * dx + dy * dy).sqrt();
                let actual = edt[(y * w + x) as usize];
                assert!(
                    (actual - expected).abs() < 1e-4,
                    "EDT mismatch at ({x},{y}): expected {expected}, got {actual}"
                );
            }
        }

        // All-inside and all-outside guards must return finite values without NaN/Inf
        let all_in = crate::math::periodic_edt_2d_pixels(32, 32, &vec![true; 32 * 32]);
        assert!(all_in.iter().all(|v| v.is_finite() && *v >= 32.0));
        let all_out = crate::math::periodic_edt_2d_pixels(32, 32, &vec![false; 32 * 32]);
        assert!(all_out.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn set_param_clamps_int_and_rejects_mismatched_variant() {
        let mut exposed = std::collections::BTreeMap::new();
        exposed.insert(
            "tiles".to_string(),
            ExposedParam {
                description: "Tile count".to_string(),
                value: ParamValue::Int { value: 4 },
                min: Some(2.0),
                max: Some(8.0),
                bindings: vec![],
            },
        );
        let mut g = MaterialGraph {
            name: "param_test".to_string(),
            seed: 1,
            resolution: 32,
            exposed_params: exposed,
            nodes: vec![],
            outputs: PbrOutputMap::default(),
        };

        // Out-of-range Int gets clamped to [2, 8]
        g.set_param("tiles", ParamValue::Int { value: 99 })
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(g.exposed_params["tiles"].value, ParamValue::Int { value: 8 });
        g.set_param("tiles", ParamValue::Int { value: -5 })
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(g.exposed_params["tiles"].value, ParamValue::Int { value: 2 });

        // Mismatched variant fails immediately with InvalidParameter
        let err = g.set_param("tiles", ParamValue::Float { value: 4.0 });
        assert!(matches!(err, Err(MatGraphError::InvalidParameter { .. })));
    }

    #[test]
    fn directx_graph_exports_normal_gl_companion_and_negative_bevel_expands_outward() {
        let dir = std::env::temp_dir().join("craft_matgraph_dx_companion_test");
        let _ = std::fs::remove_dir_all(&dir);

        let g = MaterialGraph {
            name: "dx_and_neg_bevel".to_string(),
            seed: 3,
            resolution: 64,
            exposed_params: Default::default(),
            nodes: vec![
                NodeDef::new(
                    "sq",
                    NodeOp::Shape {
                        kind: ShapeKind::Square,
                        scale: 0.4,
                        sides: 4,
                        rounding: 0.0,
                        bevel: 0.0,
                    },
                ),
                NodeDef::new(
                    "bev",
                    NodeOp::Bevel {
                        distance: -0.08,
                        smoothing: 0.0,
                        corner_mode: BevelCornerMode::Round,
                        threshold: 0.5,
                    },
                )
                .with_input("input", "sq"),
                NodeDef::new(
                    "nm",
                    NodeOp::HeightToNormal {
                        strength: 3.0,
                        format: NormalFormat::Directx,
                        detail_weight: 0.65,
                    },
                )
                .with_input("input", "bev"),
            ],
            outputs: PbrOutputMap {
                height: Some(InputRef::node("bev")),
                normal: Some(InputRef::node("nm")),
                ..Default::default()
            },
        };

        let (mat, _) = evaluate_graph(&g, None).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(mat.normal_format, NormalFormat::Directx);
        // Negative bevel expands outward from 0.4 square: pixel just outside square (u=0.73, v=0.5) > 0
        assert!(mat.height.sample_uv(0.73, 0.5) > 0.1);
        assert!(mat.height.sample_uv(0.5, 0.5) > 0.99);

        let manifest = mat
            .save_to_dir(&dir, EnginePack::All)
            .unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(manifest.normal_format, NormalFormat::Directx);
        assert!(dir.join("normal.png").exists());
        assert!(dir.join("normal_gl.png").exists());

        let n_dx = image::open(dir.join("normal.png"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .to_rgba8();
        let n_gl = image::open(dir.join("normal_gl.png"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .to_rgba8();
        for (p_dx, p_gl) in n_dx.pixels().zip(n_gl.pixels()) {
            let g_sum = i32::from(p_dx.0[1]) + i32::from(p_gl.0[1]);
            assert!((g_sum - 255).abs() <= 1);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wind_drift_blend_covers_full_distance_beyond_180_base_steps() {
        // At res=1024, base_step_px=2.0 -> 180 base steps = 360px = 0.351 UV.
        // With dist_uv=0.50 (512px > 360px), step_px must scale up proportionally so sand
        // still reaches past 0.42 UV downwind (would be truncated at 0.35 UV before the fix!).
        let res = 1024u32;
        let mut h_data = vec![0.20f32; (res * res) as usize];
        let mut s_data = vec![0.0f32; (res * res) as usize];
        // Narrow source strip at x in 32..64 across all rows
        for y in 0..res {
            let row = (y * res) as usize;
            for x in 32..64 {
                s_data[row + x as usize] = 1.0;
            }
        }
        // Keep floor flat
        let _ = &mut h_data;
        let stone = GrayBuf {
            width: res,
            height: res,
            data: h_data,
        };
        let source = GrayBuf {
            width: res,
            height: res,
            data: s_data,
        };
        let out = crate::ops::drift::eval_wind_drift_blend(
            &stone, &source, None, 0.0, 0.50, 0.85, 0.30, 0.40, 0.90, 0.0, 0.05, 0.5, 0.0,
        );
        let cov = out
            .resolve("drift", Some("sand_coverage"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        // Check downwind at x = 64 + 450 = 514 (distance = 450/1024 = 0.44 UV > 0.351 UV old cap!)
        let val = cov.data[(512 * res + 514) as usize];
        assert!(
            val > 0.5,
            "expected sand drift to reach 0.44 UV at 1024px without 180-step truncation, got cov={val}"
        );
    }

    #[test]
    fn planar_voronoi_strata_is_periodic_planar_and_resolution_independent() {
        let eval_at = |res: u32| {
            let prior = crate::ops::generators::eval_perlin_noise(res, 3.0, 1.0, 2, 0.5, 2.0, 77, false)
                .resolve("pr", None)
                .unwrap_or_else(|e| unreachable!("{e}"))
                .as_gray();
            let wx = crate::ops::generators::eval_perlin_noise(res, 2.0, 2.0, 3, 0.5, 2.0, 88, false)
                .resolve("wx", None)
                .unwrap_or_else(|e| unreachable!("{e}"))
                .as_gray();
            let wy = crate::ops::generators::eval_perlin_noise(res, 2.0, 2.0, 3, 0.5, 2.0, 99, false)
                .resolve("wy", None)
                .unwrap_or_else(|e| unreachable!("{e}"))
                .as_gray();
            crate::ops::strata::eval_planar_voronoi_strata(
                res,
                Some(&prior),
                Some(&wx),
                Some(&wy),
                3,
                2,
                0.5,
                0.76,
                -15.0,
                0.38,
                0.032,
                0.036,
                0.42,
                2.2,
                0.06,
                0.22,
                0.24,
                0.014,
                0.095,
                1.85,
                0.065,
                0.0065,
                101,
            )
        };

        let out_hi = eval_at(256);
        let h_hi = out_hi
            .resolve("st", Some("height"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let pid_hi = out_hi
            .resolve("st", Some("plate_id"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let cw_hi = out_hi
            .resolve("st", Some("cliff_wall"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let ld_hi = out_hi
            .resolve("st", Some("lip_dist"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let lp_hi = out_hi
            .resolve("st", Some("lip_drop"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let dx_hi = out_hi
            .resolve("st", Some("lip_dir_x"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let dy_hi = out_hi
            .resolve("st", Some("lip_dir_y"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();

        // 1. All 7 ports finite and in [0..1]
        for buf in [&h_hi, &pid_hi, &cw_hi, &ld_hi, &lp_hi, &dx_hi, &dy_hi] {
            assert!(buf.data.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
        }

        // 2. Quantitative Torus seamlessness check (both axes!)
        let h_img = h_hi.to_image_f32().unwrap_or_else(|e| unreachable!("{e}"));
        let seam = craft_seamless::analyze_seams(&h_img, craft_seamless::TileAxis::Both, false);
        assert!(
            seam.overall_seam_score < 0.08,
            "PlanarVoronoiStrata must be 100% periodic on Torus, got seam={:?}",
            seam
        );
        // Also verify boundary row/col gradient matches interior mean (zero wrap seam!)
        let mut bx_diff = 0.0f64;
        let mut ix_diff = 0.0f64;
        let mut by_diff = 0.0f64;
        let mut iy_diff = 0.0f64;
        for i in 0..256i32 {
            bx_diff += (h_hi.get_wrap(0, i) - h_hi.get_wrap(255, i)).abs() as f64;
            ix_diff += (h_hi.get_wrap(128, i) - h_hi.get_wrap(127, i)).abs() as f64;
            by_diff += (h_hi.get_wrap(i, 0) - h_hi.get_wrap(i, 255)).abs() as f64;
            iy_diff += (h_hi.get_wrap(i, 128) - h_hi.get_wrap(i, 127)).abs() as f64;
        }
        assert!(
            (bx_diff / 256.0) < 0.04 && (by_diff / 256.0) < 0.04,
            "boundary jumps must be smooth on torus: bx={:.4} (int={:.4}), by={:.4} (int={:.4})",
            bx_diff / 256.0,
            ix_diff / 256.0,
            by_diff / 256.0,
            iy_diff / 256.0
        );

        // 3. Plate interior second-difference flatness (exact affine planes => ~0 Laplacian inside plates!)
        let mut lap_sum = 0.0f64;
        let mut lap_cnt = 0usize;
        let margin = 8i32; // stay strictly away from cliff wall & minor transition zones
        for y in 0..256i32 {
            for x in 0..256i32 {
                let idx = (y as u32 * 256 + x as u32) as usize;
                let h0 = h_hi.data[idx];
                if cw_hi.data[idx] < 1e-4 && ld_hi.data[idx] > 0.03 && h0 > 0.01 && h0 < 0.99 {
                    let id0 = pid_hi.data[idx];
                    let same_plate = (pid_hi.get_wrap(x - margin, y) - id0).abs() < 1e-5
                        && (pid_hi.get_wrap(x + margin, y) - id0).abs() < 1e-5
                        && (pid_hi.get_wrap(x, y - margin) - id0).abs() < 1e-5
                        && (pid_hi.get_wrap(x, y + margin) - id0).abs() < 1e-5
                        && cw_hi.get_wrap(x - 1, y) < 1e-4
                        && cw_hi.get_wrap(x + 1, y) < 1e-4
                        && cw_hi.get_wrap(x, y - 1) < 1e-4
                        && cw_hi.get_wrap(x, y + 1) < 1e-4;
                    if same_plate {
                        let lap = (h_hi.get_wrap(x - 1, y)
                            + h_hi.get_wrap(x + 1, y)
                            + h_hi.get_wrap(x, y - 1)
                            + h_hi.get_wrap(x, y + 1)
                            - 4.0 * h0)
                            .abs();
                        lap_sum += lap as f64;
                        lap_cnt += 1;
                    }
                }
            }
        }
        assert!(lap_cnt > 1000, "expected large flat plate interior area, got {lap_cnt} px");
        let mean_lap = lap_sum / lap_cnt as f64;
        assert!(
            mean_lap < 1e-5,
            "plate interiors must be exact affine planes (mean |Laplacian| < 1e-5), got {mean_lap:.6}"
        );

        // 4. Resolution independence across 128 vs 256
        let out_lo = eval_at(128);
        let h_lo = out_lo
            .resolve("st", Some("height"))
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        let mut mae = 0.0f64;
        for y in 0..128 {
            let v = (y as f32 + 0.5) / 128.0;
            for x in 0..128 {
                let u = (x as f32 + 0.5) / 128.0;
                mae += (h_lo.data[(y * 128 + x) as usize] - h_hi.sample_uv(u, v)).abs() as f64;
            }
        }
        mae /= (128 * 128) as f64;
        assert!(
            mae < 0.02,
            "PlanarVoronoiStrata must be resolution-independent across 128 vs 256, got MAE={mae:.4}"
        );
    }

    #[test]
    fn ridge_chisel_bevel_zero_strength_and_out_of_support_exact_identity() {
        let res = 128u32;
        let flat_h = GrayBuf::new(res, res, 0.72);
        let far_lip = GrayBuf::new(res, res, 1.0);
        let no_drop = GrayBuf::new(res, res, 0.0);

        // 1. Zero strength => bit-for-bit identity
        let z_out = crate::ops::strata::eval_ridge_chisel_bevel(
            &flat_h, &far_lip, &no_drop, 0.0, 0.05, 1.5, 16, 0.05, 0.04, 0.10, -50.0, 20.0, 0.004, 420,
        );
        let z_h = z_out.resolve("c", Some("height")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let z_f = z_out.resolve("c", Some("facet_mask")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        assert_eq!(z_h.data, flat_h.data, "zero strength must be bit-for-bit identical");
        assert!(z_f.data.iter().all(|&v| v == 0.0));

        // 2. Active single compact wedge (zero lip_drop) => pixels far outside wedge must have ZERO drift (no k/4 drop!)
        let w_out = crate::ops::strata::eval_ridge_chisel_bevel(
            &flat_h, &far_lip, &no_drop, 1.0, 0.05, 1.5, 1, 0.06, 0.03, 0.08, -45.0, 0.0, 0.005, 123,
        );
        let w_h = w_out.resolve("c", Some("height")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let untouched = w_h.data.iter().filter(|&&v| (v - 0.72).abs() == 0.0).count();
        let carved = w_h.data.iter().filter(|&&v| v < 0.719).count();
        assert!(carved > 5, "single wedge should carve local pixels, got {carved}");
        assert!(
            untouched > (res * res) as usize * 80 / 100,
            "outside compact wedge support must have exact 0.0 drift (no smin k/4 drop), untouched={untouched}"
        );
    }

    #[test]
    fn stress_fracture_trace_zero_strength_identity_and_carves_along_lips() {
        let res = 128u32;
        let strata = crate::ops::strata::eval_planar_voronoi_strata(
            res, None, None, None, 3, 2, 0.5, 0.75, -15.0, 0.40, 0.03, 0.0, 0.4, 2.2, 0.12, 0.15,
            0.22, 0.014, 0.09, 1.85, 0.05, 0.006, 202,
        );
        let h = strata.resolve("s", Some("height")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let ld = strata.resolve("s", Some("lip_dist")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let lp = strata.resolve("s", Some("lip_drop")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let dx = strata.resolve("s", Some("lip_dir_x")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let dy = strata.resolve("s", Some("lip_dir_y")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();

        let z_out = crate::ops::strata::eval_stress_fracture_trace(
            &h, &ld, &lp, &dx, &dy, 0.0, 8, 0.05, 0.25, 0.004, 0.03, 0.015, 0.7, 2.4, 888,
        );
        let zh = z_out.resolve("f", Some("height")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        assert_eq!(zh.data, h.data, "zero-strength fracture must be bit-for-bit identical");

        let a_out = crate::ops::strata::eval_stress_fracture_trace(
            &h, &ld, &lp, &dx, &dy, 1.0, 8, 0.05, 0.25, 0.005, 0.03, 0.015, 0.7, 2.4, 888,
        );
        let cm = a_out.resolve("f", Some("crack_mask")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let sf = a_out.resolve("f", Some("sand_fill")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        assert!(cm.data.iter().any(|&v| v > 0.5), "expected stress cracks carved");
        assert!(sf.data.iter().any(|&v| v > 0.5), "expected sand_fill shoulder mask");
    }

    #[test]
    fn curve_monotone_smooth_min_max_zero_drift_and_normal_to_slope_conventions() {
        // 1. Curve monotonicity & endpoint fidelity (no spline overshoot)
        let ramp = GrayBuf::from_fn(64, 64, |x, _, _, _| x as f32 / 63.0);
        let pts = vec![[0.0, 0.05], [0.35, 0.15], [0.55, 0.85], [1.0, 0.95]];
        let c_out = crate::ops::tone::eval_curve(&Value::Gray(Arc::new(ramp)), &pts, false)
            .resolve("c", None)
            .unwrap_or_else(|e| unreachable!("{e}"))
            .as_gray();
        for x in 1..64 {
            assert!(
                c_out.data[x] >= c_out.data[x - 1] - 1e-5,
                "Fritsch-Carlson curve must stay monotone non-decreasing"
            );
        }
        assert!((c_out.data[0] - 0.05).abs() < 1e-3);
        assert!((c_out.data[63] - 0.95).abs() < 1e-3);

        // 2. SmoothMinMax zero-drift outside smoothness band & crisp binary dominant_mask
        let a = GrayBuf::from_fn(32, 32, |x, _, _, _| if x < 16 { 0.8 } else { 0.2 });
        let b = GrayBuf::from_fn(32, 32, |x, _, _, _| if x < 16 { 0.2 } else { 0.8 });
        let sm = crate::ops::tone::eval_smooth_min_max(&a, &b, SmoothCombineMode::Max, 0.05, 0.0);
        let smh = sm.resolve("sm", Some("height")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let dom = sm.resolve("sm", Some("dominant_mask")).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        assert!((smh.data[0] - 0.8).abs() < 1e-6, "exact max outside smoothness k");
        assert_eq!(dom.data[0], 0.0);
        assert_eq!(dom.data[20], 1.0);

        // 3. NormalToSlope OpenGL (+Y up) vs DirectX (-Y up) equivalence
        let up_gl = ColorBuf::new(16, 16, [0.5, 0.85, 0.85, 1.0]); // tilted toward +Y
        let up_dx = ColorBuf::new(16, 16, [0.5, 0.15, 0.85, 1.0]); // same geometric slope in DirectX
        let s_gl = crate::ops::pbr::eval_normal_to_slope(&Value::color(up_gl), 90.0, 30.0, NormalFormat::Opengl, 0.0, 1.0, 1.0)
            .resolve("ng", None).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        let s_dx = crate::ops::pbr::eval_normal_to_slope(&Value::color(up_dx), 90.0, 30.0, NormalFormat::Directx, 0.0, 1.0, 1.0)
            .resolve("nd", None).unwrap_or_else(|e| unreachable!("{e}")).as_gray();
        assert!((s_gl.data[0] - s_dx.data[0]).abs() < 1e-5, "OpenGL and DirectX normal projections must match");
        assert!(s_gl.data[0] > 0.8, "upward slope should score high at azimuth=90 deg");
    }

    #[test]
    fn strata_downstream_param_tweak_reuses_eval_cache() {
        let mut g = MaterialGraph {
            name: "strata_cache_test".to_string(),
            seed: 101,
            resolution: 128,
            exposed_params: BTreeMap::from([(
                "normal_strength".to_string(),
                ExposedParam {
                    description: "Normal depth".to_string(),
                    value: ParamValue::Float { value: 4.0 },
                    min: Some(1.0),
                    max: Some(8.0),
                    bindings: vec![ParamBinding {
                        node_id: "nrm".to_string(),
                        field: "strength".to_string(),
                        scale: 1.0,
                        bias: 0.0,
                    }],
                },
            )]),
            nodes: vec![
                NodeDef::new("strata", NodeOp::PlanarVoronoiStrata {
                    count_x: 3, count_y: 2, stagger: 0.5, jitter: 0.76, angle_deg: -15.0,
                    elong_y: 0.38, weight_random: 0.032, warp_intensity: 0.0, tier_snap: 0.42,
                    tier_steps: 2.2, height_random: 0.06, tilt_strength: 0.22, wall_scale: 0.24,
                    min_wall: 0.014, max_wall: 0.095, wall_gamma: 1.85, lip_threshold: 0.065,
                    lip_rounding: 0.0065, seed: 101,
                }),
                NodeDef::new("chisel", NodeOp::RidgeChiselBevel {
                    strength: 1.0, lip_bevel_width: 0.05, lip_bevel_slope: 1.4, wedge_count: 10,
                    wedge_depth: 0.04, wedge_width: 0.04, wedge_length: 0.10, angle_deg: -50.0,
                    angle_random_deg: 20.0, smoothness: 0.0035, seed: 420,
                })
                .with_input("height", "strata.height")
                .with_input("lip_dist", "strata.lip_dist")
                .with_input("lip_drop", "strata.lip_drop"),
                NodeDef::new("cracks", NodeOp::StressFractureTrace {
                    strength: 1.0, crack_count: 6, min_lip_drop: 0.06, crack_length: 0.22,
                    crack_width: 0.004, crack_depth: 0.026, step_amplitude: 0.012,
                    branch_prob: 0.7, sand_width_scale: 2.4, seed: 888,
                })
                .with_input("height", "chisel.height")
                .with_input("lip_dist", "strata.lip_dist")
                .with_input("lip_drop", "strata.lip_drop")
                .with_input("lip_dir_x", "strata.lip_dir_x")
                .with_input("lip_dir_y", "strata.lip_dir_y"),
                NodeDef::new("nrm", NodeOp::HeightToNormal {
                    strength: 4.0, format: NormalFormat::Opengl, detail_weight: 0.55,
                }).with_input("input", "cracks.height"),
                NodeDef::new("slope", NodeOp::NormalToSlope {
                    azimuth_deg: 145.0, elevation_deg: 30.0, format: NormalFormat::Opengl,
                    low: 0.45, high: 0.85, gamma: 1.0,
                }).with_input("input", "nrm"),
            ],
            outputs: PbrOutputMap {
                base_color: Some("slope".into()),
                height: Some("cracks.height".into()),
                normal: Some("nrm".into()),
                roughness: None,
                metallic: None,
                ao: None,
                emissive: None,
            },
        };

        let mut cache = EvalCache::new();
        let (_m1, rep1) = evaluate_graph(&g, Some(&mut cache)).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(rep1.stats.cache_misses, 5);

        g.set_param("normal_strength", ParamValue::Float { value: 6.2 }).unwrap_or_else(|e| unreachable!("{e}"));
        let (_m2, rep2) = evaluate_graph(&g, Some(&mut cache)).unwrap_or_else(|e| unreachable!("{e}"));
        // Upstream strata + chisel + cracks (3 nodes) must be 100% cache hits!
        assert_eq!(rep2.stats.cache_hits, 3, "upstream strata/chisel/cracks must hit EvalCache");
        assert_eq!(rep2.stats.cache_misses, 2, "only nrm + slope should recompute");
    }
}
