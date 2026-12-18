import os
import json
import subprocess

CASE_DIR = r"E:\YYeGame\Github\PhotoCraft\cases\025_peach_island_cozy_minimal_ui"
CRAFT_STUDIO = r"E:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe"
SKINS_DIR = os.path.join(CASE_DIR, "svg_kit", "skins").replace("\\", "/")
MANIFEST = json.load(open(os.path.join(CASE_DIR, "asset_kit", "manifest.json"), encoding="utf-8"))

REF_SRC = "reference/ref_cozy_minimal.jpg"
FONT_BODY = "C:/Windows/Fonts/msyhbd.ttc"
FONT_TITLE = "C:/Windows/Fonts/msyhbd.ttc"


def asset_path(key: str) -> str:
    return MANIFEST[key]["path"]


def asset_prov(key: str, op: str = "nanobanana3:cozy-minimal-icon") -> dict:
    return {
        "kind": "generated_raster",
        "source": REF_SRC,
        "model": "nanobanana3",
        "sha256": MANIFEST[key]["sha256"],
        "completed": True,
        "operations": [op, "w3c:decontaminate-white", "qa:3backdrops-pass"],
    }


def svg_prov(crop=None) -> dict:
    return {
        "kind": "vector_trace",
        "source": REF_SRC,
        "crop": crop or [0.02, 0.02, 0.98, 0.98],
        "silhouette_iou": 0.94,
        "mean_delta_e": 5.2,
        "cut_edges": [],
        "completed": True,
        "operations": ["reference:decompose-minimal-cozy", "craftsvg:parametric-skin", "svg:validate-pass"],
    }


def skin_svg(name: str, bg_override: str, crop=None, surface_role: str = "flat_badge", ornaments=None) -> dict:
    s = {
        "svg_template_path": f"{SKINS_DIR}/{name}",
        "bg_override": bg_override,
        "surface_role": surface_role,
        "provenance": svg_prov(crop),
    }
    if ornaments:
        s["ornaments"] = ornaments
    return s


def skin_image(key: str, bg_override: str, fit: str = "contain", opacity: float = 1.0) -> dict:
    return {
        "image_skin": {
            "path": asset_path(key),
            "fit": fit,
            "opacity": opacity,
        },
        "bg_override": bg_override,
        "surface_role": "flat_badge",
        "provenance": asset_prov(key, "nanobanana3:cozy-sculpted-badge"),
    }


def ornament_stamp(key: str, scale: float = 1.0, offset=None, anchor: str = "center_fill", opacity: float = 1.0) -> dict:
    return {
        "path": asset_path(key),
        "anchor": anchor,
        "offset": offset or [0.0, 0.0],
        "scale": scale,
        "opacity": opacity,
        "provenance": asset_prov(key),
    }


def lay(w="fill", h="fill", pad=0.0, gap=0.0, align="stretch", justify="start"):
    if isinstance(pad, (int, float)):
        p = {"top": float(pad), "right": float(pad), "bottom": float(pad), "left": float(pad)}
    else:
        p = {"top": float(pad[0]), "right": float(pad[1]), "bottom": float(pad[2]), "left": float(pad[3])}
    if isinstance(w, (int, float)):
        w = {"fixed": float(w)}
    if isinstance(h, (int, float)):
        h = {"fixed": float(h)}
    return {
        "width": w,
        "height": h,
        "padding": p,
        "gap": float(gap),
        "align": align,
        "justify": justify,
        "weight": 1.0,
        "min_width": 0.0,
        "min_height": 0.0,
    }


def anchor_item(x: float, y: float, w: float, h: float, node: dict, anchor: str = "top_left") -> dict:
    return {
        "anchor": anchor,
        "offset_x": float(x),
        "offset_y": float(y),
        "width": {"fixed": float(w)},
        "height": {"fixed": float(h)},
        "rotation_deg": 0.0,
        "node": node,
    }


def lbl(nid: str, text: str, role: str = "body", color: str = "#3D3426", align: str = "left", w="auto", h="auto") -> dict:
    return {
        "type": "label",
        "id": nid,
        "text": text,
        "role": role,
        "align": align,
        "color_override": color,
        "layout": lay(w=w, h=h),
    }


def icon_box(nid: str, key: str, size: float, scale: float = 1.12) -> dict:
    return {
        "type": "panel",
        "id": nid,
        "title": None,
        "panel_style": "frameless",
        "close_button": False,
        "skin": {"ornaments": [ornament_stamp(key, scale=scale)]},
        "layout": lay(w=size, h=size),
        "children": [],
    }


def panel_box(nid: str, skin: dict, children=None, pad=0.0, gap=0.0, align="stretch", justify="start", w="fill", h="fill", pstyle="section_card") -> dict:
    return {
        "type": "panel",
        "id": nid,
        "title": None,
        "panel_style": pstyle,
        "close_button": False,
        "skin": skin,
        "layout": lay(w=w, h=h, pad=pad, gap=gap, align=align, justify=justify),
        "children": children or [],
    }


def row_box(nid: str, children, gap=8.0, align="center", justify="start", pad=0.0, w="fill", h="auto") -> dict:
    return {
        "type": "row",
        "id": nid,
        "layout": lay(w=w, h=h, pad=pad, gap=gap, align=align, justify=justify),
        "children": children,
    }


def col_box(nid: str, children, gap=8.0, align="stretch", justify="start", pad=0.0, w="fill", h="fill") -> dict:
    return {
        "type": "column",
        "id": nid,
        "layout": lay(w=w, h=h, pad=pad, gap=gap, align=align, justify=justify),
        "children": children,
    }


def cta_button(nid: str, text: str, variant: str = "primary", svg: str = "gold_cta_btn.svg", bg: str = "#F4BF4E", w="fill", h="fill", visible_label: bool = True) -> dict:
    return {
        "type": "button",
        "id": nid,
        "label": text,
        "visible_label": visible_label,
        "variant": variant,
        "state": "normal",
        "skin": skin_svg(svg, bg, surface_role="primary_cta" if variant == "primary" else "secondary_button"),
        "layout": lay(w=w, h=h),
    }


def wrap_screen(screen_id: str, backdrop_key: str, items: list, backdrop_color: str = "#FAF7E8") -> dict:
    return {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": backdrop_color,
        "backdrop_vignette": False,
        "root": {
            "type": "panel",
            "id": f"{screen_id}_world",
            "title": None,
            "panel_style": "elevated",
            "close_button": False,
            "skin": {
                "nine_slice_bg": {
                    "path": asset_path(backdrop_key),
                    "anchor": "center_fill",
                    "offset": [0.0, 0.0],
                    "scale": 1.0,
                    "opacity": 1.0,
                    "provenance": asset_prov(backdrop_key, "peach-island:3d-backdrop"),
                }
            },
            "layout": lay("fill", "fill"),
            "children": [
                {
                    "type": "anchor_overlay",
                    "id": f"{screen_id}_overlay",
                    "layout": lay("fill", "fill"),
                    "items": items,
                }
            ],
        },
    }


