# Perceptual color intelligence & typography policy

> Part of the `game-ui-design` skill. `SKILL.md` is the single source of truth for the workflow, the delivery gate and the resolved policies; this file keeps the detailed reference material. `<ROOT>` is the current workspace root (see `SKILL.md` §0).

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

