---
name: game-ui-design
description: >-
  Design, compose, aesthetically lint, visually verify, and export commercial-grade Game UI
  screens (HUD, Guild, Inventory, Character, QuestLog, Settings), 9-slice panels, 4-state buttons,
  HUD meters, rarity slots, HeroStages, parametric CraftSVG skin kits, W3C-decontaminated painterly
  asset sheets, and 4 Universal Craft Primitives using `craft-studio` (`craft-ui-composer` v5) and
  PhotoCraft 7-layer PSD recipes. Use whenever the user wants game UI screens, multi-candidate
  layouts, Unity/Godot/Unreal 9-slice + ui_bounds.json assets, or reference-calibrated StyleDNA UI kits.
---

# Game UI Design Director & Hybrid Production Architecture (v5)

Use this workflow whenever a user requests commercial Game UI screens, HUDs, UI kits, or layout exploration. The pipeline strictly separates **Stage 1: Semantic UI Design Decision (`UIBrief` -> 3 Layout Candidates + Aesthetic Linter)** from **Stage 2: Hybrid Parametric CraftSVG + Painterly AssetKit Rendering (`7-Layer PSD + 9-Slice + ui_bounds.json`)** on PhotoCraft's native single-truth Rust/`resvg 0.48.1` renderer.

## Tool Locations

- **Standalone high-speed CLI**: `e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe`
- **Rust core crate**: `e:\YYeGame\Github\PhotoCraft\craft-studio\crates\craft-ui-composer`
- **PhotoCraft CLI / Desktop (UI Studio + PS AssetKit Live Bridge + Layered PSD)**:
  - `e:\YYeGame\Github\PhotoCraft\photocraft\target\release\photocraft-cli.exe`
  - `e:\YYeGame\Github\PhotoCraft\photocraft\target\release\photocraft.exe`

## Finalized Hybrid Game UI Production Architecture (v5)

Proven with zero genre-specific engine branches across 3 contrasting commercial styles:

| Reference Case | Outline & Shading Grammar | Surface Material | Proven Asset & Lint Metrics |
| :--- | :--- | :--- | :--- |
| **`003` Comic Xianxia** | Bold `#111111` comic ink + hard extrusion (`+4.0–4.4px`) | Dark obsidian `#0A0B0F` + vermilion lacquer scroll | Stem ratio `0.655`, 12/12 die-cut torture `0` fallbacks, `79.3 ms` 1× bake |
| **`004` Cozy Woodgrain Island** | Soft warm cocoa hairline + caramel 2.5D lip (`+3.8px`) | Sunlit woodgrain planks + cream biscuit cards | 44 SVG kit files, 28 stamps, stem ratio `0.526`, 5/5 screens `100/100` Lint |
| **`005` Tiki-Sandstone Island** | Zero-outline bevelled tonal step shading | Carved sandstone + tattered papyrus parchment | 6/6 screens `100/100` Lint, 46 SVG skins, 20 painterly assets, 6×7-layer PSDs, WCAG `>= 7.65:1` |

### 1. Reference StyleDNA Grammar Lock
Before writing a single SVG skin or painterly prompt, decompose the reference image(s) into `*_style.json` along five mandatory axes:
- **Outline grammar**: bold comic ink (`#111111`) vs. warm hairline vs. zero-outline bevelled tonal step shading.
- **3D extrusion thickness & light direction**: unified scene key-light angle, directional thick-lip depth (`thick_offset`), and bevel step profile.
- **Surface material**: sunlit woodgrain planks, tattered papyrus/parchment, carved sandstone blocks, or Xuan/comic ink-paper (`SurfaceKind`).
- **Jewel accent triad**: primary CTA gem, secondary/utility accent, and alert highlight — all WCAG `>= 4.5:1` verified on actual panel fills.
- **Typography extrusion**: title drop-offset/emboss treatment, warm/charcoal body ink (never muddy black boxes on light surfaces), and disciplined font-scale spread.

