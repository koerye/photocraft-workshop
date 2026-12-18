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

# Game UI Design — core workflow (v5.3)

This file is the **single source of truth** for the Game UI workflow, its delivery gate and its
policies. Read it completely; open a `reference/` file only for the step you are working on.
Where `AGENT_MANUAL.md`, `PROJECT_STATE.md`, a case note or a `reference/` file disagrees with this
file, this file wins.

## 0. Paths — resolve before running anything

- `<ROOT>` is the workspace root of the current session: the directory that holds
  `AGENT_MANUAL.md`, `cases/`, `craft-studio/` and `photocraft/`. Never run binaries from, or
  archive into, a different checkout of PhotoCraft.
- craft-studio CLI: `<ROOT>\craft-studio.exe` (canonical synced runtime entrypoint; fallback to
  build output `<ROOT>\craft-studio\target\release\craft-studio.exe` if rebuilt without syncing).
- PhotoCraft: `<ROOT>\photocraft.exe` and `<ROOT>\photocraft-cli.exe` (canonical synced runtime
  entrypoints; build outputs live under `<ROOT>\photocraft\target\{release-fast,release}\`). Start
  it with live MCP via `<ROOT>\start_photocraft_mcp.ps1`.
- Before trusting a lint result, check that the binary is newer than the last change under
  `craft-studio/crates/craft-ui-composer/src`.

## 1. Pipeline

Every step is required. If you skip one, write the step and the reason into `case_meta.json`.

1. **Reference → StyleDNA** (`*_style.json`). Decompose outline grammar, light direction and
   extrusion depth, surface material, accent triad and typography. Set `color_policy_version: 2`,
   `luminance_key`, `shadow_material`, and an explicit `typography.font_path` (never rely on the
   system default font). Extract colours with `craft-studio color extract --regions` on annotated
   regions. Details: `reference/color-typography.md`.
2. **Layout.** No layout reference → author a coordinate-free `UIBrief` and run `ui brief` for 3
   candidates. A reference fixes the layout → write the `UISpec` directly and record that.
   Prefer semantic widgets (`button`, `icon_slot`, `tab_bar`, `slider`, `toggle_switch`,
   `list_item`, `progress_bar`, `badge`) over `panel` + `label` look-alikes (see §4).
3. **Trace → complete → extend (mandatory when there is a reference).** Set `StyleDNA.reference_images`.
   Vectorize every decorative element from the reference with the software's SVG workshop
   (MCP `control_call` `studio.ui.svg_workshop`: `sourcePath` → `action: propose` for the element
   checklist → per element `crop` + `mode` + `action: trace` → poll `fidelity` / `cutEdges`).
   Any `cutEdges` (crop cut, occlusion) must be completed: `stripGroups` for traced backdrop and
   fragments, `mirror` across a cut side, or a merge of several traces; re-check until no cut
   remains, then `savePath` (writes `*.provenance.json`) and copy that provenance into the stamp /
   skin. Extend traced pieces into what the screens need (recolor, states, sizes) with
   `derived_from` set. Hand-drawn stand-ins fail `UNTRACED_ORNAMENT`; uncompleted traces fail
   `TRACE_INCOMPLETE`. CLI equivalents: `svg propose`, `svg trace`, `svg complete`.
4. **Skins and assets (Dual-Track Rule).**
   - **Track 1 — Geometric / Vector / Arcade / Pixel UI** (clean lines, skewed cartoon, crisp pixel):
     parametric CraftSVG templates (`skin.svg_template` / `skin.svg_template_path`, ≤ 16 KiB, `svg validate` 0 errors/0 warnings). Start from an archived case's skin kit and adapt it before writing new SVG from scratch.
   - **Track 2 — Hand-Inked / Carved-Stone / Painterly-Sculpted UI** (chipped stone, torn rolled scrolls, feathered shields, hanging cloth banners, organic moss borders):
     never force flat geometric SVG polygons onto organic sculpted hardware. Generate clean text-free sculpted PNG parts (connected-component isolated + W3C 3-backdrop QA) and mount them via `NodeSkin.image_skin` (`Contain` / `Stretch` / `Cover` / `NineSlice { left, top, right, bottom }` + optional `content_insets`), with honest `TraceProvenance { kind: "generated_raster", source, model, sha256, completed: true }`. Use `Button.visible_label: false` for carved icon-only buttons (retaining `label` for a11y/playtest), and use `AnchorItem { rotation_deg, overlap_group }` for fanned cards or tilted deck stacks (the engine handles 2×2 supersampled premultiplied rotation + per-group foreground-alpha attenuation so rear card text never bleeds through in 7-layer exports). Details: `reference/architecture.md`, `reference/cli-and-vectorization.md`.
5. **Compile and lint.** `ui compile` (also writes `{stem}_lint.json`), `ui lint`, or MCP
   `ui_studio_load` (returns `lintScore`, `lintIssues`, `renderAudit`). Fix every issue in §2.
   7-layer PSD over MCP: `ui_studio_send_to_photo` (reply `layers: 7`) then `doc_save` to a `.psd`.
6. **Visual critique.** Open the composite and a 1:1 reference-vs-generated board, critique against
   `reference/craft-gates.md`, run at least one polish round, then re-lint.
7. **Deliver and archive.** 7-layer PSD, `ui_bounds.json`, `nine_slice.json`, archive into
   `<ROOT>\cases\` (`reference/mcp-and-archive.md`).

## 2. Delivery gate

**Machine-checked** — read them from the lint report; all must hold:

| Check | Lint field / issue code | Requirement |
| :--- | :--- | :--- |
| Overall score | `overall_score` | ≥ 95 (flagship screens 100) |
| Text contrast, nominal | `WCAG_FAIL` | none |
| Text contrast, rendered pixels | `RENDER_WCAG_FAIL`, `render_audit.text_checks` | none (worst decile of the pixels actually baked under each glyph, so skins, stamps and textures count) |
| Sibling overlaps | `sibling_overlaps` / `OVERLAP` | 0 |
| Primary CTA | `primary_cta_count` / `CTA_CONFLICT` | ≤ 1 |
| Barren light expanses | `render_audit.barren_area_ratio` / `RENDER_BARREN_EXPANSE` | ≤ 0.12 of the main modal |
| Text drawn over / jammed into text | `TEXT_COLLISION`, `render_audit.text_collisions` | none |
| Reference provenance | `UNTRACED_ORNAMENT`, `TRACE_INCOMPLETE` | none (every ornament / skin traced from the reference and completed) |
| Player-facing copy | `DEBUG_TEXT_LEAK`, `VERSION_TEXT` | none |
| 9-slice | stress sheet `max_corner_channel_diff` | 0 |

The lint proves hygiene and legibility, not style fidelity: a screen can pass every row and still
look nothing like the reference. The visual critique is therefore never optional.

**Visual critique** (reject if violated; full text with examples in `reference/craft-gates.md`):

1. No "white form + corner stickers": every frame, plaque, tab, card, bar, button and slot shares
   one stroke weight, extrusion depth and light direction, drawn by parametric skins.
2. No engineering or debug copy in player-facing UI.
3. Every modal has a scrim chosen by `luminance_key`, and ornaments never collide with the HUD.
4. No empty 60 % white wastelands on narrative, chat or detail screens.
5. Painterly sprites pass the 3-backdrop QA with no halo or outline chew.
6. At least one side-by-side reference critique and polish round before delivery.

## 3. Resolved policies

Earlier documents contradicted each other on these points; this is the decision.

- **Outlines.** Unify stroke weight, extrusion depth and light direction across all components.
  The outline colour follows the genre: cozy / storybook / casual → each component's own deeper
  chromatic shade (leaf card → forest green, gold card → caramel); comic, ink-wash and hand-inked
  parchment → one dark ink. Never one harsh dark-brown outline on every cozy card.
- **Modal scrim.** Always present, chosen by `luminance_key`: `high_key_sunlit` → light cream veil
  plus bokeh; `split_chiaroscuro` → warm umber vignette; `low_key_luminous` → midnight veil.
  Never a grey-black scrim on a high-key screen.
- **Version and build strings** stay off player-facing screens; put them on an About sub-page.
  A frame-rate *setting* such as `高帧率 60FPS` is a legitimate option label.
- **Layout candidates** (`ui brief`) are required without a layout reference, optional with one.
- **Polish rounds:** at least one.
- **Data vs. code.** New themes, skins and screens are data (JSON / SVG / PNG, hot-loaded through
  `cases/` or MCP, no recompile). Engine fixes are code changes with tests and a rebuild.

## 4. Known engine limitations

State these to the user instead of working around them silently.

- `panel`, `row`, `button` and `icon_slot` accept a `skin` (`NodeSkin`: `svg_template` /
  `svg_template_path`, `image_skin` with `Contain`/`Stretch`/`Cover`/`NineSlice` + `content_insets`,
  `bg_override`). A skinned `button` keeps its CTA, contrast and state semantics (`visible_label: false`
  renders pure carved-icon art while keeping `label` for a11y/playtest); a skinned `icon_slot`
  replaces only the tile frame. `AnchorItem` supports `rotation_deg` + `overlap_group` (fanned cards /
  tilted stacks with 7-layer foreground-alpha masking). `tab_bar`, `slider`, `toggle_switch`,
  `progress_bar`, `list_item` and `badge` still take no skin: never rebuild them as `panel` +
  `label` look-alikes (CTA and state checks cannot see those); list any pseudo-widget in
  `case_meta.json`.
- `AnchorOverlay` roots skip the structural whitespace check; the barren-expanse audit still
  checks their largest modal panel (30–95 % of the canvas).
- `bg_override` is the *nominal* surface: the nominal contrast check uses it, and buttons, badges
  and slots derive their automatic text colours from it, but it does not change what an SVG skin
  paints. Keep it truthful to the skin's real fill; the rendered audit catches it when it is not.

## 5. Reference index

- `reference/architecture.md` — StyleDNA grammar lock, CraftSVG skin kit rules, painterly sheets
  and W3C decontamination, the 4 craft primitives, two-stage director, widget vocabulary, presets.
- `reference/cli-and-vectorization.md` — every `craft-studio ui|svg` command, the 4-stage
  reference-to-CraftSVG vectorization loop, the archived `design_engine`.
- `reference/craft-gates.md` — the 6 visual critique rules in full, function-first semantics,
  PSD / engine handoff.
- `reference/color-typography.md` — anti-darkening colour policy, `craft-studio color` tools,
  CJK typography and stroke rules.
- `reference/mcp-and-archive.md` — live MCP tools and the case library archival procedure.
