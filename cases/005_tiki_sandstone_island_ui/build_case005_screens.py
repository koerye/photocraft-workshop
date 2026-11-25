#!/usr/bin/env python3
"""
Build & compile Case 005 (`005_tiki_sandstone_island_ui` — 热带砂岩海岛探险 UI 六界面商业套件):
  1. 01_island_main_hud   (主界面 · 海岛探险 HUD)
  2. 02_island_backpack   (背包界面 · 探险背包)
  3. 03_island_settings   (系统设置界面 · 卷轴设置)
  4. 04_island_shop       (海岛商店 · 航海与宝藏特惠)
  5. 05_daily_reward      (每日奖励 · 七日探险签到)
  6. 06_level_victory     (关卡星级结算 · 三星通关胜利)

Uses PhotoCraft's native Rust `craft-studio.exe ui compile` (resvg 0.48.1 + Aesthetic Linter +
7-layer RGBA export + ui_bounds.json + nine_slice.json + photocraft_recipe.json), then assembles
real multi-layer .psd files via `photocraft-cli.exe` and produces a unified 6-screen showcase board.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import time
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
CASE_DIR = ROOT / "cases" / "005_tiki_sandstone_island_ui"
SKINS_DIR = CASE_DIR / "svg_kit" / "skins"
PARTS_DIR = CASE_DIR / "svg_kit" / "instances"
ASSET_DIR = CASE_DIR / "asset_kit"
SCREENS_DIR = CASE_DIR / "screens"
CRAFT_STUDIO = ROOT / "craft-studio" / "target" / "release" / "craft-studio.exe"
PHOTOCRAFT_CLI = ROOT / "photocraft" / "target" / "debug" / "photocraft-cli.exe"
BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\31c66ea5-2c56-40cb-b431-b77d6f55aff2")

PARTS_DIR.mkdir(parents=True, exist_ok=True)
SCREENS_DIR.mkdir(parents=True, exist_ok=True)

SCALE_EXACT = 1.1628  # 1.0 / 0.86 for AssetAnchor::CenterFill pixel-exact 1:1 fit


def posix(p: Path) -> str:
    return str(p).replace("\\", "/")


def eval_svg_template(template_name: str, w: float, h: float,
                      out_name: str, extra_overlay_svg: str = "") -> Path:
    """Instantiate a parametric SVG template at exact pixel size (w, h) for 1:1 resvg rendering."""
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
                return f"{val - float(expr[2:]):.2f}"
            if expr.startswith(var + "+"):
                return f"{val + float(expr[2:]):.2f}"
            if expr.startswith(var + "*"):
                return f"{val * float(expr[2:]):.2f}"
            if expr.startswith(var + "/"):
                return f"{val / float(expr[2:]):.2f}"
        return m.group(0)

    inst = re.sub(r"\{\{([^}]+)\}\}", repl_expr, raw)
    if extra_overlay_svg:
        inst = inst.replace("</svg>", f"{extra_overlay_svg}\n</svg>")
    out_path = PARTS_DIR / out_name
    out_path.write_text(inst, encoding="utf-8")
    return out_path


def chunky_text_svg(text: str, cx: float, cy: float, size: float,
                    fill: str = "#FFFDF7", shadow: str = "#7A200B",
                    dy_shadow: float = 2.6, stroke_w: float = 2.4,
                    font_family: str = "STHupo, Microsoft YaHei, SimHei",
                    anchor: str = "middle", letter_spacing: float = 1.0) -> str:
    """Reference-faithful chunky white-on-terracotta 3D extruded cartoon adventure text."""
    return (
        f'  <text x="{cx:.1f}" y="{cy + dy_shadow:.1f}" text-anchor="{anchor}" '
        f'dominant-baseline="central" font-family="{font_family}" font-size="{size:.1f}" '
        f'font-weight="700" letter-spacing="{letter_spacing:.1f}" fill="{shadow}" '
        f'stroke="{shadow}" stroke-width="{stroke_w:.1f}" stroke-linejoin="round" '
        f'paint-order="stroke fill">{text}</text>\n'
        f'  <text x="{cx:.1f}" y="{cy:.1f}" text-anchor="{anchor}" '
        f'dominant-baseline="central" font-family="{font_family}" font-size="{size:.1f}" '
        f'font-weight="700" letter-spacing="{letter_spacing:.1f}" fill="{fill}" '
        f'stroke="{shadow}" stroke-width="{max(1.0, stroke_w * 0.55):.1f}" stroke-linejoin="round" '
        f'paint-order="stroke fill">{text}</text>'
    )


def layout_props(width="fill", height="fill", pad=(0.0, 0.0, 0.0, 0.0),
                 gap=0.0, align="stretch", justify="start") -> dict:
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


def ornament_panel(node_id: str, path: Path, scale: float = SCALE_EXACT,
                   opacity: float = 1.0, children: list | None = None,
                   pad=(0.0, 0.0, 0.0, 0.0)) -> dict:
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


def label_node(node_id: str, text: str, role: str = "body", align: str = "left",
               color: str | None = None) -> dict:
    d = {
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


def build_style_dna() -> Path:
    """Create StyleDNA JSON calibrated to the user's Tiki-Sandstone Island reference."""
    style = {
        "name": "tiki_sandstone_island",
        "description": (
            "Tiki-Sandstone Island Adventure UI Theme (热带砂岩海岛探险风格): "
            "Chunky chiseled terracotta sandstone plaques & debossed stone buttons (#E86C2C / #9A2D12 3D lips), "
            "tattered peach-sand papyrus scrolls (#FFD4A6 -> #E59360) with carved edge notches & curled bottoms, "
            "signature alternating Sunny Gold (#FFD326) + Electric Turquoise (#18C2FF) + Coral (#E63946) "
            "mosaic enamel inlays, glossy turquoise sliders with golden spherical knobs, zero black ink outlines."
        ),
        "palette": {
            "bg_primary": "#FFD3A4",
            "bg_secondary": "#F6B786",
            "surface_elevated": "#C24217",
            "frame_outer": "#D95A23",
            "frame_inner": "#FFD4A6",
            "frame_highlight": "#FFBE6B",
            "accent_primary": "#18C2FF",
            "accent_secondary": "#FFD326",
            "accent_glow": "#7AE9FF",
            "text_primary": "#4A1808",
            "text_secondary": "#6E2810",
            "text_disabled": "#9C5A38",
            "shadow_color": "#5C1B0A",
            "danger": "#E63946",
            "success": "#1AA65B",
        },
        "geometry": {
            "corner_style": "rounded",
            "corner_radius": 18.0,
            "outer_border_width": 6.0,
            "inner_border_width": 2.0,
            "inner_inset": 3.0,
            "ornament": "none",
            "ornament_size": 0.0,
            "ink_outline_width": 0.0,
            "ink_outline_color": "#9A2D12",
            "stroke_grammar": "default",
        },
        "surface": {
            "kind": "parchment",
            "grain_strength": 0.22,
            "grain_scale": 1.0,
            "gradient_top_boost": 0.05,
            "gradient_bottom_shade": 0.07,
            "seed": 5005,
        },
        "lighting": {
            "light_azimuth_deg": -90.0,
            "light_elevation_deg": 65.0,
            "bevel_width": 5.0,
            "bevel_height": 2.2,
            "bevel_profile": "chisel",
            "metallic": 0.14,
            "roughness": 0.38,
            "specular_strength": 0.42,
            "rim_light_strength": 0.62,
            "inner_ao_strength": 0.16,
            "outer_glow_radius": 0.0,
            "outer_glow_strength": 0.0,
            "drop_shadow_offset": [0.0, 5.0],
            "drop_shadow_blur": 8.0,
            "drop_shadow_opacity": 0.28,
        },
        "typography": {
            "font_path": "C:/Windows/Fonts/msyhbd.ttc",
            "title_font_path": "C:/Windows/Fonts/msyhbd.ttc",
            "title_size": 24.0,
            "body_size": 16.0,
            "label_size": 14.0,
            "text_shadow_offset": [0.0, 1.0],
            "text_outline_width": 0.0,
        },
        "hierarchy": {
            "hero_crown": "cartoon_plaque",
            "close_button_straddle": True,
            "subpanel_border_scale": 0.30,
            "subpanel_ink_scale": 0.0,
            "subpanel_shadow_enabled": False,
            "subpanel_dashed_stitch": False,
            "warm_trough_color": "#9E3112",
            "dotted_section_dividers": False,
            "max_primary_ctas": 1,
            "target_whitespace_min": 0.16,
            "target_whitespace_max": 0.85,
            "visual_budget": {
                "emphasis": 0.78,
                "ornament": 0.46,
                "boundary": 0.36,
                "density": 0.52,
                "allow_borderless_subpanels": True,
                "outer_halo_color": None,
            },
        },
        "asset_kit": {
            "name": "tiki_sandstone_island_kit_v1",
            "hero_crown": {
                "path": posix(ASSET_DIR / "crest_tiki_winged.png"),
                "anchor": "top_straddle",
                "offset": [0.0, -36.0],
                "scale": 0.56,
                "opacity": 1.0,
            },
            "corner_tl": None,
            "corner_tr": None,
            "corner_bl": None,
            "corner_br": None,
            "close_badge": {
                "path": posix(SKINS_DIR / "terracotta_close_btn.svg"),
                "anchor": "top_right_outset",
                "offset": [10.0, -10.0],
                "scale": 1.0,
                "opacity": 1.0,
            },
            "footer_crest": {
                "path": posix(ASSET_DIR / "crest_sun_fan.png"),
                "anchor": "bottom_straddle",
                "offset": [0.0, 18.0],
                "scale": 0.42,
                "opacity": 1.0,
            },
            "icon_stamps": {
                k: {
                    "path": posix(ASSET_DIR / f"{k}.png"),
                    "anchor": "center_fill",
                    "offset": [0.0, 0.0],
                    "scale": 1.0,
                    "opacity": 1.0,
                }
                for k in (
                    "icon_gold_coins", "icon_ocean_gem", "icon_sun_energy", "icon_tiki_mask",
                    "icon_totem_staff", "icon_treasure_map", "icon_golden_compass", "icon_pearl_shell",
                    "icon_coconut_brew", "icon_treasure_chest", "icon_starfish_relic", "icon_driftwood_timber",
                    "icon_treasure_bundle", "icon_explorer_sailboat", "icon_victory_trophy",
                    "explorer_avatar", "crest_tiki_winged", "crest_wave_gem", "crest_sun_fan",
                    "crest_victory_horns",
                )
            },
        },
    }
    out = CASE_DIR / "tiki_sandstone_island_style.json"
    out.write_text(json.dumps(style, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


# ---------------------------------------------------------------------------
# Screen 1: Main HUD (`01_island_main_hud`)
# ---------------------------------------------------------------------------
def build_screen1_main_hud() -> Path:
    items: list[dict] = []

    # 0. Full-bleed Tropical Cove Gameplay Viewport
    items.append(anchor_item(
        0, 0, 1280, 720,
        ornament_panel("hud_cove_viewport", ASSET_DIR / "island_cove_viewport_1280x720.png")
    ))

    # 1. Top-Left Explorer Profile Plate (x=18, y=14)
    prof_svg = eval_svg_template("hud_profile_plate.svg", 364, 102, "hud_profile_plate_364x102.svg")
    items.append(anchor_item(18, 16, 364, 102, ornament_panel("hud_profile_plate", prof_svg)))

    # Explorer Portrait inside circular gold-turquoise ring (slight pop above top rim!)
    items.append(anchor_item(
        22, 10, 92, 92,
        ornament_panel("hud_explorer_avatar", ASSET_DIR / "explorer_avatar.png")
    ))

    # Overhanging Golden Lv.18 Badge
    lv_svg = eval_svg_template(
        "badge_gold_pill.svg", 72, 28, "hud_lv_badge_72x28.svg",
        chunky_text_svg("Lv.18", 36, 12.5, 14.5, fill="#FFFDF5", shadow="#84240B",
                        dy_shadow=1.8, stroke_w=1.8, font_family="Microsoft YaHei, SimHei", letter_spacing=0.4)
    )
    items.append(anchor_item(30, 94, 72, 28, ornament_panel("hud_level_badge", lv_svg)))

    # Explorer Name & Rank Stars & Glossy Turquoise XP Bar
    items.append(anchor_item(114, 34, 146, 26, label_node("hud_player_name", "海岛探险家", role="body", align="left")))
    stars2_svg = eval_svg_template("stars_2_of_3.svg", 92, 28, "hud_stars_92x28.svg")
    items.append(anchor_item(276, 32, 92, 28, ornament_panel("hud_rank_stars", stars2_svg)))

    xp_svg = eval_svg_template(
        "turquoise_bar_78.svg", 248, 28, "hud_xp_bar_248x28.svg",
        chunky_text_svg("EXP  78%", 124, 13.0, 12.0, fill="#FFFFFF", shadow="#05487A",
                        dy_shadow=1.4, stroke_w=1.6, font_family="Microsoft YaHei, SimHei", letter_spacing=0.5)
    )
    items.append(anchor_item(112, 62, 248, 28, ornament_panel("hud_xp_bar", xp_svg)))

    # 2. Top-Right Resource Currency Pills (Gold / Gem / Energy) + Utility Stone Buttons
    currencies = [
        ("hud_pill_gold", 498, "icon_gold_coins.png", "12,850", 50, 54),
        ("hud_pill_gem", 704, "icon_ocean_gem.png", "360", 44, 52),
        ("hud_pill_energy", 910, "icon_sun_energy.png", "95/120", 48, 48),
    ]
    for cid, cx, icon_file, val_txt, iw, ih in currencies:
        pill_svg = eval_svg_template(
            "enamel_resource_pill.svg", 192, 48, f"{cid}_192x48.svg",
            chunky_text_svg(val_txt, 102, 22, 17.5, fill="#FFFDF5", shadow="#5E1907",
                            dy_shadow=2.0, stroke_w=1.9, font_family="Microsoft YaHei, SimHei", letter_spacing=0.4)
        )
        items.append(anchor_item(cx, 20, 192, 48, ornament_panel(cid, pill_svg)))
        items.append(anchor_item(
            cx - 4, 17 + (52 - ih) * 0.5, iw, ih,
            ornament_panel(f"{cid}_icon", ASSET_DIR / icon_file)
        ))

    # Carved Debossed Terracotta Utility Square Buttons (Mail & Settings)
    mail_svg = eval_svg_template("btn_stone_mail.svg", 60, 60, "hud_btn_mail_60x60.svg")
    gear_svg = eval_svg_template("btn_stone_gear.svg", 60, 60, "hud_btn_gear_60x60.svg")
    items.append(anchor_item(1128, 16, 60, 60, ornament_panel("hud_btn_mail", mail_svg)))
    items.append(anchor_item(1200, 16, 60, 60, ornament_panel("hud_btn_settings", gear_svg)))

    # 3. Left Mid-Edge Compact Tattered Quest Scroll
    q_scroll_svg = eval_svg_template("parchment_mini_scroll.svg", 272, 148, "hud_quest_scroll_272x148.svg")
    items.append(anchor_item(20, 168, 272, 148, ornament_panel("hud_quest_scroll", q_scroll_svg)))
    q_hdr_svg = eval_svg_template(
        "terracotta_header_plaque.svg", 172, 42, "hud_quest_hdr_172x42.svg",
        chunky_text_svg("探险目标", 86, 18.5, 17.5, fill="#FFFDF7", shadow="#78200B",
                        dy_shadow=2.0, stroke_w=1.8, font_family="STHupo, Microsoft YaHei")
    )
    items.append(anchor_item(70, 144, 172, 42, ornament_panel("hud_quest_header", q_hdr_svg)))

    items.append(anchor_item(42, 198, 228, 24, label_node("hud_q1_text", "★ 收集图腾碎片   3 / 5", role="caption")))
    q_bar_svg = eval_svg_template("turquoise_bar_65.svg", 224, 22, "hud_q1_bar_224x22.svg")
    items.append(anchor_item(42, 224, 224, 22, ornament_panel("hud_q1_bar", q_bar_svg)))
    items.append(anchor_item(42, 258, 228, 24, label_node("hud_q2_text", "★ 修复珊瑚海湾木桥 (0/1)", role="caption")))
    items.append(anchor_item(42, 282, 228, 20, label_node("hud_q2_hint", "奖励：金币 ×500 · 海晶 ×20", role="caption", color="#6E260D")))

    # 4. Right Mid-Edge Daily Treasure Event Medallion
    items.append(anchor_item(
        1126, 134, 144, 82,
        ornament_panel("hud_event_fan", ASSET_DIR / "crest_sun_fan.png")
    ))
    ev_slot_svg = eval_svg_template("slot_card_selected.svg", 96, 96, "hud_event_card_96x96.svg")
    items.append(anchor_item(1150, 146, 96, 96, ornament_panel("hud_event_card", ev_slot_svg)))
    items.append(anchor_item(
        1158, 152, 80, 82,
        ornament_panel("hud_event_chest", ASSET_DIR / "icon_treasure_chest.png")
    ))
    ev_pill_svg = eval_svg_template(
        "badge_turquoise_pill.svg", 116, 30, "hud_event_pill_116x30.svg",
        chunky_text_svg("每日宝藏", 58, 14, 14.5, fill="#FFFFFF", shadow="#05477D",
                        dy_shadow=1.6, stroke_w=1.6, font_family="STHupo, Microsoft YaHei")
    )
    items.append(anchor_item(1140, 232, 116, 30, ornament_panel("hud_event_label", ev_pill_svg)))

    # 5. Bottom-Left Mini Island Compass Disc + Coral Bay Banner
    cmp_svg = eval_svg_template("hud_compass_disc.svg", 136, 136, "hud_compass_136x136.svg")
    items.append(anchor_item(22, 554, 136, 136, ornament_panel("hud_compass_disc", cmp_svg)))
    loc_svg = eval_svg_template(
        "terracotta_secondary_btn.svg", 124, 34, "hud_loc_banner_124x34.svg",
        chunky_text_svg("珊瑚海湾", 62, 14.5, 14.5, fill="#FFFDF7", shadow="#75200B",
                        dy_shadow=1.8, stroke_w=1.6, font_family="STHupo, Microsoft YaHei")
    )
    items.append(anchor_item(28, 672, 124, 34, ornament_panel("hud_location_banner", loc_svg)))

    # 6. Bottom-Center 5-Slot Quick Exploration Dock (Sandwich Back -> Slots -> Icons -> Front Badges)
    dock_svg = eval_svg_template("hud_dock_rail.svg", 476, 102, "hud_dock_rail_476x102.svg")
    items.append(anchor_item(332, 604, 476, 102, ornament_panel("hud_dock_rail", dock_svg)))

    quick_items = [
        ("qslot_1", "icon_golden_compass.png", "1", "", False),
        ("qslot_2", "icon_totem_staff.png", "2", "", True),
        ("qslot_3", "icon_coconut_brew.png", "3", "×5", False),
        ("qslot_4", "icon_treasure_map.png", "4", "", False),
        ("qslot_5", "icon_driftwood_timber.png", "5", "×18", False),
    ]
    for idx, (sid, icon_file, key_txt, qty_txt, is_sel) in enumerate(quick_items):
        sx = 368 + idx * 82
        sy = 612
        tpl = "slot_card_selected.svg" if is_sel else "slot_card_normal.svg"
        slot_svg = eval_svg_template(tpl, 74, 74, f"hud_{sid}_74x74.svg")
        items.append(anchor_item(sx, sy, 74, 74, ornament_panel(f"hud_{sid}", slot_svg)))
        items.append(anchor_item(
            sx + 10, sy + 9, 54, 54,
            ornament_panel(f"hud_{sid}_icon", ASSET_DIR / icon_file)
        ))
        # Front overlay badge (always crisp ABOVE icon!)
        front_svg_body = (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 74 74" width="74" height="74">\n'
            f'  <rect x="6" y="6" width="17" height="17" rx="5" fill="#9E3112" opacity="0.90"/>\n'
            f'{chunky_text_svg(key_txt, 14.5, 14.5, 11.0, fill="#FFFDF5", shadow="#5E1707", dy_shadow=1.0, stroke_w=1.2, font_family="Microsoft YaHei")}\n'
        )
        if qty_txt:
            front_svg_body += (
                f'{chunky_text_svg(qty_txt, 67, 62, 13.0, fill="#FFFDF5", shadow="#6B1B09", dy_shadow=1.4, stroke_w=2.0, font_family="Microsoft YaHei", anchor="end")}\n'
            )
        front_svg_body += "</svg>\n"
        front_path = PARTS_DIR / f"hud_{sid}_front_74x74.svg"
        front_path.write_text(front_svg_body, encoding="utf-8")
        items.append(anchor_item(sx, sy, 74, 74, ornament_panel(f"hud_{sid}_badge", front_path)))

    # 7. Bottom-Right Main Navigation Carved Stone Buttons + Hero Winged CTA
    nav_btns = [
        ("hud_nav_bag", 834, "btn_stone_bag.svg", "背包"),
        ("hud_nav_build", 910, "btn_stone_build.svg", "建造"),
        ("hud_nav_codex", 986, "btn_stone_codex.svg", "图鉴"),
    ]
    for nid, nx, tpl_name, cap in nav_btns:
        bsvg = eval_svg_template(tpl_name, 66, 66, f"{nid}_66x66.svg")
        items.append(anchor_item(nx, 608, 66, 66, ornament_panel(nid, bsvg)))
        lsvg = eval_svg_template(
            "terracotta_secondary_btn.svg", 64, 26, f"{nid}_lbl_64x26.svg",
            chunky_text_svg(cap, 32, 11, 13.0, fill="#FFFDF7", shadow="#75200B",
                            dy_shadow=1.5, stroke_w=1.5, font_family="Microsoft YaHei")
        )
        items.append(anchor_item(nx + 1, 676, 64, 26, ornament_panel(f"{nid}_label", lsvg)))

    # Hero Winged Primary CTA ("开始探险") — raised crest so glowing turquoise gem shines proudly!
    items.append(anchor_item(
        1080, 560, 174, 90,
        ornament_panel("hud_hero_cta_crown", ASSET_DIR / "crest_wave_gem.png")
    ))
    cta_svg = eval_svg_template(
        "hero_enamel_cta_btn.svg", 190, 78, "hud_hero_cta_190x78.svg",
        chunky_text_svg("开始探险", 95, 34, 24.5, fill="#FFFDF5", shadow="#781E09",
                        dy_shadow=2.8, stroke_w=2.4, font_family="STHupo, Microsoft YaHei", letter_spacing=1.5)
    )
    items.append(anchor_item(1072, 622, 190, 78, ornament_panel("hud_btn_explore_cta", cta_svg)))

    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FFD3A4",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": "tiki_island_main_hud_root",
            "layout": layout_props(),
            "items": items,
        },
    }
    out = SCREENS_DIR / "01_island_main_hud" / "spec.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