### 2. Parametric CraftSVG Safe Subset Skin Kit (`svg_kit/skins/*.svg`)
- **Size & safety cap**: strictly **`< 16 KiB`** per template (`MAX_SVG_TEMPLATE_BYTES = 16_384`) within the **CraftSVG Safe Subset** (no `<foreignObject>`, `<script>`, CSS `calc()`, or external URLs; use `objectBoundingBox` gradients).
- **Parametric placeholders**: use `{{w}}`, `{{h}}`, `{{w-N}}`, `{{h-N}}`, `{{w*0.xx}}`, `{{h*0.xx}}`, `{{r}}`, and palette tokens (`{{bg}}`, `{{ink}}`, etc.) evaluated natively by `eval_svg_template`.
- **0-Warning Validation Gate**: every template MUST pass `craft-studio svg validate` with `0` errors and `0` warnings before wiring into `NodeSkin.svg_template_path`.
- **Dedicated widget-class templates**: author distinct templates for progress bars, sliders, mosaic/stone toggles, carved stone/wood buttons, and tattered scroll/modal frames:
  - Never stretch heavy modal frames onto thin progress bars or sliders (prevents collapsed or negative inner heights on small `{{h}}`).
  - Never rely on unbounded `{{r}}` pill-corner radii on tall modals (use fixed/clamped corner radii or proportional offsets so modals never warp into pills).

### 3. Cohesive Master-Anchored Painterly Asset Sheets + W3C Edge Decontamination
- **Single-reference sprite sheets**: generate grouped painterly assets (avatars, badges, item icons, carved ornaments) on pure **`#FFFFFF` white** under a strict single-reference style lock so brush grain, lighting direction, and color temperature stay cohesive across every screen.
- **3-step transparent RGBA extraction**:
  1. **Exterior flood-fill** from sheet borders (preserves interior white eyes, teeth, and specular highlights).
  2. **W3C white-matte un-premultiplication** on semi-transparent anti-aliased fringe pixels (`rgb_true = (rgb_obs - (1 - a) * 255) / a`).
  3. **EDT nearest-core color pull** to purge residual white haloing along feathered edges.
- **Mandatory 3-Backdrop QA Contact Sheet (`qa_*_3backdrops.png`)**: before assembling any screen, render and inspect every extracted sprite via `read_file` simultaneously over **`#FFFFFF` pure white**, **`#12141E` obsidian dark**, and the **actual UI surface** (parchment / woodgrain / sandstone).

### 4. Four Universal Craft Primitives (Native `craft-ui-composer` Kernel v5)
- **`SandwichDockSkin`** (`Back / Content / Front` tree-ordered layering on `Row`/`Panel` `NodeSkin`):
  - **3-Slice Natural Stem-Ratio Law**: set `back_stretch_rail` height directly from the asset's natural stem-to-endcap ratio (e.g., `131/249 = 0.526` wave rail; `205/313 = 0.655` vermilion scroll) so stretchable rails meet curled/rolled end-caps with zero step seam across `6/8/10+` slots.
  - **Dynamic First/Last Slot Anchors**: `back_first_slot`, `back_last_slot`, `front_first_slot`, `front_last_slot` track slot reordering automatically without obscuring keycaps or cost badges.
  - **`AssetAnchor::CenterFill` Exact `scale = 1.1628` Rule**: `CenterFill` applies an intrinsic `0.86` inset factor (`host_rect * 0.86 * scale`); set **`scale: 1.1628`** (`1 / 0.86`) whenever a stamp must fill its host rect edge-to-edge at 100%.
- **`SurfaceEdgeSpec`**: unified directional 2.5D thick lip (`thick_offset`, `thick_fill`, `thick_stroke`) + crisp inner rim highlight (`inner_rim_color`, `inner_rim_width`) + grounded contact AO (`contact_ao_color`, `contact_ao_offset`, `contact_ao_blur`).
- **`WidgetInteractionState`**: `Default | Hover | Pressed | Cooldown | Disabled | Focus` derived from one shared contour and hitbox — zero layout shift or baseline jitter across states.
- **`ContourPolicy`**: `FixedRounded` (default) | `FixedCircle` | `CustomPath { svg_d }` | `ConstrainedDieCut(DieCutConstraints)` (explicit opt-in). `ConstrainedDieCut` runs a pure-Rust 2D Felzenszwalb-Huttenlocher exact EDT (cached via `fnv1a_64` LRU) with hard invariant gates (`min_waist_gate = 0.72`, `max_perimeter_ratio = 1.26`), **`upper_min_width_ratio` (`0.74`)** guard against pear-shaped shoulder collapse on narrow icons over wide labels, optional `silhouette_override_path`, and deterministic fallback to `FixedRounded`.

