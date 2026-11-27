---
name: material-graph
description: >-
  Author, evaluate, visually inspect, iterate, and export Substance-Designer-class
  100% seamless procedural PBR materials (BaseColor, Height, Normal, Roughness,
  Metallic, AO, Emissive + Unity MaskMap / Unreal & Godot ORM) using `craft-matgraph`
  JSON DAGs and `craft-pbr-preview` 3D GGX verification contact sheets. Use whenever
  the user wants procedural game materials, PBR texture sets, or reference-to-PBR
  material synthesis.
---

# Procedural PBR Material Graph Agent Skill (`craft-matgraph` + `craft-pbr-preview`)

Use this workflow whenever a user wants to create, modify, or pack physically-based (PBR) seamless game materials from a prompt, preset, or reference image. Every node in `craft-matgraph` operates on an exact periodic Torus topology (`rem_euclid` + bilinear filtering), so every generated material is mathematically 4-way seamless at arbitrary power-of-two resolutions (`256`, `512`, `1024`, `2048`, `4096`).

## Tool & Crate Locations

- **Procedural PBR Engine Crate**: `e:\YYeGame\Github\PhotoCraft\craft-studio\crates\craft-matgraph`
- **3D GGX Contact-Sheet Renderer**: `e:\YYeGame\Github\PhotoCraft\craft-studio\crates\craft-pbr-preview`
- **Standalone CLI (wired & built)**: `e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe`
  ```powershell
  # List presets / dump editable MaterialGraph JSON IR
  & "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" material presets
  & "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" material preset weathered_mossy_bricks --out graph.json --resolution 512

  # Evaluate graph -> export 6 PBR maps + Unity MaskMap / UE & Godot ORM + 3D GGX contact sheet
  & "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" material eval graph.json `
    --out-dir out_pbr --resolution 1024 --pack all --preview-out verify_pbr_sheet.png --param moss_amount=0.45

  # Fast 3D GGX contact sheet preview only
  & "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" material preview graph.json --out verify_pbr_sheet.png

  # Benchmark in-process cold evaluation & per-exposed-param EvalCache hot-refresh timings
  & "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" material bench graph.json --resolution 1024
  ```
- **Built-in Showcase Presets**:
  1. `weathered_mossy_bricks` — Staggered chipped stone bricks + FloodFill tilt/color + HeightBlend mossy mortar
  2. `scifi_brushed_metal_panel` — Chamfered titanium hull plating + countersunk rivets + brushed grain + curvature edge scratches + cyan emissive strip
  3. `stylized_cobblestone` — Voronoi flagstones + FloodFill domes/tilts + SlopeBlur painterly facets + worn specular tops & dirt crevices
  4. `aged_wood_planks` — Staggered oak/walnut planks + warped fiber rings/knots + per-plank decoupled UV grain + bevel wear
  5. `stylized_painted_tiles` — Hand-painted 3×3 square lavender-gray stone tiles + gouache brushwork + creamy top-left bevel highlights + meandering marble veins + organic pits & dark charcoal grout

---

## Standard AI-Agent Material Authoring Loop (Mandatory Visual Verification)

1. **Decompose the Reference / Prompt into Substance Layers**:
   - **Macro Structure** (large silhouette/layout): `TileGenerator`, `VoronoiCells`, `Shape`, `TileSampler`, `SplatterCircular`
   - **Per-Element Identity** (breaks CG repetition!): `FloodFill` (`random_gray`, `random_slope`, `distance_to_edge`, `gradient_x/y`)
   - **Meso Sculpting & Weathering**: `SlopeBlur` (`min` for chipped stone/erosion), `Bevel` (`round|angular`), `DirectionalWarp`, `MultiDirectionalWarp`, `HeightBlend` (mortar, moss, snow, mud settling naturally into crevices!)
   - **Micro Surface Detail**: High-frequency `PerlinNoise` (isotropic grit or anisotropic brushed/wood fibers), ridged micro-pits
   - **PBR Derivation**: `HeightToNormal` → `HeightToAo` → `HeightToCurvature` (drives convex edge wear & concave crevice grime!) → `GradientMap` BaseColor → `RoughnessFromHeight` → `Metallic` → optional `Emissive`
2. **Author or Patch the `MaterialGraph` JSON**:
   - Expose 3–5 high-leverage `exposed_params` (e.g., `moss_amount`, `edge_wear`, `normal_strength`, `base_roughness`) so subsequent iterations take a single parameter patch AND hit `EvalCache` on all unchanged upstream nodes!
   - Remember spatial parameters (`radius`, `distance`, `intensity`, `width`) are in **normalized UV space `[0.0..1.0]`** (resolution-independent: `0.01` ≈ 5px at 512×512 and 10px at 1024×1024).
3. **Evaluate & Render the 3D PBR Verification Contact Sheet**:
   - Evaluate at `512×512` during rapid look-dev, then upscale `resolution` to `1024` or `2048` for final delivery.
   - Always render the `render_pbr_sheet` contact sheet (Left: 2×2 MSAA Cook-Torrance GGX 3D PBR Sphere with Studio IBL + Steep Parallax Relief; Top-Right: Oblique 2×2 Tiled Lit PBR Plane centered on the 4-way seam cross; Bottom-Right: 6 Channel Thumbnails `BaseColor | Normal | Roughness | Metallic | AO | Height`).
4. **Inspect the Contact Sheet with `read_file` (Mandatory!)**:
   - **Sphere silhouette & specular**: Does metal actually read as metallic (`metallic >= 0.8`, `roughness 0.16..0.42`)? Does stone/moss read matte (`roughness 0.65..0.92`, `metallic = 0.0`)? Does normal strength pop cleanly without inverted bumps or crunchy aliasing?
   - **2×2 Oblique Tiled Plane**: Check the orange seam-cross ticks at the top/bottom/left/right margins — verify zero visible seam step under grazing specular light AND no distracting macro blotch grid!
   - **6 Channel Thumbnails**: Verify `Height` spans a healthy `[0.1..0.9]` range, `AO` cleanly darkens crevices without crushing flat tops, `Roughness` has realistic contrast between worn/smooth tops and matte crevices, and `Normal` is rich pastel blue-violet (`#8080FF` flat areas) without noisy spikes.
