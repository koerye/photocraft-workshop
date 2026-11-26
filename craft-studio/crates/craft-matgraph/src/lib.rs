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
}
