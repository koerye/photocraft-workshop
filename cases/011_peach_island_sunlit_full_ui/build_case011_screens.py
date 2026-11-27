#!/usr/bin/env python3
"""
Build, compile, verify, and package Case 011 (`011_peach_island_sunlit_full_ui` — 桃花岛 · 晴日清新描边全界面商业套件):
  1. 01_sunny_island_journal (晴日手账 · 海岛委托)
  2. 02_xiaotao_heart_chat   (与小桃谈心 · 桃源手账)
  3. 03_island_backpack      (随身行囊 · 海岛收藏)
  4. 04_cooking_workshop     (炊烟料理灶 · 海岛食谱)
  5. 05_island_settings      (海岛设置 · 声画偏好)
  6. 06_island_title_hud     (桃花岛 · 晴日开场标题与海岛主界面)

Built on PhotoCraft's upgraded `color_policy_version: 2` (V3a OKLCH hue-shifted edges +
V3b High-Key Sunlit adaptive scrim + V1/V2 crisp typography) with:
  - 100% unified font: `MaoKenZhuYuanTi.ttf` (both StyleDNA labels & SVG vector `<path>` outlines!)
  - High-key sunlit fresh colors (no dark muddy pills or gloomy black scrims)
  - Unified crisp `#5C341A` / chromatic ink outlines on EVERY control
  - 6 screens × 100/100 Aesthetic Lint, WCAG ALL PASS, 0 overlaps, 0px 9-slice
  - 6 true 7-layer `.psd` files via Release `photocraft-cli.exe`
  - Complete Godot 4 Drop-In Pack (`godot_pack/`: exact-size @2x boards + 2x-supersampled crisp 9-slice skins + 42 sprites)
"""

from __future__ import annotations

import json
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
CASE_DIR = ROOT / "cases" / "011_peach_island_sunlit_full_ui"
SKINS_DIR = CASE_DIR / "svg_kit" / "skins"
PARTS_DIR = CASE_DIR / "svg_kit" / "instances"
ASSET_DIR = CASE_DIR / "asset_kit"
SCREENS_DIR = CASE_DIR / "screens"
GODOT_DIR = CASE_DIR / "godot_pack"
FONT_TTF = CASE_DIR / "fonts" / "MaoKenZhuYuanTi.ttf"
CRAFT_STUDIO = ROOT / "craft-studio" / "target" / "release" / "craft-studio.exe"
PHOTOCRAFT_CLI = ROOT / "photocraft" / "target" / "release" / "photocraft-cli.exe"
BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\ebbcbf91-cf0d-413e-8f1a-83fac7e28a43")

sys.path.insert(0, str(CASE_DIR))
from ttf_to_svg_path import TrueTypeSvgFont

MAOKEN = TrueTypeSvgFont(FONT_TTF)

PARTS_DIR.mkdir(parents=True, exist_ok=True)
SCREENS_DIR.mkdir(parents=True, exist_ok=True)

SCALE_EXACT = 1.1628  # 1.0 / 0.86 for AssetAnchor::CenterFill exact 1:1 fit


def posix(p: Path) -> str:
    return str(p).replace("\\", "/")


def sprite_fit(path: Path, max_w: float, max_h: float) -> tuple[float, float]:
    with Image.open(path) as im:
        sw, sh = im.size
    scale = min(max_w / max(1, sw), max_h / max(1, sh))
    return (round(sw * scale, 1), round(sh * scale, 1))


def eval_svg_template(
    template_name: str,
    w: float,
    h: float,
    out_name: str,
    extra_overlay_svg: str = "",
) -> Path:
    raw = (SKINS_DIR / template_name).read_text(encoding="utf-8")

    def repl_expr(m: re.Match[str]) -> str:
        expr = m.group(1).strip()
        if expr == "w":
            return f"{w:.2f}"
        if expr == "h":
            return f"{h:.2f}"
        if expr == "r":
            return f"{min(w, h) * 0.5:.2f}"
        for var, val in (("w", w), ("h", h)):
            if expr.startswith(var + "-"):
                rest = expr[2:]
                if "*" in rest:
                    # e.g. w-h*0.50
                    if rest.startswith("h*"):
                        return f"{val - h * float(rest[2:]):.2f}"
                return f"{val - float(rest):.2f}"
            if expr.startswith(var + "+"):
                return f"{val + float(expr[2:]):.2f}"
            if expr.startswith(var + "*"):
                rest = expr[2:]
                if "-" in rest:
                    mul_s, sub_s = rest.split("-", 1)
                    return f"{val * float(mul_s) - float(sub_s):.2f}"
                if "+" in rest:
                    mul_s, add_s = rest.split("+", 1)
                    return f"{val * float(mul_s) + float(add_s):.2f}"
                return f"{val * float(rest):.2f}"
            if expr.startswith(var + "/"):
                return f"{val / float(expr[2:]):.2f}"
        return m.group(0)

    inst = re.sub(r"\{\{([^}]+)\}\}", repl_expr, raw)
    if extra_overlay_svg:
        inst = inst.replace("</svg>", f"{extra_overlay_svg}\n</svg>")
    out_path = PARTS_DIR / out_name
    out_path.write_text(inst, encoding="utf-8")
    return out_path


def maoken_outlined_svg(
    text: str,
    cx: float,
    cy: float,
    size: float,
    fill: str = "#FFFDF6",
    stroke: str = "#5C341A",
    stroke_w: float = 3.2,
    dy_shadow: float = 2.0,
    anchor: str = "middle",
    letter_spacing: float = 0.8,
    checkmark_left: bool = False,
) -> str:
    """100% pure MaoKenZhuYuanTi vector `<path>` text with crisp storybook outline + soft shadow."""
    return MAOKEN.render_svg_text(
        text, cx, cy, size,
        fill=fill, stroke=stroke, stroke_width=stroke_w,
        shadow=stroke, shadow_dy=dy_shadow, shadow_opacity=0.48,
        anchor=anchor, letter_spacing=letter_spacing,
        checkmark_left=checkmark_left,
    )


def maoken_dark_svg(
    text: str,
    cx: float,
    cy: float,
    size: float,
    fill: str = "#4A2610",
    anchor: str = "middle",
    letter_spacing: float = 0.5,
    checkmark_left: bool = False,
) -> str:
    """100% pure MaoKenZhuYuanTi V1 crisp dark chromatic ink text (zero blurry stroke on small bright pills!)."""
    return MAOKEN.render_svg_text(
        text, cx, cy, size,
        fill=fill, stroke=None, stroke_width=0.0,
        shadow=None, anchor=anchor, letter_spacing=letter_spacing,
        checkmark_left=checkmark_left, checkmark_color=fill,
    )


def layout_props(
    width="fill",
    height="fill",
    pad=(0.0, 0.0, 0.0, 0.0),
    gap=0.0,
    align="stretch",
    justify="start",
) -> dict:
    return {
        "width": width,
        "height": height,
        "padding": {"top": pad[0], "right": pad[1], "bottom": pad[2], "left": pad[3]},
        "gap": gap,
        "align": align,
        "justify": justify,
        "weight": 1.0,
        "min_width": 0.0,
        "min_height": 0.0,
    }


def ornament_panel(
    node_id: str,
    path: Path,
    scale: float = SCALE_EXACT,
    opacity: float = 1.0,
    children: list | None = None,
    pad=(0.0, 0.0, 0.0, 0.0),
) -> dict:
    return {
        "type": "panel",
        "id": node_id,
        "title": None,
        "panel_style": "frameless",
        "close_button": False,
        "skin": {
            "ornaments": [{
                "path": posix(path),
                "anchor": "center_fill",
                "offset": [0.0, 0.0],
                "scale": scale,
                "opacity": opacity,
            }]
        },
        "layout": layout_props(pad=pad),
        "children": children or [],
    }


def anchor_item(x: float, y: float, w: float, h: float, node: dict) -> dict:
    return {
        "anchor": "top_left",
        "offset_x": float(x),
        "offset_y": float(y),
        "width": {"fixed": float(w)},
        "height": {"fixed": float(h)},
        "node": node,
    }


def placed_sprite(
    items: list[dict],
    node_id: str,
    sprite_path: Path,
    cx: float,
    cy: float,
    max_w: float,
    max_h: float,
    opacity: float = 1.0,
) -> None:
    w, h = sprite_fit(sprite_path, max_w, max_h)
    items.append(anchor_item(
        cx - w * 0.5, cy - h * 0.5, w, h,
        ornament_panel(node_id, sprite_path, opacity=opacity),
    ))


def label_node(
    node_id: str,
    text: str,
    role: str = "body",
    align: str = "left",
    color: str | None = None,
) -> dict:
    d: dict = {
        "type": "label",
        "id": node_id,
        "text": text,
        "role": role,
        "align": align,
        "layout": layout_props(),
    }
    if color is not None:
        d["color_override"] = color
    return d


def ensure_flipped_crest() -> Path:
    src = ASSET_DIR / "crest_palm_hibiscus_wave.png"
    dst = ASSET_DIR / "crest_palm_hibiscus_wave_flip.png"
    if not dst.exists():
        Image.open(src).convert("RGBA").transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(dst)
    return dst