5. **Verify Seamless Scores & Export Engine Pack**:
   - Check `MaterialEvalReport`: both `base_color_seam.overall_seam_score` and `height_seam.overall_seam_score` must be `< 0.12` (`verdict == "seamless"`).
   - Export with `PbrMaterialSet::save_to_dir(out_dir, pack)` (and `NormalFormat` / 16-bit height export options where supported):
     - Always writes: `base_color.png`, `height.png`, `normal.png`, `roughness.png`, `metallic.png`, `ao.png` (+ `emissive.png` if present).
     - **`NormalFormat` (`opengl` vs `directx`)**: `height_to_normal.format` (and export normal-format options) selects OpenGL `+Y` up (Unity / Godot / glTF) vs DirectX `-Y` down (Unreal Engine) tangent-space normal conventions.
     - **16-bit Height Export**: When authoring displacement or steep parallax relief maps, export 16-bit grayscale height (`u16` / 16-bit PNG) to eliminate 8-bit contour stair-stepping on smooth slopes and bevels.
     - `EnginePack::UnityMaskMap` → `mask_map.png` (`R=Metallic, G=AO, B=DetailMask(1.0), A=1.0-Roughness`).
     - `EnginePack::UnrealOrm` / `EnginePack::GodotOrm` → `orm.png` (`R=AO, G=Roughness, B=Metallic`).
     - `EnginePack::All` → writes both `mask_map.png` and `orm.png`.

---

## `MaterialGraph` JSON IR Schema

```json
{
  "name": "weathered_stone_wall",
  "seed": 42,
  "resolution": 512,
  "exposed_params": {
    "normal_strength": {
      "description": "Tangent-space normal map relief depth",
      "type": "float",
      "value": 3.2,
      "min": 0.5,
      "max": 6.0,
      "bindings": [
        { "node_id": "normal", "field": "strength", "scale": 1.0, "bias": 0.0 }
      ]
    }
  },
  "nodes": [
    {
      "id": "bricks",
      "op": {
        "op": "tile_generator",
        "count_x": 4,
        "count_y": 8,
        "offset_stagger": 0.5,
        "gap_x": 0.045,
        "gap_y": 0.065,
        "bevel": 0.14,
        "luma_random": 0.22,
        "shape": "brick",
        "seed": 101
      }
    },
    {
      "id": "ff",
      "op": { "op": "flood_fill", "threshold": 0.4, "seed": 202 },
      "inputs": { "input": "bricks.mask" }
    },
    {
      "id": "normal",
      "op": { "op": "height_to_normal", "strength": 3.2, "format": "opengl", "detail_weight": 0.65 },
      "inputs": { "input": "bricks.height" }
    }
  ],
  "outputs": {
    "base_color": "color_node",
    "height": "bricks.height",
    "normal": "normal",
    "roughness": "rough_node",
    "metallic": "metal_node",
    "ao": "ao_node",
    "emissive": null
  }
}
```

