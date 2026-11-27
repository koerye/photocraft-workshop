# `design_engine/` — v3 Research & Multi-Candidate Prototype Engine (Maintenance Mode)

> **Status**: **Archived / Maintenance Mode** (retained for reference benchmarks, layout-search experiments, and Safe Subset SVG helper tests).

## Production Pipeline Note

All current **v4 / v5 production Game UI and PBR Material pipelines** invoke the native Rust binaries directly:
- **UI & SVG & Color & Material & Seamless compilation**: `craft-studio\target\release\craft-studio.exe`
- **Headless PS / Layered `.psd` Assembly & Live MCP**: `photocraft\target\release\photocraft-cli.exe` + `photocraft.exe`

Do not add new v5 production features to `design_engine/`; instead author pure-data `StyleDNA`, `UISpec`, `CraftSVG`, or `MaterialGraph` artifacts directly under `cases/` and verify via `craft-studio.exe` and `tools/validate_cases.py`.

## Running the Unit Tests

From the workspace root:
```powershell
python -m unittest discover -s design_engine -v
```