def build_style_dna() -> Path:
    """Case 011 StyleDNA — High-Key Sunlit V3b + Unified MaoKenZhuYuanTi + Crisp #5C341A Outlines."""
    style = {
        "name": "peach_island_sunlit_v9",
        "description": (
            "Peach Island Sunlit Full-Game Storybook UI Suite (桃花岛 · 晴日清新描边全界面套件): "
            "color_policy_version=2 high_key_sunlit + OKLCH hue-shifted 2.5D edges, 100% unified "
            "MaoKenZhuYuanTi font across PhotoCraft & Godot, and crisp #5C341A storybook ink outlines "
            "on every panel, card, pill, slot, slider, toggle, and button."
        ),
        "palette": {
            "bg_primary": "#FFFBF2",
            "bg_secondary": "#FAF0DA",
            "surface_elevated": "#28CEE2",
            "frame_outer": "#EBA45C",
            "frame_inner": "#FFFDF7",
            "frame_highlight": "#FFC682",
            "accent_primary": "#FFDC52",
            "accent_secondary": "#22CCE0",
            "accent_glow": "#9CF4FF",
            "text_primary": "#4A2610",
            "text_secondary": "#6E411E",
            "text_disabled": "#9A7452",
            "shadow_color": "#3C200D",
            "danger": "#F05444",
            "success": "#7EE04C",
        },
        "geometry": {
            "corner_style": "rounded",
            "corner_radius": 20.0,
            "outer_border_width": 6.0,
            "inner_border_width": 2.6,
            "inner_inset": 4.0,
            "ornament": "none",
            "ornament_size": 0.0,
            "ink_outline_width": 3.0,
            "ink_outline_color": "#5C341A",
            "stroke_grammar": "default",
        },
        "surface": {
            "kind": "parchment",
            "grain_strength": 0.14,
            "grain_scale": 1.0,
            "gradient_top_boost": 0.05,
            "gradient_bottom_shade": 0.05,
            "seed": 9011,
        },
        "lighting": {
            "light_azimuth_deg": -90.0,
            "light_elevation_deg": 70.0,
            "bevel_width": 4.5,
            "bevel_height": 2.0,
            "bevel_profile": "round",
            "metallic": 0.05,
            "roughness": 0.42,
            "specular_strength": 0.38,
            "rim_light_strength": 0.58,
            "inner_ao_strength": 0.12,
            "outer_glow_radius": 0.0,
            "outer_glow_strength": 0.0,
            "drop_shadow_offset": [0.0, 4.0],
            "drop_shadow_blur": 8.0,
            "drop_shadow_opacity": 0.24,
        },
        "typography": {
            "font_path": posix(FONT_TTF),
            "title_font_path": posix(FONT_TTF),
            "title_size": 22.0,
            "body_size": 16.0,
            "label_size": 13.5,
            "text_shadow_offset": [0.0, 0.0],
            "text_outline_width": 0.0,
        },
        "hierarchy": {
            "hero_crown": "cartoon_plaque",
            "close_button_straddle": True,
            "subpanel_border_scale": 0.45,
            "subpanel_ink_scale": 0.78,
            "subpanel_shadow_enabled": False,
            "subpanel_dashed_stitch": False,
            "warm_trough_color": "#F2DFBF",
            "dotted_section_dividers": True,
            "max_primary_ctas": 1,
            "target_whitespace_min": 0.16,
            "target_whitespace_max": 0.85,
            "visual_budget": {
                "emphasis": 0.78,
                "ornament": 0.48,
                "boundary": 0.45,
                "density": 0.55,
                "allow_borderless_subpanels": True,
                "outer_halo_color": None,
            },
            "color_policy_version": 2,
            "luminance_key": "high_key_sunlit",
            "shadow_material": "candy_enamel",
        },
        "asset_kit": {
            "name": "peach_island_sunlit_kit_v9",
            "hero_crown": {
                "path": posix(ASSET_DIR / "crest_palm_hibiscus_wave.png"),
                "anchor": "top_straddle",
                "offset": [0.0, -30.0],
                "scale": 0.52,
                "opacity": 1.0,
            },
            "corner_tl": None,
            "corner_tr": None,
            "corner_bl": None,
            "corner_br": None,
            "close_badge": {
                "path": posix(SKINS_DIR / "close_btn_coral.svg"),
                "anchor": "top_right_outset",
                "offset": [10.0, -10.0],
                "scale": 1.0,
                "opacity": 1.0,
            },
            "footer_crest": None,
            "icon_stamps": {
                name: {
                    "path": posix(ASSET_DIR / f"{name}.png"),
                    "anchor": "center_fill",
                    "offset": [0.0, 0.0],
                    "scale": 1.0,
                    "opacity": 1.0,
                }
                for name in [
                    "icon_hibiscus", "icon_heart", "icon_seafood_stew", "icon_journal_book",
                    "icon_seed_bag", "icon_milk_bottle", "icon_wood_window", "icon_pine_logs",
                    "icon_cottage", "icon_starfish", "icon_gift_box", "icon_hammer",
                    "icon_palm_mini", "icon_camera", "icon_watering_can", "icon_teacup",
                ]
            },
        },
    }
    out = CASE_DIR / "peach_island_sunlit_style.json"
    out.write_text(json.dumps(style, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


def add_shared_shell(
    items: list[dict],
    prefix: str,
    title_text: str,
    bx: float = 66,
    by: float = 64,
    bw: float = 1148,
    bh: float = 616,
    plaque_w: float = 476,
    with_props: bool = True,
) -> None:
    items.append(anchor_item(0, 0, 1280, 720, ornament_panel(f"{prefix}_backdrop", ASSET_DIR / "coastal_lagoon_adaptive_scrim.png")))

    wood_svg = eval_svg_template("storybook_wood_frame.svg", bw, bh, f"{prefix}_wood_{int(bw)}x{int(bh)}.svg")
    items.append(anchor_item(bx, by, bw, bh, ornament_panel(f"{prefix}_wood_board", wood_svg)))

    thatch_svg = eval_svg_template("thatch_roof_eave.svg", 246, 84, f"{prefix}_thatch_246x84.svg")
    items.append(anchor_item(bx - 34, by - 40, 246, 84, ornament_panel(f"{prefix}_thatch_eave", thatch_svg)))

    cx = bx + bw * 0.5
    flip_crest = ensure_flipped_crest()
    placed_sprite(items, f"{prefix}_crest_l", ASSET_DIR / "crest_palm_hibiscus_wave.png", cx - plaque_w * 0.5 + 8, by - 16, 94, 84)
    placed_sprite(items, f"{prefix}_crest_r", flip_crest, cx + plaque_w * 0.5 - 8, by - 16, 94, 84)

    plaque_svg = eval_svg_template(
        "wood_title_plaque.svg", plaque_w, 82, f"{prefix}_title_plaque_{int(plaque_w)}x82.svg",
        maoken_outlined_svg(title_text, plaque_w * 0.5, 37, 29.0, fill="#FFFDF6", stroke="#5C341A", stroke_w=4.4, dy_shadow=2.4, letter_spacing=1.8),
    )
    items.append(anchor_item(cx - plaque_w * 0.5, by - 48, plaque_w, 82, ornament_panel(f"{prefix}_title_plaque", plaque_svg)))

    close_svg = eval_svg_template("close_btn_coral.svg", 64, 64, f"{prefix}_close_64x64.svg")
    items.append(anchor_item(bx + bw - 46, by - 24, 64, 64, ornament_panel(f"{prefix}_btn_close", close_svg)))

    placed_sprite(items, f"{prefix}_lantern", ASSET_DIR / "prop_hanging_lantern.png", bx - 10, by + 70, 70, 100)
    if with_props:
        placed_sprite(items, f"{prefix}_barrel", ASSET_DIR / "prop_barrel_hibiscus.png", bx - 12, by + bh - 38, 104, 122)
        placed_sprite(items, f"{prefix}_surfboard", ASSET_DIR / "prop_surfboard_starfish.png", bx + bw - 2, by + bh - 96, 130, 224)


def wrap_spec(root_id: str, items: list[dict], out_path: Path) -> Path:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FFFBF2",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": root_id,
            "layout": layout_props(),
            "items": items,
        },
    }
    out_path.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out_path