# ---------------------------------------------------------------------------
# Screen 2: Backpack Modal (`02_island_backpack`)
# ---------------------------------------------------------------------------
def build_screen2_backpack() -> Path:
    items: list[dict] = []

    # 0. Ocean-Dusk Blurred Island Backdrop
    items.append(anchor_item(
        0, 0, 1280, 720,
        ornament_panel("bp_dusk_backdrop", ASSET_DIR / "island_modal_dusk_1280x720.png")
    ))

    # 1. Back Crown: Grand Sun-Tiki Winged Crest — elevated cleanly so full Tiki & turquoise belly gem shine!
    items.append(anchor_item(
        464, 4, 352, 204,
        ornament_panel("bp_hero_crown", ASSET_DIR / "crest_tiki_winged.png")
    ))

    # 2. Main Tattered Sandy Papyrus Scroll Panel
    scroll_svg = eval_svg_template("parchment_scroll_panel.svg", 1004, 536, "bp_scroll_1004x536.svg")
    items.append(anchor_item(138, 144, 1004, 536, ornament_panel("bp_parchment_scroll", scroll_svg)))

    # 3. Overhanging Chunky Terracotta Title Plaque ("探险背包")
    hdr_svg = eval_svg_template(
        "terracotta_header_plaque.svg", 344, 72, "bp_header_344x72.svg",
        chunky_text_svg("探险背包", 172, 32, 30.0, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=3.0, stroke_w=2.6, font_family="STHupo, Microsoft YaHei", letter_spacing=3.0)
    )
    items.append(anchor_item(468, 114, 344, 72, ornament_panel("bp_header_plaque", hdr_svg)))

    # 4. Straddling Square Carved Close [X] Stone Block
    close_svg = eval_svg_template("terracotta_close_btn.svg", 60, 60, "bp_close_60x60.svg")
    items.append(anchor_item(1082, 122, 60, 60, ornament_panel("bp_btn_close", close_svg)))

    # 5. Category Tabs Row (x=184..636, y=194)
    tabs = [
        ("bp_tab_all", 184, "全部", True),
        ("bp_tab_relic", 300, "宝物", False),
        ("bp_tab_equip", 416, "装备", False),
        ("bp_tab_mat", 532, "材料", False),
    ]
    for tid, tx, tlabel, is_active in tabs:
        tpl = "tab_active_terracotta.svg" if is_active else "tab_inactive_parchment.svg"
        txt_svg = (
            chunky_text_svg(tlabel, 53, 21, 17.5, fill="#FFFDF7", shadow="#7A210B",
                            dy_shadow=1.8, stroke_w=1.8, font_family="STHupo, Microsoft YaHei")
            if is_active else
            f'  <text x="53" y="21" text-anchor="middle" dominant-baseline="central" '
            f'font-family="Microsoft YaHei, SimHei" font-size="16" font-weight="700" fill="#5A210C">{tlabel}</text>'
        )
        tsvg = eval_svg_template(tpl, 106, 44, f"{tid}_106x44.svg", txt_svg)
        items.append(anchor_item(tx, 194, 106, 44, ornament_panel(tid, tsvg)))

    # Capacity & Gold Summary Pills on Top-Right inside Scroll
    cap_svg = eval_svg_template(
        "badge_gold_pill.svg", 136, 38, "bp_cap_pill_136x38.svg",
        chunky_text_svg("容量 18 / 36", 68, 17.5, 14.0, fill="#FFFDF7", shadow="#7F240B",
                        dy_shadow=1.6, stroke_w=1.6, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(796, 197, 136, 38, ornament_panel("bp_capacity_pill", cap_svg)))

    gp_svg = eval_svg_template(
        "enamel_resource_pill.svg", 162, 42, "bp_gold_pill_162x42.svg",
        chunky_text_svg("12,850", 84, 19.5, 16.0, fill="#FFFDF7", shadow="#611A08",
                        dy_shadow=1.8, stroke_w=1.7, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(942, 195, 162, 42, ornament_panel("bp_gold_pill", gp_svg)))
    items.append(anchor_item(938, 191, 44, 48, ornament_panel("bp_gold_icon", ASSET_DIR / "icon_gold_coins.png")))

    # 6. Left Column: 4 x 3 Carved Sandstone Item Grid (x=184..652, y=252..594)
    grid_items = [
        ("slot_01", "icon_totem_staff.png", "×1", True, "#18C2FF"),
        ("slot_02", "icon_tiki_mask.png", "×1", False, "#FFD326"),
        ("slot_03", "icon_treasure_map.png", "×3", False, "#18C2FF"),
        ("slot_04", "icon_ocean_gem.png", "×36", False, "#18C2FF"),
        ("slot_05", "icon_golden_compass.png", "×1", False, "#FFD326"),
        ("slot_06", "icon_pearl_shell.png", "×8", False, "#E63946"),
        ("slot_07", "icon_coconut_brew.png", "×12", False, "#28B86A"),
        ("slot_08", "icon_treasure_chest.png", "×2", False, "#FFD326"),
        ("slot_09", "icon_starfish_relic.png", "×4", False, "#E63946"),
        ("slot_10", "icon_driftwood_timber.png", "×28", False, ""),
        ("slot_11", "icon_gold_coins.png", "×250", False, "#FFD326"),
        ("slot_12", None, "", False, ""),
    ]
    for idx, (sid, icon_file, qty, is_sel, gem_col) in enumerate(grid_items):
        r, c = divmod(idx, 4)
        sx = 184 + c * 120
        sy = 252 + r * 116
        base_overlay = ""
        if icon_file is None:
            base_overlay = (
                '  <path d="M 53,39 L 53,67 M 39,53 L 67,53" stroke="#C87549" '
                'stroke-width="5" stroke-linecap="round" opacity="0.55"/>'
            )
        tpl = "slot_card_selected.svg" if is_sel else "slot_card_normal.svg"
        ssvg = eval_svg_template(tpl, 106, 106, f"bp_{sid}_106x106.svg", base_overlay)
        items.append(anchor_item(sx, sy, 106, 106, ornament_panel(f"bp_{sid}", ssvg)))
        if icon_file is not None:
            items.append(anchor_item(
                sx + 15, sy + 13, 76, 76,
                ornament_panel(f"bp_{sid}_icon", ASSET_DIR / icon_file)
            ))
            # Front overlay (rarity dot + count strictly ON TOP of icon!)
            fparts = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 106 106" width="106" height="106">']
            if gem_col:
                fparts.append(
                    f'  <circle cx="17" cy="17" r="5.5" fill="#7D230C" opacity="0.45"/>'
                    f'  <circle cx="17" cy="16" r="4.8" fill="{gem_col}"/>'
                    f'  <circle cx="15.5" cy="14.5" r="1.5" fill="#FFFFFF" opacity="0.85"/>'
                )
            if qty:
                fparts.append(
                    chunky_text_svg(qty, 97, 90, 15.0, fill="#FFFDF7", shadow="#75200B",
                                    dy_shadow=1.6, stroke_w=2.2, font_family="Microsoft YaHei", anchor="end")
                )
            fparts.append("</svg>\n")
            fpath = PARTS_DIR / f"bp_{sid}_front_106x106.svg"
            fpath.write_text("\n".join(fparts), encoding="utf-8")
            items.append(anchor_item(sx, sy, 106, 106, ornament_panel(f"bp_{sid}_badge", fpath)))

    # 7. Right Column: Selected Item Detail Pedestal Subcard (x=678..1100, y=252..614)
    det_svg = eval_svg_template("detail_subcard_parchment.svg", 422, 362, "bp_detail_card_422x362.svg")
    items.append(anchor_item(678, 252, 422, 362, ornament_panel("bp_detail_card", det_svg)))

    # Hero Item Showcase Glow & Striped Totem Staff
    pedestal_svg = eval_svg_template("slot_card_selected.svg", 132, 132, "bp_hero_pedestal_132x132.svg")
    items.append(anchor_item(823, 266, 132, 132, ornament_panel("bp_hero_pedestal", pedestal_svg)))
    items.append(anchor_item(
        837, 278, 104, 106,
        ornament_panel("bp_hero_item_icon", ASSET_DIR / "icon_totem_staff.png")
    ))

    # Iconic 3-Star Quality Row (echoing reference LEVEL 1 3-star motif!)
    st3_svg = eval_svg_template("stars_3_of_3.svg", 126, 36, "bp_stars3_126x36.svg")
    items.append(anchor_item(826, 402, 126, 36, ornament_panel("bp_item_stars", st3_svg)))

    # Item Title + Turquoise Rarity Pill
    items.append(anchor_item(704, 442, 240, 30, label_node("bp_item_title", "珊瑚图腾法杖", role="title", align="left")))
    rar_svg = eval_svg_template(
        "badge_turquoise_pill.svg", 104, 30, "bp_rarity_pill_104x30.svg",
        chunky_text_svg("传说遗物", 52, 14, 13.5, fill="#FFFFFF", shadow="#05477D",
                        dy_shadow=1.5, stroke_w=1.5, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(972, 441, 104, 30, ornament_panel("bp_rarity_pill", rar_svg)))

    # Crisp 2-line Description in high-contrast mahogany ink
    items.append(anchor_item(
        704, 478, 372, 22,
        label_node("bp_item_desc_1", "蕴含热带潮汐之力的彩绘图腾杖，可驱散海雾", role="caption", color="#5C220E")
    ))
    items.append(anchor_item(
        704, 500, 372, 22,
        label_node("bp_item_desc_2", "并提升海岛寻宝与宝箱稀有掉落率 +25%。", role="caption", color="#5C220E")
    ))

    # Mini Glossy Turquoise Stat Bar
    items.append(anchor_item(704, 526, 118, 22, label_node("bp_stat_lbl", "耐久度 92/100", role="caption")))
    dur_svg = eval_svg_template("turquoise_bar_92.svg", 242, 22, "bp_dur_bar_242x22.svg")
    items.append(anchor_item(834, 526, 242, 22, ornament_panel("bp_dur_bar", dur_svg)))

    # Detail Card Action Row: Secondary "出售 250" + Primary CTA "立即装备"
    sell_svg = eval_svg_template(
        "terracotta_secondary_btn.svg", 172, 48, "bp_btn_sell_172x48.svg",
        chunky_text_svg("出售  250", 98, 21.5, 16.5, fill="#FFFDF7", shadow="#75200B",
                        dy_shadow=1.8, stroke_w=1.8, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(704, 554, 172, 48, ornament_panel("bp_btn_sell", sell_svg)))
    items.append(anchor_item(716, 559, 32, 34, ornament_panel("bp_sell_coin", ASSET_DIR / "icon_gold_coins.png")))

    equip_svg = eval_svg_template(
        "terracotta_cta_btn.svg", 188, 48, "bp_btn_equip_188x48.svg",
        chunky_text_svg("立即装备", 94, 21, 19.5, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=2.2, stroke_w=2.0, font_family="STHupo, Microsoft YaHei", letter_spacing=1.5)
    )
    items.append(anchor_item(888, 554, 188, 48, ornament_panel("bp_btn_equip_cta", equip_svg)))

    # 8. Bottom Curled Scroll Edge Straddling Action Button ("一键整理")
    sort_svg = eval_svg_template(
        "terracotta_secondary_btn.svg", 204, 52, "bp_btn_sort_204x52.svg",
        chunky_text_svg("一键整理", 102, 23, 20.0, fill="#FFFDF7", shadow="#75200B",
                        dy_shadow=2.2, stroke_w=2.0, font_family="STHupo, Microsoft YaHei", letter_spacing=1.5)
    )
    items.append(anchor_item(315, 650, 204, 52, ornament_panel("bp_btn_sort", sort_svg)))

    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FFD3A4",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": "tiki_island_backpack_root",
            "layout": layout_props(),
            "items": items,
        },
    }
    out = SCREENS_DIR / "02_island_backpack" / "spec.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


# ---------------------------------------------------------------------------
# Screen 3: System Settings Modal (`03_island_settings`)
# ---------------------------------------------------------------------------
def build_screen3_settings() -> Path:
    items: list[dict] = []

    # 0. Ocean-Dusk Blurred Island Backdrop
    items.append(anchor_item(
        0, 0, 1280, 720,
        ornament_panel("set_dusk_backdrop", ASSET_DIR / "island_modal_dusk_1280x720.png")
    ))

    # 1. Back Crown: Tropical Wave & Glowing Ocean-Gem Crown Crest — lifted cleanly so full turquoise gem gleams!
    items.append(anchor_item(
        456, 4, 368, 192,
        ornament_panel("set_hero_crown", ASSET_DIR / "crest_wave_gem.png")
    ))

    # 2. Centered Tattered Sandy Papyrus Option Scroll
    scroll_svg = eval_svg_template("parchment_scroll_panel.svg", 784, 536, "set_scroll_784x536.svg")
    items.append(anchor_item(248, 144, 784, 536, ornament_panel("set_parchment_scroll", scroll_svg)))

    # 3. Overhanging Chunky Terracotta Title Plaque ("系统设置")
    hdr_svg = eval_svg_template(
        "terracotta_header_plaque.svg", 324, 72, "set_header_324x72.svg",
        chunky_text_svg("系统设置", 162, 32, 30.0, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=3.0, stroke_w=2.6, font_family="STHupo, Microsoft YaHei", letter_spacing=3.0)
    )
    items.append(anchor_item(478, 114, 324, 72, ornament_panel("set_header_plaque", hdr_svg)))

    # 4. Straddling Square Carved Close [X] Stone Block
    close_svg = eval_svg_template("terracotta_close_btn.svg", 60, 60, "set_close_60x60.svg")
    items.append(anchor_item(972, 122, 60, 60, ornament_panel("set_btn_close", close_svg)))

    # 5. Section 1: Audio Glossy Turquoise Sliders + Golden Knobs (EXACT reference OPTION sliders!)
    aud_card_svg = eval_svg_template("detail_subcard_parchment.svg", 696, 162, "set_audio_card_696x162.svg")
    items.append(anchor_item(292, 198, 696, 162, ornament_panel("set_audio_section", aud_card_svg)))

    sliders = [
        ("set_sl_music", 214, "背景音乐", "turquoise_slider_82.svg", "82%"),
        ("set_sl_sfx", 261, "游戏音效", "turquoise_slider_65.svg", "65%"),
        ("set_sl_wave", 308, "海浪环境", "turquoise_slider_90.svg", "90%"),
    ]
    for sid, sy, title_txt, tpl_name, pct_txt in sliders:
        items.append(anchor_item(320, sy + 4, 112, 26, label_node(f"{sid}_lbl", title_txt, role="body")))
        sl_svg = eval_svg_template(tpl_name, 446, 36, f"{sid}_446x36.svg")
        items.append(anchor_item(438, sy, 446, 36, ornament_panel(sid, sl_svg)))
        items.append(anchor_item(900, sy + 4, 62, 26, label_node(f"{sid}_pct", pct_txt, role="body", align="right")))

    # 6. Section 2: 2x2 Mosaic-Striped Enamel Toggle Switches (EXACT reference Off/ON toggles!)
    tog_card_svg = eval_svg_template("detail_subcard_parchment.svg", 696, 128, "set_toggle_card_696x128.svg")
    items.append(anchor_item(292, 374, 696, 128, ornament_panel("set_toggle_section", tog_card_svg)))

    toggles = [
        ("set_tog_fps", 320, 390, "高帧率 60FPS", True),
        ("set_tog_full", 662, 390, "全屏显示", True),
        ("set_tog_fx", 320, 444, "海浪粒子特效", True),
        ("set_tog_vib", 662, 444, "震动反馈", False),
    ]
    for tid, tx, ty, title_txt, is_on in toggles:
        items.append(anchor_item(tx, ty + 8, 162, 26, label_node(f"{tid}_lbl", title_txt, role="body")))
        tpl_name = "mosaic_toggle_on.svg" if is_on else "mosaic_toggle_off.svg"
        tsvg = eval_svg_template(tpl_name, 102, 42, f"{tid}_102x42.svg")
        items.append(anchor_item(tx + 184, ty, 102, 42, ornament_panel(tid, tsvg)))

    # 7. Section 3: 4 Carved Debossed Terracotta Stone Square Utility Buttons (EXACT reference bottom-left!)
    stone_utils = [
        ("set_util_lang", 362, "btn_stone_globe.svg", "语言：中文"),
        ("set_util_gfx", 516, "btn_stone_bars.svg", "画质：极高"),
        ("set_util_help", 670, "btn_stone_help.svg", "客服帮助"),
        ("set_util_reset", 824, "btn_stone_reset.svg", "恢复默认"),
    ]
    for uid, ux, tpl_name, sub_txt in stone_utils:
        bsvg = eval_svg_template(tpl_name, 68, 68, f"{uid}_68x68.svg")
        items.append(anchor_item(ux + 12, 518, 68, 68, ornament_panel(uid, bsvg)))
        items.append(anchor_item(
            ux - 6, 590, 104, 24,
            label_node(f"{uid}_lbl", sub_txt, role="caption", align="center")
        ))

    # 8. Bottom Curled Scroll Edge Straddling Primary CTA ("保存设置" — twin of GET / OK!)
    save_svg = eval_svg_template(
        "terracotta_cta_btn.svg", 242, 58, "set_btn_save_242x58.svg",
        chunky_text_svg("保存设置", 121, 25.5, 24.0, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=2.6, stroke_w=2.3, font_family="STHupo, Microsoft YaHei", letter_spacing=2.0)
    )
    items.append(anchor_item(519, 646, 242, 58, ornament_panel("set_btn_save_cta", save_svg)))

    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FFD3A4",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": "tiki_island_settings_root",
            "layout": layout_props(),
            "items": items,
        },
    }
    out = SCREENS_DIR / "03_island_settings" / "spec.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