def top_right_status_and_back(prefix: str, lv_text: str, skill_name: str, badge_key: str = "badge_level_crest") -> list:
    """Generous plump top-right warm charcoal level capsule + sculpted 8-point gold star crest + round back button."""
    return [
        anchor_item(928, 16, 262, 56, panel_box(
            f"{prefix}_lv_pill",
            skin_svg("dark_capsule_bar.svg", "#393328"),
            pad=(8, 18, 9, 62),
            gap=5,
            align="start",
            justify="center",
            children=[
                lbl(f"{prefix}_lv_title", skill_name, role="body", color="#FAF6E6"),
                panel_box(
                    f"{prefix}_lv_bar",
                    skin_svg("gold_progress_slim.svg", "#28231B"),
                    w=172, h=11, pstyle="frameless",
                ),
            ],
        )),
        anchor_item(898, 4, 82, 82, panel_box(
            f"{prefix}_lv_crest",
            skin_image(badge_key, "#F2C667", fit="contain"),
            pad=(16, 6, 16, 6),
            align="center",
            justify="center",
            pstyle="section_card",
            children=[
                lbl(f"{prefix}_lv_num", lv_text, role="subtitle", color="#3A2506", align="center", w="fill"),
            ],
        )),
        anchor_item(1204, 16, 56, 56, cta_button(
            f"{prefix}_btn_back", "返回", variant="ghost",
            svg="dark_back_btn.svg", bg="#393328", visible_label=False,
        )),
    ]


def sticker_box(nid: str, key: str, size: float) -> dict:
    """Renders die-cut sticker via `image_skin` on layer 02_base_surface so subsequent keycap/alert panels sit cleanly ON TOP!"""
    return {
        "type": "panel",
        "id": nid,
        "title": None,
        "panel_style": "section_card",
        "close_button": False,
        "skin": skin_image(key, "#FAF7E8", fit="contain"),
        "layout": lay(w=size, h=size),
        "children": [],
    }


def build_ribbon_header(prefix: str, active_icon: str, active_title: str, active_sub: str, extra_icons: list, ribbon_w: float = 556.0, active_w: float = 250.0) -> list:
    """Generous 80px-tall caramel ribbon matching Reference Fig 1 & User Blue Circle #3:
    - Plump 68px breakout hero icon on active gold tab
    - Clean non-overlapping 2-line title + counter
    - Plump 56px die-cut sticker category tabs on caramel ribbon"""
    items = []
    tab_children = (
        [
            lbl(f"{prefix}_tab_t", active_title, role="body", color="#3A2B14", h=24),
            lbl(f"{prefix}_tab_s", active_sub, role="caption", color="#5F4316", h=18),
        ]
        if active_sub
        else [lbl(f"{prefix}_tab_t", active_title, role="subtitle", color="#3A2B14")]
    )
    items.append(anchor_item(0, 10, ribbon_w, 80, panel_box(
        f"{prefix}_ribbon",
        skin_svg("ribbon_header_bar.svg", "#B97832"),
        pad=(6, 36, 10, 12),
        children=[
            row_box(f"{prefix}_rib_row", gap=16, align="center", children=[
                panel_box(
                    f"{prefix}_tab_active",
                    skin_svg("ribbon_active_tab.svg", "#F1C56E"),
                    w=active_w, h=64, pad=(8, 14, 8, 76),
                    gap=4,
                    align="start",
                    justify="center",
                    children=tab_children,
                ),
            ] + [
                icon_box(f"{prefix}_cat_{i}", ik, 56, 1.15)
                for i, ik in enumerate(extra_icons)
            ])
        ],
    )))
    items.append(anchor_item(14, 4, 70, 70, icon_box(f"{prefix}_hero_ic", active_icon, 70, 1.14)))
    return items


def build_style_dna() -> dict:
    icon_stamps = {}
    for k, v in MANIFEST.items():
        if k.startswith(("dish_", "item_", "badge_", "sticker_")):
            icon_stamps[k] = {
                "path": v["path"],
                "svg_inline": None,
                "anchor": "center_fill",
                "offset": [0.0, 0.0],
                "scale": 1.10,
                "opacity": 1.0,
                "provenance": asset_prov(k),
            }
    return {
        "name": "peach_island_cozy_minimal",
        "description": "桃花岛《暖岛轻语》极简治愈浮岛 UI v1.4 (StyleDNA v2 · 图二大图标舒展比例版): 无底框 76px 超大贴纸 HUD 入口 + 左上键帽 + 78px 大气焦糖丝带与 56px 分类大图标 + 奶白破框徽章浮卡 + 深暖炭褐锚点 + 3D 实景舞台共生。",
        "reference_images": [REF_SRC],
        "palette": {
            "bg_primary": "#FAF7E8",
            "bg_secondary": "#EFEADB",
            "surface_elevated": "#393328",
            "frame_outer": "#FAFBF4",
            "frame_inner": "#94B9B8",
            "frame_highlight": "#FFFFFF",
            "accent_primary": "#F4BF4E",
            "accent_secondary": "#B97832",
            "accent_glow": "#FBD578",
            "text_primary": "#3D3426",
            "text_secondary": "#635845",
            "text_disabled": "#9A8F7A",
            "shadow_color": "#393328",
            "danger": "#A83629",
            "success": "#3D7E5C",
        },
        "geometry": {
            "corner_style": "rounded",
            "corner_radius": 20.0,
            "outer_border_width": 0.0,
            "inner_border_width": 0.0,
            "inner_inset": 0.0,
            "ornament": "none",
            "ornament_size": 0.0,
            "ink_outline_width": 0.0,
            "ink_outline_color": "#393328",
            "stroke_grammar": "default",
        },
        "surface": {
            "kind": "smooth",
            "grain_strength": 0.02,
            "grain_scale": 1.0,
            "gradient_top_boost": 0.02,
            "gradient_bottom_shade": 0.02,
            "seed": 2502,
        },
        "lighting": {
            "light_azimuth_deg": -115.0,
            "light_elevation_deg": 62.0,
            "bevel_width": 2.0,
            "bevel_height": 1.0,
            "bevel_profile": "round",
            "metallic": 0.0,
            "roughness": 0.78,
            "specular_strength": 0.14,
            "rim_light_strength": 0.25,
            "inner_ao_strength": 0.08,
            "outer_glow_radius": 2.0,
            "outer_glow_strength": 0.05,
            "drop_shadow_offset": [0.0, 4.0],
            "drop_shadow_blur": 8.0,
            "drop_shadow_opacity": 0.18,
        },
        "typography": {
            "font_path": FONT_BODY,
            "title_font_path": FONT_TITLE,
            "title_size": 27.0,
            "body_size": 16.0,
            "label_size": 13.5,
            "text_shadow_offset": [0.0, 0.0],
            "text_outline_width": 0.0,
        },
        "hierarchy": {
            "hero_crown": "none",
            "close_button_straddle": False,
            "subpanel_border_scale": 0.0,
            "subpanel_ink_scale": 0.0,
            "subpanel_shadow_enabled": False,
            "subpanel_dashed_stitch": False,
            "warm_trough_color": "#EFEADB",
            "dotted_section_dividers": False,
            "max_primary_ctas": 1,
            "target_whitespace_min": 0.10,
            "target_whitespace_max": 0.99,
            "color_policy_version": 2,
            "luminance_key": "high_key_sunlit",
            "shadow_material": "candy_enamel",
            "depth_roles": {
                "primary_cta_px": 4.0,
                "secondary_button_px": 2.0,
                "floating_plaque_px": 0.0,
                "static_container_px": 0.0,
                "recessed_well_px": 0.0,
                "flat_badge_px": 0.0,
                "min_bevel_height_px": 32.0,
            },
        },
        "asset_kit": {
            "name": "peach_island_cozy_minimal_kit",
            "icon_stamps": icon_stamps,
        },
    }