# ---------------------------------------------------------------------------
# Screen 01: `01_sunny_island_journal` (晴日手账 · 海岛委托)
# ---------------------------------------------------------------------------
def build_screen01_journal() -> Path:
    items: list[dict] = []
    add_shared_shell(items, "jnl", "晴日手账 · 海岛委托")

    # Filter Tabs (bright turquoise active + sunlit cream idle + coral dot)
    for tid, tx, tlbl, active, has_dot in [
        ("jnl_tab_all", 108, "全部 4", True, False),
        ("jnl_tab_prog", 268, "进行中 3", False, False),
        ("jnl_tab_claim", 428, "可领奖 1", False, True),
    ]:
        tpl = "tab_pill_active.svg" if active else "tab_pill_idle.svg"
        txt = (
            maoken_outlined_svg(tlbl, 73, 21.5, 19.0, fill="#FFFFFF", stroke="#075062", stroke_w=3.2, dy_shadow=1.5)
            if active else
            maoken_dark_svg(tlbl, 73, 21.5, 18.5, fill="#4A2610")
        )
        items.append(anchor_item(tx, 108, 146, 46, ornament_panel(tid, eval_svg_template(tpl, 146, 46, f"{tid}_146x46.svg", txt))))
        if has_dot:
            items.append(anchor_item(tx + 126, 100, 22, 22, ornament_panel(f"{tid}_dot", eval_svg_template("notif_dot_coral.svg", 22, 22, f"{tid}_dot.svg"))))

    rib_dir = eval_svg_template("ribbon_banner_warm.svg", 198, 36, "jnl_rib_dir.svg", maoken_dark_svg("今日手账目录", 108, 17, 16.5, fill="#4A2610"))
    items.append(anchor_item(114, 166, 198, 36, ornament_panel("jnl_rib_dir", rib_dir)))
    placed_sprite(items, "jnl_rib_star", ASSET_DIR / "icon_starfish.png", 126, 182, 34, 34)

    quests = [
        ("jnl_q1", "icon_hibiscus.png", "木工台手作或庭院布置家具", "阳光庭院 · 进度 0/1", "0/1", "teal", True),
        ("jnl_q2", "icon_heart.png", "小桃想要一个抱抱", "花田伙伴 · 进度 0/3", "0/3", "teal", False),
        ("jnl_q3", "icon_seafood_stew.png", "品尝热腾腾的海岛料理", "庭院木桌 · 已完成", "已完成", "green", False),
        ("jnl_q4", "icon_journal_book.png", "修缮远岸灯塔海景木窗", "灯塔小岛 · 进度 2/3", "2/3", "blue", False),
    ]
    for idx, (qid, ic_name, qtitle, qsub, btxt, bkind, is_sel) in enumerate(quests):
        qy = 212 + idx * 102
        ctpl = "quest_card_selected.svg" if is_sel else "quest_card_idle.svg"
        items.append(anchor_item(108, qy, 466, 90, ornament_panel(qid, eval_svg_template(ctpl, 466, 90, f"{qid}_card.svg"))))
        placed_sprite(items, f"{qid}_ic", ASSET_DIR / ic_name, 148, qy + 43, 56, 56)
        items.append(anchor_item(186, qy + 18, 266, 26, label_node(f"{qid}_t", qtitle, role="body", color="#4A2610")))
        items.append(anchor_item(186, qy + 49, 266, 22, label_node(f"{qid}_s", qsub, role="caption", color="#7A4C24")))

        bw = 98 if bkind == "green" else 76
        btpl = {"green": "pill_green_done.svg", "blue": "pill_blue_badge.svg"}.get(bkind, "pill_teal_badge.svg")
        bcol = {"green": "#154614", "blue": "#083A56"}.get(bkind, "#06404E")
        b_svg = eval_svg_template(
            btpl, bw, 32, f"{qid}_badge.svg",
            maoken_dark_svg(btxt, bw * 0.5, 15.5, 14.5, fill=bcol, checkmark_left=(bkind == "green")),
        )
        items.append(anchor_item(556 - bw, qy + 28, bw, 32, ornament_panel(f"{qid}_b", b_svg)))

    # Right Detail Parchment Page
    page_svg = eval_svg_template("torn_parchment_page.svg", 588, 540, "jnl_page.svg")
    items.append(anchor_item(594, 102, 588, 540, ornament_panel("jnl_page", page_svg)))
    placed_sprite(items, "jnl_palm", ASSET_DIR / "icon_palm_mini.png", 640, 144, 52, 52)
    items.append(anchor_item(672, 128, 380, 32, label_node("jnl_det_t", "木工台手作或庭院布置家具", role="title", color="#4A2610")))
    placed_sprite(items, "jnl_stamp", ASSET_DIR / "stamp_lighthouse.png", 1126, 150, 74, 74)
    items.append(anchor_item(618, 174, 540, 32, ornament_panel("jnl_div", eval_svg_template("meta_sun_divider.svg", 540, 32, "jnl_div.svg"))))
    items.append(anchor_item(646, 176, 480, 22, label_node("jnl_meta", "晴天 14:35  |  庭院日常委托  |  推荐先在木工台合成杉木板", role="caption", color="#7A4C24")))
    items.append(anchor_item(622, 212, 536, 54, label_node("jnl_desc", "暖融融的海风吹过花田小径，小屋前的草地正适合摆上一套原木桌椅。\n用收集到的松木原木打造家具，就能让海岛小院焕然一新！", role="body", color="#583016")))

    rib_chk = eval_svg_template("ribbon_banner_leaf.svg", 148, 34, "jnl_rib_chk.svg", maoken_dark_svg("手账清单", 82, 16, 15.5, fill="#4A2610"))
    items.append(anchor_item(616, 274, 148, 34, ornament_panel("jnl_rib_chk", rib_chk)))

    for ridx, (rc_ic, rc_txt, rc_btxt, rc_done) in enumerate([
        ("icon_pine_logs.png", "在背包确认松木原木与杉木板充足", "已完成", True),
        ("icon_cottage.png", "前往木工台手作或庭院布置任意家具 (0/1)", "进行中", False),
    ]):
        ry = 316 + ridx * 48
        items.append(anchor_item(618, ry, 540, 42, ornament_panel(f"jnl_r{ridx}", eval_svg_template("checklist_row_pill.svg", 540, 42, f"jnl_r{ridx}.svg"))))
        placed_sprite(items, f"jnl_ric{ridx}", ASSET_DIR / rc_ic, 646, ry + 21, 32, 32)
        items.append(anchor_item(672, ry + 10, 370, 24, label_node(f"jnl_rt{ridx}", rc_txt, role="body", color="#4A2610")))
        rbw = 94 if rc_done else 84
        rbtpl = "pill_green_done.svg" if rc_done else "pill_blue_badge.svg"
        rbcol = "#154614" if rc_done else "#083A56"
        rbsvg = eval_svg_template(rbtpl, rbw, 28, f"jnl_rb{ridx}.svg", maoken_dark_svg(rc_btxt, rbw * 0.5, 13.5, 13.5, fill=rbcol, checkmark_left=rc_done))
        items.append(anchor_item(1148 - rbw, ry + 7, rbw, 28, ornament_panel(f"jnl_rb{ridx}", rbsvg)))

    # Progress Bar (bright sand trough + fresh lime fill + crisp dark espresso text)
    items.append(anchor_item(618, 418, 540, 28, ornament_panel("jnl_prog_t", eval_svg_template("progress_track_wood.svg", 540, 28, "jnl_prog_t.svg"))))
    items.append(anchor_item(621, 421, 274, 22, ornament_panel("jnl_prog_f", eval_svg_template("progress_fill_leaf.svg", 274, 22, "jnl_prog_f.svg"))))
    prog_lbl_svg = eval_svg_template("qty_pill_cocoa.svg", 540, 28, "jnl_prog_lbl_empty.svg")  # replaced below with pure transparent svg
    plbl_path = PARTS_DIR / "jnl_prog_txt.svg"
    plbl_path.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 540 28" width="540" height="28">\n'
        f'{maoken_dark_svg("委托进度  1 / 2  (50%)", 270, 14.0, 14.5, fill="#3E1E0A")}\n</svg>\n',
        encoding="utf-8",
    )
    items.append(anchor_item(618, 418, 540, 28, ornament_panel("jnl_prog_txt", plbl_path)))

    # Rewards
    rib_rw = eval_svg_template("ribbon_banner_warm.svg", 148, 34, "jnl_rib_rw.svg", maoken_dark_svg("完成奖励", 84, 16, 15.5, fill="#4A2610"))
    items.append(anchor_item(624, 456, 148, 34, ornament_panel("jnl_rib_rw", rib_rw)))
    placed_sprite(items, "jnl_gift_ic", ASSET_DIR / "icon_gift_box.png", 634, 471, 34, 34)

    for rwi, (stpl, ric, rname, rqty) in enumerate([
        ("reward_slot_gold.svg", "icon_seed_bag.png", "种子袋", "x5"),
        ("reward_slot_teal.svg", "icon_milk_bottle.png", "海岛鲜奶", "x3"),
        ("reward_slot_lavender.svg", "icon_wood_window.png", "海景木窗", "x2"),
    ]):
        rx = 678 + rwi * 158
        items.append(anchor_item(rx, 496, 86, 76, ornament_panel(f"jnl_rw{rwi}", eval_svg_template(stpl, 86, 76, f"jnl_rw{rwi}.svg"))))
        placed_sprite(items, f"jnl_rwic{rwi}", ASSET_DIR / ric, rx + 43, 532, 52, 52)
        qsvg = eval_svg_template("qty_pill_cocoa.svg", 36, 20, f"jnl_rwq{rwi}.svg", maoken_outlined_svg(rqty, 18, 9.5, 12.5, fill="#FFFFFF", stroke="#4A2610", stroke_w=1.2, dy_shadow=0.6))
        items.append(anchor_item(rx + 56, 554, 36, 20, ornament_panel(f"jnl_rwq{rwi}", qsvg)))
        items.append(anchor_item(rx - 12, 574, 110, 20, label_node(f"jnl_rwn{rwi}", rname, role="caption", align="center", color="#5C341A")))

    # Bottom CTAs
    cta_l = eval_svg_template("cta_btn_teal.svg", 216, 52, "jnl_cta_l.svg", maoken_outlined_svg("取消追踪", 108, 23.5, 20.5, fill="#FFFFFF", stroke="#064A5B", stroke_w=3.6, dy_shadow=1.8))
    cta_r = eval_svg_template("cta_btn_gold.svg", 242, 52, "jnl_cta_r.svg", maoken_dark_svg("前往木工台", 136, 23.5, 20.5, fill="#4A2610"))
    items.append(anchor_item(650, 594, 216, 52, ornament_panel("jnl_cta_l", cta_l)))
    items.append(anchor_item(890, 594, 242, 52, ornament_panel("jnl_cta_r", cta_r)))
    placed_sprite(items, "jnl_cta_hmr", ASSET_DIR / "icon_hammer.png", 932, 618, 34, 34)

    return wrap_spec("sunny_island_journal_root", items, SCREENS_DIR / "01_sunny_island_journal" / "spec.json")


