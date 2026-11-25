#!/usr/bin/env python3
"""
Assemble real 7-layer .psd files for Case 005 screens via photocraft-cli (preserving existing 3 PSDs
and building the 3 new commercial expansion PSDs for 6 real PSDs total), write case_meta.json,
and update 005_tiki_sandstone_island_ui in cases/index.json & cases/README.md.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
CASE_DIR = ROOT / "cases" / "005_tiki_sandstone_island_ui"
PHOTOCRAFT_CLI = ROOT / "photocraft" / "target" / "debug" / "photocraft-cli.exe"


def posix(p: Path) -> str:
    return str(p).replace("\\", "/")


def build_psd_from_layers(screen_dir: Path, psd_out: Path, recipe_out: Path) -> int:
    layers_dir = screen_dir / "layers"
    layer_files = sorted(layers_dir.glob("*.png"))
    if not layer_files:
        raise FileNotFoundError(f"No layers found in {layers_dir}")
    args: list[str] = [
        str(PHOTOCRAFT_CLI), "run",
        str(layer_files[0]),
        "--cmd", "layer.renameLayer", "--params", json.dumps({"name": layer_files[0].stem}),
    ]
    cmds_record: list[dict] = [
        {"cmd": "file.open", "path": posix(layer_files[0])},
        {"cmd": "layer.renameLayer", "name": layer_files[0].stem},
    ]
    for lf in layer_files[1:]:
        p_place = {"path": posix(lf)}
        p_ren = {"name": lf.stem}
        args += ["--cmd", "file.placeEmbedded", "--params", json.dumps(p_place)]
        args += ["--cmd", "layer.renameLayer", "--params", json.dumps(p_ren)]
        cmds_record.append({"cmd": "file.placeEmbedded", **p_place})
        cmds_record.append({"cmd": "layer.renameLayer", **p_ren})
    args += ["--out", str(psd_out)]
    recipe_out.write_text(json.dumps(cmds_record, ensure_ascii=False, indent=2), encoding="utf-8")

    res = subprocess.run(args, capture_output=True, text=True)
    if res.returncode != 0 or not psd_out.exists():
        raise RuntimeError(f"photocraft-cli PSD build failed for {psd_out.name}:\n{res.stdout}\n{res.stderr}")
    size_kb = psd_out.stat().st_size / 1024.0
    print(f"[OK] Built {psd_out.name} ({len(layer_files)} layers, {size_kb:.1f} KiB)")
    return len(layer_files)


def main() -> int:
    screens_info = [
        ("01_island_main_hud", "island_main_hud", "01 主界面 · 珊瑚海湾探险 HUD", "tiki_island_hud_7layers.psd", False),
        ("02_island_backpack", "island_backpack", "02 背包界面 · 探险背包", "tiki_island_backpack_7layers.psd", False),
        ("03_island_settings", "island_settings", "03 系统设置界面 · 卷轴设置", "tiki_island_settings_7layers.psd", False),
        ("04_island_shop", "island_shop", "04 海岛商店 · 航海与宝藏特惠", "tiki_island_shop_7layers.psd", True),
        ("05_daily_reward", "island_reward", "05 每日奖励 · 七日探险签到", "tiki_island_reward_7layers.psd", True),
        ("06_level_victory", "island_victory", "06 关卡星级结算 · 三星通关胜利", "tiki_island_victory_7layers.psd", True),
    ]

    meta_screens = []
    for sid, stem, title_zh, psd_name, force_build in screens_info:
        sdir = CASE_DIR / "screens" / sid
        psd_path = CASE_DIR / psd_name
        recipe_path = CASE_DIR / f"{stem}_psd_batch.json"
        if force_build or not psd_path.exists():
            layer_cnt = build_psd_from_layers(sdir, psd_path, recipe_path)
        else:
            layer_cnt = len(sorted((sdir / "layers").glob("*.png")))
            size_kb = psd_path.stat().st_size / 1024.0
            print(f"[KEEP] Intact {psd_path.name} ({layer_cnt} layers, {size_kb:.1f} KiB)")
        lint = json.loads((sdir / "lint.json").read_text(encoding="utf-8"))
        meta_screens.append({
            "id": sid,
            "title_zh": title_zh,
            "canvas": [1280, 720],
            "spec": f"screens/{sid}/spec.json",
            "composite": f"screens/{sid}/{stem}_composite.png",
            "lint_json": f"screens/{sid}/lint.json",
            "nine_slice_json": f"screens/{sid}/{stem}_nine_slice.json",
            "ui_bounds_json": f"screens/{sid}/{stem}_ui_bounds.json",
            "report_json": f"screens/{sid}/{stem}_report.json",
            "layers_dir": f"screens/{sid}/layers",
            "psd_file": psd_name,
            "psd_layers": layer_cnt,
            "psd_size_kib": round(psd_path.stat().st_size / 1024.0, 1),
            "lint_metrics": {
                "overall_score": lint["overall_score"],
                "wcag_all_passed": lint["wcag_all_passed"],
                "wcag_min_ratio": round(lint["wcag_min_ratio"], 2),
                "sibling_overlaps": lint["sibling_overlaps"],
                "primary_cta_count": lint["primary_cta_count"],
                "whitespace_ratio": round(lint["whitespace_ratio"], 3),
                "subpanel_weight_attenuated": lint["subpanel_weight_attenuated"],
            },
        })

    # Write case_meta.json
    case_meta = {
        "case_id": "005_tiki_sandstone_island_ui",
        "title": "热带砂岩海岛探险 UI 六界面商业套件 (Tiki-Sandstone Island Adventure 6-Screen Commercial UI Kit)",
        "category": "game_ui",
        "created_at": "2026-11-25T17:28:00+08:00",
        "updated_at": "2026-11-25T18:20:00+08:00",
        "pipeline": "Reference-Calibrated StyleDNA + 46 Parametric CraftSVG Skins + 20 W3C-Decontaminated Painterly Assets + Native Rust craft-studio (resvg 0.48.1) + 6 Real 7-Layer PSDs",
        "reference_image": "reference/user_reference_sandstone_ui.jpg",
        "showcase_board": "tiki_island_6screens_showcase.png",
        "showcase_board_3screens": "tiki_island_3screens_showcase.png",
        "qa_sprites_board": "qa_all16_sprites_3backdrops.png",
        "qa_bonus_sprites_board": "qa_bonus4_sprites_3backdrops.png",
        "style_dna": {
            "name": "tiki_sandstone_island",
            "file": "tiki_sandstone_island_style.json",
            "surface_kind": "parchment",
            "svg_skins_count": 46,
            "painterly_assets_count": 20,
            "nine_slice": {
                "source_size": [180, 140],
                "max_corner_channel_diff": 0,
                "unity_border": [28, 33, 28, 28],
                "godot_patch_margin": {"left": 28, "top": 28, "right": 28, "bottom": 33},
                "unreal_slate_margin": [28, 28, 28, 33],
            },
            "stress_sheet": {
                "file": "tiki_sandstone_stress_sheet.png",
                "wcag_all_passed": True,
                "wcag_min_ratio": 5.05,
                "max_corner_channel_diff": 0,
            },
        },
        "screens": meta_screens,
    }
    (CASE_DIR / "case_meta.json").write_text(json.dumps(case_meta, ensure_ascii=False, indent=2), encoding="utf-8")
    print("[OK] Wrote case_meta.json")

    # Update cases/index.json cleanly (idempotent)
    idx_path = ROOT / "cases" / "index.json"
    idx_data = json.loads(idx_path.read_text(encoding="utf-8"))
    new_entry = {
        "id": "005_tiki_sandstone_island_ui",
        "number": 5,
        "title": "热带砂岩海岛探险 UI 六界面商业套件 (Tiki-Sandstone Island Adventure 6-Screen Commercial UI Kit)",
        "category": "game_ui",
        "created_at": "2026-11-25T17:28:00+08:00",
        "updated_at": "2026-11-25T18:20:00+08:00",
        "dir": "cases/005_tiki_sandstone_island_ui",
        "meta": "cases/005_tiki_sandstone_island_ui/case_meta.json",
        "reference": "cases/005_tiki_sandstone_island_ui/reference/user_reference_sandstone_ui.jpg",
        "primary_preview": "cases/005_tiki_sandstone_island_ui/tiki_island_6screens_showcase.png",
        "verification_sheets": [
            "cases/005_tiki_sandstone_island_ui/tiki_island_6screens_showcase.png",
            "cases/005_tiki_sandstone_island_ui/tiki_island_3screens_showcase.png",
            "cases/005_tiki_sandstone_island_ui/qa_all16_sprites_3backdrops.png",
            "cases/005_tiki_sandstone_island_ui/qa_bonus4_sprites_3backdrops.png",
            "cases/005_tiki_sandstone_island_ui/tiki_sandstone_stress_sheet.png",
        ],
        "editable_sources": [
            "cases/005_tiki_sandstone_island_ui/tiki_sandstone_island_style.json",
            "cases/005_tiki_sandstone_island_ui/screens/01_island_main_hud/spec.json",
            "cases/005_tiki_sandstone_island_ui/screens/02_island_backpack/spec.json",
            "cases/005_tiki_sandstone_island_ui/screens/03_island_settings/spec.json",
            "cases/005_tiki_sandstone_island_ui/screens/04_island_shop/spec.json",
            "cases/005_tiki_sandstone_island_ui/screens/05_daily_reward/spec.json",
            "cases/005_tiki_sandstone_island_ui/screens/06_level_victory/spec.json",
        ],
        "layered_psd": "cases/005_tiki_sandstone_island_ui/tiki_island_hud_7layers.psd",
        "layered_psds": [
            "cases/005_tiki_sandstone_island_ui/tiki_island_hud_7layers.psd",
            "cases/005_tiki_sandstone_island_ui/tiki_island_backpack_7layers.psd",
            "cases/005_tiki_sandstone_island_ui/tiki_island_settings_7layers.psd",
            "cases/005_tiki_sandstone_island_ui/tiki_island_shop_7layers.psd",
            "cases/005_tiki_sandstone_island_ui/tiki_island_reward_7layers.psd",
            "cases/005_tiki_sandstone_island_ui/tiki_island_victory_7layers.psd",
        ],
        "metrics": {
            "screens_scores": {
                "01_island_main_hud": 100,
                "02_island_backpack": 100,
                "03_island_settings": 100,
                "04_island_shop": 100,
                "05_daily_reward": 100,
                "06_level_victory": 100,
            },
            "wcag_all_passed": True,
            "wcag_min_ratio": 7.65,
            "nine_slice_max_corner_diff_px": 0,
            "sibling_overlaps": 0,
            "svg_skins": 46,
            "painterly_assets": 20,
            "psd_files": 6,
            "psd_layers": 7,
        },
    }
    idx_data["cases"] = [c for c in idx_data["cases"] if c.get("id") != "005_tiki_sandstone_island_ui"]
    idx_data["cases"].append(new_entry)
    idx_data["next_case_number"] = max(idx_data.get("next_case_number", 5), 6)
    idx_data["updated_at"] = "2026-11-25T18:20:00+08:00"
    idx_path.write_text(json.dumps(idx_data, ensure_ascii=False, indent=2), encoding="utf-8")
    print("[OK] Updated cases/index.json")

    # Update cases/README.md cleanly (replace existing 005 row or append after 004)
    readme_path = ROOT / "cases" / "README.md"
    readme = readme_path.read_text(encoding="utf-8")
    row = (
        "| `005` | **热带砂岩海岛探险 UI 六界面商业套件**<br>（主界面 HUD / 探险背包 / 卷轴设置 / 海岛商店 / 每日奖励 / 关卡星级结算，1280×720） | `game_ui` | "
        "[六界面商业总览](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_6screens_showcase.png) · "
        "[主界面 HUD](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/screens/01_island_main_hud/island_main_hud_composite.png) · "
        "[海岛商店](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/screens/04_island_shop/island_shop_composite.png) · "
        "[每日奖励](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/screens/05_daily_reward/island_reward_composite.png) · "
        "[关卡胜利](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/screens/06_level_victory/island_victory_composite.png) | "
        "[参考对照总览](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_3screens_showcase.png) · "
        "[16 件基础素材质检表](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/qa_all16_sprites_3backdrops.png) · "
        "[4 件新增素材质检表](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/qa_bonus4_sprites_3backdrops.png) · "
        "[9-Slice 压测表](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_sandstone_stress_sheet.png) | "
        "[StyleDNA JSON](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_sandstone_island_style.json) · "
        "[主界面 PSD](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_hud_7layers.psd) · "
        "[背包 PSD](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_backpack_7layers.psd) · "
        "[设置 PSD](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_settings_7layers.psd) · "
        "[商店 PSD](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_shop_7layers.psd) · "
        "[签到 PSD](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_reward_7layers.psd) · "
        "[结算 PSD](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/tiki_island_victory_7layers.psd) · "
        "[元数据](file:///e:/YYeGame/Github/PhotoCraft/cases/005_tiki_sandstone_island_ui/case_meta.json) | "
        "全 6 屏 **100/100**、WCAG **`>= 7.65:1`**（新增 3 屏 **`8.94:1`**）、9-Slice **`0px` 角误差**、0 重叠、46 个参数化 SVG 皮肤 + 20 件无白边手绘素材 + 6 份真 7 层 PSD |"
    )
    lines = readme.splitlines()
    if any(ln.startswith("| `005` |") for ln in lines):
        out_lines = [row if ln.startswith("| `005` |") else ln for ln in lines]
        readme_path.write_text("\n".join(out_lines) + "\n", encoding="utf-8")
        print("[OK] Updated existing Case 005 row in cases/README.md")
    else:
        anchor_line = "| `004` |"
        out_lines = []
        inserted = False
        for ln in lines:
            out_lines.append(ln)
            if ln.startswith(anchor_line) and not inserted:
                out_lines.append(row)
                inserted = True
        readme_path.write_text("\n".join(out_lines) + "\n", encoding="utf-8")
        print("[OK] Appended Case 005 row to cases/README.md")
    return 0


if __name__ == "__main__":
    sys.exit(main())