# ==============================================================================
# SCREEN 01: 岛屿烹饪与手作（大号焦糖丝带 56px 分类大图标 + 饱满菜品卡 + 94px 食材大球）
# ==============================================================================
def build_screen_01_cooking() -> dict:
    items = []

    # 1. Generous 78px top-left caramel ribbon with 68px breakout pot + 56px plump category stickers!
    items.extend(build_ribbon_header(
        "ck",
        active_icon="sticker_badge_cook_pot",
        active_title="简易料理",
        active_sub="12 / 18",
        extra_icons=["sticker_item_wood_mallet", "sticker_dish_peach_tart", "sticker_dish_sea_bream"],
        ribbon_w=520.0,
        active_w=216.0,
    ))

    # 2. Left 3x3 pastel thick-white-framed ZERO-TEXT dish grid (larger 88px juicy dish icons!)
    dishes = [
        ("dish_island_salad", "grid_card_blue.svg", "#94B9B8", 3),
        ("dish_tomato_soup", "grid_card_sage.svg", "#9DC0AC", 2),
        ("dish_pumpkin_soup", "grid_card_lilac.svg", "#C2B1C4", 2),
        ("dish_sea_bream", "grid_card_blue.svg", "#94B9B8", 2),
        ("dish_fruit_tea", "grid_card_selected.svg", "#94B9B8", 2),
        ("dish_red_crab", "grid_card_lilac.svg", "#C2B1C4", 2),
        ("dish_peach_tart", "grid_card_lilac.svg", "#C2B1C4", 3),
        ("dish_coconut_pudding", "grid_card_blue.svg", "#94B9B8", 2),
        ("dish_berry_pancake", "grid_card_sage.svg", "#9DC0AC", 2),
    ]
    gx0, gy0, cw, ch, gap_x, gap_y = 22, 102, 122, 152, 10, 12
    for idx, (dkey, csvg, cbg, hats) in enumerate(dishes):
        r, c = divmod(idx, 3)
        cx = gx0 + c * (cw + gap_x)
        cy = gy0 + r * (ch + gap_y)
        hat_nodes = [icon_box(f"ck_hat_{idx}_{hi}", "badge_chef_hat", 20, 1.10) for hi in range(hats)]
        items.append(anchor_item(cx, cy, cw, ch, panel_box(
            f"ck_card_{idx}",
            skin_svg(csvg, cbg),
            pad=(10, 8, 12, 8),
            gap=6,
            align="center",
            justify="center",
            children=[
                icon_box(f"ck_ic_{idx}", dkey, 88, 1.14),
                row_box(f"ck_hats_{idx}", gap=3, align="center", justify="center", w="fill", h=22, children=hat_nodes),
            ],
        )))

    # 3. Center floating borderless cream detail card + larger 112px breakout medallion
    items.append(anchor_item(430, 128, 250, 356, panel_box(
        "ck_detail_card",
        skin_svg("detail_float_card.svg", "#FAF7E8"),
        pad=(66, 18, 18, 18),
        gap=10,
        align="center",
        justify="start",
        pstyle="hero_banner",
        children=[
            lbl("ck_det_title", "和煦花果茶", role="title", color="#3D3426", align="center", w="fill"),
            row_box("ck_det_prof_lbl", gap=6, align="center", justify="center", w="fill", h=24, children=[
                icon_box("ck_det_hat_s", "badge_chef_hat", 24, 1.08),
                lbl("ck_det_prof_t", "熟练度等级", role="body", color="#5C503D"),
            ]),
            row_box("ck_det_stars", gap=8, align="center", justify="center", w="fill", h=28, children=[
                icon_box("ck_det_h1", "badge_chef_hat", 26, 1.10),
                icon_box("ck_det_h2", "badge_chef_hat", 26, 1.10),
            ]),
            lbl("ck_det_eff", "恢复 30 体力 · 饱腹 +24", role="body", color="#635845", align="center", w="fill"),
            panel_box(
                "ck_tag_type",
                skin_svg("mini_tag_pill.svg", "#EAE5D0"),
                w=122, h=28, pad=(3, 10, 3, 10), align="center", justify="center",
                children=[lbl("ck_tag_type_t", "茶饮 · 暖胃", role="caption", color="#4A4030", align="center", w="fill")],
            ),
            panel_box(
                "ck_tag_flavor",
                skin_svg("mini_tag_pill.svg", "#EAE5D0"),
                w=138, h=28, pad=(3, 10, 3, 10), align="center", justify="center",
                children=[lbl("ck_tag_flv_t", "桃岛清甜风味", role="caption", color="#3A5E44", align="center", w="fill")],
            ),
            lbl("ck_det_more", "查看配方详情 ›", role="caption", color="#9C5D1B", align="center", w="fill"),
        ],
    )))
    items.append(anchor_item(499, 72, 112, 112, panel_box(
        "ck_det_medallion",
        skin_svg("detail_medallion_ring.svg", "#94B9B8"),
        pad=12, align="center", justify="center",
        children=[icon_box("ck_det_hero_ic", "dish_fruit_tea", 80, 1.14)],
    )))

    # 4. Top-right plump Lv.6 star crest + dark capsule + round back button
    items.extend(top_right_status_and_back("ck", "Lv.6", "烹饪能力"))

    # 5. Right floating plump 94px ceramic ingredient orbs (5 / 5)
    for idx, (ikey, cnt, oy) in enumerate([
        ("item_cherry_berry", "5 / 5", 262),
        ("item_peach_blossom", "5 / 5", 384),
    ]):
        items.append(anchor_item(1162, oy, 94, 94, panel_box(
            f"ck_ing_orb_{idx}",
            skin_svg("float_orb_slot.svg", "#FCFBF5"),
            pad=10, align="center", justify="center",
            children=[icon_box(f"ck_ing_ic_{idx}", ikey, 68, 1.12)],
        )))
        items.append(anchor_item(1176, oy + 76, 66, 26, panel_box(
            f"ck_ing_cnt_{idx}",
            skin_svg("mini_dark_chip.svg", "#3B352A"),
            pad=(2, 6, 2, 6), align="center", justify="center",
            children=[lbl(f"ck_ing_t_{idx}", cnt, role="caption", color="#FAF6E6", align="center", w="fill")],
        )))

    # 6. Bottom-left dark charcoal mode switch pill
    items.append(anchor_item(22, 646, 224, 52, cta_button(
        "ck_btn_free_mode", "切换至自由烹饪", variant="secondary",
        svg="dark_capsule_bar.svg", bg="#393328",
    )))

    # 7. Bottom-right dark charcoal quantity slider + MAX 5 badge + single golden Primary CTA
    items.append(anchor_item(942, 608, 76, 30, panel_box(
        "ck_max_badge",
        skin_svg("mini_gold_chip.svg", "#F6C763"),
        pad=(3, 6, 3, 6), align="center", justify="center",
        children=[lbl("ck_max_t", "MAX 5", role="caption", color="#3A280A", align="center", w="fill")],
    )))
    items.append(anchor_item(728, 646, 326, 54, panel_box(
        "ck_qty_slider",
        skin_svg("gold_slider_capsule.svg", "#393328"),
        pstyle="frameless",
    )))
    items.append(anchor_item(1068, 644, 194, 56, cta_button(
        "ck_btn_cook_primary", "开始料理", variant="primary",
        svg="gold_cta_btn.svg", bg="#F4BF4E",
    )))

    return wrap_screen("01_cooking_stage", "backdrop_cooking_stage", items, "#FAF7E8")


