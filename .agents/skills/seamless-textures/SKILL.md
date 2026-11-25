---
name: seamless-textures
description: >-
  Analyze, verify, and repair four-way or unidirectional seamless textures for games
  and UI using `craft-studio` and PhotoCraft (`tile.analyze`, `tile.makeSeamless`,
  `tile.offsetHalf`, `view.patternPreview`, `view.seamHeatmap`). Use whenever the user
  provides a texture/reference image to check tile continuity, eliminate seams, remove
  lighting stripes, or prepare seamless game assets.
---

# Seamless Textures Agent Skill

Use this workflow whenever a user wants to check whether a texture tiles cleanly (4-way, horizontal-only, or vertical-only), fix visible seams/lighting drift, or inspect/edit tile seams inside PhotoCraft.

## Tool Locations

- **Standalone high-speed CLI**: `e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe`
- **PhotoCraft CLI (with `tile.*` commands)**: `e:\YYeGame\Github\PhotoCraft\photocraft\target\debug\photocraft-cli.exe` (or `target\release\photocraft-cli.exe`)
- **PhotoCraft Desktop (with `View › Pattern Preview` & `View › Seam Heatmap`)**: `e:\YYeGame\Github\PhotoCraft\photocraft\target\debug\photocraft.exe` (or `target\release\photocraft.exe`)

## Standard Agent Loop (Mandatory Visual Verification)

### 1. Diagnose First (Quantify + Visualize)
Run `craft-studio seamless analyze` to inspect seam discontinuity, lighting drift, and structure score:

```powershell
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" seamless analyze <input.png> `
  --axis both `
  --sheet-out <diag_sheet.png>
```

- Check `overall_seam_score` (`< 0.12` = seamless, `>= 0.28` = visible/severe seam).
- Check `luminance_drift` (`> 0.05` means uneven lighting will create stripes when tiled 3×3).
- Check `recommended_strategy`:
  - `min_cut_quilt`: structured textures (bricks, stones, wood planks, scales, geometric tiles) — avoids ghosting/double edges.
  - `multiband_pyramid`: organic / stochastic / brushed textures (soil, grass, clouds, water, brushed metal, fabric).
  - `offset_inpaint`: when 80–90% of the original framing must stay untouched and only a narrow seam band should be healed.
- Use `--axis horizontal` for horizontal trims/roads/UI bars and `--axis vertical` for vertical trims/waterfalls.

### 2. Synthesize & Generate Before/After Comparison Sheet

```powershell
& "e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe" seamless fix <input.png> `
  --out <output_seamless.png> `
  --axis both `
  --strategy auto `
  --compare-out <compare_sheet.png>
```

Optional overrides when iterating:
- `--strategy pyramid|quilt|inpaint`
- `--equalize 0.0..1.0` (increase to `0.6–0.85` if 3×3 tiling still shows brightness bands; set `0.0` if intentional vignette/color variation must remain)
- `--overlap 0.10..0.36` (for `quilt`) or `0.03..0.16` (for `inpaint`)
- `--seed <u64>` (for deterministic retries of `inpaint`)

### 3. Visual Verification (Required Before Delivery)
Always inspect `<compare_sheet.png>` with `read_file`:
- **Left panel**: 1×1 with green/yellow/red edge heatmap ribbon (should be uniformly green along active edges).
- **Middle panel**: 2×2 view with subtle dashed seam guides (check center cross for broken structures, ghosting, or brightness steps).
- **Right panel**: 3×3 macro view (check for repeating grid spots or vertical/horizontal illumination stripes).

If defects remain:
- Blurry/ghosted bricks or tiles → switch to `--strategy quilt`.
- Hard jagged cut in smooth gradients → switch to `--strategy pyramid`.
- Macro light/dark bands in 3×3 → increase `--equalize` (e.g. `0.75`).
- Minor localized artifact on an otherwise great tile → open in PhotoCraft with `Pattern Preview` + `Seam Heatmap` or `tile.offsetHalf` for targeted repair.

### 4. PhotoCraft Direct Integration (Interactive or Layered PSD)
Inside PhotoCraft (via CLI, MCP, `--control`, or GUI menu):
- `tile.analyze` (`Filter > Other > Analyze Seamless`) — inspect current layer or document composite.
- `tile.makeSeamless` (`Filter > Other > Make Seamless`) — repair active pixel layer in one Undo/Redo step, preserving 8/16/32-bit depth.
- `tile.offsetHalf` (`Filter > Other > Offset 50% (Wrap)`) — move edges to center for manual Clone/Healing/Brush work; run again to restore framing.
- `view.patternPreview` (`View > Pattern Preview`) — toggle infinite 4-way tiled canvas filling the surrounding pasteboard with cross-edge Brush/Clone/Healing/Move editing.
- `view.seamHeatmap` (`View > Seam Heatmap` or `ui.set {"seamHeatmap": true}`) — immediately fills the dark empty pasteboard around the tile with connected 4-way tiled neighbors (at the current zoom, no zooming out required), overlays the live green/yellow/red edge error ribbon + status metrics pill, and enables wrap-around Brush/Clone/Healing editing across tile edges.

## Mandatory Case Library Archival (`cases/`)

**Standing Workspace Policy**: Every completed AI seamless texture repair/creation task MUST be archived in `e:\YYeGame\Github\PhotoCraft\cases\NNN_<slug>\` (including `reference/`, seamless output PNG, diagnostic/comparison sheet, and `case_meta.json`) and registered in `cases/index.json` and `cases/README.md`.