### 5. Single-Truth Rust Compile -> Visual Inspection Loop -> Real 7-Layer PSD -> Live MCP Push
1. **Compile**: run `craft-studio ui compile` (`resvg 0.48.1`, zero Chrome variance) -> verify **`100/100` Aesthetic Lint**, `sibling_overlaps == 0`, `wcag_all_passed == true`, and `max_corner_channel_diff == 0`.
2. **Inspect & Polish**: open full-resolution `*_composite.png`, `*_stress_sheet.png`, and showcase boards via `read_file`; execute **1 focused polish round** on visual rhythm, padding, and contrast, then re-compile to confirm clean metrics.
3. **Assemble 7-Layer `.psd`**: run `photocraft-cli run` against `*_photocraft_recipe.json` to emit editable 7-layer `.psd` files (`01_drop_shadow` .. `07_typography`) plus `*_ui_bounds.json` and `*_nine_slice.json`.
4. **Live MCP Push & Archive**: preview live in PhotoCraft via `studio_case_open` + `ui_screenshot` (zero recompile) and permanently archive in `cases/`.

## Two-Stage Design Director, StyleDNA Hierarchy & Built-in Presets

Never hand-compute pixel coordinates or pack every widget into equal-weight boxes:

### Stage 1 — Pure Semantic `UIBrief` -> 3 Distinct Layout Candidates + Aesthetic Linter
1. Author coordinate-free `UIBrief` JSON (`archetype`: `guild | inventory | character | quest_log | settings`; `title`, `subtitle`, `tabs`, `active_tab`, `tab_dots`, `hero`, `items`, `stats`, `quests`, `settings`, `actions` with strictly `<= 1` primary CTA).
2. Run `craft-studio ui brief` to compile **3 structurally distinct candidates** (`主视觉聚焦构图`, `双栏交互构图`, `顶栏仪表盘构图`), score every candidate (`AestheticLintReport`), and emit a 3-up `*_candidates_compare.png` for single-round `read_file` selection.

### Stage 2 — `StyleDNA` Visual Weight Attenuation, `AssetKit` & `UISpec` Vocabulary
- **Automatic Weight Attenuation (`StyleDNA.hierarchy`)**: root `HeroFrame` (`PanelStyle::Elevated`) owns expressive borders, `HeroCrownStyle` (`xianxia_eave | scroll_ribbon | ink_brush_frame | cartoon_plaque`), and optional straddling `×` close badge. Nested `SectionCard` / `HeroBanner` / `Recessed` panels attenuate borders (`subpanel_border_scale`, `subpanel_ink_scale: 0.0`, `subpanel_shadow_enabled: false`, `subpanel_dashed_stitch`) and use warm troughs (`warm_trough_color`).
- **Hybrid `AssetKit` (`StyleDNA.asset_kit`)**: binds PNG/SVG stamps (or live PhotoCraft PS documents via **从 PS 导入饰件**) to `hero_crown`, `corner_tl/tr/bl/br`, `close_badge`, `footer_crest`, and `icon_stamps[key]` (`IconSlot.stamp_key` / `HeroStage.stamp_key`) with `0px` 9-slice corner distortion.
- **Widget Vocabulary**:
  - Containers & Panels: `column`, `row`, `stack`, `grid`, `panel` (`elevated | section_card | hero_banner | recessed`, `nine_slice`, `close_button`, `skin`).
  - Interactive & Focal: `hero_stage`, `list_item` (`stamp_key`, `pill_style`), `toggle_switch`, `slider`, `button` (4 states × 4 variants), `progress_bar`, `icon_slot` (`rpg_rarity | clean_cozy | borderless | arch_tab`, `alert_dot`), `tab_bar` (`notification_dots`), `badge`, `divider`, `label`, `BubbleTail::BottomCenter`.