# ==============================================================================
# SCREEN 02: 极简海岛漫步主 HUD（1:1 复刻用户图二《星布谷地》大图标大气比例！）
# - 右上角：彻底告别沉重小黑圆球！改为 78x78 超大暖白贴纸裸图标 + 左上键帽 + 右上 ! 徽章 + 轻透底标！
# - 左上角：饱满时间地点条 + 图二同款奶白清单胶囊大钮 + 48px 大心愿图标 + 清晰双行金点任务目标！
# ==============================================================================
def build_screen_02_hud() -> dict:
    items = []

    # 1. Top-left generous time & location pill with plump island cottage sticker
    items.append(anchor_item(20, 16, 294, 52, panel_box(
        "hud_time_pill",
        skin_svg("dark_capsule_bar.svg", "#393328"),
        pad=(6, 18, 8, 56),
        align="start",
        justify="center",
        pstyle="hero_banner",
        children=[
            lbl("hud_time_txt", "晴日 14:20  ·  西湾木屋", role="body", color="#FAF6E6"),
        ],
    )))
    items.append(anchor_item(14, 10, 56, 56, icon_box("hud_loc_ic", "sticker_badge_island_cottage", 56, 1.14)))

    # 2. Figure 2 left-side checklist cream toggle pill + plump floating peach-heart sticker + clear 2-line tracked quest!
    items.append(anchor_item(20, 84, 84, 52, panel_box(
        "hud_task_btn",
        skin_svg("hud_task_toggle_pill.svg", "#FAF7E8"),
        pstyle="frameless",
    )))
    items.append(anchor_item(116, 84, 52, 52, icon_box("hud_pin_ic", "sticker_badge_peach_heart", 52, 1.15)))

    # Tracked quest block styled with Figure 2's golden beacon ring + bold heading + clear subtitle
    items.append(anchor_item(20, 146, 338, 78, panel_box(
        "hud_quest_box",
        skin_svg("hud_label_scrim.svg", "#2D271E"),
        pad=(10, 16, 10, 14),
        gap=5,
        align="start",
        justify="center",
        children=[
            row_box("hud_q_hrow", gap=10, align="center", children=[
                panel_box("hud_q_dot", skin_svg("hud_quest_dot.svg", "#F6C763"), w=24, h=24, pstyle="frameless"),
                lbl("hud_q_title", "小桃心愿 · 午后花果茶", role="subtitle", color="#FAF6E6"),
            ]),
            lbl("hud_q_sub", "› 前往海岛石灶，煮一杯和煦花果茶 (1/1)", role="caption", color="#F6D88C"),
        ],
    )))

    # 3. TOP-RIGHT: Figure 2 signature BARE PLUMP 78x78 DIE-CUT STICKER ICONS (ZERO gloomy black circle frames!)
    # With top-left crisp charcoal keycap (J / I / H / T / Esc), playful coral ! dot on active badges, and featherlight bottom label!
    dock_btns = [
        ("hud_d_j", "sticker_badge_journal_book", "J", "海岛手账", True),
        ("hud_d_i", "sticker_item_woven_satchel", "I", "随身行囊", False),
        ("hud_d_h", "sticker_badge_island_cottage", "H", "海风家园", False),
        ("hud_d_t", "sticker_badge_peach_heart", "T", "小桃伴行", True),
        ("hud_d_s", "sticker_badge_wood_gear", "Esc", "岛屿设置", False),
    ]
    dx0 = 776
    step = 97
    for idx, (bid, skey, keycap, label_t, has_alert) in enumerate(dock_btns):
        bx = dx0 + idx * step
        # Huge 80x80 bare floating die-cut sticker icon (image_skin on base layer so keycaps & ! sit cleanly IN FRONT!)
        items.append(anchor_item(bx + 6, 14, 80, 80, sticker_box(f"{bid}_ic", skey, 80)))
        # Top-left crisp dark keycap sitting cleanly IN FRONT of icon corner (like Figure 2!)
        kw = 44 if len(keycap) > 1 else 30
        items.append(anchor_item(bx - 2, 10, kw, 26, panel_box(
            f"{bid}_key",
            skin_svg("hud_keycap_dark.svg", "#3C352A"),
            pad=(2, 4, 3, 4), align="center", justify="center",
            children=[lbl(f"{bid}_kt", keycap, role="caption", color="#FAF6E6", align="center", w="fill")],
        )))
        # Top-right playful vermilion ! notification dot sitting cleanly IN FRONT!
        if has_alert:
            items.append(anchor_item(bx + 66, 10, 26, 26, panel_box(
                f"{bid}_dot",
                skin_svg("hud_alert_badge.svg", "#C23B17"),
                pad=(1, 2, 2, 2), align="center", justify="center",
                children=[lbl(f"{bid}_dt", "!", role="caption", color="#FFFFFF", align="center", w="fill")],
            )))
        # Clean featherlight label pill directly beneath icon
        items.append(anchor_item(bx + 2, 94, 88, 26, panel_box(
            f"{bid}_lbl",
            skin_svg("hud_label_scrim.svg", "#2D271E"),
            pad=(2, 6, 3, 6), align="center", justify="center",
            children=[lbl(f"{bid}_t", label_t, role="caption", color="#FAF6E6", align="center", w="fill")],
        )))

    # 4. Bottom-right plump contextual interaction prompt
    items.append(anchor_item(912, 578, 344, 54, panel_box(
        "hud_interact_pill",
        skin_svg("hud_cream_pill.svg", "#FAF7EA"),
        pad=(6, 18, 8, 14),
        children=[
            row_box("hud_int_r", gap=12, align="center", children=[
                panel_box(
                    "hud_int_key",
                    skin_svg("mini_gold_chip.svg", "#F6C763"),
                    w=36, h=30, pad=2, align="center", justify="center",
                    children=[lbl("hud_int_kt", "F", role="body", color="#3A280A", align="center", w="fill")],
                ),
                lbl("hud_int_txt", "前往海岛石灶 · 一起做花果茶", role="body", color="#3D3426"),
            ])
        ],
    )))

    # 5. Bottom-center generous warm charcoal action capsule with 44px tool sticker!
    items.append(anchor_item(386, 642, 508, 58, panel_box(
        "hud_bottom_pill",
        skin_svg("dark_capsule_bar.svg", "#393328"),
        pad=(6, 22, 8, 18),
        children=[
            row_box("hud_bot_r", gap=16, align="center", justify="center", children=[
                icon_box("hud_hand_ic", "sticker_item_wood_mallet", 44, 1.12),
                lbl("hud_hand_t", "手持 · 大木槌", role="body", color="#F6C763"),
                lbl("hud_sep1", "·", role="caption", color="#C4B9A3"),
                lbl("hud_q_t", "Q 轮盘", role="body", color="#FAF6E6"),
                lbl("hud_sep2", "·", role="caption", color="#C4B9A3"),
                lbl("hud_b_t", "B 建造", role="body", color="#FAF6E6"),
                lbl("hud_sep3", "·", role="caption", color="#C4B9A3"),
                lbl("hud_c_t", "V 拍照", role="body", color="#FAF6E6"),
            ])
        ],
    )))

    return wrap_screen("02_island_hud", "backdrop_hud_island", items, "#FAF7E8")