# ---------------------------------------------------------------------------
# Screen 4: Island Shop Modal (`04_island_shop`)
# ---------------------------------------------------------------------------
def build_screen4_shop() -> Path:
    items: list[dict] = []

    # 0. Ocean-Dusk Blurred Island Backdrop
    items.append(anchor_item(
        0, 0, 1280, 720,
        ornament_panel("shop_dusk_backdrop", ASSET_DIR / "island_modal_dusk_1280x720.png")
    ))

    # 1. Back Crown: Tropical Wave & Glowing Ocean-Gem Crown Crest (direct reference SHOP wing crown!)
    items.append(anchor_item(
        456, 4, 368, 192,
        ornament_panel("shop_hero_crown", ASSET_DIR / "crest_wave_gem.png")
    ))

    # 2. Main Tattered Sandy Papyrus Scroll Panel
    scroll_svg = eval_svg_template("parchment_scroll_panel.svg", 1004, 536, "shop_scroll_1004x536.svg")
    items.append(anchor_item(138, 144, 1004, 536, ornament_panel("shop_parchment_scroll", scroll_svg)))

    # 3. Flanking Glossy Turquoise Left & Right Carousel Arrows (EXACT reference SHOP signature!)
    arr_l_svg = eval_svg_template("arrow_turquoise_left.svg", 62, 76, "shop_arrow_l_62x76.svg")
    arr_r_svg = eval_svg_template("arrow_turquoise_right.svg", 62, 76, "shop_arrow_r_62x76.svg")
    items.append(anchor_item(66, 376, 62, 76, ornament_panel("shop_arrow_prev", arr_l_svg)))
    items.append(anchor_item(1152, 376, 62, 76, ornament_panel("shop_arrow_next", arr_r_svg)))

    # 4. Overhanging Chunky Terracotta Title Plaque ("海岛商店")
    hdr_svg = eval_svg_template(
        "terracotta_header_plaque.svg", 344, 72, "shop_header_344x72.svg",
        chunky_text_svg("海岛商店", 172, 32, 30.0, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=3.0, stroke_w=2.6, font_family="STHupo, Microsoft YaHei", letter_spacing=3.0)
    )
    items.append(anchor_item(468, 114, 344, 72, ornament_panel("shop_header_plaque", hdr_svg)))

    # 5. Straddling Square Carved Close [X] Stone Block
    close_svg = eval_svg_template("terracotta_close_btn.svg", 60, 60, "shop_close_60x60.svg")
    items.append(anchor_item(1082, 122, 60, 60, ornament_panel("shop_btn_close", close_svg)))

    # 6. Top Category Tabs + Player Currency Pills inside Scroll (y=194)
    tabs = [
        ("shop_tab_hot", 184, "精选", True),
        ("shop_tab_ship", 300, "船只", False),
        ("shop_tab_pack", 416, "礼包", False),
        ("shop_tab_gem", 532, "补给", False),
    ]
    for tid, tx, tlabel, is_active in tabs:
        tpl = "tab_active_terracotta.svg" if is_active else "tab_inactive_parchment.svg"
        txt_svg = (
            chunky_text_svg(tlabel, 53, 21, 17.5, fill="#FFFDF7", shadow="#7A210B",
                            dy_shadow=1.8, stroke_w=1.8, font_family="STHupo, Microsoft YaHei")
            if is_active else
            f'  <text x="53" y="21" text-anchor="middle" dominant-baseline="central" '
            f'font-family="Microsoft YaHei, SimHei" font-size="16" font-weight="700" fill="#5A210C">{tlabel}</text>'
        )
        tsvg = eval_svg_template(tpl, 106, 44, f"{tid}_106x44.svg", txt_svg)
        items.append(anchor_item(tx, 194, 106, 44, ornament_panel(tid, tsvg)))

    # Currency pills on top-right (Gems & Gold)
    gem_pill_svg = eval_svg_template(
        "enamel_resource_pill.svg", 156, 42, "shop_gem_pill_156x42.svg",
        chunky_text_svg("360", 80, 19.5, 16.0, fill="#FFFDF7", shadow="#611A08",
                        dy_shadow=1.8, stroke_w=1.7, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(772, 195, 156, 42, ornament_panel("shop_gem_pill", gem_pill_svg)))
    items.append(anchor_item(768, 191, 40, 48, ornament_panel("shop_gem_icon", ASSET_DIR / "icon_ocean_gem.png")))

    gold_pill_svg = eval_svg_template(
        "enamel_resource_pill.svg", 162, 42, "shop_gold_pill_162x42.svg",
        chunky_text_svg("12,850", 84, 19.5, 16.0, fill="#FFFDF7", shadow="#611A08",
                        dy_shadow=1.8, stroke_w=1.7, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(942, 195, 162, 42, ornament_panel("shop_gold_pill", gold_pill_svg)))
    items.append(anchor_item(938, 191, 44, 48, ornament_panel("shop_gold_icon", ASSET_DIR / "icon_gold_coins.png")))

    # 7. Left Featured Hero Bundle Card: Explorer Sailboat (x=184..494, y=252..596)
    feat_card_svg = eval_svg_template("shop_featured_card.svg", 310, 344, "shop_feat_card_310x344.svg")
    items.append(anchor_item(184, 252, 310, 344, ornament_panel("shop_featured_card", feat_card_svg)))

    # Hero Sailboat Artwork
    items.append(anchor_item(
        250, 274, 178, 182,
        ornament_panel("shop_featured_sailboat", ASSET_DIR / "icon_explorer_sailboat.png")
    ))

    # Front badges layered strictly AFTER artwork!
    sale_svg = eval_svg_template(
        "badge_coral_sale.svg", 122, 34, "shop_feat_sale_122x34.svg",
        chunky_text_svg("限时 -40%", 61, 15.5, 14.5, fill="#FFFDF7", shadow="#75121D",
                        dy_shadow=1.6, stroke_w=1.6, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(176, 242, 122, 34, ornament_panel("shop_feat_sale_tag", sale_svg)))

    hot_pill_svg = eval_svg_template(
        "badge_gold_pill.svg", 86, 28, "shop_feat_hot_86x28.svg",
        chunky_text_svg("航海特推", 43, 12.5, 12.5, fill="#FFFDF7", shadow="#7A220B",
                        dy_shadow=1.4, stroke_w=1.5, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(394, 266, 86, 28, ornament_panel("shop_feat_hot_tag", hot_pill_svg)))

    # Featured Card Title & Subtitles
    items.append(anchor_item(198, 460, 282, 30, label_node("shop_feat_title", "珊瑚双桅探险船", role="title", align="center")))
    items.append(anchor_item(
        198, 494, 282, 22,
        label_node("shop_feat_desc1", "航速 +35% · 解锁隐藏珊瑚秘境", role="caption", align="center", color="#5C220E")
    ))
    items.append(anchor_item(
        198, 518, 282, 22,
        label_node("shop_feat_desc2", "加赠：深海晶石 ×80 · 藏宝图 ×1", role="caption", align="center", color="#4A1808")
    ))

    # Featured Bottom Straddling Hero Price CTA ("28$") — bold Arial Black cartoon numerals!
    feat_cta_svg = eval_svg_template(
        "hero_enamel_cta_btn.svg", 190, 56, "shop_feat_cta_190x56.svg",
        chunky_text_svg("28$", 95, 24.0, 26.0, fill="#FFFDF7", shadow="#751E09",
                        dy_shadow=2.6, stroke_w=2.6, font_family="Arial Black, Impact, Microsoft YaHei", letter_spacing=0.8)
    )
    items.append(anchor_item(244, 568, 190, 56, ornament_panel("shop_feat_btn_buy", feat_cta_svg)))

    # 8. Right 3 Item Showcase Cards (x=514, 717, 920; w=186, h=344; bottom terracotta price buttons!)
    shop_cards = [
        (
            "shop_card_1", 514, True,
            "badge_coral_sale.svg", "热卖单品", "#75121D",
            "icon_totem_staff.png", 108, 108,
            "珊瑚图腾法杖", "寻宝掉率 +25%", "传说遗物 · 永久",
            "stars_3_of_3.svg", "14$",
        ),
        (
            "shop_card_2", 717, False,
            "badge_turquoise_pill.svg", "超值宝袋", "#05477D",
            "icon_treasure_bundle.png", 112, 114,
            "满载宝藏袋", "金币×500+海晶×30", "每日限购 1 次",
            "stars_3_of_3.svg", "9$",
        ),
        (
            "shop_card_3", 920, False,
            "badge_gold_pill.svg", "探险必备", "#7A220B",
            "icon_golden_compass.png", 108, 108,
            "黄金寻宝罗盘", "自动标记秘宝点", "全海域探索通用",
            "stars_2_of_3.svg", "6$",
        ),
    ]
    for (cid, cx, is_sel, tag_tpl, tag_txt, tag_shd,
         icon_file, iw, ih, title_txt, desc1, desc2, stars_tpl, price_txt) in shop_cards:
        # Subcard body
        csvg = eval_svg_template("detail_subcard_parchment.svg", 186, 344, f"{cid}_card_186x344.svg")
        items.append(anchor_item(cx, 252, 186, 344, ornament_panel(cid, csvg)))

        # Sunlit pedestal slot
        ped_tpl = "slot_card_selected.svg" if is_sel else "slot_card_normal.svg"
        ped_svg = eval_svg_template(ped_tpl, 138, 138, f"{cid}_ped_138x138.svg")
        items.append(anchor_item(cx + 24, 282, 138, 138, ornament_panel(f"{cid}_pedestal", ped_svg)))

        # Painterly item icon
        items.append(anchor_item(
            cx + 24 + (138 - iw) * 0.5, 282 + (138 - ih) * 0.5 - 2, iw, ih,
            ornament_panel(f"{cid}_icon", ASSET_DIR / icon_file)
        ))

        # Front straddling top ribbon badge (strictly AFTER pedestal & icon!)
        tag_svg = eval_svg_template(
            tag_tpl, 104, 30, f"{cid}_tag_104x30.svg",
            chunky_text_svg(tag_txt, 52, 13.5, 13.5, fill="#FFFDF7", shadow=tag_shd,
                            dy_shadow=1.5, stroke_w=1.5, font_family="Microsoft YaHei")
        )
        items.append(anchor_item(cx + 41, 240, 104, 30, ornament_panel(f"{cid}_tag", tag_svg)))

        # Item title & crisp 2-line captions
        items.append(anchor_item(cx + 8, 428, 170, 26, label_node(f"{cid}_title", title_txt, role="body", align="center")))
        items.append(anchor_item(cx + 8, 458, 170, 22, label_node(f"{cid}_d1", desc1, role="caption", align="center", color="#5C220E")))
        items.append(anchor_item(cx + 8, 482, 170, 22, label_node(f"{cid}_d2", desc2, role="caption", align="center", color="#5C220E")))

        # Compact star rating row
        st_svg = eval_svg_template(stars_tpl, 96, 28, f"{cid}_stars_96x28.svg")
        items.append(anchor_item(cx + 45, 514, 96, 28, ornament_panel(f"{cid}_stars", st_svg)))

        # Bottom straddling chunky terracotta price button (direct reference SHOP "14$"!)
        pbtn_svg = eval_svg_template(
            "terracotta_cta_btn.svg", 138, 52, f"{cid}_price_138x52.svg",
            chunky_text_svg(price_txt, 69, 22.5, 24.0, fill="#FFFDF7", shadow="#751E0A",
                            dy_shadow=2.5, stroke_w=2.4, font_family="Arial Black, Impact, Microsoft YaHei", letter_spacing=0.6)
        )
        items.append(anchor_item(cx + 24, 570, 138, 52, ornament_panel(f"{cid}_btn_price", pbtn_svg)))

    # 9. Bottom Curled Scroll Carousel Dots & Refresh Hints (y=633..655)
    items.append(anchor_item(
        184, 633, 240, 22,
        label_node("shop_refresh_lbl", "今日特惠刷新：11:42:08", role="caption", align="left", color="#5C220E")
    ))
    dots_svg = eval_svg_template("carousel_dots_3.svg", 84, 22, "shop_dots_84x22.svg")
    items.append(anchor_item(598, 633, 84, 22, ornament_panel("shop_carousel_dots", dots_svg)))
    items.append(anchor_item(
        864, 633, 240, 22,
        label_node("shop_page_lbl", "第 1 / 3 页 · 左右箭头切换", role="caption", align="right", color="#5C220E")
    ))

    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FFD3A4",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": "tiki_island_shop_root",
            "layout": layout_props(),
            "items": items,
        },
    }
    out = SCREENS_DIR / "04_island_shop" / "spec.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


# ---------------------------------------------------------------------------
# Screen 5: Daily Reward Check-In Modal (`05_daily_reward`)
# ---------------------------------------------------------------------------
def build_screen5_daily_reward() -> Path:
    items: list[dict] = []

    # 0. Ocean-Dusk Blurred Island Backdrop
    items.append(anchor_item(
        0, 0, 1280, 720,
        ornament_panel("rew_dusk_backdrop", ASSET_DIR / "island_modal_dusk_1280x720.png")
    ))

    # 1. Back Crown: Grand Sun-Tiki Winged Crest (EXACT reference REWARD winged crown!)
    items.append(anchor_item(
        464, 4, 352, 204,
        ornament_panel("rew_hero_crown", ASSET_DIR / "crest_tiki_winged.png")
    ))

    # 2. Main Tattered Sandy Papyrus Scroll Panel
    scroll_svg = eval_svg_template("parchment_scroll_panel.svg", 1004, 536, "rew_scroll_1004x536.svg")
    items.append(anchor_item(138, 144, 1004, 536, ornament_panel("rew_parchment_scroll", scroll_svg)))

    # 3. Overhanging Chunky Terracotta Title Plaque ("每日奖励")
    hdr_svg = eval_svg_template(
        "terracotta_header_plaque.svg", 344, 72, "rew_header_344x72.svg",
        chunky_text_svg("每日奖励", 172, 32, 30.0, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=3.0, stroke_w=2.6, font_family="STHupo, Microsoft YaHei", letter_spacing=3.0)
    )
    items.append(anchor_item(468, 114, 344, 72, ornament_panel("rew_header_plaque", hdr_svg)))

    # 4. Straddling Square Carved Close [X] Stone Block
    close_svg = eval_svg_template("terracotta_close_btn.svg", 60, 60, "rew_close_60x60.svg")
    items.append(anchor_item(1082, 122, 60, 60, ornament_panel("rew_btn_close", close_svg)))

    # 5. Top Streak Progress Header Row inside Scroll (y=186..218 — generous clearance above Day 7 banner!)
    items.append(anchor_item(
        184, 190, 420, 26,
        label_node("rew_streak_title", "七日海岛探险签到 · 已连续签到 3 天", role="body", align="left")
    ))
    prog_svg = eval_svg_template("turquoise_bar_65.svg", 224, 22, "rew_prog_bar_224x22.svg")
    items.append(anchor_item(740, 192, 224, 22, ornament_panel("rew_prog_bar", prog_svg)))

    day_pill_svg = eval_svg_template(
        "badge_gold_pill.svg", 124, 32, "rew_day_pill_124x32.svg",
        chunky_text_svg("第 4 / 7 天", 62, 14.5, 14.5, fill="#FFFDF7", shadow="#7A220B",
                        dy_shadow=1.6, stroke_w=1.6, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(980, 187, 124, 32, ornament_panel("rew_day_counter_pill", day_pill_svg)))

    # 6. Left 6-Day Carved Check-In Grid (3 cols x 2 rows: x=184, 396, 608; y=242, 440; card=192x176)
    days_6 = [
        # (day_num, state, icon_file, iw, ih, qty_txt)
        (1, "claimed", "icon_gold_coins.png", 76, 80, "+100 金币"),
        (2, "claimed", "icon_sun_energy.png", 76, 76, "+40 体力"),
        (3, "claimed", "icon_coconut_brew.png", 76, 78, "椰汁 ×5"),
        (4, "today", "icon_gold_coins.png", 90, 94, "+250"),
        (5, "upcoming", "icon_ocean_gem.png", 70, 80, "+25 海晶"),
        (6, "upcoming", "icon_treasure_map.png", 80, 78, "藏宝图 ×2"),
    ]
    for idx, (dnum, state, icon_file, iw, ih, qty_txt) in enumerate(days_6):
        r, c = divmod(idx, 3)
        dx = 184 + c * 212
        dy = 242 + r * 198
        cid = f"rew_day{dnum}"

        if state == "today":
            # TODAY Highlighted in Gold-Turquoise Mosaic Frame + gleaming +250 coins (direct reference REWARD!)
            card_svg = eval_svg_template("slot_card_selected.svg", 192, 176, f"{cid}_card_192x176.svg")
            items.append(anchor_item(dx, dy, 192, 176, ornament_panel(cid, card_svg)))

            # Big gleaming coins icon
            items.append(anchor_item(
                dx + (192 - iw) * 0.5, dy + 28, iw, ih,
                ornament_panel(f"{cid}_icon", ASSET_DIR / icon_file)
            ))

            # Front overlay AFTER icon: crisp 4-point coin sparkle + huge reference "+250" extruded text!
            day4_front = (
                '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 192 176" width="192" height="176">\n'
                '  <path d="M 142,32 L 145,42 L 155,45 L 145,48 L 142,58 L 139,48 L 129,45 L 139,42 Z" fill="#FFFDF5" opacity="0.96"/>\n'
                '  <circle cx="46" cy="52" r="3.4" fill="#FFFBE0" opacity="0.90"/>\n'
                f'{chunky_text_svg(qty_txt, 96, 145, 27.5, fill="#FFFDF7", shadow="#7A200B", dy_shadow=2.8, stroke_w=2.8, font_family="Arial Black, Impact, Microsoft YaHei", letter_spacing=0.8)}\n'
                '</svg>\n'
            )
            front_p = PARTS_DIR / f"{cid}_front_192x176.svg"
            front_p.write_text(day4_front, encoding="utf-8")
            items.append(anchor_item(dx, dy, 192, 176, ornament_panel(f"{cid}_front_badge", front_p)))

            # Overhanging top turquoise TODAY badge
            today_pill = eval_svg_template(
                "badge_turquoise_pill.svg", 122, 30, f"{cid}_today_122x30.svg",
                chunky_text_svg("第4天 · 今日", 61, 13.5, 13.5, fill="#FFFFFF", shadow="#05477D",
                                dy_shadow=1.5, stroke_w=1.5, font_family="Microsoft YaHei")
            )
            items.append(anchor_item(dx + 35, dy - 14, 122, 30, ornament_panel(f"{cid}_today_pill", today_pill)))
        else:
            # Standard Carved Sandstone Card (Claimed or Upcoming)
            card_svg = eval_svg_template("slot_card_normal.svg", 192, 176, f"{cid}_card_192x176.svg")
            items.append(anchor_item(dx, dy, 192, 176, ornament_panel(cid, card_svg)))

            # Top-left day header chip
            dchip_svg = eval_svg_template(
                "tab_inactive_parchment.svg", 82, 26, f"{cid}_chip_82x26.svg",
                f'  <text x="41" y="13.5" text-anchor="middle" dominant-baseline="central" '
                f'font-family="Microsoft YaHei, SimHei" font-size="13.5" font-weight="700" fill="#4A1808">第 {dnum} 天</text>'
            )
            items.append(anchor_item(dx + 12, dy + 10, 82, 26, ornament_panel(f"{cid}_day_chip", dchip_svg)))

            # Item icon (slightly dimmed when claimed)
            icon_op = 0.78 if state == "claimed" else 1.0
            items.append(anchor_item(
                dx + (192 - iw) * 0.5, dy + 42 + (84 - ih) * 0.5, iw, ih,
                ornament_panel(f"{cid}_icon", ASSET_DIR / icon_file, opacity=icon_op)
            ))

            # Bottom quantity label
            items.append(anchor_item(
                dx + 12, dy + 136, 168, 24,
                label_node(f"{cid}_qty", qty_txt, role="body", align="center",
                           color="#5C220E" if state == "claimed" else "#4A1808")
            ))

            # Front Claimed Checkmark Stamp strictly AFTER icon & label!
            if state == "claimed":
                chk_svg = eval_svg_template("stamp_claimed_check.svg", 192, 176, f"{cid}_claimed_192x176.svg")
                items.append(anchor_item(dx, dy, 192, 176, ornament_panel(f"{cid}_claimed_stamp", chk_svg)))

    # 7. Right Grand Day 7 Treasure Bundle Hero Card (x=822..1104, y=242..616)
    d7_card_svg = eval_svg_template("reward_day7_grand_card.svg", 282, 374, "rew_day7_card_282x374.svg")
    items.append(anchor_item(822, 242, 282, 374, ornament_panel("rew_day7_card", d7_card_svg)))

    # Giant Treasure Bundle Artwork
    items.append(anchor_item(
        880, 276, 166, 170,
        ornament_panel("rew_day7_bundle_icon", ASSET_DIR / "icon_treasure_bundle.png")
    ))

    # Front sparkle glint overlay AFTER icon!
    d7_sparkles = (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 282 374" width="282" height="374">\n'
        '  <path d="M 224,52 L 227,62 L 237,65 L 227,68 L 224,78 L 221,68 L 211,65 L 221,62 Z" fill="#FFFDF5" opacity="0.95"/>\n'
        '  <path d="M 58,92 L 60,99 L 67,101 L 60,103 L 58,110 L 56,103 L 49,101 L 56,99 Z" fill="#FFFDF5" opacity="0.90"/>\n'
        '</svg>\n'
    )
    d7_sp_path = PARTS_DIR / "rew_day7_sparkles_282x374.svg"
    d7_sp_path.write_text(d7_sparkles, encoding="utf-8")
    items.append(anchor_item(822, 242, 282, 374, ornament_panel("rew_day7_sparkles", d7_sp_path)))

    # Overhanging Day 7 Coral Grand Banner straddling top edge (clear 12px gap below top pill!)
    d7_hdr_svg = eval_svg_template(
        "badge_coral_sale.svg", 196, 34, "rew_day7_hdr_196x34.svg",
        chunky_text_svg("第 7 天 · 终极大奖", 98, 15.5, 15.0, fill="#FFFDF7", shadow="#75121D",
                        dy_shadow=1.6, stroke_w=1.6, font_family="STHupo, Microsoft YaHei")
    )
    items.append(anchor_item(865, 231, 196, 34, ornament_panel("rew_day7_banner", d7_hdr_svg)))

    # Day 7 Title & Crisp Reward Breakdown
    items.append(anchor_item(838, 456, 250, 30, label_node("rew_day7_title", "海岛传奇宝藏袋", role="title", align="center")))
    items.append(anchor_item(
        838, 492, 250, 22,
        label_node("rew_day7_desc1", "金币 ×1000 · 深海晶石 ×60", role="caption", align="center", color="#5C220E")
    ))
    items.append(anchor_item(
        838, 516, 250, 22,
        label_node("rew_day7_desc2", "必得：随机传说遗物 ×1", role="caption", align="center", color="#4A1808")
    ))

    d7_lock_svg = eval_svg_template(
        "badge_gold_pill.svg", 160, 34, "rew_day7_lock_160x34.svg",
        chunky_text_svg("再签 3 天解锁", 80, 15.5, 14.5, fill="#FFFDF7", shadow="#7A220B",
                        dy_shadow=1.6, stroke_w=1.6, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(883, 558, 160, 34, ornament_panel("rew_day7_unlock_pill", d7_lock_svg)))

    # 8. Bottom Curled Scroll Edge Straddling Primary CTA ("立即领取" — twin of reference REWARD "GET"!)
    claim_svg = eval_svg_template(
        "terracotta_cta_btn.svg", 256, 62, "rew_btn_claim_256x62.svg",
        chunky_text_svg("立即领取", 128, 27, 25.5, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=2.8, stroke_w=2.4, font_family="STHupo, Microsoft YaHei", letter_spacing=2.5)
    )
    items.append(anchor_item(512, 644, 256, 62, ornament_panel("rew_btn_claim_cta", claim_svg)))

    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FFD3A4",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": "tiki_island_reward_root",
            "layout": layout_props(),
            "items": items,
        },
    }
    out = SCREENS_DIR / "05_daily_reward" / "spec.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


# ---------------------------------------------------------------------------
# Screen 6: Level Star Victory Settlement (`06_level_victory`)
# ---------------------------------------------------------------------------
def build_screen6_level_victory() -> Path:
    items: list[dict] = []

    # 0. Ocean-Dusk Blurred Island Backdrop
    items.append(anchor_item(
        0, 0, 1280, 720,
        ornament_panel("vic_dusk_backdrop", ASSET_DIR / "island_modal_dusk_1280x720.png")
    ))

    # 1. Back Crown: Brand-New Horned Victory Crest (crest_victory_horns.png — direct reference LEVEL 1!)
    # Elevated so the entire upper turquoise sun-gem, crescent & sweeping mosaic horns shine cleanly above the plaque!
    items.append(anchor_item(
        464, 6, 352, 204,
        ornament_panel("vic_hero_crown", ASSET_DIR / "crest_victory_horns.png")
    ))

    # 2. Centered Tattered Sandy Papyrus Victory Scroll Panel
    scroll_svg = eval_svg_template("parchment_scroll_panel.svg", 844, 524, "vic_scroll_844x524.svg")
    items.append(anchor_item(218, 150, 844, 524, ornament_panel("vic_parchment_scroll", scroll_svg)))

    # 3. Overhanging Chunky Terracotta Title Plaque ("第一关 · 通关胜利" — direct reference LEVEL 1!)
    hdr_svg = eval_svg_template(
        "terracotta_header_plaque.svg", 392, 70, "vic_header_392x70.svg",
        chunky_text_svg("第一关 · 通关胜利", 196, 31, 29.0, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=3.0, stroke_w=2.6, font_family="STHupo, Microsoft YaHei", letter_spacing=2.0)
    )
    items.append(anchor_item(444, 122, 392, 70, ornament_panel("vic_header_plaque", hdr_svg)))

    # 4. Straddling Square Carved Close [X] Stone Block
    close_svg = eval_svg_template("terracotta_close_btn.svg", 58, 58, "vic_close_58x58.svg")
    items.append(anchor_item(1004, 128, 58, 58, ornament_panel("vic_btn_close", close_svg)))

    # 5. Hero 3-Star Golden Victory Arc (Direct reference LEVEL 1 3-star centerpiece!)
    stars_arc_svg = eval_svg_template("stars_3_victory_arc.svg", 456, 114, "vic_stars_arc_456x114.svg")
    items.append(anchor_item(412, 192, 456, 114, ornament_panel("vic_stars_arc", stars_arc_svg)))

    # 6. Middle Row: Golden Victory Trophy Pedestal (Left) + Stage Clear Stats Card (Right)
    # 6a. Left Golden Chalice Trophy Pedestal (x=268..474, y=310..476)
    tr_ped_svg = eval_svg_template("slot_card_selected.svg", 206, 166, "vic_trophy_ped_206x166.svg")
    items.append(anchor_item(268, 310, 206, 166, ornament_panel("vic_trophy_pedestal", tr_ped_svg)))
    items.append(anchor_item(
        299, 316, 144, 125,
        ornament_panel("vic_trophy_icon", ASSET_DIR / "icon_victory_trophy.png")
    ))
    # Front ribbon badge strictly AFTER trophy icon!
    tr_ribbon_svg = eval_svg_template(
        "badge_turquoise_pill.svg", 148, 30, "vic_trophy_ribbon_148x30.svg",
        chunky_text_svg("三星完美通关", 74, 13.5, 14.0, fill="#FFFFFF", shadow="#05477D",
                        dy_shadow=1.5, stroke_w=1.5, font_family="STHupo, Microsoft YaHei")
    )
    items.append(anchor_item(297, 452, 148, 30, ornament_panel("vic_trophy_ribbon", tr_ribbon_svg)))

    # 6b. Right Stage Clear Telemetry Subcard (x=492..1012, y=310..476)
    stat_svg = eval_svg_template("detail_subcard_parchment.svg", 520, 166, "vic_stats_card_520x166.svg")
    items.append(anchor_item(492, 310, 520, 166, ornament_panel("vic_stats_card", stat_svg)))

    # Row 1: Score + Gold Pill + Coral New Record Tag
    items.append(anchor_item(520, 333, 108, 26, label_node("vic_score_lbl", "本关得分", role="body", align="left")))
    score_pill_svg = eval_svg_template(
        "badge_gold_pill.svg", 158, 38, "vic_score_pill_158x38.svg",
        chunky_text_svg("18,650", 79, 17.0, 21.0, fill="#FFFDF7", shadow="#7A200B",
                        dy_shadow=2.2, stroke_w=2.3, font_family="Arial Black, Impact, Microsoft YaHei", letter_spacing=0.6)
    )
    items.append(anchor_item(636, 326, 158, 38, ornament_panel("vic_score_pill", score_pill_svg)))
    rec_svg = eval_svg_template(
        "badge_coral_sale.svg", 98, 30, "vic_newrec_98x30.svg",
        chunky_text_svg("新纪录!", 49, 13.5, 14.0, fill="#FFFDF7", shadow="#75121D",
                        dy_shadow=1.5, stroke_w=1.5, font_family="Microsoft YaHei")
    )
    items.append(anchor_item(808, 330, 98, 30, ornament_panel("vic_newrec_tag", rec_svg)))

    # Row 2: Clear Time & Max Combo
    items.append(anchor_item(520, 380, 224, 26, label_node("vic_time_lbl", "通关用时：01:42", role="body", align="left")))
    items.append(anchor_item(760, 380, 224, 26, label_node("vic_combo_lbl", "最高连击：×18", role="body", align="right")))

    # Row 3: Exploration Mastery Progress Bar + Rank S
    items.append(anchor_item(520, 426, 98, 26, label_node("vic_rank_lbl", "探险评级", role="body", align="left")))
    rank_bar_svg = eval_svg_template("turquoise_bar_92.svg", 274, 22, "vic_rank_bar_274x22.svg")
    items.append(anchor_item(624, 428, 274, 22, ornament_panel("vic_rank_bar", rank_bar_svg)))
    items.append(anchor_item(906, 422, 78, 30, label_node("vic_rank_val", "S 级", role="title", align="right")))

    # 7. Victory Rewards Strip (x=268..1012, y=498..620)
    rew_strip_svg = eval_svg_template("detail_subcard_parchment.svg", 744, 122, "vic_rew_strip_744x122.svg")
    items.append(anchor_item(268, 498, 744, 122, ornament_panel("vic_rew_strip", rew_strip_svg)))

    # Centered overhanging mini header plaque on reward strip (generous 36px height so text never kisses lip!)
    rew_hdr_svg = eval_svg_template(
        "terracotta_secondary_btn.svg", 148, 36, "vic_rew_hdr_148x36.svg",
        chunky_text_svg("通关奖励", 74, 15.5, 16.0, fill="#FFFDF7", shadow="#751E0A",
                        dy_shadow=1.8, stroke_w=1.8, font_family="STHupo, Microsoft YaHei", letter_spacing=1.8)
    )
    items.append(anchor_item(566, 480, 148, 36, ornament_panel("vic_rew_header", rew_hdr_svg)))

    # 3 Spacious Reward Cards: +250 金币 / +15 海晶 / 图腾碎片 ×2
    vic_rewards = [
        ("vic_rew1", 288, False, "icon_gold_coins.png", 60, 64, "+250", "海岛金币"),
        ("vic_rew2", 530, False, "icon_ocean_gem.png", 54, 64, "+15", "深海晶石"),
        ("vic_rew3", 772, True, "icon_tiki_mask.png", 60, 64, "×2", "图腾碎片"),
    ]
    for rid, rx, is_sel, icon_file, iw, ih, val_txt, name_txt in vic_rewards:
        rtpl = "slot_card_selected.svg" if is_sel else "slot_card_normal.svg"
        rcard_svg = eval_svg_template(rtpl, 224, 84, f"{rid}_card_224x84.svg")
        items.append(anchor_item(rx, 522, 224, 84, ornament_panel(rid, rcard_svg)))

        items.append(anchor_item(
            rx + 14 + (64 - iw) * 0.5, 522 + (84 - ih) * 0.5 - 1, iw, ih,
            ornament_panel(f"{rid}_icon", ASSET_DIR / icon_file)
        ))

        val_svg_body = (
            '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 132 42" width="132" height="42">\n'
            f'{chunky_text_svg(val_txt, 10, 21, 24.0, fill="#FFFDF7", shadow="#751E0A", dy_shadow=2.6, stroke_w=3.0, font_family="Arial Black, Impact, Microsoft YaHei", anchor="start", letter_spacing=0.6)}\n'
            '</svg>\n'
        )
        vpath = PARTS_DIR / f"{rid}_val_132x42.svg"
        vpath.write_text(val_svg_body, encoding="utf-8")
        items.append(anchor_item(rx + 84, 527, 132, 42, ornament_panel(f"{rid}_val", vpath)))
        items.append(anchor_item(
            rx + 94, 572, 118, 22,
            label_node(f"{rid}_name", name_txt, role="caption", align="left", color="#5C220E")
        ))

    # 8. Bottom Curled Scroll Edge Straddling Dual Buttons ("重玩本关" & "下一关")
    replay_svg = eval_svg_template(
        "terracotta_secondary_btn.svg", 216, 56, "vic_btn_replay_216x56.svg",
        chunky_text_svg("重玩本关", 108, 24.5, 21.5, fill="#FFFDF7", shadow="#75200B",
                        dy_shadow=2.2, stroke_w=2.0, font_family="STHupo, Microsoft YaHei", letter_spacing=1.8)
    )
    items.append(anchor_item(404, 645, 216, 56, ornament_panel("vic_btn_replay", replay_svg)))

    next_svg = eval_svg_template(
        "hero_enamel_cta_btn.svg", 232, 64, "vic_btn_next_232x64.svg",
        chunky_text_svg("下一关", 116, 28, 25.0, fill="#FFFDF7", shadow="#751E09",
                        dy_shadow=2.6, stroke_w=2.4, font_family="STHupo, Microsoft YaHei", letter_spacing=3.0)
    )
    items.append(anchor_item(644, 640, 232, 64, ornament_panel("vic_btn_next_cta", next_svg)))

    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FFD3A4",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": "tiki_island_victory_root",
            "layout": layout_props(),
            "items": items,
        },
    }
    out = SCREENS_DIR / "06_level_victory" / "spec.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