- **Input references**: `"node_id"` connects to a node's default port; `"node_id.port"` connects to a named port on a multi-port node.
- **Auto-promotion**: Connecting a `Gray` output to a `Color` input automatically replicates `[v, v, v, 1.0]`; connecting `Color` to `Gray` extracts Rec.709 luminance.
- **Exposed param types**: `"float"`, `"int"`, `"bool"`, `"color"` (`[r, g, b, a]`). `bindings[].field` supports dot-separated nested JSON paths (e.g. `"intensity"`, `"rgba"`, `"stops.0.1"`).

---

## Complete Node Catalog (37 Production Torus NodeOps: 36 Catalog Ops + `LiveImage`)

### Generators (9)
| `op` | Key Parameters | Inputs | Output Ports |
|---|---|---|---|
| `perlin_noise` | `scale_x`, `scale_y`, `octaves` (1..12), `persistence`, `lacunarity`, `seed`, `ridged` (bool) | — | `out` (Gray) |
| `voronoi_cells` | `scale_x`, `scale_y`, `jitter` (0..1), `seed` | — | `f1` *(default)*, `f2_minus_f1`, `edge_distance`, `cell_id` |
| `white_noise` | `seed` | — | `out` (Gray) |
| `shape` | `kind`: `disc\|square\|paraboloid\|bell\|capsule\|polygon\|star\|brick\|wave`, `scale`, `sides`, `rounding`, `bevel` | — | `out` (Gray) |
| `gradient` | `kind`: `linear\|radial\|axial`, `angle_deg`, `tiling` | — | `out` (Gray) |
| `constant_gray` | `value` (0..1) | — | `out` (Gray) |
| `constant_color` | `rgba`: `[r, g, b, a]` | — | `out` (Color) |
| `bitmap_input` | `path` (file path, resized to graph resolution) | — | `out` (Color) |
| `live_image` | `asset_id`, `label`, opt `fallback_path` (in-memory link from PhotoCraft PS workspace with portable PNG fallback) | — | `out` (Color) |

### Pattern, Scatter & v2 Masonry / Drift Primitives (7)
> v2 adds the lossless integer tile-topology bus `Value::Layout(Arc<TileLayoutBuf>)` plus 4 stylized sculpting & directional drift primitives (`TileContactLayout`, `PlanarChiselBevel`, `EdgeSeededFracture`, `WindDriftBlend`).

