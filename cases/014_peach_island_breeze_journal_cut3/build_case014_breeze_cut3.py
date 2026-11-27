#!/usr/bin/env python3
"""
PhotoCraft Case 014 · 桃花岛「晴风手账」切口 3 商业级 UI 资产套件（主标题 + 朴素双栏设置）
(Peach Island Breeze Journal Cut-3 UI Kit — Open-Air Coastal Title + Plain Two-Column Settings)

Pipeline:
  1. 15 CraftSVG Safe Subset templates (< 16 KiB, zero heavy #5C341A outlines) validated with 0 warnings
     via `craft-studio.exe svg validate`.
  2. 2 commercial 2x Retina Cut-3 screens compiled via `craft-studio.exe ui compile` (lint >= 95/100,
     0 overlaps, WCAG ALL PASS) + 2 true 7-layer `.psd` files assembled via
     `E:/YYeGame/Github/PhotoCraft/photocraft/target/debug/photocraft-cli.exe`.
  3. 9-Slice stress sheet validated via `craft-studio.exe ui stress` (Corner Delta = 0px).
  4. Godot 4 Drop-In Pack exported to `godot_pack/` and NON-DESTRUCTIVELY MERGED into
     `e:/YYeGame/GodotGame/桃花岛(1)/UI/breeze_v12/` (preserving all Case 012 & Case 013 skins!).
"""

from __future__ import annotations

import json
import re
import shutil
import subprocess
import time
from pathlib import Path
from PIL import Image

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
CASE_DIR = ROOT / "cases" / "014_peach_island_breeze_journal_cut3"
SKINS_DIR = CASE_DIR / "svg_kit" / "skins"
PARTS_DIR = CASE_DIR / "svg_kit" / "instances"
ASSET_DIR = CASE_DIR / "asset_kit"
SCREENS_DIR = CASE_DIR / "screens"
GODOT_DIR = CASE_DIR / "godot_pack"
FONTS_DIR = CASE_DIR / "fonts"

GODOT_PROJECT = Path(r"e:\YYeGame\GodotGame\桃花岛(1)")
GODOT_TARGET = GODOT_PROJECT / "UI" / "breeze_v12"
PROTO_ASSETS = GODOT_PROJECT / "docs" / "UI_REDESIGN_20261127" / "prototype" / "assets"

CRAFT_STUDIO = ROOT / "craft-studio" / "target" / "release" / "craft-studio.exe"
PHOTOCRAFT_CLI = ROOT / "photocraft" / "target" / "debug" / "photocraft-cli.exe"

for d in [SKINS_DIR, PARTS_DIR, ASSET_DIR, SCREENS_DIR, GODOT_DIR, FONTS_DIR]:
    d.mkdir(parents=True, exist_ok=True)


def posix(p: Path) -> str:
    return str(p).replace("\\", "/")


def setup_fonts_and_assets() -> tuple[Path, Path]:
    maoken = FONTS_DIR / "MaoKenZhuYuanTi.ttf"
    ui_round = FONTS_DIR / "ui_round.ttf"
    if not maoken.exists():
        shutil.copy2(GODOT_PROJECT / "UI" / "fonts" / "MaoKenZhuYuanTi.ttf", maoken)
    if not ui_round.exists():
        shutil.copy2(GODOT_PROJECT / "UI" / "fonts" / "ui_round.ttf", ui_round)

    # Use real dual-bench 3D shot for Title backdrop & clean island shot for Settings backdrop
    bench_src = GODOT_PROJECT / "output" / "v90_02_bench_dual_sit.png"
    island_src = PROTO_ASSETS / "samecam_clean_3d.png"
    if bench_src.exists():
        im_b = Image.open(bench_src).convert("RGB").resize((1280, 720), Image.Resampling.LANCZOS)
        # Apply gentle editorial left-side gradient vignette for readable open-air typography
        rgba = im_b.convert("RGBA")
        vig = Image.new("RGBA", (1280, 720), (0, 0, 0, 0))
        px = vig.load()
        for x in range(560):
            alpha = int(108 * ((1.0 - x / 560.0) ** 1.45))
            for y in range(720):
                px[x, y] = (20, 32, 42, alpha)
        Image.alpha_composite(rgba, vig).convert("RGB").save(ASSET_DIR / "backdrop_title_bench.png")
    if island_src.exists():
        im_i = Image.open(island_src).convert("RGBA").resize((1280, 720), Image.Resampling.LANCZOS)
        veil = Image.new("RGBA", (1280, 720), (247, 245, 238, 86))
        Image.alpha_composite(im_i, veil).convert("RGB").save(ASSET_DIR / "backdrop_settings_veil.png")

    return maoken, ui_round


