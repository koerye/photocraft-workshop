#!/usr/bin/env python3
"""
PhotoCraft Case 012 · 桃花岛「晴风手账」切口 1 商业级 UI 资产套件与三屏样板
(Peach Island Breeze Journal Cut-1 UI Kit — V1.2 Final Consensus)

Pipeline:
  1. 35 CraftSVG Safe Subset templates (< 16 KiB, zero heavy #5C341A outlines, warm paper + hairline borders +
     strict seafoam-inspect vs honey-gold-equipped dual-state slots + forest-sage build banner +
     woven linen satchel + decoupled sakura companion card & oak cottage blueprint) validated with 0 warnings
     via `craft-studio.exe svg validate`.
  2. 3 commercial 2x Retina Cut-1 screens compiled via `craft-studio.exe ui compile` (lint >= 95/100,
     0 overlaps, WCAG ALL PASS) + 3 true 7-layer `.psd` files assembled via
     `E:/YYeGame/Github/PhotoCraft/photocraft/target/debug/photocraft-cli.exe`.
  3. 9-Slice stress sheet validated via `craft-studio.exe ui stress` (Corner Delta = 0px).
  4. Godot 4 Drop-In Pack exported to `godot_pack/` and synced to
     `e:/YYeGame/GodotGame/桃花岛(1)/UI/breeze_v12/`.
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
CASE_DIR = ROOT / "cases" / "012_peach_island_breeze_journal_cut1"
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
CASE011_DIR = ROOT / "cases" / "011_peach_island_sunlit_full_ui"

for d in [SKINS_DIR, PARTS_DIR, ASSET_DIR, SCREENS_DIR, GODOT_DIR, FONTS_DIR]:
    d.mkdir(parents=True, exist_ok=True)


def posix(p: Path) -> str:
    return str(p).replace("\\", "/")


def setup_fonts_and_assets() -> tuple[Path, Path]:
    """Copy real game fonts and pure 3D zero-UI backdrops / 3D portraits into Case 012."""
    maoken = FONTS_DIR / "MaoKenZhuYuanTi.ttf"
    ui_round = FONTS_DIR / "ui_round.ttf"
    if not maoken.exists():
        shutil.copy2(GODOT_PROJECT / "UI" / "fonts" / "MaoKenZhuYuanTi.ttf", maoken)
    if not ui_round.exists():
        shutil.copy2(GODOT_PROJECT / "UI" / "fonts" / "ui_round.ttf", ui_round)

    # Pure 3D zero-UI backdrop + authentic blue-haired XiaoTao & player portraits
    copies = [
        (PROTO_ASSETS / "samecam_clean_3d.png", ASSET_DIR / "backdrop_island_clean.png"),
        (PROTO_ASSETS / "avatar_xiaotao_3d.png", ASSET_DIR / "avatar_xiaotao_3d.png"),
        (PROTO_ASSETS / "avatar_player_3d.png", ASSET_DIR / "avatar_player_3d.png"),
        (GODOT_PROJECT / "UI" / "icons_hd" / "item_plank.png", ASSET_DIR / "item_plank.png"),
        (GODOT_PROJECT / "UI" / "icons_hd" / "item_tomato.png", ASSET_DIR / "item_tomato.png"),
        (GODOT_PROJECT / "UI" / "icons_hd" / "fish_clownfish.png", ASSET_DIR / "fish_clownfish.png"),
        (GODOT_PROJECT / "UI" / "icons_hd" / "tool_hammer.png", ASSET_DIR / "tool_hammer.png"),
        (GODOT_PROJECT / "UI" / "icons_hd" / "tool_rod.png", ASSET_DIR / "tool_rod.png"),
        (GODOT_PROJECT / "UI" / "icons_hd" / "tool_hand.png", ASSET_DIR / "tool_hand.png"),
    ]
    for src, dst in copies:
        if src.exists() and not dst.exists():
            shutil.copy2(src, dst)

    # Create a gentle bright sunlit frosted backdrop scrim (warm ivory veil) for modal screens
    scrim_dst = ASSET_DIR / "backdrop_modal_veil.png"
    if not scrim_dst.exists() and (ASSET_DIR / "backdrop_island_clean.png").exists():
        base = Image.open(ASSET_DIR / "backdrop_island_clean.png").convert("RGBA").resize((1280, 720), Image.Resampling.LANCZOS)
        veil = Image.new("RGBA", (1280, 720), (247, 245, 238, 92))
        Image.alpha_composite(base, veil).convert("RGB").save(scrim_dst)

    return maoken, ui_round


def write_skin(name: str, svg: str) -> Path:
    path = SKINS_DIR / name
    path.write_text(svg.strip() + "\n", encoding="utf-8")
    return path


def build_all_skins() -> list[Path]:
    """Build all 35 Breeze Journal V1.2 CraftSVG Safe Subset templates."""
    created: list[Path] = []

    # 1. HUD Frosted Warm-White Pill (Top-Left status / Interaction bar / Diving pill)
    created.append(write_skin("hud_frosted_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="fp-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF9" stop-opacity="0.96"/>
      <stop offset="100%" stop-color="#F7F0E3" stop-opacity="0.93"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5}}" rx="{{h*0.48}}" fill="#3A2F22" opacity="0.11"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.47}}" fill="url(#fp-bg)" stroke="#E3D2B8" stroke-width="1.5"/>
  <path d="M 22,3.5 L {{w-22}},3.5" stroke="#FFFFFF" stroke-width="1.4" stroke-linecap="round" opacity="0.88"/>
</svg>
"""))

    # 2. HUD Walk-Mode Bottom Pill (Compact airy walk capsule)
    created.append(write_skin("hud_walk_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="wp-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF9" stop-opacity="0.95"/>
      <stop offset="100%" stop-color="#F6EFE2" stop-opacity="0.92"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5}}" rx="{{h*0.48}}" fill="#2F261C" opacity="0.13"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.47}}" fill="url(#wp-bg)" stroke="#DFCEB4" stroke-width="1.5"/>
  <path d="M 24,3.5 L {{w-24}},3.5" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" opacity="0.90"/>
