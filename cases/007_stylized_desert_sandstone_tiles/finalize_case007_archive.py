#!/usr/bin/env python3
"""
Assemble real 6-channel layered .psd for Case 007 via Release photocraft-cli,
write case_meta.json, register in cases/index.json & cases/README.md, and copy
verification previews to brain artifact directory.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\31c66ea5-2c56-40cb-b431-b77d6f55aff2")
CASE_DIR = ROOT / "cases" / "007_stylized_desert_sandstone_tiles"
PHOTOCRAFT_CLI = ROOT / "photocraft" / "target" / "release" / "photocraft-cli.exe"
if not PHOTOCRAFT_CLI.exists():
    PHOTOCRAFT_CLI = ROOT / "photocraft" / "target" / "debug" / "photocraft-cli.exe"


def posix(p: Path) -> str:
    return str(p).replace("\\", "/")


def build_channel_psd() -> Path:
    channels = [
        ("01_base_color", CASE_DIR / "base_color.png"),
        ("02_ao", CASE_DIR / "ao.png"),
        ("03_roughness", CASE_DIR / "roughness.png"),
        ("04_metallic", CASE_DIR / "metallic.png"),
        ("05_height", CASE_DIR / "height.png"),
        ("06_normal", CASE_DIR / "normal.png"),
    ]
    psd_out = CASE_DIR / "stylized_desert_sandstone_tiles_channels.psd"
    args = [
        str(PHOTOCRAFT_CLI), "run",
        str(channels[0][1]),
        "--cmd", "layer.renameLayer", "--params", json.dumps({"name": channels[0][0]}),
    ]
    for lname, lpath in channels[1:]:
        args += ["--cmd", "file.placeEmbedded", "--params", json.dumps({"path": posix(lpath)})]
        args += ["--cmd", "layer.renameLayer", "--params", json.dumps({"name": lname})]
    args += ["--out", str(psd_out)]

    res = subprocess.run(args, capture_output=True, text=True)
    if res.returncode != 0 or not psd_out.exists():
        raise RuntimeError(f"PSD assembly failed:\n{res.stdout}\n{res.stderr}")
    print(f"[OK] Built {psd_out.name} (6 layers, {psd_out.stat().st_size / 1024.0:.1f} KiB)")
    return psd_out


def main() -> int:
    psd_out = build_channel_psd()

    # Copy verification previews to artifact dir
    for name in ("pbr_preview_sheet.png", "reference_vs_generated_compare.png", "seamless_check_sheet.png"):
        shutil.copy2(CASE_DIR / name, BRAIN / f"case007_{name}")

    meta = {
        "case_id": "007_stylized_desert_sandstone_tiles",
        "title": "沙漠风蚀手绘砂岩方砖无缝 PBR 材质 (Stylized Desert Sandstone Tiles with Windblown Sand)",
        "category": "pbr_material",
        "created_at": "2026-11-26T10:15:00+08:00",
        "pipeline": "craft-matgraph 120-Node Pure Torus DAG + craft-pbr-preview 3D GGX Contact Sheet + Unity MaskMap / UE-Godot ORM + 6-Layer PSD",
        "reference": "reference/ref_desert_sandstone_tiles.jpg",
        "graph_file": "stylized_desert_sandstone_tiles_graph.json",
        "primary_preview": "pbr_preview_sheet.png",
        "comparison_board": "reference_vs_generated_compare.png",
        "seamless_check_sheet": "seamless_check_sheet.png",
        "layered_psd": psd_out.name,
        "resolution": [1024, 1024],
        "node_count": 120,
        "eval_ms_1024": 1188.76,
        "exposed_params": [
            "sand_drift_amount",
            "crack_amount",
            "edge_chip_strength",
            "normal_strength",
            "stone_roughness",
        ],
        "pbr_maps": {
            "base_color": "base_color.png",
            "height": "height.png",
            "normal": "normal.png",
            "roughness": "roughness.png",
            "metallic": "metallic.png",
            "ao": "ao.png",
            "unity_mask_map": "mask_map.png",
            "unreal_godot_orm": "orm.png",
        },
        "metrics": {
            "base_color_seam_score": 0.0,
            "height_seam_score": 0.0174,
            "seamless_verdict": "seamless",
            "repetitiveness_risk": 0.2622,
            "psd_layers": 6,
        },
    }
    (CASE_DIR / "case_meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf-8")
    print("[OK] Wrote case_meta.json")

    # Register in cases/index.json (idempotent)
    idx_path = ROOT / "cases" / "index.json"
    idx_data = json.loads(idx_path.read_text(encoding="utf-8"))
    entry = {
        "id": "007_stylized_desert_sandstone_tiles",
        "number": 7,
        "title": "沙漠风蚀手绘砂岩方砖无缝 PBR 材质 (Stylized Desert Sandstone Tiles)",
        "category": "pbr_material",
        "created_at": "2026-11-26T10:15:00+08:00",
        "dir": "cases/007_stylized_desert_sandstone_tiles",
        "meta": "cases/007_stylized_desert_sandstone_tiles/case_meta.json",
        "reference": "cases/007_stylized_desert_sandstone_tiles/reference/ref_desert_sandstone_tiles.jpg",
        "primary_preview": "cases/007_stylized_desert_sandstone_tiles/pbr_preview_sheet.png",
        "base_color": "cases/007_stylized_desert_sandstone_tiles/base_color.png",
        "verification_sheets": [
            "cases/007_stylized_desert_sandstone_tiles/pbr_preview_sheet.png",
            "cases/007_stylized_desert_sandstone_tiles/reference_vs_generated_compare.png",
            "cases/007_stylized_desert_sandstone_tiles/seamless_check_sheet.png",
        ],
        "editable_sources": [
            "cases/007_stylized_desert_sandstone_tiles/stylized_desert_sandstone_tiles_graph.json",
        ],
        "engine_packs": [
            "cases/007_stylized_desert_sandstone_tiles/mask_map.png",
            "cases/007_stylized_desert_sandstone_tiles/orm.png",
        ],
        "layered_psd": "cases/007_stylized_desert_sandstone_tiles/stylized_desert_sandstone_tiles_channels.psd",
        "metrics": {
            "resolution": [1024, 1024],
            "node_count": 120,
            "eval_ms_1024": 1188.76,
            "base_color_seam_score": 0.0,
            "height_seam_score": 0.0174,
            "seamless_verdict": "seamless",
            "psd_layers": 6,
        },
    }
    idx_data["cases"] = [c for c in idx_data["cases"] if c.get("id") != "007_stylized_desert_sandstone_tiles"]
    idx_data["cases"].append(entry)
    idx_data["next_case_number"] = max(idx_data.get("next_case_number", 7), 8)
    idx_data["updated_at"] = "2026-11-26T10:15:00+08:00"
    idx_path.write_text(json.dumps(idx_data, ensure_ascii=False, indent=2), encoding="utf-8")
    print("[OK] Updated cases/index.json")

    # Append row to cases/README.md (idempotent)
    readme_path = ROOT / "cases" / "README.md"
    readme = readme_path.read_text(encoding="utf-8")
    row = (
        "| `007` | **沙漠风蚀手绘砂岩方砖无缝 PBR 材质**<br>（1024×1024 6×6 凿边砂岩方砖 + 裂纹剥落 + 杏金风吹流沙 HeightBlend） | `pbr_material` | "
        "[3D GGX PBR 预览表](file:///e:/YYeGame/Github/PhotoCraft/cases/007_stylized_desert_sandstone_tiles/pbr_preview_sheet.png) · "
        "[参考对照与 2×2 平铺](file:///e:/YYeGame/Github/PhotoCraft/cases/007_stylized_desert_sandstone_tiles/reference_vs_generated_compare.png) | "
        "[1×1 / 2×2 / 3×3 无缝体检表](file:///e:/YYeGame/Github/PhotoCraft/cases/007_stylized_desert_sandstone_tiles/seamless_check_sheet.png) | "
        "[120 节点材质图 JSON](file:///e:/YYeGame/Github/PhotoCraft/cases/007_stylized_desert_sandstone_tiles/stylized_desert_sandstone_tiles_graph.json) · "
        "[真 6 通道 PSD](file:///e:/YYeGame/Github/PhotoCraft/cases/007_stylized_desert_sandstone_tiles/stylized_desert_sandstone_tiles_channels.psd) · "
        "[元数据](file:///e:/YYeGame/Github/PhotoCraft/cases/007_stylized_desert_sandstone_tiles/case_meta.json) | "
        "`1024×1024`、BaseColor 无缝误差 **`0.0` (`seamless`)**、Height **`0.017`**、含 Unity `mask_map.png` + UE/Godot `orm.png`、5 个实时暴露参数可交互微调 |"
    )
    if "| `007` |" not in readme:
        lines = readme.splitlines()
        out_lines = []
        inserted = False
        # Insert after the last table row before '---'
        for i, ln in enumerate(lines):
            if not inserted and ln.strip() == "---" and i > 10:
                out_lines.append(row)
                out_lines.append("")
                inserted = True
            out_lines.append(ln)
        readme_path.write_text("\n".join(out_lines) + "\n", encoding="utf-8")
        print("[OK] Appended Case 007 row to cases/README.md")
    else:
        print("[OK] Case 007 already present in cases/README.md")
    return 0


if __name__ == "__main__":
    sys.exit(main())