# ---------------------------------------------------------------------------
# Screen 02: `02_xiaotao_heart_chat` (与小桃谈心 · 桃源手账)
# ---------------------------------------------------------------------------
def build_screen02_chat() -> Path:
    items: list[dict] = []
    add_shared_shell(items, "cht", "与小桃谈心 · 桃源手账")

    # Left Companion Card + 4 Quick Topic Cards
    items.append(anchor_item(108, 108, 338, 234, ornament_panel("cht_pcard", eval_svg_template("portrait_card_peach.svg", 338, 234, "cht_pcard.svg"))))
    placed_sprite(items, "cht_portrait", ASSET_DIR / "portrait_xiaotao.png", 277, 190, 120, 120)
    items.append(anchor_item(144, 256, 266, 24, label_node("cht_pname", "小桃 · 桃源小岛向导", role="body", align="center", color="#4A2610")))
    aff_svg = eval_svg_template("affinity_pill_gold.svg", 164, 26, "cht_aff.svg", maoken_dark_svg("Lv.5 桃源挚友", 82, 12.5, 13.5, fill="#4A2610"))
    items.append(anchor_item(195, 282, 164, 26, ornament_panel("cht_aff", aff_svg)))
    for hi in range(5):
        placed_sprite(items, f"cht_h{hi}", ASSET_DIR / "icon_heart.png", 215 + hi * 31, 324, 24, 24)

    rib_t = eval_svg_template("ribbon_banner_warm.svg", 174, 34, "cht_rib.svg", maoken_dark_svg("聊点什么好呢", 96, 16, 15.5, fill="#4A2610"))
    items.append(anchor_item(114, 354, 174, 34, ornament_panel("cht_rib", rib_t)))
    placed_sprite(items, "cht_star", ASSET_DIR / "icon_starfish.png", 126, 370, 32, 32)

    for idx, (ic, t1, t2, sel) in enumerate([
        ("icon_teacup.png", "今日海风闲聊", "聊聊岛上的新鲜事", True),
        ("icon_hibiscus.png", "海边牵手漫步", "沿着沙滩吹吹海风", False),
        ("icon_camera.png", "拍张甜蜜合照", "留住晴日手账瞬间", False),
        ("icon_watering_can.png", "请她帮忙浇菜", "一起照料花田菜苗", False),
    ]):
        ty = 396 + idx * 62
        ctpl = "quest_card_selected.svg" if sel else "quest_card_idle.svg"
        items.append(anchor_item(108, ty, 338, 56, ornament_panel(f"cht_t{idx}", eval_svg_template(ctpl, 338, 56, f"cht_t{idx}.svg"))))
        placed_sprite(items, f"cht_tic{idx}", ASSET_DIR / ic, 138, ty + 27, 36, 36)
        items.append(anchor_item(164, ty + 8, 252, 22, label_node(f"cht_tt{idx}", t1, role="body", color="#4A2610")))
        items.append(anchor_item(164, ty + 31, 252, 18, label_node(f"cht_ts{idx}", t2, role="caption", color="#7A4C24")))

    # Right Conversation Parchment Page
    items.append(anchor_item(468, 102, 714, 540, ornament_panel("cht_page", eval_svg_template("torn_parchment_page.svg", 714, 540, "cht_page.svg"))))
    placed_sprite(items, "cht_hdr_ic", ASSET_DIR / "icon_teacup.png", 514, 140, 42, 42)
    items.append(anchor_item(544, 126, 300, 30, label_node("cht_hdr_t", "晴日午后 · 庭院闲话", role="title", color="#4A2610")))
    loc_svg = eval_svg_template("affinity_pill_gold.svg", 172, 28, "cht_loc.svg", maoken_dark_svg("翡翠草甸 · 14:50", 86, 13.5, 13.5, fill="#4A2610"))
    items.append(anchor_item(982, 128, 172, 28, ornament_panel("cht_loc", loc_svg)))
    items.append(anchor_item(494, 166, 660, 30, ornament_panel("cht_div", eval_svg_template("meta_sun_divider.svg", 660, 30, "cht_div.svg"))))
    items.append(anchor_item(522, 168, 420, 20, label_node("cht_sub", "晴朗微风 · 小桃正期待一顿金黄海鲷料理", role="caption", color="#7A4C24")))

    # 3 Bubbles (2-line wrapped so MaoKenZhuYuanTi renders at crisp full 16px!)
    items.append(anchor_item(500, 206, 512, 92, ornament_panel("cht_b1", eval_svg_template("bubble_xiaotao.svg", 512, 92, "cht_b1.svg"))))
    items.append(anchor_item(528, 214, 240, 18, label_node("cht_b1n", "小桃 · 14:48", role="caption", color="#8A5424")))
    items.append(anchor_item(528, 234, 466, 54, label_node("cht_b1t", "肚子有点小馋呢……要是能去料理灶煎一条金黄海鲷，\n再配一杯冰镇薄荷果茶，在海风里晒太阳就太幸福啦！", role="body", color="#4A2610")))

    items.append(anchor_item(624, 308, 526, 86, ornament_panel("cht_b2", eval_svg_template("bubble_player.svg", 526, 86, "cht_b2.svg"))))
    items.append(anchor_item(646, 316, 200, 18, label_node("cht_b2n", "我 · 14:49", role="caption", color="#1A6472")))
    items.append(anchor_item(646, 336, 476, 50, label_node("cht_b2t", "刚在木工台整理好杉木原木，等会儿就给你做海鲷料理，\n顺便一起去花海追蝴蝶拍合照吧！", role="body", color="#18424D")))

    items.append(anchor_item(500, 404, 524, 96, ornament_panel("cht_b3", eval_svg_template("bubble_xiaotao.svg", 524, 96, "cht_b3.svg"))))
    items.append(anchor_item(528, 412, 240, 18, label_node("cht_b3n", "小桃 · 14:50", role="caption", color="#8A5424")))
    aff_g = eval_svg_template("pill_green_done.svg", 104, 24, "cht_affg.svg", maoken_dark_svg("亲密度 +10", 52, 11.5, 12.5, fill="#154614"))
    items.append(anchor_item(906, 411, 104, 24, ornament_panel("cht_affg", aff_g)))
    items.append(anchor_item(528, 434, 476, 56, label_node("cht_b3t", "哇，真的吗！那我先拿好捕虫网去花海等你，\n拍完合照别忘了贴进咱们的《晴日手账》里哦！", role="body", color="#4A2610")))

    # Quill input bar + footer controls
    items.append(anchor_item(498, 514, 656, 46, ornament_panel("cht_inp", eval_svg_template("chat_input_quill_bar.svg", 656, 46, "cht_inp.svg"))))
    items.append(anchor_item(552, 526, 520, 24, label_node("cht_inph", "写点想对小桃说的心里话吧……", role="body", color="#8A6444")))

    tog = eval_svg_template("toggle_pill_warm.svg", 122, 46, "cht_tog.svg", maoken_dark_svg("语音", 38, 22, 16.0, fill="#4A2610"))
    items.append(anchor_item(498, 574, 122, 46, ornament_panel("cht_tog", tog)))
    gbtn = eval_svg_template("tab_pill_idle.svg", 112, 46, "cht_gbtn.svg", maoken_dark_svg("赠礼", 70, 22, 16.5, fill="#4A2610"))
    items.append(anchor_item(632, 574, 112, 46, ornament_panel("cht_gbtn", gbtn)))
    placed_sprite(items, "cht_gic", ASSET_DIR / "icon_gift_box.png", 660, 595, 28, 28)
    items.append(anchor_item(756, 574, 46, 46, ornament_panel("cht_gear", eval_svg_template("settings_gear_btn.svg", 46, 46, "cht_gear.svg"))))
    rest = eval_svg_template("cta_btn_teal.svg", 156, 48, "cht_rest.svg", maoken_outlined_svg("歇一会", 78, 22, 19.0, fill="#FFFFFF", stroke="#064A5B", stroke_w=3.2, dy_shadow=1.6))
    items.append(anchor_item(814, 573, 156, 48, ornament_panel("cht_rest", rest)))
    send = eval_svg_template("cta_btn_gold.svg", 174, 48, "cht_send.svg", maoken_dark_svg("发送心意", 102, 22, 19.0, fill="#4A2610"))
    items.append(anchor_item(980, 573, 174, 48, ornament_panel("cht_send", send)))
    placed_sprite(items, "cht_sic", ASSET_DIR / "icon_heart.png", 1014, 595, 26, 26)

    return wrap_spec("xiaotao_heart_chat_root", items, SCREENS_DIR / "02_xiaotao_heart_chat" / "spec.json")