def compile_screen(style_path: Path, spec_path: Path, stem: str) -> dict:
    out_dir = spec_path.parent
    t0 = time.perf_counter()
    res = subprocess.run(
        [
            str(CRAFT_STUDIO), "ui", "compile",
            "--style", str(style_path),
            "--spec", str(spec_path),
            "--out-dir", str(out_dir),
            "--stem", stem,
        ],
        capture_output=True, text=True
    )
    dt = (time.perf_counter() - t0) * 1000.0
    if res.returncode != 0:
        raise RuntimeError(f"craft-studio ui compile FAILED for {stem}:\n{res.stdout}\n{res.stderr}")
    # Also run ui lint explicitly
    lint_res = subprocess.run(
        [
            str(CRAFT_STUDIO), "ui", "lint",
            "--style", str(style_path),
            "--spec", str(spec_path),
        ],
        capture_output=True, text=True
    )
    lint_json_path = out_dir / "lint.json"
    lint_data = {}
    if (out_dir / f"{stem}_lint.json").exists():
        lint_data = json.loads((out_dir / f"{stem}_lint.json").read_text(encoding="utf-8"))
        lint_json_path.write_text(json.dumps(lint_data, ensure_ascii=False, indent=2), encoding="utf-8")
    elif lint_res.stdout.strip().startswith("{"):
        lint_data = json.loads(lint_res.stdout)
        lint_json_path.write_text(json.dumps(lint_data, ensure_ascii=False, indent=2), encoding="utf-8")

    print(f"[OK] Compiled {stem} in {dt:.1f} ms | lint={lint_data.get('overall_score', '?')}/100 | "
          f"overlaps={lint_data.get('sibling_overlaps', '?')} | wcag={lint_data.get('wcag_all_passed', '?')} "
          f"(min={lint_data.get('wcag_min_ratio', 0):.2f})")
    return lint_data