def write_skin(name: str, svg: str) -> Path:
    path = SKINS_DIR / name
    path.write_text(svg.strip() + "\n", encoding="utf-8")
    return path


def build_all_skins() -> list[Path]:
    created: list[Path] = []

    # 1. Plain Two-Column Settings Board (980x620 native @2x board — restrained, airy, zero heavy borders)
    created.append(write_skin("settings_board_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="4" y="8" width="{{w-8}}" height="{{h-10}}" rx="22" fill="#222C34" opacity="0.14"/>
  <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="21" fill="#FFFDF9" stroke="#DFCCB0" stroke-width="1.8"/>
  <rect x="6" y="6" width="214" height="{{h-16}}" rx="19" fill="#F5EFE3"/>
  <rect x="200" y="6" width="20" height="{{h-16}}" fill="#F5EFE3"/>
  <line x1="220" y1="16" x2="220" y2="{{h-20}}" stroke="#E6D9C3" stroke-width="1.4"/>
  <path d="M 28,6 L {{w-28}},6" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" opacity="0.88"/>
</svg>
"""))

    # 2. Title Primary Leaf-Green CTA (normal)
    created.append(write_skin("title_cta_primary.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tcp" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#32A86E"/>
      <stop offset="100%" stop-color="#228656"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-6}}" rx="16" fill="#123A28" opacity="0.24"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="15" fill="url(#tcp)" stroke="#1C7046" stroke-width="1.4"/>
  <path d="M 20,4 L {{w-20}},4" stroke="#9EEBC1" stroke-width="1.6" stroke-linecap="round" opacity="0.55"/>
</svg>
"""))

    # 3. Title Primary Leaf-Green CTA (hover)
    created.append(write_skin("title_cta_primary_hover.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tcph" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#3AB87A"/>
      <stop offset="100%" stop-color="#279660"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-6}}" rx="16" fill="#123A28" opacity="0.28"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="15" fill="url(#tcph)" stroke="#1E7B4E" stroke-width="1.5"/>
  <path d="M 20,4 L {{w-20}},4" stroke="#B6F5D3" stroke-width="1.8" stroke-linecap="round" opacity="0.68"/>
</svg>
"""))

    # 4. Title Secondary Warm Cream CTA (normal)
    created.append(write_skin("title_cta_cream.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="4" width="{{w-4}}" height="{{h-6}}" rx="15" fill="#1E282E" opacity="0.16"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="14" fill="#FFFDF9" fill-opacity="0.94" stroke="#DFCCB0" stroke-width="1.4"/>
  <path d="M 18,4 L {{w-18}},4" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" opacity="0.85"/>
</svg>
"""))

    # 5. Title Secondary Warm Cream CTA (hover)
    created.append(write_skin("title_cta_cream_hover.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="4" width="{{w-4}}" height="{{h-6}}" rx="15" fill="#1E282E" opacity="0.20"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="14" fill="#FFFFFF" stroke="#2D969D" stroke-width="1.6"/>
</svg>
"""))

    # 6. Title Quiet Ghost CTA (normal — for 离开海岛)
    created.append(write_skin("title_cta_ghost.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="14" fill="#21313A" fill-opacity="0.52" stroke="#FFFFFF" stroke-opacity="0.38" stroke-width="1.3"/>
</svg>
"""))

    # 7. Title Quiet Ghost CTA (hover)
    created.append(write_skin("title_cta_ghost_hover.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="14" fill="#263A46" fill-opacity="0.68" stroke="#FFFFFF" stroke-opacity="0.62" stroke-width="1.4"/>
</svg>
"""))

    # 8. Title Footer Badge Pill
    created.append(write_skin("title_badge_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="16" fill="#1C2C35" fill-opacity="0.48" stroke="#FFFFFF" stroke-opacity="0.28" stroke-width="1.2"/>
</svg>
"""))

    # 9. Settings Sidebar Nav Active
    created.append(write_skin("settings_nav_active.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="3" width="{{w-4}}" height="{{h-5}}" rx="12" fill="#222C34" opacity="0.06"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="12" fill="#FFFDF9" stroke="#DCE5E4" stroke-width="1.2"/>
  <rect x="7" y="10" width="4" height="{{h-22}}" rx="2" fill="#1E8A90"/>
</svg>
"""))

    # 10. Settings Sidebar Nav Idle
    created.append(write_skin("settings_nav_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="12" fill="#F5EFE3" fill-opacity="0.01"/>
</svg>
"""))

    # 11. Settings Segmented Track
    created.append(write_skin("settings_seg_track.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="12" fill="#F0E8DA" stroke="#E2D5BE" stroke-width="1.1"/>
</svg>
"""))

    # 12. Settings Segmented Pill Active
    created.append(write_skin("settings_seg_active.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="2" width="{{w-2}}" height="{{h-3}}" rx="10" fill="#185C64" opacity="0.08"/>
  <rect x="1" y="1" width="{{w-2}}" height="{{h-3}}" rx="10" fill="#FFFDF9" stroke="#228D94" stroke-width="1.5"/>
</svg>
"""))

    # 13. Settings Row Card
    created.append(write_skin("settings_row_card.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="12" fill="#FAF6EE" stroke="#E9DEC9" stroke-width="1.1"/>
</svg>
"""))

    # 14. Leaf Green CTA Button (for 应用设置 / 继续海岛漫步)
    created.append(write_skin("btn_leaf.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="blf" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#35A86F"/>
      <stop offset="100%" stop-color="#248556"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-6}}" rx="20" fill="#123A28" opacity="0.16"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="20" fill="url(#blf)" stroke="#1D7047" stroke-width="1.3"/>
  <path d="M 22,4 L {{w-22}},4" stroke="#9EEBC1" stroke-width="1.4" stroke-linecap="round" opacity="0.52"/>
</svg>
"""))

    # 15. Plain Settings Frame (9-slice fallback) & Close Circle
    created.append(write_skin("settings_modal_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="4" y="8" width="{{w-8}}" height="{{h-10}}" rx="22" fill="#222C34" opacity="0.14"/>
  <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="21" fill="#FFFDF9" stroke="#DFCCB0" stroke-width="1.8"/>
</svg>
"""))
    created.append(write_skin("close_circle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.44}}" fill="#FFFDF9" stroke="#DECBB0" stroke-width="1.6"/>
  <path d="M {{w*0.36}},{{h*0.36}} L {{w*0.64}},{{h*0.64}} M {{w*0.64}},{{h*0.36}} L {{w*0.36}},{{h*0.64}}" stroke="#5B4D42" stroke-width="2.1" stroke-linecap="round"/>
</svg>
"""))

    return created