### Built-in Commercial Presets (7 Styles)
- `xianxia_chibi` — Warm honey rice-paper Xianxia Q-version: curved `飞檐木框` roof eave crown, straddling coral `×` badge, warm chestnut ink, jade plaques, imperial gold CTA.
- `wuxia_ink` — Chinese ink-wash martial arts: Xuan rice paper, `井`字 brush-stroke corners, vermilion wax-seal CTA, zero plastic gloss.
- `vintage_emerald_rpg` — Matte espresso-obsidian interior, oxidized verdigris-emerald & antique-brass filigree, swallowtail scroll ribbon, burnished gold CTA.
- `chibi_cartoon_pop` — Royal-indigo outlined Q-version cartoon UI, lavender-white interior, dashed stitched subcards, 3D extruded header plaque, sunny amber CTA.
- `dark_fantasy_gold` — Gothic-arch dark carved slate + antique brushed gold chisel frame + filigree diamond ornaments.
- `scifi_mecha_neon` — Chamfered carbon-weave armored hull + stepped titanium bevel + cyan/amber tech notches + plasma glow.
- `stylized_glass_rpg` — Translucent frosted sapphire glass + pearlescent rounded rims + diagonal sheen + glow bars.

## Standard CLI Commands

### 1. Semantic Brief -> 3 Candidates & 5-Screen Acceptance Benchmark
```powershell
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" ui brief `
  --brief guild --style xianxia_chibi --out-dir out_guild
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" ui benchmark5 `
  --style xianxia_chibi --out-dir out_benchmark_5
```
(`--brief` accepts a custom `brief.json` or canonical archetype slug `guild | inventory | character | quest_log | settings`; `benchmark5` outputs all 5 screens, 7-layer PNGs, PSD recipes, 9-slice/bounds JSON, lint reports, and the unified showcase board.)

### 2. Direct UISpec Compile, Aesthetic Lint, Stress Sheet & Standalone 9-Slice
```powershell
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" ui lint --style xianxia_chibi --spec dialog.json
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" ui compile --style style_dna.json --spec dialog.json --out-dir out_ui --stem screen
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" ui stress --style xianxia_chibi --out stress_sheet.png
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" ui nine-slice --style xianxia_chibi --width 180 --height 140 --out-dir out_panel --stem frame_panel
```

### 3. Modular CraftSVG Validation, Render, Layer Split & Local `Unlimited-SVG` Vectorization Loop (`resvg 0.48.1`, 192 MiB LRU Cache)
```powershell
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" svg validate --in master.svg [--profile template|asset]
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" svg render --in master.svg --out preview.png
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" svg split --in master.svg --out-dir out_split
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" svg trace --in atomic_icon.png --out icon.svg --mode icon --qa-out qa_icon.png
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" svg purify --in raw.svg --out clean.svg --mode widget-skin --strip-text
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" svg recolor --in icon.svg --out icon_jade.svg --hue-shift 150
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" svg compare --source atomic_icon.png --svg icon.svg --mode icon --qa-out qa_icon.png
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
  --craft-studio "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe"