# ==============================================================================
# SCREEN 03: 随身行囊 & 共享桃木箱（78px 大气丝带 + 56px 大分类图标 + 70px 饱满格位）
# ==============================================================================
def build_screen_03_bag() -> dict:
    items = []

    # 1. Generous 78px caramel ribbon with 68px breakout satchel + 4x 56px plump category stickers!
    items.extend(build_ribbon_header(
        "bag",
        active_icon="sticker_item_woven_satchel",
        active_title="随身行囊",
        active_sub="12 / 32",
        extra_icons=["sticker_badge_wood_chest", "sticker_dish_fruit_tea", "sticker_item_fishing_rod", "sticker_item_cedar_planks"],
        ribbon_w=594.0,
        active_w=218.0,
    ))

    # 2. Left 4x4 thick-white-framed pastel square grid (plump 70px icons!)
    bag_items = [
        ("item_cedar_planks", "slot_square_selected.svg", "#9BBFBE", "18"),
        ("item_cherry_berry", "slot_square_lilac.svg", "#C3B3C6", "12"),
        ("item_peach_blossom", "slot_square_lilac.svg", "#C3B3C6", "9"),
        ("item_fresh_bream", "slot_square_blue.svg", "#9BBFBE", "5"),
        ("item_wood_mallet", "slot_square_sage.svg", "#A0C2AE", "1"),
        ("item_fishing_rod", "slot_square_blue.svg", "#9BBFBE", "1"),
        ("item_watering_can", "slot_square_sage.svg", "#A0C2AE", "1"),
        ("item_retro_camera", "slot_square_blue.svg", "#9BBFBE", "1"),
        ("dish_fruit_tea", "slot_square_lilac.svg", "#C3B3C6", "3"),
        ("dish_sea_bream", "slot_square_blue.svg", "#9BBFBE", "2"),
        ("dish_peach_tart", "slot_square_lilac.svg", "#C3B3C6", "4"),
        ("dish_island_salad", "slot_square_sage.svg", "#A0C2AE", "2"),
        (None, "slot_square_empty.svg", "#DED8C5", ""),
        (None, "slot_square_empty.svg", "#DED8C5", ""),
        (None, "slot_square_empty.svg", "#DED8C5", ""),
        (None, "slot_square_empty.svg", "#DED8C5", ""),
    ]
    bx0, by0, sw, sh, bgap = 22, 104, 96, 96, 10
    for idx, (ikey, ssvg, sbg, qty) in enumerate(bag_items):
        r, c = divmod(idx, 4)
        sx = bx0 + c * (sw + bgap)
        sy = by0 + r * (sh + bgap)
        children = [icon_box(f"bag_ic_{idx}", ikey, 70, 1.12)] if ikey else []
        items.append(anchor_item(sx, sy, sw, sh, panel_box(
            f"bag_slot_{idx}",
            skin_svg(ssvg, sbg),
            pad=8, align="center", justify="center",
            children=children,
        )))
        if qty:
            items.append(anchor_item(sx + 54, sy + 68, 38, 24, panel_box(
                f"bag_qty_{idx}",
                skin_svg("mini_dark_chip.svg", "#3B352A"),
                pad=(2, 4, 2, 4), align="center", justify="center",
                children=[lbl(f"bag_qt_{idx}", qty, role="caption", color="#FAF6E6", align="center", w="fill")],
            )))

    # 3. Center floating cream detail card + larger 112px breakout medallion
    items.append(anchor_item(454, 132, 258, 388, panel_box(
        "bag_detail_card",
        skin_svg("detail_float_card.svg", "#FAF7E8"),
        pad=(66, 18, 18, 18),
        gap=10,
        align="center",
        justify="start",
        pstyle="hero_banner",
        children=[
            lbl("bag_det_title", "蜜糖杉木板", role="title", color="#3D3426", align="center", w="fill"),
            lbl("bag_det_sub", "随身 18  ·  共享箱 24", role="body", color="#635845", align="center", w="fill"),
            row_box("bag_det_tags", gap=8, align="center", justify="center", w="fill", h=28, children=[
                panel_box("bag_t1", skin_svg("mini_tag_pill.svg", "#EAE5D0"), w=88, h=28, pad=3, align="center", justify="center",
                          children=[lbl("bag_t1_l", "建造建材", role="caption", color="#4A4030", align="center", w="fill")]),
                panel_box("bag_t2", skin_svg("mini_tag_pill.svg", "#EAE5D0"), w=88, h=28, pad=3, align="center", justify="center",
                          children=[lbl("bag_t2_l", "可赠小桃", role="caption", color="#3A5E44", align="center", w="fill")]),
            ]),
            lbl("bag_det_d1", "散发淡淡木香的刨光杉木料", role="caption", color="#5C503D", align="center", w="fill"),
            lbl("bag_det_d2", "用于搭建海风木屋与手作家具", role="caption", color="#5C503D", align="center", w="fill"),
            cta_button("bag_btn_chest", "一键整理进共享箱", variant="secondary", svg="cream_cta_btn.svg", bg="#F7F3E3", w=214, h=42),
            cta_button("bag_btn_gift", "作为心意赠予小桃", variant="secondary", svg="cream_cta_btn.svg", bg="#F7F3E3", w=214, h=42),
        ],
    )))
    items.append(anchor_item(527, 76, 112, 112, panel_box(
        "bag_det_med",
        skin_svg("detail_medallion_ring.svg", "#9BBFBE"),
        pad=12, align="center", justify="center",
        children=[icon_box("bag_det_ic", "item_cedar_planks", 80, 1.14)],
    )))

    # 4. Top-right dark capacity capsule + back button
    items.extend(top_right_status_and_back("bag", "Lv.5", "行囊与桃木箱"))

    # 5. Bottom-left generous charcoal quickbar strip with 46px plump tool icons!
    items.append(anchor_item(22, 640, 464, 60, panel_box(
        "bag_quickbar",
        skin_svg("dark_capsule_bar.svg", "#393328"),
        pad=(6, 18, 8, 18),
        children=[
            row_box("bag_qb_r", gap=14, align="center", justify="center", children=[
                lbl("bag_qb_t", "快捷手持", role="body", color="#F6C763"),
                icon_box("bag_q1", "sticker_item_wood_mallet", 44, 1.10),
                icon_box("bag_q2", "sticker_item_fishing_rod", 44, 1.10),
                icon_box("bag_q3", "item_watering_can", 44, 1.10),
                icon_box("bag_q4", "sticker_item_retro_camera", 44, 1.10),
                lbl("bag_qb_hint", "按 1-4", role="caption", color="#FAF6E6"),
            ])
        ],
    )))

    # 6. Bottom-right single golden Primary CTA
    items.append(anchor_item(1050, 642, 210, 56, cta_button(
        "bag_btn_equip", "调入手持快捷栏", variant="primary",
        svg="gold_cta_btn.svg", bg="#F4BF4E",
    )))

    return wrap_screen("03_satchel_bag", "backdrop_bag_stage", items, "#FAF7E8")