| `op` | Key Parameters | Inputs | Output Ports |
|---|---|---|---|
| `tile_generator` | `count_x`, `count_y`, `offset_stagger`, `gap_x`, `gap_y`, `bevel`, `size_random`, `pos_random`, `rot_random_deg`, `luma_random`, `shape`: `brick\|square\|disc\|paraboloid`, `seed` | — | `height` *(default)*, `cell_id`, `mask` |
| `tile_sampler` | `count_x`, `count_y`, `offset_stagger`, `scale`, `size_random`, `pos_random`, `rot_random_deg`, `luma_random`, `scale_map_strength`, `rot_map_strength`, `mask_threshold`, `blend_mode`: `max\|add\|alpha`, `seed` | `pattern`, opt `scale_map`, opt `rot_map`, opt `mask_map` | `out` (Gray) |
| `splatter_circular` | `count`, `radius`, `scale`, `rot_align`, `rot_random_deg`, `size_random`, `luma_random`, `rings`, `seed` | `pattern` | `out` (Gray) |
| `tile_contact_layout` | `count_x`, `count_y`, `offset_stagger`, `shared_edge_wobble`, `shared_edge_freq`, `contact_gap`, `retreat_depth`, `retreat_density`, `bevel_width`, `corner_round`, `tilt_strength`, `height_random`, `grout_height`, `offset_x`, `offset_y`, `seed` | — | `height` *(default)*, `mask`, `dist_to_edge`, `random_gray`, `random_slope`, `layout` (`TileLayoutBuf`) |
| `planar_chisel_bevel` | `chip_density`, `max_corner_chips`, `max_edge_chips`, `chip_width`, `chip_depth`, `asymmetry`, `ridge_softness`, `irregularity`, `compound_prob`, `seed` | `layout` (`TileLayoutBuf`), `height` (`Gray`) | `height` *(default)*, `facet_mask`, `ridge_mask` |
| `edge_seeded_fracture` | `crack_density`, `crack_width`, `crack_depth`, `crack_length`, `mouth_flare`, `shard_density`, `shard_size`, `shard_sink`, `shard_tilt`, `seed` | `layout` (`TileLayoutBuf`), `height` (`Gray`), opt `damage_weight` (`Gray`) | `height` *(default)*, `crack_mask`, `shard_mask`, `lip_mask` |
| `wind_drift_blend` | `wind_angle_deg`, `max_distance`, `sand_elevation`, `source_threshold`, `decay_per_uv`, `occlusion_block`, `lateral_spread`, `coverage_scale`, `edge_crispness`, `detail_strength` | `stone_height` (`Gray`), `sand_source` (`Gray`), opt `sand_detail` (`Gray`) | `height` *(default)*, `sand_thickness`, `sand_coverage` |

### Sculpt & Deform
| `op` | Key Parameters | Inputs | Output Ports |
|---|---|---|---|
| `directional_warp` | `intensity` (UV), `angle_deg` | `source`, `warp` | `out` (matches `source`) |
| `multi_directional_warp` | `intensity` (UV), `directions` (`2\|4\|8`), `mode`: `average\|min\|max`, `angle_offset_deg` | `source`, `warp` | `out` (matches `source`) |
| `slope_blur` | `intensity` (UV), `samples` (1..32), `mode`: `blur\|min\|max` | `source`, `slope` | `out` (matches `source`) |
| `blur` | `radius` (UV) | `input` | `out` (matches `input`) |
| `bevel` | `distance` (UV, negative = outward), `smoothing` (UV), `corner_mode`: `round\|angular`, `threshold` | `input` | `out` (Gray) |
| `edge_detect` | `width` (UV), `roundness`, `tolerance` | `input` | `out` (Gray) |
| `flood_fill` | `threshold`, `seed` | `input` | `random_gray` *(default)*, `gradient_x`, `gradient_y`, `random_slope`, `bbox_size`, `distance_to_edge` |
| `transform_2d` | `scale_x`, `scale_y`, `rotate_deg`, `offset_x`, `offset_y` | `input` | `out` (matches `input`) |

### Tone, Blend & Color
| `op` | Key Parameters | Inputs | Output Ports |
|---|---|---|---|
| `levels` | `in_low`, `in_high`, `gamma`, `out_low`, `out_high` | `input` | `out` (matches `input`) |
| `histogram_scan` | `position` (0..1), `contrast` (0..1), `invert_position` | `input` | `out` (Gray) |
| `histogram_range` | `range` (0..1), `position` (0..1) | `input` | `out` (Gray) |
| `invert` | — | `input` | `out` (matches `input`) |
| `blend` | `mode`: `copy\|add\|subtract\|multiply\|screen\|overlay\|max\|min\|soft_light\|divide`, `opacity` | `bg`, `fg`, opt `mask` | `out` (Color if either is Color, else Gray) |
| `height_blend` | `height_offset` (-1..1), `contrast` (0..1) | `height_a`, `height_b`, opt `color_a`, opt `color_b` | `height` *(default)*, `mask` (0=A, 1=B), `color` |
| `gradient_map` | `stops`: `[[t, [r, g, b, a]], ...]` | `input` | `out` (Color) |
| `hsl_adjust` | `hue_deg`, `saturation` (-1..1), `lightness` (-1..1) | `input` | `out` (Color) |
| `sharpen` | `intensity` | `input` | `out` (matches `input`) |