```
Runs the 7-stage pipeline: signal normalizer (`brief.normalized.json`) -> OpenCV/LAB Reference Interpreter (`reference_evidence.json` + `StyleDNA` with `StrokeGrammar` & `VisualBudget`) -> visual-independent `UI-IR` -> 6 Universal Macro Space Families (`ModalDialog`, `SplitInspector`, `EdgeAnchoredHUD`, `DockWorkspace`, `ScrollForm`, `CardDeck`) -> Rust render + anti-office-form CV audit -> anonymized blind A/B boards (`qa/blind_compare_{AB,BA}.png`) + single-shot `repair_once` -> `cases/design_memory.json` tracking.

## Mandatory Visual Inspection & Anti-Regression Commercial Craft Gates (ZERO SHORTCUTS)

> **CRITICAL ANTI-REGRESSION LAW**: Any future AI conversation MUST reject "white web form + 4 corner stickers" shortcuts. Passing `craft-studio ui compile` with exit code 0 is NEVER equivalent to commercial UI quality!

### The 6 Unbreakable Anti-Degradation Rules (Instant Reject If Violated)
1. **ZERO "White Form + Stickers" Shelling & Architectural Craft Discipline (v5.1)**: NEVER reuse a generic white/cream modal box + default CSS/flat pills and merely slap 4 flowers/shells onto the corners, AND NEVER wrap every cozy colored card/button/badge in one uniform harsh dark-brown/black outline (`#4A2C1B`) that flattens hierarchy into a "vector wireframe diagram". Every screen MUST satisfy 4 structural laws:
   - **Chromatic Self-Tinted Outlines** (cozy/storybook/casual genres): tint each colored card/button/close-badge outline to its own deeper saturated chromatic shade (leaf card → deep forest green, gold card → deep caramel amber, pink SSR card → deep berry crimson, coral close badge → deep coral); reserve heavy dark ink strictly for structural outer anchors or hand-inked dark-parchment styles (*Mini Warriors* / comic).
   - **4-Sided Thick Bezel Framing & Organic Silhouette Breakouts**: wrap game cards in 4-sided thick tactile bezels (not a top color bar + bare 3-sided thin line) with soft curved header seams, subtle tapered/deckled silhouettes, protruding side ribbon ears, arched scalloped title plaques, and embedded corner controls.
   - **Function-First Visual Semantics Matrix (功能优先语义边界 — NEVER Over-Decorate Functional States!)**: Visual energy MUST follow functional intent, NOT blind "make it flashier" styling:
     - **Reward Claim / Grand Prize / Active Rank Milestone (`可领取 / 终极大奖 / 当前段位`)**: Here — and ONLY here — deploy warm sunburst rays, outer glow, or celebratory badges to pull urgent player attention.
     - **Inventory / Grid Selection (`选中态`)**: Use a **clean, crisp high-contrast border rim (`#F0BD42` / `#FFE996`) over a calm dark/neutral well** — ZERO sunburst rays or loud outer halos that cause switching fatigue, blur item details, or collide semantically with item rarity / claimable-reward cues.
     - **Detail / Inspector Preview Showcase (`详情预览框`)**: Use a **calm matte display recess with subtle brass/wood trim** (distinct from grid selection cursors!) so the item silhouette and adjacent description text read effortlessly.
     - **Settings / Form Sections (`设置/表单卡片`)**: Keep multi-row reading interiors calm and uniform (NEVER put sunburst rays behind settings copy).
   - **High-Saturation Juicy Item Slots (`82–88%` Icon Fill Ratio) & Spotlight Backdrop Scrim**: keep reward tiles vibrant and distinct from the card background (e.g., saturated candy-lemon gingham or deeply recessed walnut wells), pack icons plumply to `82–88%` of slot dimensions, and tune modal scrim depth so the focal modal pops cleanly as a lit stage.
2. **ZERO Engineering / Debug Text Leaks Inside Game UI**: NEVER put LLM provider names, latencies, model IDs, or developer jargon (`DeepSeek 已连接 (701ms)`, `API`, `deepseek-chat`, `FPS`, `Token`, `JSON`, `v7.0`) into player-facing game UI headers, footers, or chat bars. All text must be 100% diegetic in-world copy; developer/AI settings belong tucked behind a subtle themed gear icon or inside a dedicated System Settings tab.
3. **Role-Driven Adaptive Modal Backdrop Scrim & Zero HUD Collisions**: NEVER blindly slap a dark grey-black `rgba(15,24,34,0.60)` scrim onto sunlit high-key cozy/storybook modals! Match the modal scrim to the screen's `LuminanceKey`:
   - `HighKeySunlit` (cozy/coastal/storybook): soft atmospheric bokeh (`~2.2px` blur) + subtle sunlit cream veil (`rgba(255,248,232,0.14–0.18)`) + localized contact drop shadow right behind the modal frame.
   - `SplitChiaroscuro` (dark world + bright reading stage, e.g. Jungle Card / Sci-Fi Mecha): warm deep-umber/navy framing vignette (`rgba(28,22,18,0.38)`).
   - `LowKeyLuminous` (atmospheric dark RPG/sci-fi): deep chromatic midnight veil (`rgba(12,16,28,0.52)`).
   Corner ornaments MUST anchor structurally to the modal frame with **ZERO collision or overlap** against underlying HUD hotbars or top-bar icons.
4. **ZERO Empty 60% White Wastelands**: Conversational, companion-chat, narrative, and detail screens MUST compose intentional game-grade visual hierarchy (e.g., 2-column split with character bust portrait + affinity hearts + diegetic topic bookmarks on the left, warm parchment dialogue bubbles + tactile quill input bar + chunky 2.5D action buttons on the right — NEVER a giant empty white rectangle with one tiny 12px line of text!).
5. **Hard Quantitative Delivery Gate (No Exceptions)**:
   - `overall_score >= 95` (**`100/100`** required for flagship screens — NEVER deliver `72/100`!),
   - `wcag_all_passed == true` (text contrast `>= 4.5:1`; NEVER deliver white text glowing/blurred over bright neon pink/cyan pills!),
   - `sibling_overlaps == 0`, `primary_cta_count <= 1`, `max_corner_channel_diff == 0` under 9-slice stretch,
   - Every painterly sprite MUST pass the **3-Backdrop W3C Decontamination QA (`#FFFFFF` / `#12141E` / actual UI fill)** with zero white halo or dark outline chew.