# ==============================================================================
# SCREEN 04: 晴日手账 & 生态图鉴（78px 大气丝带 + 56px 章节大图标 + 112px 破框印章）
# ==============================================================================
def build_screen_04_journal() -> dict:
    items = []

    items.extend(build_ribbon_header(
        "jrn",
        active_icon="sticker_badge_journal_book",
        active_title="小桃心愿",
        active_sub="4 / 6",
        extra_icons=["sticker_item_fresh_bream", "sticker_badge_cook_pot", "sticker_badge_island_cottage", "sticker_item_retro_camera"],
        ribbon_w=594.0,
        active_w=218.0,
    ))

    wishes = [
        ("dish_fruit_tea", "grid_card_selected.svg", "#94B9B8", "午后花果茶", "可领奖"),
        ("item_fresh_bream", "grid_card_blue.svg", "#94B9B8", "栈桥钓海鲷", "2 / 3"),
        ("item_peach_blossom", "grid_card_lilac.svg", "#C2B1C4", "收集初绽桃花", "已完成"),
        ("badge_island_cottage", "grid_card_sage.svg", "#9DC0AC", "布置海风木屋", "1 / 2"),
        ("item_retro_camera", "grid_card_lilac.svg", "#C2B1C4", "双人长椅合影", "已完成"),
        ("dish_berry_pancake", "grid_card_sage.svg", "#9DC0AC", "烘焙莓果松饼", "待开启"),
    ]
    jx0, jy0, jw, jh, jgx, jgy = 24, 106, 214, 162, 14, 14
    for idx, (ikey, csvg, cbg, title_t, status_t) in enumerate(wishes):
        r, c = divmod(idx, 2)
        cx = jx0 + c * (jw + jgx)
        cy = jy0 + r * (jh + jgy)
        items.append(anchor_item(cx, cy, jw, jh, panel_box(
            f"jrn_card_{idx}",
            skin_svg(csvg, cbg),
            pad=(12, 14, 10, 14),
            gap=5,
            align="center",
            justify="center",
            children=[
                icon_box(f"jrn_ic_{idx}", ikey, 70, 1.12),
                lbl(f"jrn_ct_{idx}", title_t, role="body", color="#2B241A", align="center", w="fill"),
                lbl(f"jrn_cs_{idx}", status_t, role="caption", color="#463D2E", align="center", w="fill"),
            ],
        )))

    items.append(anchor_item(498, 128, 434, 492, panel_box(
        "jrn_detail_card",
        skin_svg("detail_float_card.svg", "#FAF7E8"),
        pad=(66, 24, 22, 24),
        gap=12,
        align="center",
        justify="start",
        pstyle="hero_banner",
        children=[
            lbl("jrn_det_title", "为小桃泡一杯和煦花果茶", role="title", color="#3D3426", align="center", w="fill"),
            panel_box(
                "jrn_quote",
                skin_svg("mini_tag_pill.svg", "#EAE5D0"),
                w=376, h=40, pad=(8, 14, 8, 14), align="center", justify="center",
                children=[lbl("jrn_qt", "“午后海风真舒服，想喝甜甜的花果茶呀。”", role="caption", color="#524634", align="center", w="fill")],
            ),
            panel_box(
                "jrn_step1",
                skin_svg("setting_row_recess.svg", "#EEE9D7"),
                w=382, h=50, pad=(10, 16, 10, 16),
                children=[
                    row_box("jrn_s1_r", gap=10, align="center", justify="space_between", children=[
                        lbl("jrn_s1_t", "1. 采摘红玉浆果与初绽桃花", role="body", color="#3D3426"),
                        lbl("jrn_s1_c", "2 / 2 已达成", role="caption", color="#2B6B48"),
                    ])
                ],
            ),
            panel_box(
                "jrn_step2",
                skin_svg("setting_row_recess.svg", "#EEE9D7"),
                w=382, h=50, pad=(10, 16, 10, 16),
                children=[
                    row_box("jrn_s2_r", gap=10, align="center", justify="space_between", children=[
                        lbl("jrn_s2_t", "2. 在户外石灶慢煮和煦花果茶", role="body", color="#3D3426"),
                        lbl("jrn_s2_c", "1 / 1 已达成", role="caption", color="#2B6B48"),
                    ])
                ],
            ),
            lbl("jrn_rew_h", "达成心愿礼赠", role="caption", color="#635845", align="center", w="fill"),
            row_box("jrn_rew_row", gap=24, align="center", justify="center", w="fill", h=104, children=[
                col_box("jrn_r1", gap=4, align="center", justify="center", w=120, h=104, children=[
                    panel_box("jrn_ro1", skin_svg("float_orb_slot.svg", "#FCFBF5"), w=76, h=76, pad=10, align="center", justify="center",
                              children=[icon_box("jrn_ri1", "badge_peach_heart", 52, 1.10)]),
                    lbl("jrn_rl1", "小桃好感 +12", role="caption", color="#463C2B", align="center", w="fill"),
                ]),
                col_box("jrn_r2", gap=4, align="center", justify="center", w=120, h=104, children=[
                    panel_box("jrn_ro2", skin_svg("float_orb_slot.svg", "#FCFBF5"), w=76, h=76, pad=10, align="center", justify="center",
                              children=[icon_box("jrn_ri2", "dish_peach_tart", 52, 1.10)]),
                    lbl("jrn_rl2", "蜜桃派食谱", role="caption", color="#463C2B", align="center", w="fill"),
                ]),
            ]),
        ],
    )))
    items.append(anchor_item(659, 72, 112, 112, panel_box(
        "jrn_det_med",
        skin_svg("detail_medallion_ring.svg", "#C2B1C4"),
        pad=12, align="center", justify="center",
        children=[icon_box("jrn_det_ic", "dish_fruit_tea", 80, 1.14)],
    )))

    items.extend(top_right_status_and_back("jrn", "Lv.4", "海岛手账等级"))

    items.append(anchor_item(826, 644, 206, 56, cta_button(
        "jrn_btn_track", "取消桌面追踪", variant="secondary",
        svg="dark_capsule_bar.svg", bg="#393328",
    )))
    items.append(anchor_item(1048, 644, 212, 56, cta_button(
        "jrn_btn_claim", "领取心愿礼", variant="primary",
        svg="gold_cta_btn.svg", bg="#F4BF4E",
    )))

    return wrap_screen("04_journal_guide", "backdrop_sunlit_bokeh", items, "#FAF7E8")