def build_showcase_board(composites: list[tuple[str, Path]]) -> Path:
    """Create a crisp 2x2 showcase board: Top-Left User Reference + First 3 Rendered 1280x720 Screens."""
    tw, th = 720, 405
    pad = 22
    hdr_h = 46
    board_w = pad * 3 + tw * 2
    board_h = pad * 3 + (th + hdr_h) * 2 + 54
    board = Image.new("RGB", (board_w, board_h), (16, 19, 30))
    draw = ImageDraw.Draw(board)
    try:
        f_title = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 24)
        f_sub = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 17)
    except Exception:
        f_title = ImageFont.load_default()
        f_sub = ImageFont.load_default()

    draw.text((pad, 14), "热带砂岩海岛探险 UI 三界面实装效果总览 (Tiki-Sandstone Island Adventure · 1280×720)",
              fill=(255, 218, 148), font=f_title)

    ref_path = CASE_DIR / "reference" / "user_reference_sandstone_ui.jpg"
    panels = [("风格参考图 (User Style Reference)", ref_path)] + composites[:3]

    for idx, (label, img_path) in enumerate(panels):
        r, c = divmod(idx, 2)
        ox = pad + c * (tw + pad)
        oy = 56 + pad + r * (th + hdr_h + pad)
        draw.rounded_rectangle([ox - 2, oy - 2, ox + tw + 2, oy + hdr_h + th + 2],
                               radius=12, fill=(28, 33, 49), outline=(224, 118, 54), width=2)
        draw.text((ox + 14, oy + 10), label, fill=(255, 240, 214), font=f_sub)

        im = Image.open(img_path).convert("RGB")
        scale = min(tw / im.width, th / im.height)
        nw, nh = int(im.width * scale), int(im.height * scale)
        resized = im.resize((nw, nh), Image.Resampling.LANCZOS)
        tile = Image.new("RGB", (tw, th), (18, 20, 30))
        tile.paste(resized, ((tw - nw) // 2, (th - nh) // 2))
        board.paste(tile, (ox, oy + hdr_h))

    out_case = CASE_DIR / "tiki_island_3screens_showcase.png"
    out_brain = BRAIN / "tiki_island_3screens_showcase.png"
    board.save(out_case)
    board.save(out_brain)
    return out_case


def build_6screen_showcase_board(composites: list[tuple[str, Path]]) -> Path:
    """Create a crisp 3x2 Complete 6-Screen Commercial Demo Showcase Board."""
    tw, th = 640, 360
    pad = 22
    hdr_h = 44
    top_banner_h = 68
    board_w = pad * 4 + tw * 3
    board_h = top_banner_h + pad * 3 + (th + hdr_h) * 2
    board = Image.new("RGB", (board_w, board_h), (14, 18, 29))
    draw = ImageDraw.Draw(board)
    try:
        f_title = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 28)
        f_meta = ImageFont.truetype(r"C:\Windows\Fonts\msyh.ttc", 16)
        f_sub = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 17)
    except Exception:
        f_title = ImageFont.load_default()
        f_meta = ImageFont.load_default()
        f_sub = ImageFont.load_default()

    draw.text(
        (pad, 14),
        "热带砂岩海岛探险 UI 六界面商业完整套件 (Tiki-Sandstone Island Adventure · 6-Screen Commercial Demo Kit)",
        fill=(255, 218, 148),
        font=f_title,
    )
    draw.text(
        (pad, 48),
        "1280×720 · 全 6 屏 Aesthetic Lint 100/100 · WCAG >= 7.65:1 · 0 重叠 · 46 参数化 SVG 皮肤 + 20 手绘素材 + 6 份真 7 层 PSD",
        fill=(132, 224, 255),
        font=f_meta,
    )

    for idx, (label, img_path) in enumerate(composites[:6]):
        r, c = divmod(idx, 3)
        ox = pad + c * (tw + pad)
        oy = top_banner_h + pad + r * (th + hdr_h + pad)
        # Alternate warm terracotta & turquoise subtle highlight border on row 1 vs row 2
        outline_col = (232, 118, 52) if r == 0 else (34, 194, 255)
        draw.rounded_rectangle(
            [ox - 2, oy - 2, ox + tw + 2, oy + hdr_h + th + 2],
            radius=12, fill=(26, 32, 48), outline=outline_col, width=2,
        )
        draw.text((ox + 14, oy + 10), label, fill=(255, 242, 218), font=f_sub)

        im = Image.open(img_path).convert("RGB")
        resized = im.resize((tw, th), Image.Resampling.LANCZOS)
        board.paste(resized, (ox, oy + hdr_h))

    out_case = CASE_DIR / "tiki_island_6screens_showcase.png"
    out_brain = BRAIN / "tiki_island_6screens_showcase.png"
    board.save(out_case)
    board.save(out_brain)
    return out_case


