# Commercial craft gates (visual critique) & PSD handoff

> Part of the `game-ui-design` skill. `SKILL.md` is the single source of truth for the workflow, the delivery gate and the resolved policies; this file keeps the detailed reference material. `<ROOT>` is the current workspace root (see `SKILL.md` §0).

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
2. **ZERO Engineering / Debug Text Leaks Inside Game UI**: NEVER put LLM provider names, latencies, model IDs, or developer jargon (`DeepSeek 已连接 (701ms)`, `API`, `deepseek-chat`, `FPS`, `Token`, `JSON`, `v7.0`) into player-facing game UI headers, footers, or chat bars. All text must be 100% diegetic in-world copy; developer/AI settings belong tucked behind a subtle themed gear icon or inside a dedicated System Settings tab. (Machine-checked as `DEBUG_TEXT_LEAK` / `VERSION_TEXT`. A frame-rate *setting* such as `高帧率 60FPS` is a legitimate option label; an FPS/latency *counter* is not.)
3. **Role-Driven Adaptive Modal Backdrop Scrim & Zero HUD Collisions**: NEVER blindly slap a dark grey-black `rgba(15,24,34,0.60)` scrim onto sunlit high-key cozy/storybook modals! Match the modal scrim to the screen's `LuminanceKey`:
   - `HighKeySunlit` (cozy/coastal/storybook): soft atmospheric bokeh (`~2.2px` blur) + subtle sunlit cream veil (`rgba(255,248,232,0.14–0.18)`) + localized contact drop shadow right behind the modal frame.
   - `SplitChiaroscuro` (dark world + bright reading stage, e.g. Jungle Card / Sci-Fi Mecha): warm deep-umber/navy framing vignette (`rgba(28,22,18,0.38)`).
   - `LowKeyLuminous` (atmospheric dark RPG/sci-fi): deep chromatic midnight veil (`rgba(12,16,28,0.52)`).
   Corner ornaments MUST anchor structurally to the modal frame with **ZERO collision or overlap** against underlying HUD hotbars or top-bar icons.
4. **ZERO Empty 60% White Wastelands**: Conversational, companion-chat, narrative, and detail screens MUST compose intentional game-grade visual hierarchy (e.g., 2-column split with character bust portrait + affinity hearts + diegetic topic bookmarks on the left, warm parchment dialogue bubbles + tactile quill input bar + chunky 2.5D action buttons on the right — NEVER a giant empty white rectangle with one tiny 12px line of text!).
5. **Hard Quantitative Delivery Gate (No Exceptions)**: the machine-checked gate is defined once, in `SKILL.md` §2 (overall score, nominal **and rendered-pixel** WCAG, overlaps, primary CTA, barren light expanses, debug copy, 9-slice corners). In addition:
   - Every painterly sprite MUST pass the **3-Backdrop W3C Decontamination QA (`#FFFFFF` / `#12141E` / actual UI fill)** with zero white halo or dark outline chew.
   - NEVER deliver white text glowing/blurred over bright neon pink/cyan pills, even when the numbers pass.
6. **Mandatory ≥1-Round Side-by-Side Reference Visual Critique Loop**: Always open rendered `*_composite.png`, `qa_*_3backdrops.png`, and a **1:1 side-by-side Reference vs Generated comparison board** via `read_file`. Critique outline weight, title-plaque mass, typography scale hierarchy, empty space, ornament grounding, and contrast ruthlessly, execute at least 1 dedicated polish round, and re-verify before delivery!

### Structured Engine & PhotoCraft PSD Handoff
- **7 Separated RGBA Layers** (`layers/01_drop_shadow.png` .. `07_typography.png`) + **`*_photocraft_recipe.json`** -> assemble into a real multi-layer `.psd` via `photocraft-cli run` (`file.placeEmbedded` + `layer.renameLayer`).
- **`*_ui_bounds.json`** (`id`, `kind`, pixel `rect`, `interactive`, 9-slice border) + **`*_nine_slice.json`** (`unity_border`, `godot_patch_margin`, `unreal_slate_margin`).
- **Godot / Unity Drop-In Pack (`godot_pack/` or `engine_pack/`)**: export clean cropped 9-slice panel textures + individual transparent widget skins & sprites alongside `ui_bounds.json` & `nine_slice.json` so game engines can drop them straight into `StyleBoxTexture` / `NinePatchRect` without re-slicing!

