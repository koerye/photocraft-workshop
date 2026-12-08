# CLI commands & reference-to-CraftSVG vectorization loop

> Part of the `game-ui-design` skill. `SKILL.md` is the single source of truth for the workflow, the delivery gate and the resolved policies; this file keeps the detailed reference material. `<ROOT>` is the current workspace root (see `SKILL.md` §0).

## Standard CLI Commands

### 1. Semantic Brief -> 3 Candidates & 5-Screen Acceptance Benchmark
```powershell
& "<ROOT>\craft-studio\target\release\craft-studio.exe" ui brief `
  --brief guild --style xianxia_chibi --out-dir out_guild
& "<ROOT>\craft-studio\target\release\craft-studio.exe" ui benchmark5 `
  --style xianxia_chibi --out-dir out_benchmark_5
```
(`--brief` accepts a custom `brief.json` or canonical archetype slug `guild | inventory | character | quest_log | settings`; `benchmark5` outputs all 5 screens, 7-layer PNGs, PSD recipes, 9-slice/bounds JSON, lint reports, and the unified showcase board.)

### 2. Direct UISpec Compile, Aesthetic Lint, Stress Sheet & Standalone 9-Slice
```powershell
& "<ROOT>\craft-studio\target\release\craft-studio.exe" ui lint --style xianxia_chibi --spec dialog.json
& "<ROOT>\craft-studio\target\release\craft-studio.exe" ui compile --style style_dna.json --spec dialog.json --out-dir out_ui --stem screen
& "<ROOT>\craft-studio\target\release\craft-studio.exe" ui stress --style xianxia_chibi --out stress_sheet.png
& "<ROOT>\craft-studio\target\release\craft-studio.exe" ui nine-slice --style xianxia_chibi --width 180 --height 140 --out-dir out_panel --stem frame_panel
```

### 3. Modular CraftSVG Validation, Render, Layer Split & Local `Unlimited-SVG` Vectorization Loop (`resvg 0.48.1`, 192 MiB LRU Cache)
```powershell
& "<ROOT>\craft-studio\target\release\craft-studio.exe" svg validate --in master.svg [--profile template|asset]
& "<ROOT>\craft-studio\target\release\craft-studio.exe" svg render --in master.svg --out preview.png
& "<ROOT>\craft-studio\target\release\craft-studio.exe" svg split --in master.svg --out-dir out_split
& "<ROOT>\craft-studio\target\release\craft-studio.exe" svg trace --in atomic_icon.png --out icon.svg --mode icon --qa-out qa_icon.png
& "<ROOT>\craft-studio\target\release\craft-studio.exe" svg purify --in raw.svg --out clean.svg --mode widget-skin --strip-text
& "<ROOT>\craft-studio\target\release\craft-studio.exe" svg recolor --in icon.svg --out icon_jade.svg --hue-shift 150
& "<ROOT>\craft-studio\target\release\craft-studio.exe" svg compare --source atomic_icon.png --svg icon.svg --mode icon --qa-out qa_icon.png
```
(Author 5–6 semantic 4–10 KB partial SVGs rather than one monolithic file; `svg split` emits full-canvas RGBA layers, cropped standalone SVGs, `ui_bounds.json`, and `photocraft_recipe.json`.)

#### Mandatory 4-Stage Reference-to-CraftSVG Vectorization & Anti-Drift Loop (When Local `Unlimited-SVG` Server Is Available)
Never throw a raw full-screen UI screenshot or blurry tiny compound card straight into `Unlimited-SVG`! Always execute this 4-stage closed loop (start local resident server once via `E:\YYeGame\Github\Unlimited-SVG\start_unlimited_svg_server.ps1` on `http://127.0.0.1:10086`):
1. **Stage A — 视觉辨识与语义拆分 (`Inspect & Decompose`)**:
   - Open the reference via `read_file` and classify every visual element into ONE of 4 tracks:
     - **Layout / Typography** → `UISpec` + Craft 4 Primitives + native `FontEngine` + `color_intel` (**NEVER trace Chinese text or HUD digits!**).
     - **Blank Widget Skins** (buttons, tabs, plaques, toggles, slider knobs, card frames) → `svg trace --mode widget-skin --strip-text` (strips `<g id="background">` AND `<g id="label|text|visible-numbers">` automatically).
     - **Atomic Stylized Icons & Ornaments** (Q-version/cartoon/outlined items, badges, hanging props, corner blossoms) → `svg trace --mode icon|ornament` (replaces 70–400 KB PNGs with 8–15 KB razor-sharp `1×/2×/4×` semantic-layered CraftSVG with zero white halo!).
     - **Painterly Backdrops / Full Character Art** → keep as 2× W3C-decontaminated PNG (do NOT force-vectorize).