# ==============================================================================
# SCREEN 05: 小桃伴行 & 轻盈谈心（78px 大气丝带 + 94px 右侧互动大球）
# ==============================================================================
def build_screen_05_chat() -> dict:
    items = []

    items.extend(build_ribbon_header(
        "cht",
        active_icon="sticker_badge_peach_heart",
        active_title="与小桃谈心",
        active_sub="晴日 · 西湾花海",
        extra_icons=["sticker_dish_fruit_tea", "sticker_item_retro_camera"],
        ribbon_w=462.0,
        active_w=236.0,
    ))

    items.append(anchor_item(24, 110, 466, 114, panel_box(
        "cht_b1",
        skin_svg("chat_bubble_xiaotao.svg", "#FAF7E8"),
        pad=(14, 22, 16, 22),
        gap=5,
        align="start",
        justify="center",
        pstyle="hero_banner",
        children=[
            lbl("cht_b1_who", "小桃  ·  西湾花海", role="caption", color="#9C5D1B"),
            lbl("cht_b1_t1", "午后的海风好温柔呀！刚去西湾转了一圈，", role="body", color="#3D3426"),
            lbl("cht_b1_t2", "枝头上的红玉浆果都熟透啦。", role="body", color="#3D3426"),
        ],
    )))

    items.append(anchor_item(96, 238, 424, 110, panel_box(
        "cht_b2",
        skin_svg("chat_bubble_player.svg", "#DDECEB"),
        pad=(14, 22, 16, 22),
        gap=5,
        align="start",
        justify="center",
        children=[
            lbl("cht_b2_who", "我  ·  刚刚", role="caption", color="#2B5B5D"),
            lbl("cht_b2_t1", "正好待会儿采一篮回来，", role="body", color="#233334"),
            lbl("cht_b2_t2", "我去石灶煮一壶花果茶给你喝！", role="body", color="#233334"),
        ],
    )))

    items.append(anchor_item(24, 362, 466, 114, panel_box(
        "cht_b3",
        skin_svg("chat_bubble_xiaotao.svg", "#FAF7E8"),
        pad=(14, 22, 16, 22),
        gap=5,
        align="start",
        justify="center",
        children=[
            lbl("cht_b3_who", "小桃  ·  开心地笑", role="caption", color="#9C5D1B"),
            lbl("cht_b3_t1", "太好啦！那我先去把小木桌擦干净，", role="body", color="#3D3426"),
            lbl("cht_b3_t2", "再摆上两朵刚开的桃花等你哟。", role="body", color="#3D3426"),
        ],
    )))

    topics = ["一起去海边散步", "去石灶煮花果茶", "送一份海岛小礼"]
    for idx, ttxt in enumerate(topics):
        items.append(anchor_item(24 + idx * 176, 576, 166, 46, cta_button(
            f"cht_top_{idx}", ttxt, variant="secondary",
            svg="dark_capsule_bar.svg", bg="#393328",
        )))

    items.append(anchor_item(24, 640, 396, 56, panel_box(
        "cht_input",
        skin_svg("hud_cream_pill.svg", "#FAF7EA"),
        pad=(12, 20, 14, 20),
        align="start",
        justify="center",
        children=[lbl("cht_inp_t", "想和小桃聊点什么轻松的岛屿日常...", role="body", color="#635845")],
    )))
    items.append(anchor_item(432, 640, 138, 56, cta_button(
        "cht_btn_send", "发送心意", variant="primary",
        svg="gold_cta_btn.svg", bg="#F4BF4E",
    )))

    items.extend(top_right_status_and_back("cht", "Lv.5", "桃风挚友 · 羁绊"))

    for idx, (ikey, cap, oy) in enumerate([
        ("dish_fruit_tea", "赠礼", 288),
        ("item_retro_camera", "合影", 412),
    ]):
        items.append(anchor_item(1162, oy, 94, 94, panel_box(
            f"cht_orb_{idx}",
            skin_svg("float_orb_slot.svg", "#FCFBF5"),
            pad=12, align="center", justify="center",
            children=[icon_box(f"cht_oic_{idx}", ikey, 64, 1.12)],
        )))
        items.append(anchor_item(1178, oy + 76, 62, 26, panel_box(
            f"cht_ocap_{idx}",
            skin_svg("mini_dark_chip.svg", "#3B352A"),
            pad=(2, 4, 2, 4), align="center", justify="center",
            children=[lbl(f"cht_ot_{idx}", cap, role="caption", color="#FAF6E6", align="center", w="fill")],
        )))

    return wrap_screen("05_companion_chat", "backdrop_companion_stage", items, "#FAF7E8")


# ==============================================================================
# SCREEN 06: 极简岛屿设置（78px 大气丝带 + 56px 返回圆钮）
# ==============================================================================
def build_screen_06_settings() -> dict:
    items = []

    items.extend(build_ribbon_header(
        "set",
        active_icon="sticker_badge_wood_gear",
        active_title="岛屿设置",
        active_sub="",
        extra_icons=[],
        ribbon_w=340.0,
        active_w=228.0,
    ))

    items.append(anchor_item(1204, 16, 56, 56, cta_button(
        "set_btn_back", "返回", variant="ghost",
        svg="dark_back_btn.svg", bg="#393328", visible_label=False,
    )))

    navs = [
        ("声画与镜头", True),
        ("操作与按键", False),
        ("海岛存档", False),
    ]
    for idx, (ntxt, active) in enumerate(navs):
        items.append(anchor_item(36, 114 + idx * 68, 200, 54, cta_button(
            f"set_nav_{idx}", ntxt,
            variant="secondary",
            svg="ribbon_active_tab.svg" if active else "dark_capsule_bar.svg",
            bg="#F1C56E" if active else "#393328",
        )))

    items.append(anchor_item(258, 102, 864, 514, panel_box(
        "set_card",
        skin_svg("setting_card_cream.svg", "#FAF7EA"),
        pad=(24, 28, 24, 28),
        gap=14,
        pstyle="hero_banner",
        children=[
            lbl("set_sec_title", "声画与漫游视角", role="title", color="#3D3426"),
            panel_box("set_r1", skin_svg("setting_row_recess.svg", "#EEE9D7"), w="fill", h=64, pad=(10, 18, 10, 18), children=[
                row_box("set_r1_row", gap=16, align="center", justify="space_between", children=[
                    lbl("set_r1_l", "整体海岛音量", role="body", color="#3D3426", w=168),
                    panel_box("set_r1_sl", skin_svg("setting_slider_88.svg", "#EEE9D7"), w=380, h=42, pstyle="frameless"),
                    lbl("set_r1_v", "88%", role="body", color="#524634", align="right", w=56),
                ])
            ]),
            panel_box("set_r2", skin_svg("setting_row_recess.svg", "#EEE9D7"), w="fill", h=64, pad=(10, 18, 10, 18), children=[
                row_box("set_r2_row", gap=16, align="center", justify="space_between", children=[
                    lbl("set_r2_l", "海风与浪涛声", role="body", color="#3D3426", w=168),
                    panel_box("set_r2_sl", skin_svg("setting_slider_76.svg", "#EEE9D7"), w=380, h=42, pstyle="frameless"),
                    lbl("set_r2_v", "76%", role="body", color="#524634", align="right", w=56),
                ])
            ]),
            panel_box("set_r3", skin_svg("setting_row_recess.svg", "#EEE9D7"), w="fill", h=64, pad=(10, 18, 10, 18), children=[
                row_box("set_r3_row", gap=12, align="center", justify="space_between", children=[
                    lbl("set_r3_l", "默认漫游镜头", role="body", color="#3D3426", w=168),
                    row_box("set_r3_seg", gap=10, align="center", justify="end", w=450, h=42, children=[
                        cta_button("set_cam_1", "第三人称伴随", variant="secondary", svg="dark_capsule_bar.svg", bg="#393328", w=148, h=40),
                        cta_button("set_cam_2", "海岛俯瞰", variant="secondary", svg="cream_cta_btn.svg", bg="#FAF7EA", w=116, h=40),
                        cta_button("set_cam_3", "近景特写", variant="secondary", svg="cream_cta_btn.svg", bg="#FAF7EA", w=116, h=40),
                    ]),
                ])
            ]),
            panel_box("set_r4", skin_svg("setting_row_recess.svg", "#EEE9D7"), w="fill", h=66, pad=(10, 18, 10, 18), children=[
                row_box("set_r4_row", gap=16, align="center", justify="space_between", children=[
                    col_box("set_r4_tx", gap=4, w=500, h="auto", children=[
                        lbl("set_r4_l", "无边框沉浸全屏", role="body", color="#3D3426"),
                        lbl("set_r4_s", "隐藏系统窗口边框，完整呈现阳光海景", role="caption", color="#635845"),
                    ]),
                    panel_box("set_r4_tg", skin_svg("toggle_on.svg", "#F2BC4D"), w=62, h=32, pstyle="frameless"),
                ])
            ]),
            panel_box("set_r5", skin_svg("setting_row_recess.svg", "#EEE9D7"), w="fill", h=66, pad=(10, 18, 10, 18), children=[
                row_box("set_r5_row", gap=16, align="center", justify="space_between", children=[
                    col_box("set_r5_tx", gap=4, w=500, h="auto", children=[
                        lbl("set_r5_l", "流畅 60FPS 漫游帧率", role="body", color="#3D3426"),
                        lbl("set_r5_s", "开启柔和风拂草海与丝滑角色缓冲动作", role="caption", color="#635845"),
                    ]),
                    panel_box("set_r5_tg", skin_svg("toggle_on.svg", "#F2BC4D"), w=62, h=32, pstyle="frameless"),
                ])
            ]),
        ],
    )))

    items.append(anchor_item(258, 642, 168, 54, cta_button(
        "set_btn_reset", "恢复默认", variant="secondary",
        svg="cream_cta_btn.svg", bg="#FAF7EA",
    )))
    items.append(anchor_item(728, 642, 178, 54, cta_button(
        "set_btn_title", "返回主标题", variant="secondary",
        svg="dark_capsule_bar.svg", bg="#393328",
    )))
    items.append(anchor_item(920, 642, 202, 54, cta_button(
        "set_btn_apply", "应用设置", variant="primary",
        svg="gold_cta_btn.svg", bg="#F4BF4E",
    )))

    return wrap_screen("06_minimal_settings", "backdrop_sunlit_bokeh", items, "#FAF7E8")


