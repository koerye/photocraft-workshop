# Game UI Functional Semantics & Chromatic Bezel Architecture (v5.1)

This note codifies the architectural and UX lessons verified through commercial multi-screen UI production (Cases `018_cozy_woodland_cafe_ui` and `019_mini_warriors_parchment_ui`) and implemented across `craft-ui-composer`, `craft-studio` CLI, and PhotoCraft's Game UI Studio (`photocraft-ui-egui`).

---

## 1. Core Design Principle: Visual Energy Follows Functional Intent

A high-craft game UI never applies visual intensity uniformly, nor does it paste celebratory glow onto every highlighted element. **First classify the control's functional role; then assign visual energy within that role's budget.**

| `FunctionalRole` | Player Intent | Sunburst / Glow | Frame Architecture | Example |
|---|---|---|---|---|
| `UrgentRewardClaim` | Drive immediate click to claim ready reward | **Allowed** (radiant rays + outer halo) | Thick 4-sided chromatic bezel (`7.5px`) | 7-Day Check-In Day 2 (`可领取`) |
| `GrandPrizeAnchor` | Anchor ultimate progression goal / limited bundle | **Allowed** (spotlight + thickest double bezel) | Thickest 4-sided chromatic bezel (`7.5px`) + inline rarity badge | Day 7 SSR Banner / Limited Tea Bundle |
| `ActiveMilestone` | Locate player's current rank / tier in a progression strip | **Allowed** (pure circular radial glow — zero rectangular clip — + status ribbon) | Sculpted gilded plinth + mini tag (`当前段位`) | Arena 6-Tier Rank Strip (`黄金`) |
| `GridSelectionCursor` | Fast cursor feedback while switching across 12+ inventory/skill slots | **Forbidden** (causes fatigue & blurs item art/counts) | Crisp high-contrast selection rim (`3.0px`) over calm dark well | Warehouse 4×3 Selected Chest Slot |
| `DetailInspectShowcase` | Inspect item silhouette & read description calmly | **Forbidden** (distinct from grid selection cursor!) | Calm matte dark-walnut/velvet recess + understated brass trim | Warehouse Right-Hand Item Preview Box |
| `StandardCard` | Quiet peer items deferring to T0/T1 focal points | **Forbidden** | 4-sided thick chromatic bezel (`6.5px`) + clean interior window | Normal Days 3/5/6 / Standard Shop Goods |
| `RecededCompleted` | Signal completion so the eye skips past it immediately | **Forbidden** | Darkened desaturated card + darkened tile + oversized 3D breakout checkmark | Claimed Day 1 / Sold-Out Shop Item |
| `SettingsFormSection` | Multi-row sliders, toggles, and labels | **Forbidden** (never place sunburst rays behind form copy) | Thick chromatic bezel (`6.0px`) + calm uniform interior | Audio / Display Settings Groups |

---

## 2. Four Architectural Craft Laws (Eliminating Flat Wireframe UI)

1. **Chromatic Self-Tinted Outlines (`derive_chromatic_outline`)**:
   - On `HighKeySunlit` cozy/storybook/casual themes, NEVER wrap every colored card, button, and close badge in one uniform harsh dark-brown/black outline (`#4A2C1B`).
   - Instead, derive each element's outline in OKLCH space via `shade_oklch` + CSS Color 4 gamut mapping (`WCAG >= 3.2:1` vs base fill while keeping chroma `C >= 0.06`): leaf cards get deep forest green, gold cards get deep caramel amber, pink SSR cards get deep berry crimson, and coral close badges get deep coral.
   - Reserve heavy charcoal/black ink strictly for dark-parchment/comic styles (`SplitChiaroscuro`, e.g. *Mini Warriors*) or high-mass outer anchors.
2. **4-Sided Thick Bezel Framing (Not Top-Bar + Thin 3-Side Wireframe)**:
   - Wrap card interior windows on **all 4 sides** (`5.5–7.5px` colored bezel shell with top highlight gloss and 2.5D bottom lip) + soft curved header seams (`Q` bezier transition) instead of a thin 3px line box with a flat top rectangle.
3. **Organic Silhouette Breakouts**:
   - Replace rigid axis-aligned rectangles with authentic game silhouettes: subtle tapered clipboards with protruding side bookmark ears, arched scalloped title ribbons casting warm paper contact shadows, cross-edge masking tape, embedded soft-tinted corner close buttons, and roasted-edge deckled parchment sheets with corner rivets.
4. **High-Saturation Juicy Item Slots (`82–88%` Fill Ratio) & Spotlight Modal Scrim**:
   - Keep reward tiles clearly separated in chroma/value from card paper (e.g., vibrant candy-lemon gingham or deeply recessed walnut vaults), pack icons to `82–88%` of slot dimensions, and tune modal scrim depth (`HighKeySunlit` twilight bokeh vs `SplitChiaroscuro` deep umber) for crisp figure-ground pop.

---

## 3. Executable Engine APIs, CLI Gates & Desktop UI Integration

### Rust Engine (`craft-ui-composer`)
- `color_intel::derive_chromatic_outline(fill, material, is_high_key) -> ChromaticBezelSpec`
- `color_intel::resolve_functional_energy(role, luminance_key) -> FunctionalEnergyBudget`
- `svg_skin::audit_svg_functional_semantics(svg, role, luminance_key) -> SvgValidationReport`
  - Emits `SEMANTIC_SUNBURST_MISUSE` (Error) if sunburst rays or bright celebration radial glows appear in selection/inspect/settings skins.
  - Emits `UNIFORM_DARK_OUTLINE_COZY` (Warning) + exact recommended chromatic outline hex when cozy high-key cards use muddy dark outlines.
  - Emits `SINGLE_EDGE_TOP_BAR_ONLY` (Warning) when a bezel card collapses into a thin `<= 3.5px` single-line wireframe.

### CLI Commands (`craft-studio.exe`)
```powershell
# 1. Derive OKLCH chromatic self-tinted outline + 4-sided bezel ramp
craft-studio color outline --hex "#84D830" --material candy-enamel --high-key

# 2. Query deterministic visual-energy budget for any functional role
craft-studio color role-budget --role grid-selection-cursor --luminance-key split-chiaroscuro

# 3. Run Function-First Semantic Gate on a CraftSVG skin template
craft-studio svg validate --in slot_vault_selected.svg --profile template --role grid-selection-cursor --luminance-key split-chiaroscuro
```

### PhotoCraft Desktop UI Studio (`crates/ui-egui/src/ui_studio/inspector.rs`)
- Under **风格 DNA → 感知配色智能 (Color Intelligence v2) → 功能语义边界 & 同色系描边推算 (v5.1)**, artists can inspect live OKLCH-derived chromatic outline swatches for the active theme's `accent_primary`, `accent_secondary`, `success`, and `danger` tokens alongside the active `FunctionalRole` visual-energy rules.