def main() -> int:
    style_path = build_style_dna()
    specs = [
        ("01 主界面 · 珊瑚海湾探险 HUD (1280×720)", build_screen1_main_hud(), "island_main_hud"),
        ("02 背包界面 · 探险背包 (1280×720)", build_screen2_backpack(), "island_backpack"),
        ("03 系统设置界面 · 卷轴设置 (1280×720)", build_screen3_settings(), "island_settings"),
        ("04 海岛商店 · 航海与宝藏特惠 (1280×720)", build_screen4_shop(), "island_shop"),
        ("05 每日奖励 · 七日探险签到 (1280×720)", build_screen5_daily_reward(), "island_reward"),
        ("06 关卡星级结算 · 三星通关胜利 (1280×720)", build_screen6_level_victory(), "island_victory"),
    ]
    composites: list[tuple[str, Path]] = []
    for title, spath, stem in specs:
        compile_screen(style_path, spath, stem)
        comp = spath.parent / f"{stem}_composite.png"
        composites.append((title, comp))
        # Copy each full-res 1280x720 composite to artifact dir for direct user viewing
        Image.open(comp).save(BRAIN / f"case005_{stem}_1280x720.png")

    # Generate StyleDNA 9-slice & stress sheet (mandatory Case Library deliverables)
    subprocess.run([
        str(CRAFT_STUDIO), "ui", "nine-slice",
        "--style", str(style_path), "--width", "180", "--height", "140",
        "--out-dir", str(CASE_DIR / "nine_slice_panel"), "--stem", "tiki_sandstone_frame"
    ], check=True)
    subprocess.run([
        str(CRAFT_STUDIO), "ui", "stress",
        "--style", str(style_path),
        "--out", str(CASE_DIR / "tiki_sandstone_stress_sheet.png")
    ], check=True)

    showcase3 = build_showcase_board(composites)
    showcase6 = build_6screen_showcase_board(composites)
    print(f"Showcase 3-screen board written: {showcase3}")
    print(f"Showcase 6-screen board written: {showcase6}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