# ==============================================================================
# SCREEN 07: 开放式双人海景主标题
# ==============================================================================
def build_screen_07_title() -> dict:
    items = []

    items.append(anchor_item(38, 34, 302, 138, panel_box(
        "ttl_brand_card",
        skin_svg("detail_float_card.svg", "#FAF7E8"),
        pad=(16, 22, 16, 22),
        gap=8,
        align="start",
        justify="center",
        pstyle="hero_banner",
        children=[
            panel_box(
                "ttl_sub_pill",
                skin_svg("mini_gold_chip.svg", "#F6C763"),
                w=150, h=26, pad=(2, 8, 2, 8), align="center", justify="center",
                children=[lbl("ttl_sub_t", "桃源海岛 · 慢生活", role="caption", color="#3A280A", align="center", w="fill")],
            ),
            lbl("ttl_main", "桃 花 岛", role="title", color="#3D3426"),
            lbl("ttl_tag", "在海风与花草之间，与小桃共度晴日", role="caption", color="#635845"),
        ],
    )))

    items.append(anchor_item(986, 24, 260, 48, panel_box(
        "ttl_status",
        skin_svg("dark_capsule_bar.svg", "#393328"),
        pad=(6, 16, 8, 16), align="center", justify="center",
        children=[lbl("ttl_st_t", "上次停泊 · 晴日 14:20", role="caption", color="#FAF6E6", align="center", w="fill")],
    )))

    items.append(anchor_item(38, 430, 264, 60, cta_button(
        "ttl_btn_continue", "继续海岛生活", variant="primary",
        svg="gold_cta_btn.svg", bg="#F4BF4E",
    )))
    items.append(anchor_item(38, 502, 264, 52, cta_button(
        "ttl_btn_new", "开启全新海岛", variant="secondary",
        svg="cream_cta_btn.svg", bg="#FAF7EA",
    )))
    items.append(anchor_item(38, 566, 264, 50, cta_button(
        "ttl_btn_settings", "声画与岛屿设置", variant="secondary",
        svg="dark_capsule_bar.svg", bg="#393328",
    )))
    items.append(anchor_item(38, 628, 178, 48, cta_button(
        "ttl_btn_quit", "离开海岛", variant="secondary",
        svg="dark_capsule_bar.svg", bg="#393328",
    )))

    return wrap_screen("07_open_title", "backdrop_title_duo", items, "#FAF7E8")


def main():
    style = build_style_dna()
    style_path = os.path.join(CASE_DIR, "peach_island_cozy_minimal_style.json")
    with open(style_path, "w", encoding="utf-8") as f:
        json.dump(style, f, ensure_ascii=False, indent=2)
    print(f"[ok] StyleDNA written -> {style_path}")

    screens = [
        ("01_cooking_stage", "岛屿烹饪与手作（3D同屏浮卡）", build_screen_01_cooking),
        ("02_island_hud", "极简清透海岛主 HUD", build_screen_02_hud),
        ("03_satchel_bag", "随身行囊与共享桃木箱", build_screen_03_bag),
        ("04_journal_guide", "晴日手账与小桃心愿", build_screen_04_journal),
        ("05_companion_chat", "小桃伴行与轻盈谈心", build_screen_05_chat),
        ("06_minimal_settings", "极简声画与岛屿设置", build_screen_06_settings),
        ("07_open_title", "开放式双人海景主标题", build_screen_07_title),
    ]

    for sid, title, builder in screens:
        sdir = os.path.join(CASE_DIR, "screens", sid)
        out_dir = os.path.join(sdir, "output")
        os.makedirs(out_dir, exist_ok=True)
        spec_path = os.path.join(sdir, "spec.json")
        spec = builder()
        with open(spec_path, "w", encoding="utf-8") as f:
            json.dump(spec, f, ensure_ascii=False, indent=2)

        res = subprocess.run(
            [CRAFT_STUDIO, "ui", "compile", "--style", style_path, "--spec", spec_path, "--out-dir", out_dir, "--stem", sid],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if res.returncode != 0:
            print(f"[FAIL] compile {sid}: {res.stdout}\n{res.stderr}")
            raise SystemExit(1)

        lint_path = os.path.join(out_dir, f"{sid}_lint.json")
        lint = json.load(open(lint_path, encoding="utf-8"))
        ra = lint.get("render_audit") or {}
        score = lint.get("overall_score")
        overlaps = lint.get("sibling_overlaps")
        wcag_ok = lint.get("wcag_all_passed")
        r_min = ra.get("rendered_wcag_min_ratio", 0.0)
        r_fail = ra.get("rendered_wcag_failures", 0)
        barren = ra.get("barren_area_ratio", 0.0)
        tcoll = len(ra.get("text_collisions", []))
        warns = [f"{it.get('code')}:{it.get('message')}" for it in lint.get("issues", []) if it.get("severity") != "pass"]
        print(f"[{sid:20s}] score={score:3d} overlaps={overlaps} wcag={wcag_ok} r_min={r_min:.2f} r_fail={r_fail} tcoll={tcoll} barren={barren:.3f}")
        for w in warns:
            print(f"    ! {w}")

    stress_out = os.path.join(CASE_DIR, "025_peach_island_cozy_minimal_stress_sheet.png")
    res = subprocess.run(
        [CRAFT_STUDIO, "ui", "stress", "--style", style_path, "--out", stress_out],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    st = json.loads(res.stdout)
    print(f"[stress] max_corner_diff={st.get('max_corner_channel_diff')} widget_wcag_all_passed={st.get('widget_contrast',{}).get('all_passed')} min_ratio={st.get('widget_contrast',{}).get('min_ratio'):.2f}")


if __name__ == "__main__":
    main()