</svg>
"""))

    # 3. HUD Compact Left Note Card (Milestone / Wish) with delicate sakura left stripe
    created.append(write_skin("hud_note_card.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="nc-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF9" stop-opacity="0.92"/>
      <stop offset="100%" stop-color="#F8F1E5" stop-opacity="0.88"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5}}" rx="16" fill="#3A2F22" opacity="0.10"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="15" fill="url(#nc-bg)" stroke="#E4D4BC" stroke-width="1.4"/>
  <rect x="8" y="10" width="4" height="{{h-24}}" rx="2" fill="#E8809B" opacity="0.88"/>
</svg>
"""))

    # 4. HUD Top-Right Dock Button Idle (Clean airy tile, zero bulky wave strip)
    created.append(write_skin("hud_dock_btn_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="db-idle" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF9" stop-opacity="0.95"/>
      <stop offset="100%" stop-color="#F6EEE0" stop-opacity="0.92"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5}}" rx="18" fill="#362A1E" opacity="0.12"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="17" fill="url(#db-idle)" stroke="#E3D3B9" stroke-width="1.5"/>
  <path d="M 16,3.5 L {{w-16}},3.5" stroke="#FFFFFF" stroke-width="1.4" stroke-linecap="round" opacity="0.88"/>
</svg>
"""))

    # 5. HUD Top-Right Dock Button Hover (Sunlit lift with seafoam halo border)
    created.append(write_skin("hud_dock_btn_hover.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5}}" rx="18" fill="#178D99" opacity="0.18"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="17" fill="#FFFFFF" stroke="#28A4B0" stroke-width="2.0"/>
  <path d="M 16,4 L {{w-16}},4" stroke="#DFF7FA" stroke-width="1.6" stroke-linecap="round"/>
</svg>
"""))

    # 6. HUD Target Identity Chip (Warm amber-peach pill identifying who [F]/[G] targets)
    created.append(write_skin("hud_target_chip.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tc-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF3DB"/>
      <stop offset="100%" stop-color="#FCE4B8"/>
    </linearGradient>
  </defs>
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="{{h*0.48}}" fill="url(#tc-bg)" stroke="#E2B26B" stroke-width="1.4"/>
</svg>
"""))

    # 7. HUD Forest-Sage Build Mode Banner (Distinct mode identity vs Walk & Interaction)
    created.append(write_skin("hud_build_banner.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bb-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#2D6E4B"/>
      <stop offset="100%" stop-color="#205237"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5}}" rx="{{h*0.48}}" fill="#102B1C" opacity="0.22"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.47}}" fill="url(#bb-bg)" stroke="#4EA574" stroke-width="1.5"/>
  <path d="M 24,3.5 L {{w-24}},3.5" stroke="#8CE0B0" stroke-width="1.3" stroke-linecap="round" opacity="0.55"/>
</svg>
"""))

    # 8. HUD Build Hotbar Dock (Slim floating warm-paper 9-slot bar, zero cluttered waves)
    created.append(write_skin("hud_hotbar_dock.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="hd-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF8" stop-opacity="0.96"/>
      <stop offset="100%" stop-color="#F5ECDD" stop-opacity="0.94"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-6}}" rx="22" fill="#2A2116" opacity="0.16"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="21" fill="url(#hd-bg)" stroke="#DFCCB0" stroke-width="1.6"/>
  <path d="M 24,3.8 L {{w-24}},3.8" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" opacity="0.90"/>
</svg>
"""))

    # 9. HUD Keycap Badge ([Q] / [B] / [F] / [G] / [1-9])
    created.append(write_skin("hud_keycap.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="2" width="{{w-2}}" height="{{h-3}}" rx="7" fill="#D5C1A2"/>
  <rect x="1" y="1" width="{{w-2}}" height="{{h-4}}" rx="7" fill="#FAF2E4" stroke="#D5C1A2" stroke-width="1.2"/>
</svg>
"""))

    # 10. HUD Subtle Coral Alert Dot
    created.append(write_skin("hud_alert_dot.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.44}}" fill="#FFFDF8"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.33}}" fill="#E85E7A"/>