2. **Stage B — 高清去字原子重生 (`Clean Atomic Regen`, Mandatory When Source Crop Is Blurry / `< 160px` / Occluded / Compound)**:
   - If the reference slice is blurry, `< 160px`, overlaid with numbers/text/arrows, or part of a cluttered card, **DO NOT trace the dirty crop directly**.
   - First use `image-generator` (strictly style-locked to the reference crop!) to regenerate ONE clean, text-free, single-subject sprite (`>= 512px`) centered on solid `#FFFFFF` white with ~12% margin, and verify visual fidelity against the reference via `read_file` BEFORE tracing!
3. **Stage C — 本地矢量化 + Rust 净化 + 可选 OKLCH 换肤 (`Trace + Purify + Recolor`)**:
   - Run `craft-studio svg trace --in <clean_atomic.png> --out <out.svg> --mode <icon|ornament|widget-skin> --qa-out <qa.png>`.
   - Automatically pads transparent sprites on pure `#FFFFFF` white, strips `<g id="background">` & fake traced labels, tight-crops `viewBox` via exact `resvg` rendered alpha bbox, validates against CraftSVG Safe Subset, and optionally shifts palette hues perceptually via `recolor_svg_oklch` (preserving dark ink outlines & white highlights).
4. **Stage D — 定量像素比对 + 1:1 视觉盲测门禁 (`Compare Gate + Auto-Retry / Fallback`)**:
   - Inspect BOTH the JSON `fidelity` report (`silhouette_iou`, `mean_oklab_delta_e`, `bg_leak_ratio`, `verdict`) AND the 4-panel `qa.png` (`Source | SVG Dark Checker | SVG Parchment | OKLab ΔE Heatmap`) via `read_file`:
     - **`pass`** (`IoU >= 0.80`, `ΔE <= 13.5`, `bg_leak <= 5%`, visual check clean) → adopt into `svg_kit/`!
     - **`retry_clean_regen`** (or visual inspection catches drift) → execute **1 targeted retry** (regenerate a cleaner/larger text-free single-subject PNG via Stage B or adjust `--temperature 0.3`), re-trace, and re-verify.
     - **`fallback_png`** (still drifts or overly painterly) → deterministically fall back to 2× W3C-decontaminated transparent PNG so visual craft NEVER degrades!

### 4. Adaptive Reference-Driven Design Engine (`design_engine` — Archived / Maintenance-Mode v3 Prototype)
> Note: `design_engine/` is archived in maintenance mode (see `design_engine/README.md`). Production v4/v5 pipelines invoke `craft-studio.exe` + `photocraft-cli.exe` directly.
```powershell
python -m design_engine run `
  --brief <request.json> `
  --out-dir <out_dir> `
  --craft-studio "<ROOT>\craft-studio\target\release\craft-studio.exe"
```
Runs the 7-stage pipeline: signal normalizer (`brief.normalized.json`) -> OpenCV/LAB Reference Interpreter (`reference_evidence.json` + `StyleDNA` with `StrokeGrammar` & `VisualBudget`) -> visual-independent `UI-IR` -> 6 Universal Macro Space Families (`ModalDialog`, `SplitInspector`, `EdgeAnchoredHUD`, `DockWorkspace`, `ScrollForm`, `CardDeck`) -> Rust render + anti-office-form CV audit -> anonymized blind A/B boards (`qa/blind_compare_{AB,BA}.png`) + single-shot `repair_once` -> `cases/design_memory.json` tracking.