### PBR Derivation
| `op` | Key Parameters | Inputs | Output Ports |
|---|---|---|---|
| `height_to_normal` | `strength`, `format`: `opengl\|directx`, `detail_weight` (0..1) | `input` | `out` (Color) |
| `height_to_ao` | `radius` (UV), `strength`, `directions` (4..32), `steps` (2..24) | `input` | `out` (Gray) |
| `height_to_curvature` | `strength`, `radius` (UV) | `input` | `out` (Gray; `0.5` neutral, `>0.5` convex, `<0.5` concave) |
| `roughness_from_height` | `base_roughness`, `variation`, `invert`, `min_roughness`, `max_roughness` | `input` | `out` (Gray) |

---

## Pro Substance Authoring Tips for AI Agents

- **Avoid CG Plastic Look**: Never use uniform constant roughness. Drive roughness from micro-grain + mask crevices matte (`0.82–0.95`) and worn convex edges/tops slightly smoother (`0.20–0.55`).
- **Break Tile Repetition**: Always run `FloodFill` on `TileGenerator.mask` or `VoronoiCells.edge_distance` masks — feed `random_slope` into height (Overlay `0.2–0.3`) and `random_gray` into your `GradientMap` color driver!
- **Decouple Wood/Stone Grain Across Seams**: Pass your fiber/stone grain through `DirectionalWarp` with `warp = flood_fill.random_gray` so adjacent planks or slabs never share continuous grain lines while still wrapping 100% seamlessly on the Torus!
- **Fast Look-Dev with `EvalCache`**: Keep an `EvalCache` alive across parameter tweaks — changing `normal_strength`, `roughness`, or `GradientMap` stops reuses 100% of upstream `FloodFill`, `SlopeBlur`, `VoronoiCells`, and `PerlinNoise` nodes in milliseconds.
- **PhotoCraft Multi-Layer `.psd` Handoff (Artist Touch-Up)**: Assemble `base_color.png`, `ao.png`, `roughness.png`, `metallic.png`, `height.png`, `normal.png` (and optional `emissive.png`) into a single layered `.psd` for PhotoCraft using `photocraft-cli run --new '{"width":N,"height":N,"background":"transparent"}'` with repeated `--cmd file.placeEmbedded --params '{"path":"..."}' --cmd layer.renameLayer --params '{"name":"..."}'` and `--out material_channels.psd`.

---

## Live MCP Injection & Zero-Recompile Policy

**NEVER register new materials into Rust built-in presets or recompile `photocraft.exe` for new creative tasks.** Procedural material DAGs are pure data:
1. **Live MCP Control (`photocraft-cli mcp`)**: When PhotoCraft is running (`start_photocraft_mcp.ps1` / `--control`), call MCP tools directly to inject and iterate live:
   - `studio_cases_list` / `studio_case_open` (`id: "002_stylized_flagstone_path"`)
   - `material_load_graph` (accepts inline `graph` JSON or disk `path` with zero recompile)
   - `material_set_params` (tweaks exposed parameters live via incremental `EvalCache`)
   - `material_export_pbr` / `material_bridge_photo` / `ui_screenshot`
2. **Direct User Import (`导入即看`)**: Users can pick any archived material from the **`案例库`** toolbar dropdown (`刷新案例库` rescans `cases/` live), click **`打开图 JSON`**, or drag-and-drop any `*_graph.json` / `case_meta.json` straight into PhotoCraft.

## Mandatory Case Library Archival (`cases/`)

**Standing Workspace Policy**: Every completed AI PBR material task MUST be permanently archived in the Case Library at `e:\YYeGame\Github\PhotoCraft\cases\`:
1. Check `cases/index.json` for the next sequential ID (`NNN_<slug>`, e.g., `002_stylized_flagstone_path`).
2. Save all source & deliverable artifacts inside `cases/NNN_<slug>/`:
   - `reference/` (copy of any user reference image(s))
   - `*_graph.json` (editable `craft-matgraph` DAG with `exposed_params`)
   - Final high-res PBR maps (`base_color.png`, `height.png`, `normal.png`, `roughness.png`, `metallic.png`, `ao.png`), engine packs (`mask_map.png`, `orm.png`), 3D GGX `pbr_preview_sheet.png`, `seamless_check_sheet.png`, and layered `*_channels.psd`
   - `case_meta.json` (id, title, category `"pbr_material"`, created_at, resolution, seamless scores, deliverables)
3. Append the new case entry to `cases/index.json` and add a clickable row to `cases/README.md`.
