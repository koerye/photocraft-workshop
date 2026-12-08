# Live MCP injection & case library archival

> Part of the `game-ui-design` skill. `SKILL.md` is the single source of truth for the workflow, the delivery gate and the resolved policies; this file keeps the detailed reference material. `<ROOT>` is the current workspace root (see `SKILL.md` §0).

## Live MCP Injection & Zero-Recompile Policy

**NEVER register new UI themes/screens into Rust presets or recompile `photocraft.exe` for new creative tasks.** Game UI styles, skins, and screens are pure data:
1. **Live MCP Control (`photocraft-cli mcp`)**: when PhotoCraft is running (`start_photocraft_mcp.ps1` / `--control`), call MCP tools directly to inject and preview live:
   - `studio_cases_list` / `studio_case_open` (`id: "005_tiki_sandstone_island_ui"`, `screen: "01_island_main_hud"`)
   - `ui_studio_load` (accepts inline JSON or paths for `style`, `spec`, `brief`, `project`, `variant`)
   - `ui_studio_export` / `ui_studio_send_to_photo` / `ui_studio_import_ps_stamp` / `ui_screenshot`
2. **Direct User Import (`导入即看`)**: pick any archived case from the **`案例库`** toolbar dropdown (`刷新案例库` rescans `cases/` live), click **`打开 JSON`**, or drag-and-drop `*_style.json` / `spec.json` / `brief*.json` / `.pcui.json` / `case_meta.json` straight into PhotoCraft.

## Mandatory Case Library Archival (`cases/`)

**Standing Workspace Policy**: every completed AI Game UI task MUST be permanently archived in the Case Library at `<ROOT>\cases\`:
1. Check `cases/index.json` for the next sequential ID (`NNN_<slug>`, e.g., `005_tiki_sandstone_island_ui`).
2. Save all source and deliverable artifacts inside `cases/NNN_<slug>/`:
   - `reference/` (copy of user reference image(s)), `*_style.json`, `svg_kit/skins/*.svg`, `asset_kit/` (transparent RGBA stamps), `qa_*_3backdrops.png`, `brief*.json` / `spec*.json`
   - Rendered composites, showcase / 3-candidate comparison board, `*_stress_sheet.png`, 7 separated layers, `*_ui_bounds.json`, `*_nine_slice.json`, `*_lint.json`, and assembled 7-layer `.psd` files
   - `case_meta.json` (`case_id`, `title`, `category: "game_ui"`, `created_at`, `pipeline`, `style_dna`, `screens`, verified metrics)
3. Append the new case entry to `cases/index.json` and add a clickable row to `cases/README.md`.