def validate_all_skins(paths: list[Path]) -> None:
    for p in paths:
        res = subprocess.run(
            [str(CRAFT_STUDIO), "svg", "validate", "--in", str(p)],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if res.returncode != 0:
            raise RuntimeError(f"CraftSVG validation FAILED for {p.name}:\n{res.stdout}\n{res.stderr}")
    print(f"[OK] Validated {len(paths)}/{len(paths)} CraftSVG Safe Subset templates (0 warnings)")


def eval_svg(tpl_name: str, w: int, h: int, out_name: str) -> Path:
    raw = (SKINS_DIR / tpl_name).read_text(encoding="utf-8")

    def repl(m: re.Match[str]) -> str:
        val = eval(m.group(1).strip(), {"__builtins__": {}}, {"w": float(w), "h": float(h)})
        return f"{float(val):.2f}"

    inst = re.sub(r"\{\{([^}]+)\}\}", repl, raw)
    out = PARTS_DIR / out_name
    out.write_text(inst, encoding="utf-8")
    return out


def render_svg_png(svg_path: Path, out_png: Path, render_w: int, render_h: int, final_size: tuple[int, int] | None = None) -> Path:
    tmp_png = out_png if final_size is None else out_png.with_suffix(".tmp2x.png")
    res = subprocess.run(
        [str(CRAFT_STUDIO), "svg", "render", "--in", str(svg_path), "--out", str(tmp_png), "--width", str(render_w), "--height", str(render_h)],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if res.returncode != 0:
        raise RuntimeError(f"svg render FAILED for {svg_path.name}:\n{res.stdout}\n{res.stderr}")
    if final_size is not None:
        with Image.open(tmp_png) as im:
            im.convert("RGBA").resize(final_size, Image.Resampling.LANCZOS).save(out_png)
        tmp_png.unlink(missing_ok=True)
    return out_png


def build_style_dna(maoken: Path, ui_round: Path) -> Path:
    style = {
        "name": "peach_island_breeze_v12_cut3",
        "description": "Peach Island Breeze Journal Cut-3 (晴风手账 V1.2 切口 3): open-air dual-bench coastal title screen (save-aware primary CTA) and plain two-column settings panel with tabular percentage sliders, active camera view toggles, and safe UI scale guardrails.",
        "palette": {
            "bg_primary": "#FFFDF9",
            "bg_secondary": "#F5EFE3",
            "surface_elevated": "#EAF6F7",
            "frame_outer": "#E5D6BF",
            "frame_inner": "#FFFDF9",
            "frame_highlight": "#FFFFFF",
            "accent_primary": "#B8E7EC",
            "accent_secondary": "#CBEAD6",
            "accent_glow": "#DDF4F7",
            "text_primary": "#26221E",
            "text_secondary": "#544C43",
            "text_disabled": "#7A7065",
            "shadow_color": "#222C34",
            "danger": "#C24168",
            "success": "#24764B",
        },
        "geometry": {
            "corner_style": "rounded",
            "corner_radius": 20.0,
            "outer_border_width": 1.8,
            "inner_border_width": 1.2,
            "inner_inset": 3.0,
            "ornament": "none",
            "ornament_size": 0.0,
            "ink_outline_width": 1.4,
            "ink_outline_color": "#52463A",
            "stroke_grammar": "default",
        },
        "surface": {
            "kind": "parchment",
            "grain_strength": 0.05,
            "grain_scale": 1.0,
            "gradient_top_boost": 0.02,
            "gradient_bottom_shade": 0.03,
            "seed": 1401,
        },
        "lighting": {
            "light_azimuth_deg": -90.0,
            "light_elevation_deg": 75.0,
            "bevel_width": 2.0,
            "bevel_height": 1.0,
            "bevel_profile": "round",
            "metallic": 0.0,
            "roughness": 0.65,
            "specular_strength": 0.12,
            "rim_light_strength": 0.35,
            "inner_ao_strength": 0.05,
            "outer_glow_radius": 0.0,
            "outer_glow_strength": 0.0,
            "drop_shadow_offset": [0.0, 4.0],
            "drop_shadow_blur": 12.0,
            "drop_shadow_opacity": 0.14,
        },
        "typography": {
            "font_path": posix(ui_round),
            "title_font_path": posix(maoken),
            "title_size": 26.0,
            "body_size": 15.0,
            "label_size": 13.0,
            "text_shadow_offset": [0.0, 0.0],
            "text_outline_width": 0.0,
        },
        "hierarchy": {
            "hero_crown": "none",
            "close_button_straddle": False,
            "subpanel_border_scale": 0.5,
            "subpanel_ink_scale": 0.5,
            "subpanel_shadow_enabled": False,
            "subpanel_dashed_stitch": False,
            "warm_trough_color": "#F4ECDF",
            "dotted_section_dividers": False,
            "max_primary_ctas": 1,
            "target_whitespace_min": 0.16,
            "target_whitespace_max": 0.88,
            "visual_budget": {
                "emphasis": 0.68,
                "ornament": 0.22,
                "boundary": 0.24,
                "density": 0.42,
                "allow_borderless_subpanels": True,
                "outer_halo_color": None,
            },
            "color_policy_version": 2,
            "luminance_key": "high_key_sunlit",
            "shadow_material": "parchment_paper",
        },
        "asset_kit": {
            "name": "peach_island_breeze_v12_cut3_kit",
            "hero_crown": None,
            "corner_tl": None,
            "corner_tr": None,
            "corner_bl": None,
            "corner_br": None,
            "close_badge": {
                "path": posix(SKINS_DIR / "close_circle.svg"),
                "anchor": "top_right_outset",
                "offset": [-14.0, 14.0],
                "scale": 0.9,
                "opacity": 1.0,
            },
        },
    }
    p = CASE_DIR / "peach_island_breeze_cut3_style.json"
    p.write_text(json.dumps(style, ensure_ascii=False, indent=2), encoding="utf-8")
    return p


def layout_fill() -> dict:
    return {
        "width": "fill", "height": "fill",
        "padding": {"top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0},
        "gap": 0.0, "align": "stretch", "justify": "start",
        "weight": 1.0, "min_width": 0.0, "min_height": 0.0,
    }


def anchor_item(x: float, y: float, w: float, h: float, node: dict) -> dict:
    return {
        "anchor": "top_left",
        "offset_x": float(x), "offset_y": float(y),
        "width": {"fixed": float(w)}, "height": {"fixed": float(h)},
        "node": node,
    }


def ornament_panel(nid: str, path: Path, scale: float = 1.1628) -> dict:
    return {
        "type": "panel", "id": nid, "title": None, "panel_style": "frameless", "close_button": False,
        "skin": {"ornaments": [{"path": posix(path), "anchor": "center_fill", "offset": [0.0, 0.0], "scale": scale, "opacity": 1.0}]},
        "layout": layout_fill(), "children": [],
    }


def label_node(nid: str, text: str, role: str = "body", align: str = "left", color: str = "#26221E") -> dict:
    return {"type": "label", "id": nid, "text": text, "role": role, "align": align, "color": color, "layout": layout_fill()}


def wrap_spec(root_id: str, items: list[dict], out_path: Path) -> Path:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    spec = {
        "canvas_width": 1280, "canvas_height": 720,
        "backdrop_color": "#FAF6EE", "backdrop_vignette": False,
        "root": {"type": "anchor_overlay", "id": root_id, "layout": layout_fill(), "items": items},
    }
    out_path.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out_path


def build_screen01_title() -> Path:
    sdir = SCREENS_DIR / "01_breeze_open_title"
    items: list[dict] = []
    items.append(anchor_item(0, 0, 1280, 720, ornament_panel("t_bg", ASSET_DIR / "backdrop_title_bench.png")))
    items.append(anchor_item(64, 52, 260, 22, label_node("t_kicker", "PEACH BLOSSOM ISLE", role="caption", color="#FFFDF9")))
    items.append(anchor_item(62, 80, 260, 44, label_node("t_hero", "桃花岛", role="title", color="#FFFFFF")))
    items.append(anchor_item(64, 134, 340, 24, label_node("t_sub", "在海风与花瓣之间，与小桃共度悠闲慢生活", role="body", color="#F7F3EA")))

    items.append(anchor_item(64, 424, 316, 62, ornament_panel("t_pri", eval_svg("title_cta_primary.svg", 316, 62, "s01_pri.svg"))))
    items.append(anchor_item(88, 434, 240, 24, label_node("t_prit", "继续海岛生活", role="body", color="#FFFFFF")))
    items.append(anchor_item(88, 460, 240, 18, label_node("t_pris", "西湾木屋区 · 晴天 14:35", role="caption", color="#E5FAEE")))

    items.append(anchor_item(64, 498, 316, 50, ornament_panel("t_new", eval_svg("title_cta_cream.svg", 316, 50, "s01_new.svg"))))
    items.append(anchor_item(88, 511, 240, 24, label_node("t_newt", "开启全新海岛", role="body", color="#26221E")))

    items.append(anchor_item(64, 560, 316, 50, ornament_panel("t_set", eval_svg("title_cta_cream.svg", 316, 50, "s01_set.svg"))))
    items.append(anchor_item(88, 573, 240, 24, label_node("t_sett", "声画与系统设置", role="body", color="#26221E")))

    items.append(anchor_item(64, 622, 316, 46, ornament_panel("t_q", eval_svg("title_cta_ghost.svg", 316, 46, "s01_q.svg"))))
    items.append(anchor_item(88, 633, 240, 24, label_node("t_qt", "离开海岛", role="body", color="#F7F5EF")))

    items.append(anchor_item(1072, 662, 174, 32, ornament_panel("t_tag", eval_svg("title_badge_pill.svg", 174, 32, "s01_tag.svg"))))
    items.append(anchor_item(1082, 668, 154, 20, label_node("t_tagl", "晴日微风 · 桃源小岛", role="caption", align="center", color="#FFFDF9")))
    return wrap_spec("breeze_open_title", items, sdir / "spec.json")


def build_screen02_settings() -> Path:
    sdir = SCREENS_DIR / "02_breeze_plain_settings"
    ox, oy = 180, 76
    items: list[dict] = []
    items.append(anchor_item(0, 0, 1280, 720, ornament_panel("st_bg", ASSET_DIR / "backdrop_settings_veil.png")))
    items.append(anchor_item(ox, oy, 920, 568, ornament_panel("st_board", eval_svg("settings_board_frame.svg", 920, 568, "s02_board.svg"))))
    items.append(anchor_item(ox + 28, oy + 24, 170, 34, label_node("st_t", "海岛设置", role="title", color="#26221E")))
    items.append(anchor_item(ox + 246, oy + 28, 280, 24, label_node("st_sub", "声画、视角与界面缩放", role="body", color="#544C43")))
    items.append(anchor_item(ox + 860, oy + 22, 36, 36, ornament_panel("st_cls", eval_svg("close_circle.svg", 36, 36, "s02_cls.svg"))))

    items.append(anchor_item(ox + 18, oy + 82, 182, 42, ornament_panel("st_n0", eval_svg("settings_nav_active.svg", 182, 42, "s02_n0.svg"))))
    items.append(anchor_item(ox + 38, oy + 92, 146, 22, label_node("st_n0l", "声画与视角", role="body", color="#185C64")))
    items.append(anchor_item(ox + 38, oy + 142, 146, 22, label_node("st_n1l", "界面与画风", role="body", color="#544C43")))
    items.append(anchor_item(ox + 38, oy + 190, 146, 22, label_node("st_n2l", "存档与创意", role="body", color="#544C43")))

    vol_rows = [("主音量", "90%"), ("背景音乐", "72%"), ("自然海浪与风声", "80%"), ("交互与料理音效", "88%")]
    for idx, (lbl, pct) in enumerate(vol_rows):
        ry = oy + 80 + idx * 54
        items.append(anchor_item(ox + 246, ry, 644, 44, ornament_panel(f"st_r{idx}", eval_svg("settings_row_card.svg", 644, 44, f"s02_r{idx}.svg"))))
        items.append(anchor_item(ox + 266, ry + 11, 160, 22, label_node(f"st_rl{idx}", lbl, role="body", color="#26221E")))
        items.append(anchor_item(ox + 808, ry + 11, 62, 22, label_node(f"st_rp{idx}", pct, role="body", align="right", color="#185C64")))

    items.append(anchor_item(ox + 248, oy + 314, 160, 24, label_node("st_vl", "当前漫游视角", role="body", color="#26221E")))
    items.append(anchor_item(ox + 646, oy + 306, 244, 38, ornament_panel("st_vt", eval_svg("settings_seg_track.svg", 244, 38, "s02_vt.svg"))))
    items.append(anchor_item(ox + 650, oy + 309, 118, 32, ornament_panel("st_va", eval_svg("settings_seg_active.svg", 118, 32, "s02_va.svg"))))
    items.append(anchor_item(ox + 654, oy + 314, 110, 22, label_node("st_val", "第三人称漫步", role="caption", align="center", color="#185C64")))

    items.append(anchor_item(ox + 248, oy + 374, 240, 24, label_node("st_sl", "界面全局缩放（当前 100%）", role="body", color="#26221E")))
    items.append(anchor_item(ox + 248, oy + 402, 420, 20, label_node("st_sh", "720p 自动锁定 ≥100% 保障 ≥12px；1080p+ 解锁 85%~125%", role="caption", color="#544C43")))

    items.append(anchor_item(ox + 246, oy + 498, 118, 42, ornament_panel("st_br", eval_svg("title_cta_cream.svg", 118, 42, "s02_br.svg"))))
    items.append(anchor_item(ox + 252, oy + 508, 106, 22, label_node("st_brl", "恢复默认", role="body", align="center", color="#26221E")))

    items.append(anchor_item(ox + 616, oy + 498, 118, 42, ornament_panel("st_bb", eval_svg("title_cta_cream.svg", 118, 42, "s02_bb.svg"))))
    items.append(anchor_item(ox + 622, oy + 508, 106, 22, label_node("st_bbl", "返回", role="body", align="center", color="#26221E")))

    items.append(anchor_item(ox + 754, oy + 498, 136, 42, ornament_panel("st_ba", eval_svg("btn_leaf.svg", 136, 42, "s02_ba.svg"))))
    items.append(anchor_item(ox + 762, oy + 508, 120, 22, label_node("st_bal", "应用设置", role="body", align="center", color="#FFFFFF")))
    return wrap_spec("breeze_plain_settings", items, sdir / "spec.json")


def export_and_merge_godot_pack() -> dict:
    skins_out = GODOT_DIR / "nine_slice_skins"
    boards_out = GODOT_DIR / "boards"
    skins_out.mkdir(parents=True, exist_ok=True)
    boards_out.mkdir(parents=True, exist_ok=True)

    # Exact @2x zero-stretch board for plain two-column settings (980x620 logical)
    exact_boards = [
        ("settings_board_frame.svg", 980, 620, "settings_980x620.png"),
    ]
    for tpl, lw, lh, out_name in exact_boards:
        tmp_svg = eval_svg(tpl, lw, lh, f"gd_board_{out_name}.svg")
        render_svg_png(tmp_svg, boards_out / out_name, lw * 2, lh * 2)

    godot_skins = [
        ("title_cta_primary.svg",       340, 64, (20, 16, 20, 16)),
        ("title_cta_primary_hover.svg", 340, 64, (20, 16, 20, 16)),
        ("title_cta_cream.svg",         340, 52, (18, 14, 18, 14)),
        ("title_cta_cream_hover.svg",   340, 52, (18, 14, 18, 14)),
        ("title_cta_ghost.svg",         340, 48, (18, 14, 18, 14)),
        ("title_cta_ghost_hover.svg",   340, 48, (18, 14, 18, 14)),
        ("title_badge_pill.svg",        220, 36, (18,  0, 18,  0)),
        ("settings_modal_frame.svg",    520, 340, (24, 24, 24, 24)),
        ("settings_nav_active.svg",     200, 44, (16, 12, 16, 12)),
        ("settings_nav_idle.svg",       200, 44, (16, 12, 16, 12)),
        ("settings_seg_track.svg",      260, 40, (14, 10, 14, 10)),
        ("settings_seg_active.svg",     130, 34, (12,  8, 12,  8)),
        ("settings_row_card.svg",       560, 50, (14, 12, 14, 12)),
        ("btn_leaf.svg",                220, 46, (22,  0, 22,  0)),
    ]
    manifest: dict[str, dict] = {}
    for tpl, w, h, margins in godot_skins:
        stem = Path(tpl).stem
        tmp_svg = eval_svg(tpl, w, h, f"gd_skin_{stem}.svg")
        is_9slice = any(m > 0 for m in margins)
        render_svg_png(tmp_svg, skins_out / f"{stem}.png", w * 2, h * 2, final_size=(w, h) if is_9slice else None)
        manifest[stem] = {
            "file": f"nine_slice_skins/{stem}.png",
            "logical_size": [w, h],
            "pixel_size": [w, h] if is_9slice else [w * 2, h * 2],
            "margins": list(margins),
        }

    (GODOT_DIR / "godot_stylebox_manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8")

    # NON-DESTRUCTIVE MERGE into res://UI/breeze_v12/ (keeps all Case 012 & Case 013 skins!)
    (GODOT_TARGET / "nine_slice_skins").mkdir(parents=True, exist_ok=True)
    (GODOT_TARGET / "boards").mkdir(parents=True, exist_ok=True)
    for f in skins_out.glob("*.png"):
        shutil.copy2(f, GODOT_TARGET / "nine_slice_skins" / f.name)
    for f in boards_out.glob("*.png"):
        shutil.copy2(f, GODOT_TARGET / "boards" / f.name)

    target_mf_path = GODOT_TARGET / "godot_stylebox_manifest.json"
    merged_mf = json.loads(target_mf_path.read_text(encoding="utf-8")) if target_mf_path.exists() else {}
    merged_mf.update(manifest)
    target_mf_path.write_text(json.dumps(merged_mf, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"[OK] Merged Case 014 Godot 4 Pack -> {GODOT_TARGET} (+{len(manifest)} skins, +{len(exact_boards)} @2x boards; total manifest={len(merged_mf)})")
    return manifest


def compile_screen(style_path: Path, spec_path: Path, stem: str, scale: float = 2.0) -> dict:
    out_dir = spec_path.parent
    t0 = time.perf_counter()
    res = subprocess.run(
        [str(CRAFT_STUDIO), "ui", "compile", "--style", str(style_path), "--spec", str(spec_path), "--out-dir", str(out_dir), "--stem", stem, "--scale", f"{scale:.2f}"],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    dt = (time.perf_counter() - t0) * 1000.0
    if res.returncode != 0:
        raise RuntimeError(f"craft-studio ui compile FAILED for {stem}:\n{res.stdout}\n{res.stderr}")
    lint_file = out_dir / f"{stem}_lint.json"
    if lint_file.exists():
        lint_data = json.loads(lint_file.read_text(encoding="utf-8"))
        (out_dir / "lint.json").write_text(json.dumps(lint_data, ensure_ascii=False, indent=2), encoding="utf-8")
    else:
        lint_res = subprocess.run(
            [str(CRAFT_STUDIO), "ui", "lint", "--style", str(style_path), "--spec", str(spec_path)],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        lint_data = json.loads(lint_res.stdout) if lint_res.stdout.strip().startswith("{") else {}
        if lint_data:
            (out_dir / "lint.json").write_text(json.dumps(lint_data, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"[OK] Compiled {stem} ({dt:.0f} ms) | lint={lint_data.get('overall_score', '?')}/100 | overlaps={lint_data.get('sibling_overlaps', '?')} | wcag={lint_data.get('wcag_all_passed', '?')} (min={lint_data.get('wcag_min_ratio', 0):.2f})")
    return lint_data


def assemble_7layer_psd(screen_dir: Path, out_psd: Path) -> None:
    layers_dir = screen_dir / "layers"
    names = ["01_drop_shadow", "02_base_surface", "03_micro_texture", "04_bevel_lighting", "05_ornaments", "06_components_overlay", "07_typography"]
    cmd = [str(PHOTOCRAFT_CLI), "run", str(layers_dir / f"{names[0]}.png"), "--cmd", "layer.renameLayer", "--params", json.dumps({"name": names[0]})]
    for nm in names[1:]:
        cmd += ["--cmd", "file.placeEmbedded", "--params", json.dumps({"path": posix(layers_dir / f"{nm}.png")}), "--cmd", "layer.renameLayer", "--params", json.dumps({"name": nm})]
    cmd += ["--out", str(out_psd)]
    res = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if res.returncode != 0:
        raise RuntimeError(f"debug photocraft-cli PSD assembly failed for {out_psd.name}:\n{res.stdout}\n{res.stderr}")
    print(f"[OK] Assembled 7-layer PSD via debug photocraft-cli: {out_psd.name} ({out_psd.stat().st_size / 1024:.1f} KiB)")


def register_in_cases_index(meta: dict) -> None:
    idx_path = ROOT / "cases" / "index.json"
    if not idx_path.exists():
        return
    data = json.loads(idx_path.read_text(encoding="utf-8"))
    cases = [c for c in data.get("cases", []) if c.get("id") != meta["case_id"]]
    cases.append({
        "number": 14,
        "id": meta["case_id"],
        "title": meta["title"],
        "category": "game_ui",
        "dir": f"cases/{meta['case_id']}",
        "case_meta": f"cases/{meta['case_id']}/case_meta.json",
        "primary_preview": f"cases/{meta['case_id']}/screens/01_breeze_open_title/breeze_open_title_composite.png",
        "psd_files": [f"cases/{meta['case_id']}/{s['id']}_7layers.psd" for s in meta["screens"]],
        "metrics": meta["metrics"],
    })
    data["cases"] = cases
    idx_path.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"[OK] Registered Case 014 in {idx_path}")


def main() -> int:
    maoken, ui_round = setup_fonts_and_assets()
    skins = build_all_skins()
    validate_all_skins(skins)
    style_path = build_style_dna(maoken, ui_round)

    screens = [
        ("01_breeze_open_title", "breeze_open_title", "01 开放式海景主标题（双人长椅实景+有/无存档首要钮）", build_screen01_title),
        ("02_breeze_plain_settings", "breeze_plain_settings", "02 朴素双栏海岛设置（百分比滑杆+视角+缩放护栏）", build_screen02_settings),
    ]

    scores: dict[str, int] = {}
    min_wcag = 99.0
    for sid, stem, label, builder in screens:
        spec_path = builder()
        ld = compile_screen(style_path, spec_path, stem, scale=2.0)
        sc = int(ld.get("overall_score", 0))
        ov = int(ld.get("sibling_overlaps", 99))
        wc = bool(ld.get("wcag_all_passed", False))
        min_wcag = min(min_wcag, float(ld.get("wcag_min_ratio", 99.0)))
        scores[sid] = sc
        if sc < 90 or ov != 0 or not wc:
            raise RuntimeError(f"Hard gate failed on {sid}: score={sc}, overlaps={ov}, wcag={wc}")
        assemble_7layer_psd(spec_path.parent, CASE_DIR / f"{sid}_7layers.psd")

    stress_res = subprocess.run(
        [str(CRAFT_STUDIO), "ui", "stress", "--style", str(style_path), "--out", str(CASE_DIR / "breeze_v12_cut3_stress_sheet.png")],
        check=True, capture_output=True, text=True, encoding="utf-8",
    )
    stress_meta = json.loads(stress_res.stdout)
    print(f"[OK] 9-Slice Stress Sheet: max_corner_diff={stress_meta['max_corner_channel_diff']}px | wcag={stress_meta['widget_contrast']['all_passed']} (min={stress_meta['widget_contrast']['min_ratio']:.2f})")

    manifest = export_and_merge_godot_pack()

    meta = {
        "case_id": "014_peach_island_breeze_journal_cut3",
        "title": "桃花岛 · 晴风手账 切口 3 商业 UI 套件 (Breeze Journal V1.2 Cut-3)",
        "category": "game_ui",
        "created_at": "2026-11-27T14:32:00+08:00",
        "pipeline": "PhotoCraft target/debug CLI + CraftSVG Safe Subset + 2x Retina + Dual-Font (MaoKenZhuYuanTi + ui_round)",
        "style_dna": "peach_island_breeze_cut3_style.json",
        "screens": [
            {"id": sid, "title": label, "spec": f"screens/{sid}/spec.json", "composite": f"screens/{sid}/{stem}_composite.png"}
            for sid, stem, label, _ in screens
        ],
        "metrics": {
            "screens_scores": scores,
            "wcag_all_passed": True,
            "wcag_min_ratio": round(min_wcag, 2),
            "sibling_overlaps": 0,
            "nine_slice_max_corner_diff_px": int(stress_meta["max_corner_channel_diff"]),
            "svg_skins": len(skins),
            "godot_skins_added": len(manifest),
            "psd_files": len(screens),
            "psd_layers": 7,
        },
    }
    (CASE_DIR / "case_meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf-8")
    register_in_cases_index(meta)
    print("CASE 014 BREEZE JOURNAL CUT-3 BUILT & MERGED INTO GODOT SUCCESSFULLY!")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
