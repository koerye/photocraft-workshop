#!/usr/bin/env python3
"""Deploy Case 008 (PhotoCraft game-ui-design SKILL v5 Master Kit) into Godot 4.6.1 《桃花岛》 UI/."""

import shutil
from pathlib import Path

CASE008 = Path(r"e:\YYeGame\Github\PhotoCraft\cases\008_peach_blossom_island_v5_ui")
PACK = CASE008 / "godot_pack"
GODOT_UI = Path(r"e:\YYeGame\GodotGame\桃花岛(1)\UI")

V7_DIR = GODOT_UI / "photocraft_v7"
Q_DIR = GODOT_UI / "q_ui"
V5_DIR = GODOT_UI / "q_ui_v5"
SKINS_DIR = GODOT_UI / "skins"
HUD_V3 = GODOT_UI / "hud_v3"


def cp(src: Path, dst: Path):
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)


def main():
    copied = 0
    # 1) Full mirror into res://UI/photocraft_v7/
    for sub in ("skins", "hud", "buttons", "controls", "ornaments", "icons"):
        for f in (PACK / sub).glob("*.png"):
            cp(f, V7_DIR / sub / f.name)
            copied += 1

    # Map new studio-painted nav icons onto existing icon_* names used in island_hud_overlay.gd
    icon_aliases = {
        "icon_nav_journal.png": ["icon_handbook.png"],
        "icon_nav_backpack.png": ["icon_backpack.png"],
        "icon_nav_homestead.png": ["icon_homestead.png"],
        "icon_nav_xiaotao.png": ["icon_companions.png"],
        "icon_nav_style.png": ["icon_wardrobe.png"],
        "icon_nav_settings.png": ["icon_settings.png"],
    }
    for src_n, aliases in icon_aliases.items():
        for al in aliases:
            cp(PACK / "icons" / src_n, V7_DIR / "icons" / al)
            copied += 1

    # 2) Deploy into res://UI/q_ui/
    q_map = {
        "skins/peach_modal_frame.png": [
            "card_chibi_cream.png", "panel_q_cream.png", "journal_frame.png", "storybook_modal_frame.png",
        ],
        "skins/peach_header_plaque.png": ["header_wood_q.png"],
        "skins/plaque_wood_crown.png": ["plaque_wood.png", "header_wood_plaque.png"],
        "skins/title_logo_plaque.png": ["title_logo_plaque.png"],
        "skins/notebook_sheet.png": ["notebook_sheet.png", "card_recessed.png"],
        "skins/card_ivory_row.png": ["card_q_row.png"],
        "skins/card_ivory_active.png": ["card_q_active.png"],
        "skins/hud_pill.png": ["hud_pill.png"],
        "skins/slot_normal.png": ["slot_q_normal.png"],
        "skins/slot_hover.png": ["slot_q_hover.png"],
        "skins/slot_selected.png": ["slot_q_selected.png"],
        # Studio-painted title & HUD icons
        "icons/icon_nav_homestead.png": ["icon_title_cottage.png", "icon_hud_home.png"],
        "icons/icon_title_sprout.png": ["icon_title_sprout.png"],
        "icons/icon_nav_settings.png": ["icon_title_gear.png"],
        "icons/icon_title_sailboat.png": ["icon_title_sailboat.png"],
        # Tactile satin-ceramic buttons
        "buttons/pill_ivory.png": ["pill_ivory.png"],
        "buttons/pill_ivory_hover.png": ["pill_ivory_hover.png"],
        "buttons/pill_ivory_pressed.png": ["pill_ivory_pressed.png"],
        "buttons/pill_sm_ivory.png": ["pill_sm_ivory.png"],
        "buttons/pill_sm_ivory_hover.png": ["pill_sm_ivory_hover.png"],
        "buttons/pill_sm_ivory_pressed.png": ["pill_sm_ivory_pressed.png"],
        "buttons/pill_aqua.png": ["pill_aqua.png", "pill_cerulean.png"],
        "buttons/pill_aqua_hover.png": ["pill_aqua_hover.png", "pill_cerulean_hover.png"],
        "buttons/pill_aqua_pressed.png": ["pill_aqua_pressed.png", "pill_cerulean_pressed.png"],
        "buttons/pill_sm_aqua.png": ["pill_sm_aqua.png", "pill_sm_cerulean.png"],
        "buttons/pill_sm_aqua_hover.png": ["pill_sm_aqua_hover.png", "pill_sm_cerulean_hover.png"],
        "buttons/pill_sm_aqua_pressed.png": ["pill_sm_aqua_pressed.png", "pill_sm_cerulean_pressed.png"],
        "buttons/pill_green.png": ["pill_green.png"],
        "buttons/pill_green_hover.png": ["pill_green_hover.png"],
        "buttons/pill_green_pressed.png": ["pill_green_pressed.png"],
        "buttons/pill_sm_green.png": ["pill_sm_green.png"],
        "buttons/pill_sm_green_hover.png": ["pill_sm_green_hover.png"],
        "buttons/pill_sm_green_pressed.png": ["pill_sm_green_pressed.png"],
        "buttons/pill_gold.png": ["pill_gold.png", "pill_yellow.png"],
        "buttons/pill_gold_hover.png": ["pill_gold_hover.png", "pill_yellow_hover.png"],
        "buttons/pill_gold_pressed.png": ["pill_gold_pressed.png", "pill_yellow_pressed.png"],
        "buttons/pill_sm_gold.png": ["pill_sm_gold.png", "pill_sm_yellow.png"],
        "buttons/pill_sm_gold_hover.png": ["pill_sm_gold_hover.png", "pill_sm_yellow_hover.png"],
        "buttons/pill_sm_gold_pressed.png": ["pill_sm_gold_pressed.png", "pill_sm_yellow_pressed.png"],
        "buttons/pill_sakura.png": ["pill_sakura.png"],
        "buttons/pill_sakura_hover.png": ["pill_sakura_hover.png"],
        "buttons/pill_sakura_pressed.png": ["pill_sakura_pressed.png"],
        "buttons/pill_sm_sakura.png": ["pill_sm_sakura.png"],
        "buttons/pill_sm_sakura_hover.png": ["pill_sm_sakura_hover.png"],
        "buttons/pill_sm_sakura_pressed.png": ["pill_sm_sakura_pressed.png"],
        "buttons/pill_coral.png": ["pill_coral.png"],
        "buttons/pill_coral_hover.png": ["pill_coral_hover.png"],
        "buttons/pill_disabled.png": ["pill_disabled.png"],
        "buttons/pill_sm_disabled.png": ["pill_sm_disabled.png"],
        # HUD, controls, and studio-painted ornaments
        "hud/hud_circle_btn.png": ["hud_circle_btn.png"],
        "hud/hud_circle_hover.png": ["hud_circle_hover.png"],
        "hud/hud_square_btn_normal.png": ["hud_square_btn_normal.png"],
        "hud/hud_square_btn_hover.png": ["hud_square_btn_hover.png"],
        "hud/pebble_tab_normal.png": ["pebble_tab_normal.png"],
        "hud/pebble_tab_hover.png": ["pebble_tab_hover.png"],
        "hud/pebble_tab_pressed.png": ["pebble_tab_pressed.png"],
        "hud/bubble_tail_tip.png": ["bubble_tail_tip.png"],
        "hud/prompt_rays.png": ["prompt_rays.png"],
        "hud/quest_collapse_down.png": ["quest_collapse_down.png"],
        "hud/quest_collapse_up.png": ["quest_collapse_up.png"],
        "hud/alert_badge_red.png": ["alert_badge_red.png"],
        "controls/slider_knob.png": ["slider_knob.png"],
        "controls/toggle_on.png": ["toggle_on.png"],
        "controls/toggle_off.png": ["toggle_off.png"],
        "ornaments/crest_peach_blossom_crown.png": ["crest_peach_blossom_crown.png"],
        "ornaments/stamp_peach_lighthouse.png": ["stamp_peach_lighthouse.png"],
        "ornaments/orn_tl_peach_branch.png": ["orn_tl_peach_branch.png", "corner_tl_peach_branch.png"],
        "ornaments/orn_tr_lantern_branch.png": ["orn_tr_lantern_branch.png", "corner_tr_leaves_blossom.png"],
        "ornaments/orn_bl_wave_blossom_pebbles.png": ["orn_bl_wave_blossom_pebbles.png", "corner_bl_blossom_pebbles.png"],
        "ornaments/orn_br_starfish_shell_wave.png": ["orn_br_starfish_shell_wave.png", "corner_br_starfish_wave.png"],
    }
    for rel, targets in q_map.items():
        src = PACK / rel
        assert src.exists(), f"Missing {src}"
        for t in targets:
            cp(src, Q_DIR / t)
            copied += 1

    # 3) Deploy into res://UI/q_ui_v5/ and res://UI/skins/
    v5_map = {
        "skins/peach_modal_frame.png": ["panel_parchment.png", "panel_wood_frame.png", "journal_frame.png"],
        "skins/notebook_sheet.png": ["card_recessed.png", "side_card.png"],
        "skins/card_ivory_row.png": ["row_card.png"],
        "skins/card_ivory_active.png": ["row_card_active.png"],
        "skins/plaque_wood_crown.png": ["header_wood_plaque.png", "plaque_wood.png"],
        "skins/hud_pill.png": ["badge_pill.png"],
        "skins/slot_normal.png": ["slot_normal.png"],
        "skins/slot_hover.png": ["slot_hover.png"],
        "skins/slot_selected.png": ["slot_selected.png"],
        "buttons/pill_green.png": ["btn_primary.png"],
        "buttons/pill_sm_green.png": ["btn_go.png", "progress_fill.png"],
        "buttons/pill_sm_green_hover.png": ["btn_go_hover.png"],
        "buttons/pill_aqua.png": ["btn_secondary.png"],
        "buttons/pill_ivory.png": ["btn_cream.png"],
        "buttons/pill_sm_aqua.png": ["tab_on.png", "side_on.png"],
        "buttons/pill_sm_ivory.png": ["tab_off.png", "side_off.png", "btn_done.png"],
        "buttons/pill_sm_ivory_hover.png": ["tab_hover.png", "side_hover.png"],
        "buttons/pill_sm_disabled.png": ["btn_locked.png"],
        "buttons/pill_coral.png": ["btn_close.png"],
    }
    for rel, targets in v5_map.items():
        src = PACK / rel
        for t in targets:
            cp(src, V5_DIR / t)
            cp(src, SKINS_DIR / t)
            copied += 2

    # 4) Refresh HUD v3 paths too
    hud_map = {
        "hud/pebble_tab_normal.png": HUD_V3 / "v3_dock/v3_pebble_tab_normal.png",
        "hud/pebble_tab_hover.png": HUD_V3 / "v3_dock/v3_pebble_tab_hover.png",
        "hud/pebble_tab_pressed.png": HUD_V3 / "v3_dock/v3_pebble_tab_pressed.png",
        "hud/alert_badge_red.png": HUD_V3 / "v3_dock/v3_badge_alert.png",
        "skins/hud_pill.png": [
            HUD_V3 / "v3_hud_full/m1_pill_bg.png",
            HUD_V3 / "v3_hud_full/m2_quest_pill.png",
            HUD_V3 / "v3_hud_full/m3_prompt_bubble.png",
        ],
        "hud/hud_square_btn_normal.png": HUD_V3 / "v3_hud_full/m1_search_btn_normal.png",
        "hud/hud_square_btn_hover.png": HUD_V3 / "v3_hud_full/m1_search_btn_hover.png",
        "hud/quest_collapse_down.png": HUD_V3 / "v3_hud_full/m2_collapse_btn.png",
        "hud/quest_collapse_up.png": HUD_V3 / "v3_hud_full/m2_collapse_btn_up.png",
        "hud/prompt_rays.png": HUD_V3 / "v3_hud_full/m3_prompt_rays.png",
        "skins/slot_normal.png": HUD_V3 / "v3_hud_full/m4_slot_normal.png",
        "skins/slot_hover.png": HUD_V3 / "v3_hud_full/m4_slot_hover.png",
        "skins/slot_selected.png": HUD_V3 / "v3_hud_full/m4_slot_selected.png",
    }
    for rel, dst in hud_map.items():
        src = PACK / rel
        if isinstance(dst, list):
            for d in dst:
                cp(src, d)
                copied += 1
        else:
            cp(src, dst)
            copied += 1

    print(f"[OK] Deployed Case 008 (PhotoCraft SKILL v5 Master Kit) -> {copied} assets installed cleanly!")


if __name__ == "__main__":
    main()