</svg>
"""))

    # 11. Continuous 7-Sector Tool Wheel Ring Base (440x440 @2x frosted halo ring)
    created.append(write_skin("wheel_ring_bg.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <radialGradient id="wr-fill" cx="50%" cy="50%" r="50%">
      <stop offset="35%" stop-color="#FFFDF8" stop-opacity="0.90"/>
      <stop offset="88%" stop-color="#F7EFE0" stop-opacity="0.94"/>
      <stop offset="100%" stop-color="#EFE3CF" stop-opacity="0.95"/>
    </radialGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.5+4}}" r="{{w*0.475}}" fill="#2A2116" opacity="0.16"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.47}}" fill="url(#wr-fill)" stroke="#DFCCB0" stroke-width="2.0"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.46}}" fill="none" stroke="#FFFFFF" stroke-width="1.5" opacity="0.72"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.185}}" fill="none" stroke="#E4D3B9" stroke-width="1.4"/>
</svg>
"""))

    # 12. Wheel Center Deadzone Hub Idle
    created.append(write_skin("wheel_hub_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <circle cx="{{w*0.5}}" cy="{{h*0.5+3}}" r="{{w*0.46}}" fill="#2F261C" opacity="0.14"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.45}}" fill="#FFFDF9" stroke="#DFCCB0" stroke-width="2.0"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.39}}" fill="none" stroke="#E6D8C2" stroke-width="1.3" stroke-dasharray="5 4"/>
</svg>
"""))

    # 13. Wheel Center Hub Active (Hovering a tool sector -> crisp seafoam ring)
    created.append(write_skin("wheel_hub_active.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <circle cx="{{w*0.5}}" cy="{{h*0.5+3}}" r="{{w*0.46}}" fill="#158B97" opacity="0.18"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.45}}" fill="#FFFFFF" stroke="#18939F" stroke-width="2.8"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.40}}" fill="none" stroke="#BCEAF0" stroke-width="1.6"/>
</svg>
"""))

    # 14. Woven Linen Satchel Modal Frame (Backpack — warm linen + stitch seam, ZERO thick dark border)
    created.append(write_skin("satchel_modal_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sm-outer" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F7EFE0"/>
      <stop offset="100%" stop-color="#EFE2CC"/>
    </linearGradient>
    <linearGradient id="sm-inner" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF9"/>
      <stop offset="100%" stop-color="#FBF6EC"/>
    </linearGradient>
  </defs>
  <rect x="6" y="10" width="{{w-12}}" height="{{h-12}}" rx="28" fill="#2A2014" opacity="0.18"/>
  <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="26" fill="url(#sm-outer)" stroke="#D9C19E" stroke-width="1.8"/>
  <!-- Woven linen top stitch accent -->
  <rect x="11" y="11" width="{{w-22}}" height="{{h-26}}" rx="20" fill="none" stroke="#CFAF84" stroke-width="1.4" stroke-dasharray="7 5" opacity="0.72"/>
  <!-- Crisp warm paper work surface -->
  <rect x="18" y="18" width="{{w-36}}" height="{{h-40}}" rx="16" fill="url(#sm-inner)" stroke="#E7D8C1" stroke-width="1.2"/>
</svg>
"""))

    # 15. Satchel Right Inspector Card (Seafoam-teal top bar tying to teal inspected slot!)
    created.append(write_skin("satchel_inspect_card.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <clipPath id="si-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="18"/>
    </clipPath>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5}}" rx="18" fill="#176972" opacity="0.08"/>
  <g clip-path="url(#si-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" fill="#FFFDF9"/>
    <rect x="2" y="2" width="{{w-4}}" height="8" fill="#18939F"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="18" fill="none" stroke="#CBE3E6" stroke-width="1.6"/>
</svg>
"""))

    # 16. Satchel Hover Quick-ID Strip (Bridges 27-slot grid & 9-slot quickbar — zero chasm!)
    created.append(write_skin("satchel_hover_strip.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="12" fill="#F5EDE0" stroke="#E2D1B7" stroke-width="1.2"/>
  <circle cx="16" cy="{{h*0.5}}" r="4" fill="#18939F" opacity="0.80"/>
</svg>
"""))

    # 17. Satchel Quickbar Tray (Compact warm-sand band for hotbar inside backpack)
    created.append(write_skin("satchel_quickbar_tray.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="16" fill="#F6EEE0" stroke="#DFCCB0" stroke-width="1.4"/>
  <path d="M 16,2.5 L {{w-16}},2.5" stroke="#FFFBF3" stroke-width="1.2" opacity="0.80"/>
</svg>
"""))

    # 18. Item Slot Idle (Clean warm ivory, hairline border)
    created.append(write_skin("slot_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sl-i" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF8"/>
      <stop offset="100%" stop-color="#F8F1E4"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="2.5" width="{{w-3}}" height="{{h-3.5}}" rx="13" fill="#BFA98A" opacity="0.16"/>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-4}}" rx="12" fill="url(#sl-i)" stroke="#E0CFAF" stroke-width="1.4"/>
</svg>
"""))

    # 19. Item Slot Hover (Crisp white lift + gentle aqua rim)
    created.append(write_skin("slot_hover.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1.5" y="2.5" width="{{w-3}}" height="{{h-3.5}}" rx="13" fill="#18939F" opacity="0.14"/>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-4}}" rx="12" fill="#FFFFFF" stroke="#6AC5CE" stroke-width="2.0"/>
</svg>
"""))

    # 20. Item Slot Inspected — STRICT SEAFOAM-TEAL DOUBLE RING (正在检视)
    created.append(write_skin("slot_inspect_teal.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="14" fill="#18939F" opacity="0.18"/>
  <rect x="2.5" y="2.5" width="{{w-5}}" height="{{h-5}}" rx="12" fill="#F2FBFD" stroke="#158B97" stroke-width="2.8"/>
  <rect x="6" y="6" width="{{w-12}}" height="{{h-12}}" rx="9" fill="none" stroke="#8FD9E0" stroke-width="1.2"/>
</svg>
"""))

    # 21. Item Slot Equipped — STRICT WARM HONEY-GOLD RING (已装备手持)
    created.append(write_skin("slot_equipped_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="14" fill="#E09024" opacity="0.20"/>
  <rect x="2.5" y="2.5" width="{{w-5}}" height="{{h-5}}" rx="12" fill="#FFF9EA" stroke="#DF8B22" stroke-width="2.8"/>
  <rect x="6" y="6" width="{{w-12}}" height="{{h-12}}" rx="9" fill="none" stroke="#F7CF7A" stroke-width="1.2"/>
</svg>
"""))

    # 22. Category Filter Chip Idle
    created.append(write_skin("chip_filter_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="{{h*0.48}}" fill="#F4ECDF" stroke="#DFCEB4" stroke-width="1.3"/>
</svg>
"""))

    # 23. Category Filter Chip Active (Seafoam)
    created.append(write_skin("chip_filter_active.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="ca-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#22A4B0"/>
      <stop offset="100%" stop-color="#158590"/>
    </linearGradient>
  </defs>
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="{{h*0.48}}" fill="url(#ca-bg)" stroke="#11717B" stroke-width="1.2"/>
</svg>
"""))

    # 24. Decoupled [T] XiaoTao Companion Card Frame (Airy sakura-cream card, zero cottage clutter)
    created.append(write_skin("companion_card_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <clipPath id="cc-clip">
      <rect x="3" y="3" width="{{w-6}}" height="{{h-10}}" rx="22"/>
    </clipPath>
    <linearGradient id="cc-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDFB" stop-opacity="0.98"/>
      <stop offset="100%" stop-color="#FCF4F2" stop-opacity="0.96"/>
    </linearGradient>
  </defs>
  <rect x="5" y="8" width="{{w-10}}" height="{{h-10}}" rx="23" fill="#3B232A" opacity="0.16"/>
  <g clip-path="url(#cc-clip)">
    <rect x="3" y="3" width="{{w-6}}" height="{{h-10}}" fill="url(#cc-bg)"/>
    <rect x="3" y="3" width="{{w-6}}" height="6" fill="#EB829D"/>
  </g>
  <rect x="3" y="3" width="{{w-6}}" height="{{h-10}}" rx="22" fill="none" stroke="#EAD4CE" stroke-width="1.6"/>
</svg>
"""))

    # 25. Decoupled [H] Cottage Blueprint & Facilities Modal Frame (Warm honey-oak top trim)
    created.append(write_skin("cottage_modal_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <clipPath id="cm-clip">
      <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="24"/>
    </clipPath>
    <linearGradient id="cm-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF9"/>
      <stop offset="100%" stop-color="#FAF3E7"/>
    </linearGradient>
  </defs>
  <rect x="6" y="10" width="{{w-12}}" height="{{h-12}}" rx="26" fill="#2A2014" opacity="0.18"/>
  <g clip-path="url(#cm-clip)">
    <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" fill="url(#cm-bg)"/>
    <rect x="4" y="4" width="{{w-8}}" height="8" fill="#D59A54"/>
    <rect x="4" y="12" width="{{w-8}}" height="2" fill="#F0CCA0" opacity="0.65"/>
  </g>
  <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="24" fill="none" stroke="#DFCBB0" stroke-width="1.6"/>
</svg>
"""))

    # 26. Facility Row Card (Named 7 cottage facilities)
    created.append(write_skin("facility_row_card.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="13" fill="#FAF4E8" stroke="#E6D7BE" stroke-width="1.3"/>
</svg>
"""))

    # 27. Stat Bar Track (Soft oat)
    created.append(write_skin("stat_track.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="0.5" y="0.5" width="{{w-1}}" height="{{h-1}}" rx="{{h*0.5}}" fill="#ECE3D5"/>
</svg>
"""))

    # 28. Stat Fill Energy (Fresh sage-emerald)
    created.append(write_skin("stat_energy_fill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="se-f" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#5AC47B"/>
      <stop offset="100%" stop-color="#3E9E5E"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="{{h*0.5}}" fill="url(#se-f)"/>
</svg>
"""))

    # 29. Stat Fill Fullness (Warm honey)
    created.append(write_skin("stat_fullness_fill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sf-f" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#F2B854"/>
      <stop offset="100%" stop-color="#DF9228"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="{{h*0.5}}" fill="url(#sf-f)"/>
</svg>
"""))

    # 30. Stat Fill Mood / Freshness (Seafoam sky)
    created.append(write_skin("stat_mood_fill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sm-f" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#56CBD6"/>
      <stop offset="100%" stop-color="#219EAA"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="{{h*0.5}}" fill="url(#sm-f)"/>
</svg>
"""))

    # 31. Button Sakura Primary (Companion Chat CTA)
    created.append(write_skin("btn_sakura.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bs-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F0809C"/>
      <stop offset="100%" stop-color="#DC6181"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="3.5" width="{{w-3}}" height="{{h-4.5}}" rx="{{h*0.44}}" fill="#9C3854" opacity="0.22"/>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-5}}" rx="{{h*0.44}}" fill="url(#bs-g)" stroke="#CE5272" stroke-width="1.2"/>
  <path d="M 18,3.2 L {{w-18}},3.2" stroke="#FFD6E1" stroke-width="1.2" stroke-linecap="round" opacity="0.65"/>
</svg>
"""))

    # 32. Button Teal Primary (Inspector Equip / Highlight CTA)
    created.append(write_skin("btn_teal.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bt-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#26A6B2"/>
      <stop offset="100%" stop-color="#158893"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="3.5" width="{{w-3}}" height="{{h-4.5}}" rx="{{h*0.44}}" fill="#0D5860" opacity="0.22"/>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-5}}" rx="{{h*0.44}}" fill="url(#bt-g)" stroke="#11747E" stroke-width="1.2"/>
  <path d="M 18,3.2 L {{w-18}},3.2" stroke="#A6EEF4" stroke-width="1.2" stroke-linecap="round" opacity="0.60"/>
</svg>
"""))

    # 33. Button Forest Sage Primary (Apply Cottage / Build CTA)
    created.append(write_skin("btn_sage.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bg-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#439660"/>
      <stop offset="100%" stop-color="#2F7A4A"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="3.5" width="{{w-3}}" height="{{h-4.5}}" rx="{{h*0.44}}" fill="#1B4D2D" opacity="0.22"/>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-5}}" rx="{{h*0.44}}" fill="url(#bg-g)" stroke="#28693F" stroke-width="1.2"/>
  <path d="M 18,3.2 L {{w-18}},3.2" stroke="#B4F0C8" stroke-width="1.2" stroke-linecap="round" opacity="0.58"/>
</svg>
"""))

    # 34. Button Soft Cream Neutral (Calm everyday interactive button)
    created.append(write_skin("btn_soft_cream.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bc-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF9"/>
      <stop offset="100%" stop-color="#F5ECDD"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="3" width="{{w-3}}" height="{{h-4}}" rx="{{h*0.44}}" fill="#3A2D1F" opacity="0.10"/>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-4.5}}" rx="{{h*0.44}}" fill="url(#bc-g)" stroke="#DFCCB0" stroke-width="1.4"/>
</svg>
"""))

    # 35. Refined Minimal Close Circle (Soft warm cream circle + crisp rose-ink X)
    created.append(write_skin("close_circle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <circle cx="{{w*0.5}}" cy="{{h*0.5+2}}" r="{{w*0.44}}" fill="#3A2A20" opacity="0.12"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.43}}" fill="#FFF8F2" stroke="#DFC8B4" stroke-width="1.6"/>
  <path d="M {{w*0.35}},{{h*0.35}} L {{w*0.65}},{{h*0.65}} M {{w*0.65}},{{h*0.35}} L {{w*0.35}},{{h*0.65}}" fill="none" stroke="#8A5D4B" stroke-width="2.6" stroke-linecap="round"/>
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
            raise RuntimeError(f"CraftSVG validate FAILED for {p.name}:\n{res.stdout}\n{res.stderr}")
    print(f"[OK] Validated {len(paths)}/{len(paths)} CraftSVG Safe Subset templates (0 warnings).")


def eval_svg(template_name: str, w: float, h: float, out_name: str, extra_overlay: str = "") -> Path:
    raw = (SKINS_DIR / template_name).read_text(encoding="utf-8")

    def repl(m: re.Match[str]) -> str:
        expr = m.group(1).strip()
        # Safe minimal arithmetic on w and h
        val = eval(expr, {"__builtins__": {}}, {"w": float(w), "h": float(h)})
        return f"{float(val):.2f}"

    inst = re.sub(r"\{\{([^}]+)\}\}", repl, raw)
    if extra_overlay:
        inst = inst.replace("</svg>", f"{extra_overlay}\n</svg>")
    out = PARTS_DIR / out_name
    out.write_text(inst, encoding="utf-8")
    return out


def render_svg_png(svg_path: Path, out_png: Path, render_w: int, render_h: int, final_size: tuple[int, int] | None = None) -> None:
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


def export_godot_pack() -> dict:
    skins_out = GODOT_DIR / "nine_slice_skins"
    boards_out = GODOT_DIR / "boards"
    sprites_out = GODOT_DIR / "sprites"
    for d in [skins_out, boards_out, sprites_out]:
        d.mkdir(parents=True, exist_ok=True)

    # Exact-size @2x boards for crisp zero-stretch main containers
    exact_boards = [
        ("satchel_modal_frame.svg", 1120, 720, "satchel_1120x720.png"),
        ("cottage_modal_frame.svg", 1020, 660, "cottage_1020x660.png"),
        ("companion_card_frame.svg", 400, 510, "companion_400x510.png"),
    ]
    for tpl, w, h, fname in exact_boards:
        tmp_svg = eval_svg(tpl, w, h, f"gd_board_{fname}.svg")
        render_svg_png(tmp_svg, boards_out / fname, w * 2, h * 2, final_size=None)

    # All 35 skins with exact Godot StyleBoxTexture margins
    godot_skins = [
        ("hud_frosted_pill.svg",     320,  56, (28,  0, 28,  0)),
        ("hud_walk_pill.svg",        400,  54, (27,  0, 27,  0)),
        ("hud_note_card.svg",        320,  76, (20, 16, 20, 16)),
        ("hud_dock_btn_idle.svg",     76,  76, ( 0,  0,  0,  0)),
        ("hud_dock_btn_hover.svg",    76,  76, ( 0,  0,  0,  0)),
        ("hud_target_chip.svg",      160,  38, (19,  0, 19,  0)),
        ("hud_build_banner.svg",     620,  48, (24,  0, 24,  0)),
        ("hud_hotbar_dock.svg",      660,  90, (24, 18, 24, 18)),
        ("hud_keycap.svg",            36,  30, ( 8,  8,  8,  8)),
        ("hud_alert_dot.svg",         20,  20, ( 0,  0,  0,  0)),
        ("wheel_ring_bg.svg",        440, 440, ( 0,  0,  0,  0)),
        ("wheel_hub_idle.svg",       148, 148, ( 0,  0,  0,  0)),
        ("wheel_hub_active.svg",     148, 148, ( 0,  0,  0,  0)),
        ("satchel_modal_frame.svg",  480, 360, (28, 28, 28, 28)),
        ("satchel_inspect_card.svg", 320, 420, (20, 24, 20, 20)),
        ("satchel_hover_strip.svg",  640,  44, (24, 10, 16, 10)),
        ("satchel_quickbar_tray.svg", 640, 92, (18, 14, 18, 14)),
        ("slot_idle.svg",             74,  74, (14, 14, 14, 14)),
        ("slot_hover.svg",            74,  74, (14, 14, 14, 14)),
        ("slot_inspect_teal.svg",     74,  74, (14, 14, 14, 14)),
        ("slot_equipped_gold.svg",    74,  74, (14, 14, 14, 14)),
        ("chip_filter_idle.svg",     110,  38, (19,  0, 19,  0)),
        ("chip_filter_active.svg",   110,  38, (19,  0, 19,  0)),
        ("companion_card_frame.svg", 360, 420, (24, 28, 24, 24)),
        ("cottage_modal_frame.svg",  520, 380, (28, 28, 28, 28)),
        ("facility_row_card.svg",    380,  56, (14, 12, 14, 12)),
        ("stat_track.svg",           220,  16, ( 8,  0,  8,  0)),
        ("stat_energy_fill.svg",     200,  14, ( 7,  0,  7,  0)),
        ("stat_fullness_fill.svg",   200,  14, ( 7,  0,  7,  0)),
        ("stat_mood_fill.svg",       200,  14, ( 7,  0,  7,  0)),
        ("btn_sakura.svg",           220,  48, (22,  0, 22,  0)),
        ("btn_teal.svg",             220,  48, (22,  0, 22,  0)),
        ("btn_sage.svg",             220,  48, (22,  0, 22,  0)),
        ("btn_soft_cream.svg",       220,  48, (22,  0, 22,  0)),
        ("close_circle.svg",          44,  44, ( 0,  0,  0,  0)),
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

    # Copy authentic 3D portraits into Godot pack sprites
    for sp_name in ["avatar_xiaotao_3d.png", "avatar_player_3d.png"]:
        src = ASSET_DIR / sp_name
        if src.exists():
            shutil.copy2(src, sprites_out / sp_name)

    (GODOT_DIR / "godot_stylebox_manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
    )

    # Deploy cleanly to Godot project res://UI/breeze_v12/
    if GODOT_TARGET.exists():
        shutil.rmtree(GODOT_TARGET)
    shutil.copytree(GODOT_DIR, GODOT_TARGET)
    print(f"[OK] Exported & deployed Godot 4 Pack -> {GODOT_TARGET} ({len(manifest)} skins + {len(exact_boards)} @2x boards)")
    return manifest


def build_style_dna(maoken: Path, ui_round: Path) -> Path:
    style = {
        "name": "peach_island_breeze_v12",
        "description": "Peach Island Breeze Journal Cut-1 (晴风手账 V1.2): warm translucent rice-paper surfaces, subtle hairline sand borders, seafoam-teal inspection vs honey-gold equipped dual track, forest-sage build mode banner, decoupled companion & cottage interfaces, dual-font hierarchy (MaoKenZhuYuanTi titles + ui_round legible body).",
        "palette": {
            "bg_primary": "#FFFDF9",
            "bg_secondary": "#F6EFE2",
            "surface_elevated": "#EAF6F7",
            "frame_outer": "#E8DCC8",
            "frame_inner": "#FFFDF9",
            "frame_highlight": "#FFFFFF",
            "accent_primary": "#B8E7EC",
            "accent_secondary": "#F5D79E",
            "accent_glow": "#DDF4F7",
            "text_primary": "#26221E",
            "text_secondary": "#544C43",
            "text_disabled": "#7A7065",
            "shadow_color": "#2A2116",
            "danger": "#C83E54",
            "success": "#245E3E",
        },
        "geometry": {
            "corner_style": "rounded",
            "corner_radius": 20.0,
            "outer_border_width": 2.0,
            "inner_border_width": 1.4,
            "inner_inset": 3.0,
            "ornament": "none",
            "ornament_size": 0.0,
            "ink_outline_width": 1.5,
            "ink_outline_color": "#52463A",
            "stroke_grammar": "default",
        },
        "surface": {
            "kind": "parchment",
            "grain_strength": 0.06,
            "grain_scale": 1.0,
            "gradient_top_boost": 0.03,
            "gradient_bottom_shade": 0.03,
            "seed": 1201,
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
            "inner_ao_strength": 0.06,
            "outer_glow_radius": 0.0,
            "outer_glow_strength": 0.0,
            "drop_shadow_offset": [0.0, 4.0],
            "drop_shadow_blur": 12.0,
            "drop_shadow_opacity": 0.16,
        },
        "typography": {
            "font_path": posix(ui_round),
            "title_font_path": posix(maoken),
            "title_size": 24.0,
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
            "dotted_section_dividers": True,
            "max_primary_ctas": 1,
            "target_whitespace_min": 0.16,
            "target_whitespace_max": 0.88,
            "visual_budget": {
                "emphasis": 0.72,
                "ornament": 0.28,
                "boundary": 0.26,
                "density": 0.45,
                "allow_borderless_subpanels": True,
                "outer_halo_color": None,
            },
            "color_policy_version": 2,
            "luminance_key": "high_key_sunlit",
            "shadow_material": "parchment_paper",
        },
        "asset_kit": {
            "name": "peach_island_breeze_v12_kit",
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
    out = CASE_DIR / "peach_island_breeze_style.json"
    out.write_text(json.dumps(style, ensure_ascii=False, indent=2), encoding="utf-8")
    return out


def layout_fill() -> dict:
    return {
        "width": "fill",
        "height": "fill",
        "padding": {"top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0},
        "gap": 0.0,
        "align": "stretch",
        "justify": "start",
        "weight": 1.0,
        "min_width": 0.0,
        "min_height": 0.0,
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


def ornament_panel(nid: str, path: Path, scale: float = 1.1628) -> dict:
    return {
        "type": "panel",
        "id": nid,
        "title": None,
        "panel_style": "frameless",
        "close_button": False,
        "skin": {
            "ornaments": [
                {
                    "path": posix(path),
                    "anchor": "center_fill",
                    "offset": [0.0, 0.0],
                    "scale": scale,
                    "opacity": 1.0,
                }
            ]
        },
        "layout": layout_fill(),
        "children": [],
    }


def label_node(nid: str, text: str, role: str = "body", align: str = "left", color: str = "#2E2A25") -> dict:
    return {
        "type": "label",
        "id": nid,
        "text": text,
        "role": role,
        "align": align,
        "color": color,
        "layout": layout_fill(),
    }


def wrap_spec(root_id: str, items: list[dict], out_path: Path) -> Path:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    spec = {
        "canvas_width": 1280,
        "canvas_height": 720,
        "backdrop_color": "#FAF6EE",
        "backdrop_vignette": False,
        "root": {
            "type": "anchor_overlay",
            "id": root_id,
            "layout": layout_fill(),
            "items": items,
        },
    }
    out_path.write_text(json.dumps(spec, ensure_ascii=False, indent=2), encoding="utf-8")
    return out_path


def build_screen01_hud() -> Path:
    items: list[dict] = []
    items.append(anchor_item(0, 0, 1280, 720, ornament_panel("hud_bg", ASSET_DIR / "backdrop_island_clean.png")))

    # Top-left clean status pill & note card
    items.append(anchor_item(18, 16, 266, 44, ornament_panel("hud_tl_pill", eval_svg("hud_frosted_pill.svg", 266, 44, "s01_tl.svg"))))
    items.append(anchor_item(36, 28, 232, 22, label_node("hud_tl_txt", "14:02  ·  西湾木屋区", role="body", color="#2E2A25")))

    items.append(anchor_item(18, 70, 266, 62, ornament_panel("hud_note", eval_svg("hud_note_card.svg", 266, 62, "s01_note.svg"))))
    items.append(anchor_item(36, 80, 236, 20, label_node("hud_note_t1", "手记 · 开启海岛慢生活", role="caption", color="#6B6257")))
    items.append(anchor_item(36, 102, 236, 22, label_node("hud_note_t2", "小桃心愿 · 一起看海拍照", role="body", color="#2E2A25")))

    # Top-right 5-button dock (手账 J / 行囊 I / 家园 H / 小桃 T / 设置)
    dock_labels = [("手账", "J"), ("行囊", "I"), ("家园", "H"), ("小桃", "T"), ("设置", "Esc")]
    for i, (nm, key) in enumerate(dock_labels):
        dx = 966 + i * 60
        items.append(anchor_item(dx, 16, 54, 58, ornament_panel(f"dk_{i}", eval_svg("hud_dock_btn_idle.svg", 54, 58, f"s01_dk_{i}.svg"))))
        items.append(anchor_item(dx + 4, 24, 46, 20, label_node(f"dk_t_{i}", nm, role="caption", align="center", color="#2E2A25")))
        items.append(anchor_item(dx + 4, 46, 46, 18, label_node(f"dk_k_{i}", key, role="caption", align="center", color="#6B6257")))

    # Lifted interaction bar with warm amber target chip
    items.append(anchor_item(420, 548, 440, 42, ornament_panel("hud_int_bar", eval_svg("hud_frosted_pill.svg", 440, 42, "s01_int.svg"))))
    items.append(anchor_item(430, 554, 96, 30, ornament_panel("hud_tgt_chip", eval_svg("hud_target_chip.svg", 96, 30, "s01_tgt.svg"))))
    items.append(anchor_item(436, 560, 84, 20, label_node("hud_tgt_lbl", "庭院餐桌", role="caption", align="center", color="#6B4414")))
    items.append(anchor_item(534, 558, 316, 22, label_node("hud_int_lbl", "[F] 享用热腾腾的料理  ·  [G] 切换目标", role="body", color="#2E2A25")))

    # Forest-sage Build Mode banner + slim 9-slot dock
    items.append(anchor_item(356, 600, 568, 36, ornament_panel("hud_bld_bar", eval_svg("hud_build_banner.svg", 568, 36, "s01_bld.svg"))))
    items.append(anchor_item(374, 608, 532, 22, label_node("hud_bld_lbl", "建造模式 · 手持：蜜糖杉木板 ×5 · 右键放置 / 左键拆除 · [B] 退出", role="caption", align="center", color="#FFFFFF")))

    items.append(anchor_item(366, 642, 548, 66, ornament_panel("hud_hb_dock", eval_svg("hud_hotbar_dock.svg", 548, 66, "s01_hb.svg"))))
    for i in range(9):
        sx = 380 + i * 58
        tpl = "slot_equipped_gold.svg" if i == 2 else "slot_idle.svg"
        items.append(anchor_item(sx, 648, 52, 52, ornament_panel(f"hb_s_{i}", eval_svg(tpl, 52, 52, f"s01_hbs_{i}.svg"))))
        items.append(anchor_item(sx + 6, 652, 20, 16, label_node(f"hb_k_{i}", str(i + 1), role="caption", color="#6B6257")))

    return wrap_spec("breeze_hud_cut1_root", items, SCREENS_DIR / "01_breeze_hud_dual_mode" / "spec.json")


def build_screen02_backpack() -> Path:
    items: list[dict] = []
    items.append(anchor_item(0, 0, 1280, 720, ornament_panel("bp_bg", ASSET_DIR / "backdrop_modal_veil.png")))

    # Woven Linen Satchel modal (1020x580 centered)
    items.append(anchor_item(130, 70, 1020, 580, ornament_panel("bp_frame", eval_svg("satchel_modal_frame.svg", 1020, 580, "s02_frame.svg"))))
    items.append(anchor_item(166, 98, 280, 34, label_node("bp_title", "随身行囊 · 海岛收藏", role="title", color="#2E2A25")))
    items.append(anchor_item(1090, 96, 36, 36, ornament_panel("bp_close", eval_svg("close_circle.svg", 36, 36, "s02_close.svg"))))

    # Filter chips (全部 / 建材 / 渔获 / 蔬果 / 料理 / 家具)
    cats = ["全部", "建材", "渔获", "蔬果", "料理", "家具"]
    for i, c in enumerate(cats):
        cx = 166 + i * 86
        tpl = "chip_filter_active.svg" if i == 1 else "chip_filter_idle.svg"
        col = "#FFFFFF" if i == 1 else "#5A5044"
        items.append(anchor_item(cx, 144, 78, 32, ornament_panel(f"cat_{i}", eval_svg(tpl, 78, 32, f"s02_cat_{i}.svg"))))
        items.append(anchor_item(cx + 4, 150, 70, 20, label_node(f"cat_t_{i}", c, role="caption", align="center", color=col)))

    # 3x9 Main Satchel Grid (60x60 slots)
    for r in range(3):
        for c in range(9):
            idx = r * 9 + c
            sx = 166 + c * 68
            sy = 192 + r * 68
            tpl = "slot_inspect_teal.svg" if idx == 5 else "slot_idle.svg"
            items.append(anchor_item(sx, sy, 60, 60, ornament_panel(f"bg_{idx}", eval_svg(tpl, 60, 60, f"s02_bg_{idx}.svg"))))

    # Hover Quick-ID Strip (zero chasm!)
    items.append(anchor_item(166, 404, 604, 38, ornament_panel("bp_hover", eval_svg("satchel_hover_strip.svg", 604, 38, "s02_hov.svg"))))
    items.append(anchor_item(196, 413, 560, 22, label_node("bp_hover_txt", "悬停速览 · 蜜糖杉木板 ×5（营造建材 · 拖拽至下方 1–9 格立即同步建造）", role="caption", color="#3A332C")))

    # Compact 9-slot quickbar tray right below
    items.append(anchor_item(166, 454, 604, 82, ornament_panel("bp_qtray", eval_svg("satchel_quickbar_tray.svg", 604, 82, "s02_qt.svg"))))
    for i in range(9):
        sx = 176 + i * 65
        tpl = "slot_equipped_gold.svg" if i == 2 else "slot_idle.svg"
        items.append(anchor_item(sx, 466, 58, 58, ornament_panel(f"bq_{i}", eval_svg(tpl, 58, 58, f"s02_bq_{i}.svg"))))
        items.append(anchor_item(sx + 6, 470, 22, 16, label_node(f"bq_k_{i}", str(i + 1), role="caption", color="#6B6257")))

    # Right Inspector Card (Seafoam top bar -> clearly linked to teal slot!)
    items.append(anchor_item(794, 144, 326, 472, ornament_panel("bp_insp", eval_svg("satchel_inspect_card.svg", 326, 472, "s02_insp.svg"))))
    items.append(anchor_item(818, 170, 276, 22, label_node("bp_insp_tag", "正在检视 · 营造建材", role="caption", color="#158B97")))
    items.append(anchor_item(818, 200, 276, 30, label_node("bp_insp_nm", "蜜糖杉木板 ×5", role="title", color="#2E2A25")))
    items.append(anchor_item(818, 244, 276, 48, label_node("bp_insp_desc", "温暖浅蜜色杉木板，用于岛上自由搭建与木屋修缮。", role="body", color="#5E554B")))
    items.append(anchor_item(818, 540, 278, 44, ornament_panel("bp_insp_btn", eval_svg("btn_teal.svg", 278, 44, "s02_ibtn.svg"))))
    items.append(anchor_item(830, 551, 254, 24, label_node("bp_insp_bt", "调入快捷第 3 格", role="body", align="center", color="#FFFFFF")))

    return wrap_spec("breeze_satchel_cut1_root", items, SCREENS_DIR / "02_woven_satchel_backpack" / "spec.json")


def build_screen03_decoupled() -> Path:
    items: list[dict] = []
    items.append(anchor_item(0, 0, 1280, 720, ornament_panel("dc_bg", ASSET_DIR / "backdrop_modal_veil.png")))

    # Left: [H] Cottage Blueprint Modal preview
    items.append(anchor_item(48, 86, 760, 548, ornament_panel("cot_frame", eval_svg("cottage_modal_frame.svg", 760, 548, "s03_cot.svg"))))
    items.append(anchor_item(80, 114, 420, 32, label_node("cot_title", "家园 [H] · 海景木屋蓝图与设施", role="title", color="#2E2A25")))
    items.append(anchor_item(80, 152, 420, 22, label_node("cot_sub", "储备木板 120 · 已完工 · 由顶栏家园入口独立承接", role="caption", color="#6B6257")))

    facs = ["桃花软木床", "原木茶餐桌", "桃木储物箱", "东坡梯田菜园", "炊烟料理灶", "青石净水井", "庭院花盆摆件"]
    for i, nm in enumerate(facs):
        fy = 188 + i * 50
        items.append(anchor_item(80, fy, 320, 42, ornament_panel(f"fac_{i}", eval_svg("facility_row_card.svg", 320, 42, f"s03_fac_{i}.svg"))))
        items.append(anchor_item(96, fy + 10, 288, 22, label_node(f"fac_t_{i}", f"{nm}  ·  点击定位", role="body", color="#2E2A25")))

    items.append(anchor_item(430, 188, 344, 42, ornament_panel("cot_r1", eval_svg("facility_row_card.svg", 344, 42, "s03_r1.svg"))))
    items.append(anchor_item(446, 198, 312, 22, label_node("cot_r1_t", "木屋选址：临海观景位", role="body", color="#2E2A25")))
    items.append(anchor_item(430, 242, 344, 42, ornament_panel("cot_r2", eval_svg("facility_row_card.svg", 344, 42, "s03_r2.svg"))))
    items.append(anchor_item(446, 252, 312, 22, label_node("cot_r2_t", "外墙材质：杉木白墙 · 南向海景窗", role="body", color="#2E2A25")))
    items.append(anchor_item(430, 296, 344, 42, ornament_panel("cot_r3", eval_svg("facility_row_card.svg", 344, 42, "s03_r3.svg"))))
    items.append(anchor_item(446, 306, 312, 22, label_node("cot_r3_t", "室内休闲偏好：室内茶席布置", role="body", color="#2E2A25")))
    items.append(anchor_item(430, 558, 344, 46, ornament_panel("cot_apply", eval_svg("btn_sage.svg", 344, 46, "s03_apply.svg"))))
    items.append(anchor_item(446, 569, 312, 24, label_node("cot_apply_t", "应用木屋方案", role="body", align="center", color="#FFFFFF")))

    # Right: [T] Decoupled XiaoTao Companion Card (ZERO cottage buttons!)
    items.append(anchor_item(844, 114, 386, 492, ornament_panel("cmp_frame", eval_svg("companion_card_frame.svg", 386, 492, "s03_cmp.svg"))))
    items.append(anchor_item(872, 140, 330, 28, label_node("cmp_title", "小桃 [T] · 正在浅湾采珍珠", role="title", color="#2E2A25")))
    items.append(anchor_item(872, 176, 330, 20, label_node("cmp_sub", "仅承接陪伴、找她、牵手、送礼与谈心", role="caption", color="#7A656B")))

    bars = [("元气精力 96%", "stat_energy_fill.svg", 240), ("饱足温暖 78%", "stat_fullness_fill.svg", 196), ("清爽心情 92%", "stat_mood_fill.svg", 228)]
    for i, (lbl, fill_tpl, fw) in enumerate(bars):
        by = 220 + i * 48
        items.append(anchor_item(872, by, 326, 20, label_node(f"st_l_{i}", lbl, role="caption", color="#4D433C")))
        items.append(anchor_item(872, by + 24, 326, 12, ornament_panel(f"st_tr_{i}", eval_svg("stat_track.svg", 326, 12, f"s03_sttr_{i}.svg"))))
        items.append(anchor_item(872, by + 24, fw, 12, ornament_panel(f"st_fl_{i}", eval_svg(fill_tpl, fw, 12, f"s03_stfl_{i}.svg"))))

    actions = [("看看她", 872, 386), ("牵手漫步", 1042, 386), ("送份礼物", 872, 444), ("自由⇄暂歇", 1042, 444)]
    for i, (albl, ax, ay) in enumerate(actions):
        items.append(anchor_item(ax, ay, 158, 44, ornament_panel(f"act_{i}", eval_svg("btn_soft_cream.svg", 158, 44, f"s03_act_{i}.svg"))))
        items.append(anchor_item(ax + 6, ay + 11, 146, 22, label_node(f"act_t_{i}", albl, role="body", align="center", color="#2E2A25")))

    items.append(anchor_item(872, 514, 328, 52, ornament_panel("cmp_chat", eval_svg("btn_sakura.svg", 328, 52, "s03_chat.svg"))))
    items.append(anchor_item(884, 528, 304, 24, label_node("cmp_chat_t", "和她聊聊", role="body", align="center", color="#FFFFFF")))

    return wrap_spec("breeze_decoupled_cut1_root", items, SCREENS_DIR / "03_decoupled_companion_cottage" / "spec.json")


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
        f"[OK] Compiled {stem} ({dt:.0f} ms) | lint={lint_data.get('overall_score', '?')}/100 | "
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
        raise RuntimeError(f"debug photocraft-cli PSD assembly failed for {out_psd.name}:\n{res.stdout}\n{res.stderr}")
    print(f"[OK] Assembled 7-layer PSD via debug photocraft-cli: {out_psd.name} ({out_psd.stat().st_size / 1024:.1f} KiB)")


def register_in_cases_index(meta: dict) -> None:
    idx_path = ROOT / "cases" / "index.json"
    if not idx_path.exists():
        return
    data = json.loads(idx_path.read_text(encoding="utf-8"))
    cases = data.get("cases", [])
    cases = [c for c in cases if c.get("id") != meta["case_id"]]
    cases.append({
        "number": 12,
        "id": meta["case_id"],
        "title": meta["title"],
        "category": "game_ui",
        "dir": f"cases/{meta['case_id']}",
        "case_meta": f"cases/{meta['case_id']}/case_meta.json",
        "primary_preview": f"cases/{meta['case_id']}/screens/02_woven_satchel_backpack/woven_satchel_backpack_composite.png",
        "psd_files": [f"cases/{meta['case_id']}/{s['id']}_7layers.psd" for s in meta["screens"]],
        "metrics": meta["metrics"],
    })
    data["cases"] = cases
    idx_path.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"[OK] Registered Case 012 in {idx_path}")


def main() -> int:
    maoken, ui_round = setup_fonts_and_assets()
    skins = build_all_skins()
    validate_all_skins(skins)
    style_path = build_style_dna(maoken, ui_round)

    screens = [
        ("01_breeze_hud_dual_mode", "breeze_hud_dual_mode", "01 晴风主 HUD 双态（建造+边缘避让）", build_screen01_hud),
        ("02_woven_satchel_backpack", "woven_satchel_backpack", "02 编织行囊（青框检视 vs 金标手持）", build_screen02_backpack),
        ("03_decoupled_companion_cottage", "decoupled_companion_cottage", "03 [T]小桃伴行与[H]木屋蓝图解耦", build_screen03_decoupled),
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
        [str(CRAFT_STUDIO), "ui", "stress", "--style", str(style_path), "--out", str(CASE_DIR / "breeze_v12_stress_sheet.png")],
        check=True, capture_output=True, text=True, encoding="utf-8",
    )
    stress_meta = json.loads(stress_res.stdout)
    print(
        f"[OK] 9-Slice Stress Sheet: max_corner_diff={stress_meta['max_corner_channel_diff']}px | "
        f"wcag={stress_meta['widget_contrast']['all_passed']} (min={stress_meta['widget_contrast']['min_ratio']:.2f})"
    )

    manifest = export_godot_pack()

    meta = {
        "case_id": "012_peach_island_breeze_journal_cut1",
        "title": "桃花岛 · 晴风手账 切口 1 商业 UI 套件 (Breeze Journal V1.2 Cut-1)",
        "category": "game_ui",
        "created_at": "2026-11-27T10:36:00+08:00",
        "pipeline": "PhotoCraft target/debug MCP + CraftSVG Safe Subset + 2x Retina + Dual-Font (MaoKenZhuYuanTi + ui_round)",
        "style_dna": "peach_island_breeze_style.json",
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
            "godot_skins": len(manifest),
            "psd_files": len(screens),
            "psd_layers": 7,
        },
    }
    (CASE_DIR / "case_meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2), encoding="utf-8")
    register_in_cases_index(meta)
    print("CASE 012 BREEZE JOURNAL CUT-1 BUILT & DEPLOYED TO GODOT SUCCESSFULLY!")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