6. **Mandatory ≥2-Round Side-by-Side Reference Visual Critique Loop**: Always open rendered `*_composite.png`, `qa_*_3backdrops.png`, and a **1:1 side-by-side Reference vs Generated comparison board** via `read_file`. Critique outline weight, title-plaque mass, typography scale hierarchy, empty space, ornament grounding, and contrast ruthlessly, execute at least 1 dedicated polish round, and re-verify before delivery!

### Structured Engine & PhotoCraft PSD Handoff
- **7 Separated RGBA Layers** (`layers/01_drop_shadow.png` .. `07_typography.png`) + **`*_photocraft_recipe.json`** -> assemble into a real multi-layer `.psd` via `photocraft-cli run` (`file.placeEmbedded` + `layer.renameLayer`).
- **`*_ui_bounds.json`** (`id`, `kind`, pixel `rect`, `interactive`, 9-slice border) + **`*_nine_slice.json`** (`unity_border`, `godot_patch_margin`, `unreal_slate_margin`).
- **Godot / Unity Drop-In Pack (`godot_pack/` or `engine_pack/`)**: export clean cropped 9-slice panel textures + individual transparent widget skins & sprites alongside `ui_bounds.json` & `nine_slice.json` so game engines can drop them straight into `StyleBoxTexture` / `NinePatchRect` without re-slicing!

## Perceptual Game UI Color Intelligence (`color_policy_version: 2`, Anti-Darkening Law)

> **NEVER darken game UI fills (`darken(0.24..0.58)`) just to pass flat web WCAG 4.5:1 on white text, and NEVER darken 2.5D thick edges via naive sRGB channel scaling (`* (1 - k)`), which destroys ~30% OKLCH chroma and turns gold/cedar muddy olive!**

1. **Always Opt Into `color_policy_version: 2` for New Themes**:
   - Set `"color_policy_version": 2`, `"luminance_key": "high_key_sunlit" | "split_chiaroscuro" | "low_key_luminous"`, and `"shadow_material": "wood_cedar" | "candy_enamel" | "parchment_paper" | "cyber_metal" | "gem_gloss"` inside `StyleDNA.hierarchy`. (Legacy `0` / missing field remains 100% backward-compatible for archived cases `001..008`.)
   - Unified `ResolvedControlStyle` drives `layout`, `baker`, and `linter` identically + activates 3 perceptual color guardrails (`reading_hierarchy`, `visible_chroma_budget`, `interactive_focus`).
2. **Use Deterministic Rust `craft-studio color` CLI Tools (Zero Guessing)**:
   - **Reference Extraction (Hybrid Agent Regions + Rust OKLab)**:
     `craft-studio color extract --image <ref.png> [--regions <regions.json>]` — ALWAYS annotate semantic regions (`backdrop`, `anchor`, `stage`, `accent_primary`, `accent_secondary`, `rarity`) as an Agent instead of relying on global dominant-color histograms or pure-Rust fallback (which swaps Stage vs Anchor on 3/4 commercial genres!).
   - **Intent-Driven OKLCH Palette Synthesis (with Multi-Modal Variants)**:
     `craft-studio color synthesize --intent <intent.json>` — generates ranked 6-role OKLCH palettes, equidistant rarity ramps, and WCAG-safe velvet/cream multi-modal variants (`variant_surface_hues`).
   - **Continuous OKLCH Hue-Shifted Thick Edges & States (`V3a`)**:
     `craft-studio color shade --hex <HEX> --delta-l <f32> --material <profile> --temp <f32>` — derives warm amber/crimson shadows on gold/cedar, cool sapphire shadows on teal/cyan, plus Hover/Pressed states with full `ShadingTrace` gamut-clipping telemetry.
   - **Real-Pixel Glyph & Stroke Legibility Audit (`1×` Device Scale Mandatory!)**:
     `craft-studio color inspect-glyph --bg <bg.png> --face <face.png> --final <final.png> --fg <HEX> --font-px <px> --outer-stroke-px <px> --shadow-dy <px>` — reports per-pixel solid WCAG/APCA quantiles, contiguous low-contrast runs, 8-connected uncovered stroke perimeter gaps, and fixed-bbox inner-counter open ratio (`diag_darkest_peak` is diagnostic ONLY, NEVER a pass gate!).