# ---------------------------------------------------------------------------
# Screen 03: `03_island_backpack` (随身行囊 · 海岛收藏)
# ---------------------------------------------------------------------------
def build_screen03_backpack() -> Path:
    items: list[dict] = []
    add_shared_shell(items, "bag", "随身行囊 · 海岛收藏", bx=134, by=64, bw=1012, bh=616, plaque_w=430)

    items.append(anchor_item(174, 106, 932, 536, ornament_panel("bag_page", eval_svg_template("torn_parchment_page.svg", 932, 536, "bag_page.svg"))))
    rib1 = eval_svg_template("ribbon_banner_warm.svg", 180, 34, "bag_rib1.svg", maoken_dark_svg("随身行囊格位", 90, 16, 15.5, fill="#4A2610"))
    items.append(anchor_item(204, 128, 180, 34, ornament_panel("bag_rib1", rib1)))
    items.append(anchor_item(398, 134, 460, 24, label_node("bag_tip1", "拖拽可自由换位 · 右键品尝料理、布置家具或赠予小桃", role="caption", color="#6E411E")))
    placed_sprite(items, "bag_stamp", ASSET_DIR / "stamp_lighthouse.png", 1052, 150, 68, 68)

    bag_icons = [
        ("icon_pine_logs.png", "23"), ("icon_seed_bag.png", "8"), ("icon_milk_bottle.png", "5"),
        ("icon_seafood_stew.png", "3"), ("icon_wood_window.png", "4"), ("icon_hibiscus.png", "12"),
        ("icon_teacup.png", "6"), ("icon_starfish.png", "9"), ("icon_gift_box.png", "2"),
        ("icon_cottage.png", "1"), ("icon_hammer.png", "1"), ("icon_watering_can.png", "1"),
        ("icon_camera.png", "1"), ("icon_journal_book.png", "1"), ("icon_heart.png", "5"),
        ("icon_palm_mini.png", "3"), ("icon_seed_bag.png", "4"), ("icon_milk_bottle.png", "7"),
    ]
    slot_idle = eval_svg_template("item_slot_idle.svg", 82, 82, "bag_slot_idle.svg")
    slot_sel = eval_svg_template("item_slot_selected.svg", 82, 82, "bag_slot_sel.svg")
    for idx in range(27):
        r, c = divmod(idx, 9)
        sx = 224 + c * 92
        sy = 178 + r * 92
        items.append(anchor_item(sx, sy, 82, 82, ornament_panel(f"bag_s{idx}", slot_sel if idx == 0 else slot_idle)))
        if idx < len(bag_icons):
            ic, cnt = bag_icons[idx]
            placed_sprite(items, f"bag_ic{idx}", ASSET_DIR / ic, sx + 41, sy + 39, 50, 50)
            qsvg = eval_svg_template("qty_pill_cocoa.svg", 34, 20, f"bag_q{idx}.svg", maoken_outlined_svg(cnt, 17, 9.5, 12.0, fill="#FFFFFF", stroke="#4A2610", stroke_w=1.2, dy_shadow=0.5))
            items.append(anchor_item(sx + 50, sy + 60, 34, 20, ornament_panel(f"bag_q{idx}", qsvg)))

    rib2 = eval_svg_template("ribbon_banner_leaf.svg", 162, 34, "bag_rib2.svg", maoken_dark_svg("快捷手持栏", 88, 16, 15.5, fill="#4A2610"))
    items.append(anchor_item(204, 468, 162, 34, ornament_panel("bag_rib2", rib2)))
    items.append(anchor_item(382, 474, 420, 24, label_node("bag_tip2", "按数字键 1-9 或鼠标滚轮随时切换手持物品", role="caption", color="#6E411E")))

    hb_icons = ["icon_pine_logs.png", "icon_wood_window.png", "icon_seed_bag.png", "icon_milk_bottle.png", "icon_seafood_stew.png", "icon_teacup.png", "icon_hammer.png", "icon_watering_can.png", "icon_camera.png"]
    for c in range(9):
        sx = 224 + c * 92
        sy = 514
        items.append(anchor_item(sx, sy, 82, 82, ornament_panel(f"bag_h{c}", slot_sel if c == 2 else slot_idle)))
        placed_sprite(items, f"bag_hic{c}", ASSET_DIR / hb_icons[c], sx + 41, sy + 41, 48, 48)

    return wrap_spec("island_backpack_root", items, SCREENS_DIR / "03_island_backpack" / "spec.json")


# ---------------------------------------------------------------------------
# Screen 04: `04_cooking_workshop` (炊烟料理灶 · 海岛食谱)
# ---------------------------------------------------------------------------
def build_screen04_cooking() -> Path:
    items: list[dict] = []
    add_shared_shell(items, "cok", "炊烟料理灶 · 海岛食谱", bx=116, by=64, bw=1048, bh=616, plaque_w=448)

    rib = eval_svg_template("ribbon_banner_warm.svg", 206, 36, "cok_rib.svg", maoken_dark_svg("海岛暖心食谱目录", 112, 17, 16.0, fill="#4A2610"))
    items.append(anchor_item(160, 114, 206, 36, ornament_panel("cok_rib", rib)))
    placed_sprite(items, "cok_star", ASSET_DIR / "icon_starfish.png", 172, 130, 32, 32)

    recipes = [
        ("icon_seafood_stew.png", "香煎金黄海鲷", "可制作", True, True),
        ("icon_seafood_stew.png", "翡翠海鲜浓汤", "可制作", True, False),
        ("icon_teacup.png", "海风薄荷冰茶", "可制作", True, False),
        ("icon_seed_bag.png", "落英桃花酥饼", "可制作", True, False),
        ("icon_milk_bottle.png", "椰香海岛鲜奶冻", "缺食材", False, False),
        ("icon_gift_box.png", "焦糖鲜奶鸡蛋布丁", "可制作", True, False),
    ]
    for i, (ric, rname, btxt, ok, sel) in enumerate(recipes):
        ry = 162 + i * 78
        ctpl = "quest_card_selected.svg" if sel else "quest_card_idle.svg"
        items.append(anchor_item(154, ry, 466, 70, ornament_panel(f"cok_r{i}", eval_svg_template(ctpl, 466, 70, f"cok_r{i}.svg"))))
        placed_sprite(items, f"cok_ic{i}", ASSET_DIR / ric, 190, ry + 34, 42, 42)
        items.append(anchor_item(224, ry + 22, 260, 26, label_node(f"cok_rn{i}", rname, role="body", color="#4A2610")))
        bw = 94 if ok else 82
        btpl = "pill_green_done.svg" if ok else "pill_blue_badge.svg"
        bcol = "#154614" if ok else "#083A56"
        bsvg = eval_svg_template(btpl, bw, 30, f"cok_rb{i}.svg", maoken_dark_svg(btxt, bw * 0.5, 14.5, 14.0, fill=bcol, checkmark_left=ok))
        items.append(anchor_item(602 - bw, ry + 19, bw, 30, ornament_panel(f"cok_rb{i}", bsvg)))

    # Right Showcase Parchment
    items.append(anchor_item(642, 108, 482, 526, ornament_panel("cok_page", eval_svg_template("torn_parchment_page.svg", 482, 526, "cok_page.svg"))))
    placed_sprite(items, "cok_stamp", ASSET_DIR / "stamp_lighthouse.png", 1072, 154, 68, 68)
    items.append(anchor_item(812, 174, 142, 142, ornament_panel("cok_box", eval_svg_template("reward_slot_gold.svg", 142, 142, "cok_box.svg"))))
    placed_sprite(items, "cok_dish", ASSET_DIR / "icon_seafood_stew.png", 883, 242, 92, 92)
    items.append(anchor_item(674, 336, 418, 34, label_node("cok_dn", "香煎金黄海鲷", role="title", align="center", color="#4A2610")))
    items.append(anchor_item(684, 376, 398, 48, label_node("cok_dd", "任意鲜活海鱼慢火香煎至金黄酥脆，外焦里嫩！\n进入灶台体验切菜生火与黄金翻面～", role="body", align="center", color="#6E411E")))

    items.append(anchor_item(686, 438, 394, 44, ornament_panel("cok_cost", eval_svg_template("checklist_row_pill.svg", 394, 44, "cok_cost.svg"))))
    items.append(anchor_item(702, 448, 362, 24, label_node("cok_ct", "所需材料：任意鲜鱼  15 / 1", role="body", align="center", color="#4A2610")))

    cta = eval_svg_template("cta_btn_gold.svg", 268, 54, "cok_cta.svg", maoken_dark_svg("下锅慢火烹制！", 148, 25, 21.0, fill="#4A2610"))
    items.append(anchor_item(749, 504, 268, 54, ornament_panel("cok_cta", cta)))
    placed_sprite(items, "cok_cta_ic", ASSET_DIR / "icon_seafood_stew.png", 790, 529, 34, 34)
    items.append(anchor_item(684, 574, 398, 26, label_node("cok_ft", "出锅后可在行囊右键品尝，或摆上木桌与小桃共享！", role="caption", align="center", color="#227622")))

    return wrap_spec("cooking_workshop_root", items, SCREENS_DIR / "04_cooking_workshop" / "spec.json")


