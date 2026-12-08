# Hybrid production architecture, primitives, director & presets

> Part of the `game-ui-design` skill. `SKILL.md` is the single source of truth for the workflow, the delivery gate and the resolved policies; this file keeps the detailed reference material. `<ROOT>` is the current workspace root (see `SKILL.md` §0).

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