3. **Hybrid `V1+V2` Typography Policy (Empirically Verified Across `1×`/`2×` & 3 CJK Fonts)**:
   - **Compact `12–15px` status pills, counts, & progress bars**: ALWAYS preserve bright reference fills + **clean dark chromatic ink (ZERO stroke)**, pairing light progress fills with a bright sand/cream trough so `0.12 / 0.50 / 0.92` fill states clear `WCAG >= 5.0:1` with `0px` low-contrast runs!
   - **Dense `16–17px` CJK labels at `1×`**: Do NOT blindly enable white stroke at `16px` — holdout testing across `Microsoft YaHei Bold`, `YouYuan`, and `STHupo` proved dense CJK (`锻造魔导装备`) chokes inner counters at `16–17px` (`Open 0.9%–8.8%`) and stays vastly sharper in clean dark ink!
   - **Display/Hero `19–30px` Active Tabs, Jewel CTAs, & Wood Title Plaques**: Calibrated white text with chromatic dark outline + 2.5D shadow is allowed when verified by `inspect-glyph`, retaining deterministic clean dark-ink fallback. **Empirically calibrated `1×` outer-stroke rule (for `paint-order="stroke fill"`)**: medium-bold sans (`Microsoft YaHei Bold`) requires **`outer_stroke_px = 1.15–1.35 px`** (`SVG stroke-width = 2.30–2.70 px`, NEVER `< 1.0 px` where `1×` coverage collapses to `~73%` and `p10 ≈ 2.9`); thin fonts (`YouYuan`) and ultra-heavy display fonts (`STHupo`) at `19–20px (1×)` MUST default to V1 clean dark ink (wait until `>= 24–30px` for stroked display titles). Bright Gold CTAs always keep crisp dark espresso ink.

## Live MCP Injection & Zero-Recompile Policy

**NEVER register new UI themes/screens into Rust presets or recompile `photocraft.exe` for new creative tasks.** Game UI styles, skins, and screens are pure data:
1. **Live MCP Control (`photocraft-cli mcp`)**: when PhotoCraft is running (`start_photocraft_mcp.ps1` / `--control`), call MCP tools directly to inject and preview live:
   - `studio_cases_list` / `studio_case_open` (`id: "005_tiki_sandstone_island_ui"`, `screen: "01_island_main_hud"`)
   - `ui_studio_load` (accepts inline JSON or paths for `style`, `spec`, `brief`, `project`, `variant`)
   - `ui_studio_export` / `ui_studio_send_to_photo` / `ui_studio_import_ps_stamp` / `ui_screenshot`
2. **Direct User Import (`导入即看`)**: pick any archived case from the **`案例库`** toolbar dropdown (`刷新案例库` rescans `cases/` live), click **`打开 JSON`**, or drag-and-drop `*_style.json` / `spec.json` / `brief*.json` / `.pcui.json` / `case_meta.json` straight into PhotoCraft.

## Mandatory Case Library Archival (`cases/`)

**Standing Workspace Policy**: every completed AI Game UI task MUST be permanently archived in the Case Library at `e:\YYeGame\Github\PhotoCraft\cases\`:
1. Check `cases/index.json` for the next sequential ID (`NNN_<slug>`, e.g., `005_tiki_sandstone_island_ui`).
2. Save all source and deliverable artifacts inside `cases/NNN_<slug>/`:
   - `reference/` (copy of user reference image(s)), `*_style.json`, `svg_kit/skins/*.svg`, `asset_kit/` (transparent RGBA stamps), `qa_*_3backdrops.png`, `brief*.json` / `spec*.json`
   - Rendered composites, showcase / 3-candidate comparison board, `*_stress_sheet.png`, 7 separated layers, `*_ui_bounds.json`, `*_nine_slice.json`, `*_lint.json`, and assembled 7-layer `.psd` files
   - `case_meta.json` (`case_id`, `title`, `category: "game_ui"`, `created_at`, `pipeline`, `style_dna`, `screens`, verified metrics)
3. Append the new case entry to `cases/index.json` and add a clickable row to `cases/README.md`.