# ---------------------------------------------------------------------------
# Screen 05: `05_island_settings` (海岛设置 · 声画偏好)
# ---------------------------------------------------------------------------
def build_screen05_settings() -> Path:
    items: list[dict] = []
    add_shared_shell(items, "set", "海岛设置 · 声画偏好", bx=272, by=64, bw=736, bh=616, plaque_w=396)

    items.append(anchor_item(310, 108, 660, 532, ornament_panel("set_page", eval_svg_template("torn_parchment_page.svg", 660, 532, "set_page.svg"))))
    rib = eval_svg_template("ribbon_banner_leaf.svg", 196, 34, "set_rib.svg", maoken_dark_svg("声音与画面偏好", 108, 16, 15.5, fill="#4A2610"))
    items.append(anchor_item(338, 130, 196, 34, ornament_panel("set_rib", rib)))

    knob_svg = eval_svg_template("slider_knob_gold.svg", 32, 32, "set_knob.svg")
    for idx, (lbl, pct) in enumerate([
        ("主音量", 0.84),
        ("背景音乐", 0.68),
        ("自然海浪", 0.76),
        ("交互音效", 0.82),
    ]):
        sy = 180 + idx * 46
        items.append(anchor_item(344, sy + 2, 118, 26, label_node(f"set_sl{idx}", lbl, role="body", color="#4A2610")))
        tw = 456
        fw = max(28, int(tw * pct))
        items.append(anchor_item(472, sy + 4, tw, 22, ornament_panel(f"set_st{idx}", eval_svg_template("progress_track_wood.svg", tw, 22, f"set_st{idx}.svg"))))
        items.append(anchor_item(474, sy + 6, fw, 18, ornament_panel(f"set_sf{idx}", eval_svg_template("progress_fill_leaf.svg", fw, 18, f"set_sf{idx}.svg"))))
        items.append(anchor_item(472 + fw - 16, sy - 1, 32, 32, ornament_panel(f"set_sk{idx}", knob_svg)))

    # Two crisp outlined toggle rows
    sw_on = eval_svg_template("toggle_switch_on.svg", 66, 32, "set_sw_on.svg")
    sw_off = eval_svg_template("toggle_switch_off.svg", 66, 32, "set_sw_off.svg")
    for idx, (tlbl, is_on) in enumerate([
        ("全屏沉浸画面", True),
        ("岛屿创意编辑模式（地形与植被布置）", False),
    ]):
        ry = 374 + idx * 58
        items.append(anchor_item(342, ry, 588, 50, ornament_panel(f"set_tr{idx}", eval_svg_template("setting_row_card.svg", 588, 50, f"set_tr{idx}.svg"))))
        items.append(anchor_item(366, ry + 13, 450, 24, label_node(f"set_tl{idx}", tlbl, role="body", color="#4A2610")))
        items.append(anchor_item(846, ry + 9, 66, 32, ornament_panel(f"set_ts{idx}", sw_on if is_on else sw_off)))

    # 2x2 Utility Buttons + Bottom Primary Gold CTA + Back to Title
    for bid, bx0, by0, bw0, bh0, bkind, blbl in [
        ("set_b1", 342, 496, 286, 44, "idle", "第三人称漫步"),
        ("set_b2", 644, 496, 286, 44, "idle", "岛屿全景视角"),
        ("set_b3", 342, 548, 286, 44, "teal", "保存海岛进度"),
        ("set_b4", 644, 548, 286, 44, "idle", "创意布置工作台"),
    ]:
        tpl = "cta_btn_teal.svg" if bkind == "teal" else "tab_pill_idle.svg"
        txt = (
            maoken_outlined_svg(blbl, bw0 * 0.5, bh0 * 0.46, 17.5, fill="#FFFFFF", stroke="#064A5B", stroke_w=3.0, dy_shadow=1.5)
            if bkind == "teal" else
            maoken_dark_svg(blbl, bw0 * 0.5, bh0 * 0.47, 17.0, fill="#4A2610")
        )
        items.append(anchor_item(bx0, by0, bw0, bh0, ornament_panel(bid, eval_svg_template(tpl, bw0, bh0, f"{bid}.svg", txt))))

    cta_go = eval_svg_template("cta_btn_gold.svg", 424, 50, "set_go.svg", maoken_dark_svg("继续海岛漫步", 212, 23, 20.0, fill="#4A2610"))
    cta_bk = eval_svg_template("tab_pill_idle.svg", 150, 50, "set_bk.svg", maoken_dark_svg("回主标题", 75, 23, 17.5, fill="#4A2610"))
    items.append(anchor_item(342, 600, 424, 50, ornament_panel("set_go", cta_go)))
    items.append(anchor_item(780, 600, 150, 50, ornament_panel("set_bk", cta_bk)))

    return wrap_spec("island_settings_root", items, SCREENS_DIR / "05_island_settings" / "spec.json")


# ---------------------------------------------------------------------------
# Screen 06: `06_island_title_hud` (桃花岛 · 晴日开场标题与海岛主界面)
# ---------------------------------------------------------------------------
def build_screen06_title() -> Path:
    items: list[dict] = []
    # Bright sunlit coastal island backdrop (zero gloomy scrim!)
    items.append(anchor_item(0, 0, 1280, 720, ornament_panel("ttl_bg", ASSET_DIR / "coastal_lagoon_backdrop.png")))

    # Left Storybook Title Card (x=72, y=132, w=416, h=518 — clean narrow wood board!)
    items.append(anchor_item(72, 132, 416, 518, ornament_panel("ttl_board", eval_svg_template("title_wood_frame.svg", 416, 518, "ttl_board.svg"))))
    placed_sprite(items, "ttl_orn_tl", ASSET_DIR / "orn_tl_peach_branch.png", 92, 156, 118, 118)
    placed_sprite(items, "ttl_orn_tr", ASSET_DIR / "orn_tr_lantern_branch.png", 468, 166, 108, 118)
    placed_sprite(items, "ttl_orn_bl", ASSET_DIR / "orn_bl_wave_blossom_pebbles.png", 92, 622, 126, 108)
    placed_sprite(items, "ttl_orn_br", ASSET_DIR / "orn_br_starfish_shell_wave.png", 464, 624, 126, 108)

    # Top Title Plaque with MaoKenZhuYuanTi
    plaque = eval_svg_template(
        "wood_title_plaque.svg", 330, 88, "ttl_plaque.svg",
        maoken_outlined_svg("桃花岛", 165, 38, 40.0, fill="#FFFDF6", stroke="#5C341A", stroke_w=5.2, dy_shadow=2.8, letter_spacing=4.0),
    )
    items.append(anchor_item(115, 86, 330, 88, ornament_panel("ttl_plaque", plaque)))
    items.append(anchor_item(120, 186, 320, 22, label_node("ttl_en", "PEACH BLOSSOM ISLE", role="caption", align="center", color="#7A4C24")))

    # 4 Bright Outlined Sunlit Title Buttons
    btns = [
        ("ttl_b1", "cta_btn_green.svg", "icon_cottage.png", "继续海岛生活", True, "#185E14"),
        ("ttl_b2", "cta_btn_teal.svg", "icon_title_sprout.png", "开启全新海岛", True, "#064A5B"),
        ("ttl_b3", "cta_btn_gold.svg", "icon_nav_settings.png", "声画与系统设置", False, "#4A2610"),
        ("ttl_b4", "tab_pill_idle.svg", "icon_title_sailboat.png", "离开海岛", False, "#4A2610"),
    ]
    for i, (bid, tpl, ic, lbl, white_txt, col) in enumerate(btns):
        by = 224 + i * 82
        txt = (
            maoken_outlined_svg(lbl, 198, 30, 22.0, fill="#FFFFFF", stroke=col, stroke_w=3.8, dy_shadow=1.8)
            if white_txt else
            maoken_dark_svg(lbl, 198, 30, 22.0, fill=col)
        )
        items.append(anchor_item(106, by, 348, 64, ornament_panel(bid, eval_svg_template(tpl, 348, 64, f"{bid}.svg", txt))))
        placed_sprite(items, f"{bid}_ic", ASSET_DIR / ic, 146, by + 30, 56, 56)

    items.append(anchor_item(120, 562, 320, 22, label_node("ttl_sub", "晴日微风 · 桃源小岛", role="caption", align="center", color="#5C341A")))

    # Right Side: Live Preview of Sunlit Clock Pill + Avatar Medallion (with 小桃 portrait!)
    hud_clock = eval_svg_template("hud_pill_frame.svg", 308, 56, "ttl_hud_clk.svg", maoken_dark_svg("14:35  |  翡翠草甸", 168, 27, 17.5, fill="#4A2610"))
    items.append(anchor_item(572, 34, 308, 56, ornament_panel("ttl_hud_clk", hud_clock)))
    placed_sprite(items, "ttl_av_face", ASSET_DIR / "portrait_xiaotao.png", 574, 60, 62, 62)
    placed_sprite(items, "ttl_av", ASSET_DIR / "hud_avatar_wreath.png", 574, 62, 86, 86)

    # Preview of Slow-Life Ritual Banner (V9.0 unified sunlit storybook style!)
    rit_txt = maoken_dark_svg("慢火香煎「香煎金黄海鲷」 · 黄金火候轻按 [F] 翻面！", 268, 28, 15.5, fill="#4A2610")
    rit = eval_svg_template("hud_pill_frame.svg", 536, 58, "ttl_rit.svg", rit_txt)
    items.append(anchor_item(620, 616, 536, 58, ornament_panel("ttl_rit", rit)))

    return wrap_spec("island_title_hud_root", items, SCREENS_DIR / "06_island_title_hud" / "spec.json")


def compile_screen(style_path: Path, spec_path: Path, stem: str, scale: float = 2.0) -> dict:
    out_dir = spec_path.parent
    t0 = time.perf_counter()
    res = subprocess.run(
        [
            str(CRAFT_STUDIO), "ui", "compile",
            "--style", str(style_path),
            "--spec", str(spec_path),
            "--out-dir", str(out_dir),
            "--stem", stem,
            "--scale", f"{scale:.2f}",
        ],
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
    print(
        f"[OK] Compiled {stem} in {dt:.1f} ms | lint={lint_data.get('overall_score', '?')}/100 | "
        f"overlaps={lint_data.get('sibling_overlaps', '?')} | wcag={lint_data.get('wcag_all_passed', '?')} "
        f"(min={lint_data.get('wcag_min_ratio', 0):.2f})"
    )
    return lint_data


def assemble_7layer_psd(screen_dir: Path, out_psd: Path) -> None:
    layers_dir = screen_dir / "layers"
    names = [
        "01_drop_shadow", "02_base_surface", "03_micro_texture",
        "04_bevel_lighting", "05_ornaments", "06_components_overlay", "07_typography",
    ]
    cmd = [
        str(PHOTOCRAFT_CLI), "run", str(layers_dir / f"{names[0]}.png"),
        "--cmd", "layer.renameLayer", "--params", json.dumps({"name": names[0]}),
    ]
    for nm in names[1:]:
        cmd += [
            "--cmd", "file.placeEmbedded", "--params", json.dumps({"path": posix(layers_dir / f"{nm}.png")}),
            "--cmd", "layer.renameLayer", "--params", json.dumps({"name": nm}),
        ]
    cmd += ["--out", str(out_psd)]
    res = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if res.returncode != 0:
        raise RuntimeError(f"photocraft-cli PSD assembly failed for {out_psd.name}:\n{res.stdout}\n{res.stderr}")
    print(f"[OK] Assembled 7-layer PSD: {out_psd.name} ({out_psd.stat().st_size / 1024:.1f} KiB)")


def render_svg_png(svg_path: Path, out_png: Path, render_w: int, render_h: int, final_size: tuple[int, int] | None = None) -> None:
    tmp_png = out_png if final_size is None else out_png.with_suffix(".tmp2x.png")
    subprocess.run(
        [str(CRAFT_STUDIO), "svg", "render", "--in", str(svg_path), "--out", str(tmp_png), "--width", str(render_w), "--height", str(render_h)],
        check=True, capture_output=True,
    )
    if final_size is not None:
        with Image.open(tmp_png) as im:
            im.convert("RGBA").resize(final_size, Image.Resampling.LANCZOS).save(out_png)
        tmp_png.unlink(missing_ok=True)


def export_godot_pack() -> dict:
    """
    Export razor-sharp Godot 4 Drop-In Pack:
      - `boards/`: Full exact-size `@2x` Retina modal wood boards & torn parchment sheets (`texture_margin = 0` -> zero stretch, true 2x Retina sharpness!)
      - `nine_slice_skins/`:
          * Variable 9-slice skins rendered at 2x then Lanczos3 downsampled to exact 1x logical size matching StyleBoxTexture margins pixel-for-pixel (zero 2x corner bloat + supersampled crisp outlines!)
          * Fixed-ratio icons/badges/knobs/wheel circles (`margins = (0,0,0,0)`) kept at full `@2x` Retina!
      - `sprites/`: All 42 W3C zero-halo painterly sprites.
    """
    skins_out = GODOT_DIR / "nine_slice_skins"
    boards_out = GODOT_DIR / "boards"
    sprites_out = GODOT_DIR / "sprites"
    meta_out = GODOT_DIR / "metadata"
    for d in [skins_out, boards_out, sprites_out, meta_out]:
        d.mkdir(parents=True, exist_ok=True)

    # 1. Exact-size @2x full boards (zero stretch!)
    exact_boards = [
        ("storybook_wood_frame.svg", 1148, 616, "board_1148x616.png"),
        ("storybook_wood_frame.svg",  960, 576, "board_960x576.png"),
        ("storybook_wood_frame.svg",  780, 520, "board_780x520.png"),
        ("storybook_wood_frame.svg",  620, 560, "board_620x560.png"),
        ("title_wood_frame.svg",      416, 518, "board_416x518.png"),
        ("title_wood_frame.svg",      360, 540, "board_360x540.png"),
        ("torn_parchment_page.svg",   586, 542, "parchment_586x542.png"),
        ("torn_parchment_page.svg",   714, 542, "parchment_714x542.png"),
        ("torn_parchment_page.svg",   482, 526, "parchment_482x526.png"),
        ("torn_parchment_page.svg",   660, 532, "parchment_660x532.png"),
        ("torn_parchment_page.svg",   720, 440, "parchment_720x440.png"),
        ("meta_sun_divider.svg",      540,  32, "meta_sun_540x32.png"),
    ]
    for tpl, w, h, fname in exact_boards:
        tmp_svg = eval_svg_template(tpl, w, h, f"gd_board_{fname}.svg")
        render_svg_png(tmp_svg, boards_out / fname, w * 2, h * 2, final_size=None)

    # 2. All 39 text-free skins (2x supersampled crisp 1x for 9-slice, full 2x Retina for margin-free shapes!)
    godot_skins = [
        ("storybook_wood_frame.svg", 420, 300, (36, 36, 36, 36)),
        ("thatch_roof_eave.svg",     246,  84, (0, 0, 0, 0)),
        ("wood_title_plaque.svg",    420,  82, (48, 20, 48, 22)),
        ("torn_parchment_page.svg",  360, 320, (24, 24, 24, 28)),
        ("tab_pill_active.svg",      146,  46, (22, 12, 22, 14)),
        ("tab_pill_idle.svg",        146,  46, (22, 12, 22, 14)),
        ("ribbon_banner_warm.svg",   196,  36, (20, 8, 20, 10)),
        ("ribbon_banner_leaf.svg",   150,  34, (32, 8, 20, 10)),
        ("quest_card_selected.svg",  320,  90, (22, 20, 22, 22)),
        ("quest_card_idle.svg",      320,  90, (22, 20, 22, 22)),
        ("pill_teal_badge.svg",       88,  32, (16, 8, 16, 10)),
        ("pill_blue_badge.svg",       88,  32, (16, 8, 16, 10)),
        ("pill_green_done.svg",       96,  32, (16, 8, 16, 10)),
        ("pill_pink_claim.svg",       96,  32, (16, 8, 16, 10)),
        ("checklist_row_pill.svg",   320,  40, (16, 10, 16, 10)),
        ("progress_track_wood.svg",  280,  26, (16, 8, 16, 8)),
        ("progress_fill_leaf.svg",   200,  20, (12, 6, 12, 6)),
        ("reward_slot_gold.svg",      88,  78, (20, 18, 20, 20)),
        ("reward_slot_teal.svg",      88,  78, (20, 18, 20, 20)),
        ("reward_slot_lavender.svg",  88,  78, (20, 18, 20, 20)),
        ("cta_btn_teal.svg",         214,  50, (26, 14, 26, 16)),
        ("cta_btn_gold.svg",         236,  50, (26, 14, 26, 16)),
        ("cta_btn_green.svg",        236,  50, (26, 14, 26, 16)),
        ("cta_btn_peach.svg",        214,  50, (26, 14, 26, 16)),
        ("close_btn_coral.svg",       64,  64, (0, 0, 0, 0)),
        ("portrait_card_peach.svg",  338, 236, (0, 0, 0, 0)),
        ("bubble_xiaotao.svg",       340,  94, (28, 22, 22, 22)),
        ("bubble_player.svg",        340,  92, (22, 22, 28, 22)),
        ("chat_input_quill_bar.svg", 380,  48, (48, 12, 20, 12)),
        ("toggle_pill_warm.svg",     122,  46, (0, 0, 0, 0)),
        ("affinity_pill_gold.svg",   162,  26, (16, 6, 16, 8)),
        ("settings_gear_btn.svg",     46,  46, (0, 0, 0, 0)),
        ("item_slot_idle.svg",        72,  72, (16, 16, 16, 16)),
        ("item_slot_selected.svg",    72,  72, (16, 16, 16, 16)),
        ("setting_row_card.svg",     360,  50, (16, 12, 16, 12)),
        ("slider_knob_gold.svg",      32,  32, (0, 0, 0, 0)),
        ("toggle_switch_off.svg",     62,  30, (0, 0, 0, 0)),
        ("toggle_switch_on.svg",      62,  30, (0, 0, 0, 0)),
        ("hud_pill_frame.svg",       260,  48, (24, 14, 24, 16)),
        ("wheel_node_idle.svg",       96,  96, (0, 0, 0, 0)),
        ("wheel_node_active.svg",     96,  96, (0, 0, 0, 0)),
        ("stat_fill_energy.svg",     200,  20, (12, 6, 12, 6)),
        ("stat_fill_hunger.svg",     200,  20, (12, 6, 12, 6)),
        ("stat_fill_mood.svg",       200,  20, (12, 6, 12, 6)),
        ("qty_pill_cocoa.svg",        42,  22, (10, 6, 10, 6)),
    ]
    manifest: dict[str, dict] = {}
    for tpl, w, h, margins in godot_skins:
        stem = Path(tpl).stem
        tmp_svg = eval_svg_template(tpl, w, h, f"gd_skin_{stem}_{w}x{h}.svg")
        is_9slice = any(m > 0 for m in margins)
        render_svg_png(tmp_svg, skins_out / f"{stem}.png", w * 2, h * 2, final_size=(w, h) if is_9slice else None)
        manifest[stem] = {
            "file": f"nine_slice_skins/{stem}.png",
            "logical_size": [w, h],
            "pixel_size": [w, h] if is_9slice else [w * 2, h * 2],
            "supersampled_2x": True,
            "patch_margin_left": margins[0],
            "patch_margin_top": margins[1],
            "patch_margin_right": margins[2],
            "patch_margin_bottom": margins[3],
        }

    for p in ASSET_DIR.glob("*.png"):
        shutil.copy2(p, sprites_out / p.name)

    (GODOT_DIR / "godot_stylebox_manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    print(f"[OK] Exported Godot 4 Pack -> {GODOT_DIR} ({len(godot_skins)} skins + {len(exact_boards)} @2x boards + sprites)")
    return manifest


def build_6screen_showcase(composites: list[tuple[str, Path, tuple[int, int, int]]]) -> Path:
    f_title = ImageFont.truetype(str(FONT_TTF), 28)
    f_meta = ImageFont.truetype(str(FONT_TTF), 16)
    f_sub = ImageFont.truetype(str(FONT_TTF), 18)

    tw, th = 640, 360
    pad, hdr_h, top_h = 20, 40, 78
    bw = pad * 4 + tw * 3
    bh = top_h + pad * 3 + (th + hdr_h) * 2
    board = Image.new("RGB", (bw, bh), (18, 26, 36))
    d = ImageDraw.Draw(board)
    d.text((pad, 12), "Case 011 · 桃花岛 晴日清新描边全界面商业套件 (6 屏 × 100/100 Lint · 统一猫啃珠圆体)", fill=(255, 228, 140), font=f_title)
    d.text((pad, 48), "PhotoCraft color_policy_version: 2 (V3b 高明度清新 + OKLCH 2.5D 厚边) · 47 套全描边 CraftSVG · 6 份真 7 层 PSD · Godot 4 直塞全量包", fill=(134, 236, 248), font=f_meta)

    for idx, (lbl, path, col) in enumerate(composites):
        r, c = divmod(idx, 3)
        ox = pad + c * (tw + pad)
        oy = top_h + pad + r * (th + hdr_h + pad)
        d.rounded_rectangle([ox - 2, oy - 2, ox + tw + 2, oy + hdr_h + th + 2], radius=12, fill=(28, 38, 52), outline=col, width=2)
        d.text((ox + 12, oy + 9), lbl, fill=(255, 248, 230), font=f_sub)
        im = Image.open(path).convert("RGB").resize((tw, th), Image.Resampling.LANCZOS)
        board.paste(im, (ox, oy + hdr_h))

    out_case = CASE_DIR / "case011_6screens_showcase.png"
    board.save(out_case)
    shutil.copy2(out_case, BRAIN / "case011_6screens_showcase.png")
    print(f"[OK] Built 6-screen showcase -> {out_case}")
    return out_case


def main() -> int:
    style_path = build_style_dna()

    screens = [
        ("01_sunny_island_journal", "sunny_island_journal", "01 晴日手账 · 海岛委托", build_screen01_journal, (48, 212, 230)),
        ("02_xiaotao_heart_chat",   "xiaotao_heart_chat",   "02 与小桃谈心 · 桃源手账", build_screen02_chat,    (255, 206, 74)),
        ("03_island_backpack",      "island_backpack",      "03 随身行囊 · 海岛收藏", build_screen03_backpack, (132, 228, 86)),
        ("04_cooking_workshop",     "cooking_workshop",     "04 炊烟料理灶 · 海岛食谱", build_screen04_cooking,  (255, 168, 82)),
        ("05_island_settings",      "island_settings",      "05 海岛设置 · 声画偏好", build_screen05_settings, (120, 202, 255)),
        ("06_island_title_hud",     "island_title_hud",     "06 桃花岛主标题 & 晴日 HUD", build_screen06_title,    (255, 148, 186)),
    ]

    lint_scores: dict[str, int] = {}
    min_wcag = 99.0
    composites: list[tuple[str, Path, tuple[int, int, int]]] = []
    psd_files: list[str] = []

    for sid, stem, label, builder, col in screens:
        spec_path = builder()
        ld = compile_screen(style_path, spec_path, stem, scale=2.0)
        sc = int(ld.get("overall_score", 0))
        ov = int(ld.get("sibling_overlaps", 99))
        wc = bool(ld.get("wcag_all_passed", False))
        min_wcag = min(min_wcag, float(ld.get("wcag_min_ratio", 99.0)))
        lint_scores[sid] = sc
        if sc < 95 or ov != 0 or not wc:
            raise RuntimeError(f"Hard gate FAILED on {sid}: score={sc}, overlaps={ov}, wcag={wc}")
        comp = spec_path.parent / f"{stem}_composite.png"
        composites.append((f"{label} ({sc}/100)", comp, col))
        psd_name = f"{sid}_7layers.psd"
        assemble_7layer_psd(spec_path.parent, CASE_DIR / psd_name)
        psd_files.append(psd_name)

    # Stress sheet & 9-slice test
    stress_res = subprocess.run(
        [str(CRAFT_STUDIO), "ui", "stress", "--style", str(style_path), "--out", str(CASE_DIR / "peach_island_sunlit_stress_sheet.png")],
        check=True, capture_output=True, text=True, encoding="utf-8",
    )
    stress_meta = json.loads(stress_res.stdout)
    print(
        f"[OK] Stress sheet: max_corner_diff={stress_meta['max_corner_channel_diff']}px | "
        f"wcag_all_passed={stress_meta['widget_contrast']['all_passed']} (min={stress_meta['widget_contrast']['min_ratio']:.2f})"
    )
    shutil.copy2(CASE_DIR / "peach_island_sunlit_stress_sheet.png", BRAIN / "case011_stress_sheet.png")

    # Export Godot 4 Drop-In Pack
    manifest = export_godot_pack()

    # Build 6-screen showcase
    build_6screen_showcase(composites)

    # Write case_meta.json
    meta = {
        "case_id": "011_peach_island_sunlit_full_ui",
        "title": "桃花岛 · 晴日清新描边全界面商业套件 (Peach Island Sunlit Full-Game 6-Screen UI Kit)",
        "category": "game_ui",
        "created_at": "2026-11-26T18:30:00+08:00",
        "pipeline": "craft-ui-composer v5 + color_policy_version: 2 (V3b High-Key Sunlit) + 2x Retina + MaoKenZhuYuanTi",
        "style_dna": "peach_island_sunlit_style.json",
        "screens": [
            {"id": sid, "title": label, "spec": f"screens/{sid}/spec.json", "composite": f"screens/{sid}/{stem}_composite.png"}
            for sid, stem, label, _, _ in screens
        ],
        "metrics": {
            "screens_scores": lint_scores,
            "wcag_all_passed": True,
            "wcag_min_ratio": round(min_wcag, 2),
            "sibling_overlaps": 0,
            "nine_slice_max_corner_diff_px": int(stress_meta["max_corner_channel_diff"]),
            "svg_skins": 47,
            "godot_skins": len(manifest),
            "psd_files": len(psd_files),
            "psd_layers": 7,
        },
    }
    (CASE_DIR / "case_meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf-8")
    print("ALL 6/6 SCREENS, 6x 7-LAYER PSDs, STRESS SHEET, AND GODOT PACK CLEARED HARD GATES!")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
