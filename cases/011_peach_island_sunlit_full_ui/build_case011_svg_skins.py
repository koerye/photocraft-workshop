#!/usr/bin/env python3
"""
Generate & validate the complete Peach Island Sunlit Full-Game Parametric CraftSVG Skin Kit
for Case 011 (`cases/011_peach_island_sunlit_full_ui/svg_kit/skins/`).

Built on PhotoCraft's upgraded `color_policy_version: 2` (V3a OKLCH hue-shifted 2.5D edges +
V3b High-Key Sunlit brightness) + all 3 user-agreed visual laws:
  1. High-key sunlit freshness (bright coastal aqua, spring lime-leaf, sunlit sky-blue, honey-gold,
     warm sunlit honey-cedar wood, ivory cream parchment — ZERO dark muddy pills or gloomy shadows).
  2. Crisp unified storybook outlines (`#5C341A` warm espresso ink / deep chromatic strokes 2.2–3.5px)
     on EVERY widget: boards, plaques, torn parchment, tabs, cards, checklist rows, pills, bars,
     backpack slots, setting rows, sliders, toggles, HUD pills, tool wheel, and ritual banners.
  3. 100% `< 16 KiB` CraftSVG Safe Subset validated with 0 warnings via `craft-studio.exe svg validate`.
"""

from __future__ import annotations

from pathlib import Path
import subprocess
import sys

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
CASE_DIR = ROOT / "cases" / "011_peach_island_sunlit_full_ui"
SKINS_DIR = CASE_DIR / "svg_kit" / "skins"
CRAFT_STUDIO = ROOT / "craft-studio" / "target" / "release" / "craft-studio.exe"

SKINS_DIR.mkdir(parents=True, exist_ok=True)


def write_skin(name: str, svg: str) -> Path:
    path = SKINS_DIR / name
    path.write_text(svg.strip() + "\n", encoding="utf-8")
    return path


def build_all_skins() -> list[Path]:
    created: list[Path] = []

    # 1. Master Sunlit Honey-Cedar Wood-Plank Board Frame (V3b high-key cedar + hemp ropes + bright seafoam strip!)
    created.append(write_skin("storybook_wood_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cedar-outer" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFC682"/>
      <stop offset="18%" stop-color="#EBA45C"/>
      <stop offset="82%" stop-color="#D28440"/>
      <stop offset="100%" stop-color="#B66024"/>
    </linearGradient>
    <linearGradient id="parchment-cav" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF7"/>
      <stop offset="56%" stop-color="#FFF6E6"/>
      <stop offset="100%" stop-color="#FAECD0"/>
    </linearGradient>
    <linearGradient id="ocean-strip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#AEF0FA" stop-opacity="0.72"/>
      <stop offset="50%" stop-color="#60D4EA" stop-opacity="0.92"/>
      <stop offset="100%" stop-color="#30B4D2" stop-opacity="0.98"/>
    </linearGradient>
    <linearGradient id="rope-grad" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#FCE4B4"/>
      <stop offset="52%" stop-color="#E2B474"/>
      <stop offset="100%" stop-color="#B47E42"/>
    </linearGradient>
    <clipPath id="inner-cav-clip">
      <rect x="26" y="26" width="{{w-52}}" height="{{h-52}}" rx="18"/>
    </clipPath>
  </defs>

  <!-- Soft grounded contact shadow -->
  <rect x="10" y="14" width="{{w-16}}" height="{{h-14}}" rx="28" fill="#2B180B" opacity="0.26"/>

  <!-- 2.5D Bottom sunlit cedar thickness lip (OKLCH warm cinnamon-amber) -->
  <rect x="4" y="10" width="{{w-8}}" height="{{h-12}}" rx="26" fill="#A04C1A" stroke="#5C341A" stroke-width="3.6"/>

  <!-- Main hand-carved honey-cedar wood board -->
  <rect x="4" y="4" width="{{w-8}}" height="{{h-16}}" rx="26" fill="url(#cedar-outer)" stroke="#5C341A" stroke-width="3.6"/>

  <!-- Bright sunlit top & left wood bevel highlight -->
  <path d="M 30,9 L {{w-30}},9" stroke="#FFE0AC" stroke-width="3.4" stroke-linecap="round" opacity="0.88"/>
  <path d="M 9,30 L 9,{{h-40}}" stroke="#F7C488" stroke-width="2.5" stroke-linecap="round" opacity="0.65"/>

  <!-- Crisp wood plank seams & warm grain strokes -->
  <line x1="250" y1="5" x2="250" y2="26" stroke="#7A421C" stroke-width="2.2" opacity="0.65"/>
  <line x1="{{w-250}}" y1="5" x2="{{w-250}}" y2="26" stroke="#7A421C" stroke-width="2.2" opacity="0.65"/>
  <line x1="340" y1="{{h-28}}" x2="340" y2="{{h-12}}" stroke="#7A421C" stroke-width="2.2" opacity="0.65"/>
  <line x1="{{w-340}}" y1="{{h-28}}" x2="{{w-340}}" y2="{{h-12}}" stroke="#7A421C" stroke-width="2.2" opacity="0.65"/>
  <path d="M 62,15 Q 140,12 215,16" fill="none" stroke="#9A5626" stroke-width="1.6" stroke-linecap="round" opacity="0.48"/>
  <path d="M {{w-215}},15 Q {{w-140}},18 {{w-62}},14" fill="none" stroke="#9A5626" stroke-width="1.6" stroke-linecap="round" opacity="0.48"/>
  <path d="M 15,140 Q 12,240 16,350" fill="none" stroke="#9A5626" stroke-width="1.6" stroke-linecap="round" opacity="0.45"/>
  <path d="M {{w-15}},170 Q {{w-12}},280 {{w-16}},390" fill="none" stroke="#9A5626" stroke-width="1.6" stroke-linecap="round" opacity="0.45"/>

  <!-- Recessed warm cream cavity with crisp ink stroke -->
  <rect x="24" y="24" width="{{w-48}}" height="{{h-48}}" rx="20" fill="#9A5828" stroke="#5C341A" stroke-width="2.8"/>
  <g clip-path="url(#inner-cav-clip)">
    <rect x="26" y="26" width="{{w-52}}" height="{{h-52}}" fill="url(#parchment-cav)"/>
    <rect x="26" y="26" width="{{w-52}}" height="14" fill="#C28246" opacity="0.14"/>
    <ellipse cx="260" cy="180" rx="280" ry="180" fill="#FFFFFF" opacity="0.56"/>
    <!-- Bright coastal turquoise wave strip peeking at bottom -->
    <path d="M 26,{{h-64}} Q 140,{{h-80}} 260,{{h-62}} T 510,{{h-66}} T 760,{{h-60}} T 1010,{{h-68}} L {{w-26}},{{h-62}} L {{w-26}},{{h-26}} L 26,{{h-26}} Z" fill="url(#ocean-strip)"/>
    <path d="M 26,{{h-54}} Q 160,{{h-68}} 300,{{h-52}} T 590,{{h-55}} T 880,{{h-50}} L {{w-26}},{{h-54}} L {{w-26}},{{h-26}} L 26,{{h-26}} Z" fill="#D2F7FF" opacity="0.56"/>
    <path d="M 76,{{h-56}} Q 130,{{h-65}} 195,{{h-55}}" fill="none" stroke="#FFFFFF" stroke-width="3.2" stroke-linecap="round" opacity="0.88"/>
    <path d="M 390,{{h-53}} Q 455,{{h-62}} 520,{{h-52}}" fill="none" stroke="#FFFFFF" stroke-width="2.8" stroke-linecap="round" opacity="0.84"/>
  </g>
  <rect x="26" y="26" width="{{w-52}}" height="{{h-52}}" rx="18" fill="none" stroke="#5C341A" stroke-width="2.8"/>

  <!-- Twin Hemp Rope Lashings -->
  <g stroke="#5C341A" stroke-width="2.4" stroke-linejoin="round">
    <rect x="284" y="1" width="14" height="31" rx="6" fill="url(#rope-grad)"/>
    <rect x="296" y="1" width="13" height="31" rx="6" fill="url(#rope-grad)"/>
    <path d="M 288,30 Q 290,46 284,54" fill="none" stroke="#E2B474" stroke-width="6.5" stroke-linecap="round"/>
    <path d="M 288,30 Q 290,46 284,54" fill="none" stroke="#5C341A" stroke-width="2.2" stroke-linecap="round"/>
    <rect x="{{w-310}}" y="1" width="13" height="31" rx="6" fill="url(#rope-grad)"/>
    <rect x="{{w-298}}" y="1" width="14" height="31" rx="6" fill="url(#rope-grad)"/>
    <path d="M {{w-290}},30 Q {{w-292}},44 {{w-286}},52" fill="none" stroke="#E2B474" stroke-width="6.5" stroke-linecap="round"/>
    <path d="M {{w-290}},30 Q {{w-292}},44 {{w-286}},52" fill="none" stroke="#5C341A" stroke-width="2.2" stroke-linecap="round"/>
    <rect x="{{w-42}}" y="20" width="38" height="11" rx="5" fill="url(#rope-grad)" transform="rotate(35 {{w-24}} 26)"/>
    <rect x="6" y="{{h-38}}" width="36" height="11" rx="5" fill="url(#rope-grad)" transform="rotate(38 24 {{h-32}})"/>
    <rect x="{{w-42}}" y="{{h-38}}" width="36" height="11" rx="5" fill="url(#rope-grad)" transform="rotate(-38 {{w-24}} {{h-32}})"/>
  </g>
</svg>
"""))

    # 2. Golden Straw Thatch Roof Eave Overhang
    created.append(write_skin("thatch_roof_eave.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="straw-top" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFEE9E"/>
      <stop offset="48%" stop-color="#FFCF5A"/>
      <stop offset="100%" stop-color="#E49C2E"/>
    </linearGradient>
    <linearGradient id="straw-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#DF9228"/>
      <stop offset="100%" stop-color="#B0651A"/>
    </linearGradient>
  </defs>
  <path d="M 10,{{h-8}} L {{w-6}},{{h-14}} L {{w-16}},{{h-2}} L 16,{{h-1}} Z" fill="#4A240D" opacity="0.28"/>
  <path d="M 10,{{h-16}} L 32,{{h-10}} L 56,{{h-16}} L 84,{{h-9}} L 112,{{h-15}} L 144,{{h-9}} L 176,{{h-15}} L 208,{{h-10}} L {{w-8}},{{h-18}} L {{w-14}},{{h-26}} L 16,{{h-24}} Z"
        fill="url(#straw-lip)" stroke="#5C341A" stroke-width="3.2" stroke-linejoin="round"/>
  <path d="M 38,10 Q {{w*0.5}},4 {{w-26}},18 L {{w-6}},{{h-22}} L {{w-28}},{{h-16}} L {{w-54}},{{h-22}} L {{w-84}},{{h-15}} L {{w-116}},{{h-22}} L {{w-148}},{{h-15}} L {{w-180}},{{h-22}} L 34,{{h-15}} L 8,{{h-22}} Z"
        fill="url(#straw-top)" stroke="#5C341A" stroke-width="3.2" stroke-linejoin="round"/>
  <g stroke="#BD761E" stroke-width="2.2" stroke-linecap="round" opacity="0.82">
    <line x1="56" y1="14" x2="36" y2="{{h-20}}"/>
    <line x1="86" y1="13" x2="70" y2="{{h-18}}"/>
    <line x1="118" y1="13" x2="108" y2="{{h-19}}"/>
    <line x1="150" y1="15" x2="146" y2="{{h-18}}"/>
    <line x1="180" y1="17" x2="184" y2="{{h-19}}"/>
    <line x1="208" y1="20" x2="216" y2="{{h-20}}"/>
  </g>
  <path d="M 48,17 Q 108,12 186,20" fill="none" stroke="#FFF8D2" stroke-width="3.2" stroke-linecap="round" opacity="0.88"/>
</svg>
"""))

    # 3. Carved Storybook Cedar Title Plaque (bright sunlit cedar + crisp outline + turquoise wave curl)
    created.append(write_skin("wood_title_plaque.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="plaque-wood" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFC47E"/>
      <stop offset="28%" stop-color="#EAA25A"/>
      <stop offset="82%" stop-color="#CE803C"/>
      <stop offset="100%" stop-color="#B45B20"/>
    </linearGradient>
    <linearGradient id="plaque-inlay" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#EBA35B"/>
      <stop offset="100%" stop-color="#CE7E3A"/>
    </linearGradient>
    <linearGradient id="leaf-g" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#8EE85C"/>
      <stop offset="100%" stop-color="#48AE34"/>
    </linearGradient>
  </defs>

  <path d="M 18,30 Q 2,14 22,6 Q 44,12 46,30 Z" fill="url(#leaf-g)" stroke="#5C341A" stroke-width="2.8"/>
  <path d="M {{w-18}},30 Q {{w-2}},14 {{w-22}},6 Q {{w-44}},12 {{w-46}},30 Z" fill="url(#leaf-g)" stroke="#5C341A" stroke-width="2.8"/>

  <path d="M 28,22 Q {{w*0.5}},12 {{w-28}},22 Q {{w-12}},{{h*0.56}} {{w-28}},{{h-2}} Q {{w*0.5}},{{h-10}} 28,{{h-2}} Q 12,{{h*0.56}} 28,22 Z"
        fill="#2C1406" opacity="0.28"/>

  <path d="M 24,18 Q {{w*0.5}},8 {{w-24}},18 Q {{w-8}},{{h*0.55}} {{w-24}},{{h-5}} Q {{w*0.5}},{{h-13}} 24,{{h-5}} Q 8,{{h*0.55}} 24,18 Z"
        fill="#9C4918" stroke="#5C341A" stroke-width="3.6" stroke-linejoin="round"/>

  <path d="M 24,13 Q {{w*0.5}},3 {{w-24}},13 Q {{w-8}},{{h*0.50}} {{w-24}},{{h-11}} Q {{w*0.5}},{{h-19}} 24,{{h-11}} Q 8,{{h*0.50}} 24,13 Z"
        fill="url(#plaque-wood)" stroke="#5C341A" stroke-width="3.6" stroke-linejoin="round"/>

  <path d="M 38,20 Q {{w*0.5}},12 {{w-38}},20 Q {{w-24}},{{h*0.50}} {{w-38}},{{h-18}} Q {{w*0.5}},{{h-25}} 38,{{h-18}} Q 24,{{h*0.50}} 38,20 Z"
        fill="url(#plaque-inlay)" stroke="#7A4018" stroke-width="2.0" opacity="0.88"/>

  <path d="M 36,15 Q {{w*0.5}},6 {{w-36}},15" fill="none" stroke="#FFE0AA" stroke-width="3.4" stroke-linecap="round" opacity="0.88"/>

  <circle cx="34" cy="{{h*0.48}}" r="4.8" fill="#F8CA86" stroke="#5C341A" stroke-width="2.2"/>
  <circle cx="{{w-34}}" cy="{{h*0.48}}" r="4.8" fill="#F8CA86" stroke="#5C341A" stroke-width="2.2"/>

  <path d="M {{w*0.5-30}},{{h-12}} Q {{w*0.5-10}},{{h-26}} {{w*0.5+6}},{{h-13}} Q {{w*0.5+18}},{{h-20}} {{w*0.5+30}},{{h-11}} Q {{w*0.5}},{{h-3}} {{w*0.5-30}},{{h-12}} Z"
        fill="#5EE0F4" stroke="#5C341A" stroke-width="2.6" stroke-linejoin="round"/>
  <path d="M {{w*0.5-18}},{{h-14}} Q {{w*0.5-4}},{{h-20}} {{w*0.5+10}},{{h-13}}" fill="none" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round"/>
</svg>
"""))

    # 4. Hand-Torn Ivory Storybook Detail Page (CRISP warm chestnut outline #865224 2.8px!)
    created.append(write_skin("torn_parchment_page.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="page-paper" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFEFA"/>
      <stop offset="68%" stop-color="#FFF9ED"/>
      <stop offset="100%" stop-color="#FAEFD4"/>
    </linearGradient>
    <linearGradient id="page-water" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#C8F4FC" stop-opacity="0"/>
      <stop offset="100%" stop-color="#7EE2F6" stop-opacity="0.26"/>
    </linearGradient>
  </defs>

  <path d="M 18,12 L {{w-18}},12 Q {{w-4}},12 {{w-4}},26 L {{w-5}},{{h-20}} Q {{w-5}},{{h-5}} {{w-20}},{{h-6}}
           Q {{w*0.78}},{{h-2}} {{w*0.62}},{{h-7}} Q {{w*0.44}},{{h-2}} {{w*0.26}},{{h-8}} Q 48,{{h-3}} 20,{{h-7}}
           Q 6,{{h-8}} 7,{{h-24}} L 6,26 Q 6,12 18,12 Z"
        fill="#8E5B2B" opacity="0.24"/>

  <path d="M 16,6 L {{w-18}},6 Q {{w-6}},6 {{w-6}},20 L {{w-6}},{{h-24}}
           Q {{w-6}},{{h-10}} {{w-22}},{{h-10}}
           L {{w-54}},{{h-12}} Q {{w-78}},{{h-7}} {{w-108}},{{h-12}}
           Q {{w*0.68}},{{h-16}} {{w*0.58}},{{h-10}}
           Q {{w*0.46}},{{h-6}} {{w*0.36}},{{h-12}}
           Q {{w*0.22}},{{h-16}} {{w*0.14}},{{h-10}}
           Q 32,{{h-8}} 18,{{h-11}}
           Q 5,{{h-12}} 6,{{h-26}}
           L 5,{{h*0.64}} L 11,{{h*0.61}} L 5,{{h*0.58}}
           L 6,20 Q 6,6 16,6 Z"
        fill="url(#page-paper)" stroke="#865224" stroke-width="2.8" stroke-linejoin="round"/>

  <path d="M 22,10 L {{w-24}},10" stroke="#FFFFFF" stroke-width="2.6" stroke-linecap="round" opacity="0.92"/>
  <circle cx="48" cy="36" r="2.2" fill="#E3C498" opacity="0.38"/>
  <circle cx="{{w-44}}" cy="112" r="2.6" fill="#E3C498" opacity="0.34"/>
  <circle cx="34" cy="{{h-128}}" r="2.0" fill="#E3C498" opacity="0.36"/>
  <circle cx="{{w-38}}" cy="{{h-92}}" r="2.4" fill="#E3C498" opacity="0.36"/>

  <path d="M 14,{{h-72}} Q {{w*0.28}},{{h-90}} {{w*0.54}},{{h-68}} T {{w-14}},{{h-76}} L {{w-14}},{{h-16}} L 14,{{h-16}} Z"
        fill="url(#page-water)"/>
</svg>
"""))

    # 5. Filter Tab Pill — ACTIVE (Luminous Sunlit Coastal Turquoise, crisp #5C341A 2.8px outline!)
    created.append(write_skin("tab_pill_active.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="teal-tab" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#64ECF8"/>
      <stop offset="48%" stop-color="#28CEE2"/>
      <stop offset="100%" stop-color="#06A9C2"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="{{h*0.44}}" fill="#00829F" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.42}}" fill="url(#teal-tab)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="14" y="6.5" width="{{w-28}}" height="7" rx="3.5" fill="#D8FCFF" opacity="0.62"/>
</svg>
"""))

    # 6. Filter Tab Pill — IDLE (Crisp Sunlit Cream 2.5D pill!)
    created.append(write_skin("tab_pill_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cream-tab" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFEFA"/>
      <stop offset="68%" stop-color="#FCF0DA"/>
      <stop offset="100%" stop-color="#EED8B4"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="{{h*0.44}}" fill="#C29968" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.42}}" fill="url(#cream-tab)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="14" y="6" width="{{w-28}}" height="6" rx="3" fill="#FFFFFF" opacity="0.82"/>
</svg>
"""))

    # 7. Coral Notification Dot
    created.append(write_skin("notif_dot_coral.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.42}}" fill="#F25646" stroke="#5C341A" stroke-width="2.6"/>
  <circle cx="{{w*0.38}}" cy="{{h*0.36}}" r="{{w*0.14}}" fill="#FFD0C6" opacity="0.90"/>
</svg>
"""))

    # 8. Warm Section Ribbon Banner (`今日手账目录`, `完成奖励`)
    created.append(write_skin("ribbon_banner_warm.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rib-warm" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#FFE0A6"/>
      <stop offset="60%" stop-color="#FAD084"/>
      <stop offset="100%" stop-color="#F2BC66"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-7}}" rx="{{h*0.44}}" fill="#C48A42" stroke="#5C341A" stroke-width="2.4"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="{{h*0.44}}" fill="url(#rib-warm)" stroke="#5C341A" stroke-width="2.4"/>
  <path d="M 14,6 L {{w-14}},6" stroke="#FFF9E6" stroke-width="2.2" stroke-linecap="round" opacity="0.84"/>
</svg>
"""))

    # 9. Leaf Section Ribbon Banner (`手账清单`)
    created.append(write_skin("ribbon_banner_leaf.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rib-leaf" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#FFE8AA"/>
      <stop offset="100%" stop-color="#F6CE78"/>
    </linearGradient>
  </defs>
  <rect x="10" y="5" width="{{w-12}}" height="{{h-7}}" rx="{{h*0.44}}" fill="#C48E44" stroke="#5C341A" stroke-width="2.4"/>
  <rect x="10" y="2" width="{{w-12}}" height="{{h-7}}" rx="{{h*0.44}}" fill="url(#rib-leaf)" stroke="#5C341A" stroke-width="2.4"/>
  <path d="M 16,{{h*0.54}} Q 2,{{h*0.20}} 8,4 Q 24,10 22,{{h*0.48}} Z" fill="#82E24E" stroke="#5C341A" stroke-width="2.2"/>
  <path d="M 19,{{h*0.62}} Q 3,{{h*0.66}} 7,{{h-4}} Q 22,{{h-4}} 23,{{h*0.58}} Z" fill="#54B836" stroke="#5C341A" stroke-width="2.2"/>
</svg>
"""))

    # 10. Quest / Recipe / Topic List Card — SELECTED (Sunlit Butter-Gold Glow + CRISP #5C341A 2.8px outline!)
    created.append(write_skin("quest_card_selected.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="qsel-fill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFCE6"/>
      <stop offset="52%" stop-color="#FFF3BC"/>
      <stop offset="100%" stop-color="#FFE696"/>
    </linearGradient>
  </defs>
  <rect x="1" y="2" width="{{w-2}}" height="{{h-2}}" rx="18" fill="#F8BD3C" opacity="0.34"/>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="16" fill="#D2861E" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="3" width="{{w-6}}" height="{{h-10}}" rx="16" fill="url(#qsel-fill)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="7" y="7" width="{{w-14}}" height="{{h-18}}" rx="12" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.90"/>
</svg>
"""))

    # 11. Quest / Recipe / Topic List Card — IDLE (Bright Cream Parchment + CRISP #6E411E 2.5px outline!)
    created.append(write_skin("quest_card_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="qidle-fill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFD"/>
      <stop offset="72%" stop-color="#FFF7E8"/>
      <stop offset="100%" stop-color="#F7E8CE"/>
    </linearGradient>
  </defs>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="16" fill="#C9A274" stroke="#6E411E" stroke-width="2.4"/>
  <rect x="3" y="3" width="{{w-6}}" height="{{h-10}}" rx="16" fill="url(#qidle-fill)" stroke="#6E411E" stroke-width="2.5"/>
  <path d="M 18,7 L {{w-18}},7" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round" opacity="0.92"/>
</svg>
"""))

    # 12. Status Badge Pill — Sunlit Aqua Teal (`0/1`, `2/3`, CRISP #076074 2.2px outline!)
    created.append(write_skin("pill_teal_badge.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="badge-teal" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#6CEAF4"/>
      <stop offset="100%" stop-color="#30C8DC"/>
    </linearGradient>
  </defs>
  <rect x="2" y="3.5" width="{{w-4}}" height="{{h-5}}" rx="{{h*0.46}}" fill="#007A94" stroke="#075B6E" stroke-width="2.2"/>
  <rect x="2" y="1.5" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.46}}" fill="url(#badge-teal)" stroke="#075B6E" stroke-width="2.2"/>
  <path d="M 10,5 L {{w-10}},5" stroke="#D8FDFF" stroke-width="2" stroke-linecap="round" opacity="0.65"/>
</svg>
"""))

    # 13. Status Badge Pill — Sunlit Sky Blue (`进行中`, `缺食材`, CRISP #0A5B8E 2.2px outline!)
    created.append(write_skin("pill_blue_badge.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="badge-blue" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#86E0FF"/>
      <stop offset="100%" stop-color="#4AC2F6"/>
    </linearGradient>
  </defs>
  <rect x="2" y="3.5" width="{{w-4}}" height="{{h-5}}" rx="{{h*0.46}}" fill="#007BB0" stroke="#0A5686" stroke-width="2.2"/>
  <rect x="2" y="1.5" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.46}}" fill="url(#badge-blue)" stroke="#0A5686" stroke-width="2.2"/>
  <path d="M 10,5 L {{w-10}},5" stroke="#E6F8FF" stroke-width="2" stroke-linecap="round" opacity="0.68"/>
</svg>
"""))

    # 14. Status Badge Pill — Sunlit Fresh Lime Green (`✓ 已完成`, `✓ 可制作`, CRISP #1D6E1C 2.2px outline!)
    created.append(write_skin("pill_green_done.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="badge-green" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#B4F472"/>
      <stop offset="100%" stop-color="#7EE04C"/>
    </linearGradient>
  </defs>
  <rect x="2" y="3.5" width="{{w-4}}" height="{{h-5}}" rx="{{h*0.46}}" fill="#169820" stroke="#19661A" stroke-width="2.2"/>
  <rect x="2" y="1.5" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.46}}" fill="url(#badge-green)" stroke="#19661A" stroke-width="2.2"/>
  <path d="M 10,5 L {{w-10}},5" stroke="#EEFFD4" stroke-width="2" stroke-linecap="round" opacity="0.68"/>
</svg>
"""))

    # 15. Status Badge Pill — Fresh Sakura Pink (`可领奖`, `小桃心愿`, CRISP #8E224C 2.2px outline!)
    created.append(write_skin("pill_pink_claim.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="badge-pink" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFC0D8"/>
      <stop offset="100%" stop-color="#FF88B4"/>
    </linearGradient>
  </defs>
  <rect x="2" y="3.5" width="{{w-4}}" height="{{h-5}}" rx="{{h*0.46}}" fill="#D4467C" stroke="#8C224A" stroke-width="2.2"/>
  <rect x="2" y="1.5" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.46}}" fill="url(#badge-pink)" stroke="#8C224A" stroke-width="2.2"/>
  <path d="M 10,5 L {{w-10}},5" stroke="#FFEBF2" stroke-width="2" stroke-linecap="round" opacity="0.72"/>
</svg>
"""))

    # 16. Checklist Row Strip (CRISP #7A4C24 2.2px outline!)
    created.append(write_skin("checklist_row_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="13" fill="#FFF7E6" stroke="#7A4C24" stroke-width="2.2"/>
  <path d="M 14,5.5 L {{w-14}},5.5" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" opacity="0.82"/>
</svg>
"""))

    # 17. Dedicated Thin Progress Bar Track (Bright Sunlit Sand Trough + CRISP #5C341A 2.4px outline!)
    created.append(write_skin("progress_track_wood.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="prog-trough" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#E6CFA8"/>
      <stop offset="50%" stop-color="#F2DFBF"/>
      <stop offset="100%" stop-color="#F8EBD0"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="{{h*0.46}}" fill="url(#prog-trough)" stroke="#5C341A" stroke-width="2.4"/>
  <rect x="6" y="5" width="{{w-12}}" height="3.5" rx="1.8" fill="#BD9666" opacity="0.28"/>
</svg>
"""))

    # 18. Dedicated Thin Progress Bar Fill (Fresh Sunlit Lime-Leaf + CRISP #2A7410 1.8px outline!)
    created.append(write_skin("progress_fill_leaf.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="prog-leaf" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#C0F460"/>
      <stop offset="48%" stop-color="#96DF38"/>
      <stop offset="100%" stop-color="#6FC212"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="{{h*0.48}}" fill="url(#prog-leaf)" stroke="#2A7410" stroke-width="1.8"/>
  <rect x="8" y="3.8" width="{{w-16}}" height="5" rx="2.5" fill="#F2FFCC" opacity="0.72"/>
</svg>
"""))

    # 19-21. Reward Item Slots (Gold / Sky-Teal / Lavender — CRISP #5C341A 2.8px outline!)
    created.append(write_skin("reward_slot_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rslot-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFCE8"/>
      <stop offset="100%" stop-color="#FFE89E"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="18" fill="#CE8E2C" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="18" fill="url(#rslot-g)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="8" y="7" width="{{w-16}}" height="{{h-18}}" rx="13" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.82"/>
</svg>
"""))

    created.append(write_skin("reward_slot_teal.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rslot-t" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F2FEFF"/>
      <stop offset="100%" stop-color="#C0EFFA"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="18" fill="#5CA8C2" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="18" fill="url(#rslot-t)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="8" y="7" width="{{w-16}}" height="{{h-18}}" rx="13" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.86"/>
</svg>
"""))

    created.append(write_skin("reward_slot_lavender.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rslot-l" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FCF7FF"/>
      <stop offset="100%" stop-color="#E4CEFA"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="18" fill="#9E7EBC" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="18" fill="url(#rslot-l)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="8" y="7" width="{{w-16}}" height="{{h-18}}" rx="13" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.84"/>
</svg>
"""))

    # 22. Secondary 2.5D Glossy CTA — Sunlit Turquoise (`取消追踪` / `歇一会` / `保存海岛进度` / `开启全新海岛`)
    created.append(write_skin("cta_btn_teal.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cta-t" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#60EBF6"/>
      <stop offset="48%" stop-color="#22CCE0"/>
      <stop offset="100%" stop-color="#00AAC2"/>
    </linearGradient>
  </defs>
  <rect x="4" y="9" width="{{w-8}}" height="{{h-10}}" rx="{{h*0.44}}" fill="#2C160A" opacity="0.22"/>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.44}}" fill="#0084A2" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-10}}" rx="{{h*0.43}}" fill="url(#cta-t)" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="16" y="7" width="{{w-32}}" height="8" rx="4" fill="#D4FDFF" opacity="0.64"/>
</svg>
"""))

    # 23. Primary 2.5D Glossy CTA — Sunlit Honey Gold (`前往木工台` / `发送心意` / `下锅烹制！` / `继续海岛漫步`)
    created.append(write_skin("cta_btn_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cta-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF7D6"/>
      <stop offset="48%" stop-color="#FFDC52"/>
      <stop offset="100%" stop-color="#EEB810"/>
    </linearGradient>
  </defs>
  <rect x="4" y="9" width="{{w-8}}" height="{{h-10}}" rx="{{h*0.44}}" fill="#2C160A" opacity="0.22"/>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.44}}" fill="#CA9200" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-10}}" rx="{{h*0.43}}" fill="url(#cta-g)" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="16" y="7" width="{{w-32}}" height="8" rx="4" fill="#FFFDF0" opacity="0.80"/>
</svg>
"""))

    # 24. Spring-Leaf 2.5D Glossy CTA — Title Screen `继续海岛生活` / Confirm
    created.append(write_skin("cta_btn_green.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cta-gr" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A6F668"/>
      <stop offset="48%" stop-color="#64DA3E"/>
      <stop offset="100%" stop-color="#3EB624"/>
    </linearGradient>
  </defs>
  <rect x="4" y="9" width="{{w-8}}" height="{{h-10}}" rx="{{h*0.44}}" fill="#2C160A" opacity="0.22"/>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.44}}" fill="#1C8814" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-10}}" rx="{{h*0.43}}" fill="url(#cta-gr)" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="16" y="7" width="{{w-32}}" height="8" rx="4" fill="#E8FFD0" opacity="0.68"/>
</svg>
"""))

    # 25. Cheerful Sakura-Peach 2.5D CTA (Companion / Heart actions)
    created.append(write_skin("cta_btn_peach.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cta-pk" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFD0E2"/>
      <stop offset="48%" stop-color="#FF92BA"/>
      <stop offset="100%" stop-color="#F06498"/>
    </linearGradient>
  </defs>
  <rect x="4" y="9" width="{{w-8}}" height="{{h-10}}" rx="{{h*0.44}}" fill="#2C160A" opacity="0.22"/>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.44}}" fill="#C23E70" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-10}}" rx="{{h*0.43}}" fill="url(#cta-pk)" stroke="#5C341A" stroke-width="3.2"/>
  <rect x="16" y="7" width="{{w-32}}" height="8" rx="4" fill="#FFF0F6" opacity="0.72"/>
</svg>
"""))

    # 26. Glossy Coral Close [×] Badge
    created.append(write_skin("close_btn_coral.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="coral-x" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FF8270"/>
      <stop offset="50%" stop-color="#F05444"/>
      <stop offset="100%" stop-color="#CA3426"/>
    </linearGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.54}}" r="{{w*0.43}}" fill="#2E120A" opacity="0.28"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.50}}" r="{{w*0.43}}" fill="#FFFBF2" stroke="#5C341A" stroke-width="3.4"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.50}}" r="{{w*0.35}}" fill="url(#coral-x)" stroke="#5C341A" stroke-width="2.4"/>
  <ellipse cx="{{w*0.44}}" cy="{{h*0.32}}" rx="{{w*0.16}}" ry="{{h*0.09}}" fill="#FFD8D0" opacity="0.72"/>
  <path d="M {{w*0.36}},{{h*0.36}} L {{w*0.64}},{{h*0.64}} M {{w*0.64}},{{h*0.36}} L {{w*0.36}},{{h*0.64}}"
        stroke="#FFFFFF" stroke-width="5.6" stroke-linecap="round"/>
</svg>
"""))

    # 27. Companion Portrait Medallion Card (Screen 02 — 小桃)
    created.append(write_skin("portrait_card_peach.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="peach-card" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF9F0"/>
      <stop offset="58%" stop-color="#FFEFDA"/>
      <stop offset="100%" stop-color="#FCE0BC"/>
    </linearGradient>
    <radialGradient id="portrait-halo" cx="50%" cy="34%" r="44%">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="68%" stop-color="#FFE6EE"/>
      <stop offset="100%" stop-color="#FAC8D6"/>
    </radialGradient>
  </defs>
  <rect x="3" y="8" width="{{w-6}}" height="{{h-10}}" rx="22" fill="#BE8046" stroke="#5C341A" stroke-width="3.0"/>
  <rect x="3" y="3" width="{{w-6}}" height="{{h-11}}" rx="22" fill="url(#peach-card)" stroke="#5C341A" stroke-width="3.0"/>
  <rect x="9" y="9" width="{{w-18}}" height="{{h-23}}" rx="16" fill="none" stroke="#DFB07C" stroke-width="1.8" stroke-dasharray="6,5"/>
  <circle cx="{{w*0.5}}" cy="82" r="64" fill="url(#portrait-halo)" stroke="#5C341A" stroke-width="3.0"/>
  <circle cx="{{w*0.5}}" cy="82" r="59" fill="none" stroke="#FFFFFF" stroke-width="2.4" opacity="0.88"/>
  <ellipse cx="44" cy="42" rx="6" ry="3.5" fill="#FFA4BA" stroke="#5C341A" stroke-width="1.4" transform="rotate(-24 44 42)"/>
  <ellipse cx="{{w-42}}" cy="52" rx="5.5" ry="3.2" fill="#FFA4BA" stroke="#5C341A" stroke-width="1.4" transform="rotate(28 {{w-42}} 52)"/>
  <ellipse cx="{{w-52}}" cy="126" rx="5" ry="3" fill="#FFC2D2" stroke="#5C341A" stroke-width="1.3" transform="rotate(-15 {{w-52}} 126)"/>
</svg>
"""))

    # 28-29. Storybook Dialogue Bubbles (小桃 honey-cream & 玩家 seafoam-aqua)
    created.append(write_skin("bubble_xiaotao.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bub-xt" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF6"/>
      <stop offset="100%" stop-color="#FEEECD"/>
    </linearGradient>
  </defs>
  <rect x="14" y="7" width="{{w-17}}" height="{{h-9}}" rx="18" fill="#CFA670" stroke="#6E401C" stroke-width="2.4"/>
  <rect x="14" y="2.5" width="{{w-17}}" height="{{h-10}}" rx="18" fill="url(#bub-xt)" stroke="#5C341A" stroke-width="2.6"/>
  <path d="M 15,24 L 3,32 L 15,40 Z" fill="#FFF7E4" stroke="#5C341A" stroke-width="2.6" stroke-linejoin="round"/>
  <rect x="14" y="22" width="5" height="20" fill="#FFF7E4"/>
  <path d="M 28,6.5 L {{w-22}},6.5" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round" opacity="0.88"/>
</svg>
"""))

    created.append(write_skin("bubble_player.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bub-pl" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F4FEFF"/>
      <stop offset="100%" stop-color="#D8F5F8"/>
    </linearGradient>
  </defs>
  <rect x="3" y="7" width="{{w-17}}" height="{{h-9}}" rx="18" fill="#82C4D0" stroke="#286470" stroke-width="2.4"/>
  <rect x="3" y="2.5" width="{{w-17}}" height="{{h-10}}" rx="18" fill="url(#bub-pl)" stroke="#245C68" stroke-width="2.6"/>
  <path d="M {{w-15}},22 L {{w-3}},30 L {{w-15}},38 Z" fill="#E6F9FB" stroke="#245C68" stroke-width="2.6" stroke-linejoin="round"/>
  <rect x="{{w-19}}" y="20" width="5" height="20" fill="#E6F9FB"/>
  <path d="M 18,6.5 L {{w-28}},6.5" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round" opacity="0.90"/>
</svg>
"""))

    # 30. Quill Writing Input Bar
    created.append(write_skin("chat_input_quill_bar.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="inp-rec" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F6E8D0"/>
      <stop offset="22%" stop-color="#FFFDF7"/>
      <stop offset="100%" stop-color="#FFFFFF"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="16" fill="url(#inp-rec)" stroke="#5C341A" stroke-width="2.8"/>
  <path d="M 16,6 L {{w-16}},6" stroke="#DFC49C" stroke-width="2" stroke-linecap="round" opacity="0.72"/>
  <g transform="translate(15, 11)">
    <path d="M 22,2 Q 10,4 5,18 L 2,26 L 10,23 Q 22,18 24,5 Z" fill="#FFD25A" stroke="#5C341A" stroke-width="2.2" stroke-linejoin="round"/>
    <path d="M 4,24 L 20,6" stroke="#5C341A" stroke-width="1.8" stroke-linecap="round"/>
    <path d="M 11,13 L 16,13 M 14,9 L 19,9" stroke="#FFF6D6" stroke-width="1.4" stroke-linecap="round"/>
  </g>
</svg>
"""))

    # 31. Warm Voice Toggle Pill
    created.append(write_skin("toggle_pill_warm.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tog-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF6"/>
      <stop offset="100%" stop-color="#F6E4C6"/>
    </linearGradient>
    <linearGradient id="tog-on" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#96EE58"/>
      <stop offset="100%" stop-color="#58C434"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-7}}" rx="{{h*0.46}}" fill="#C29868" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-8}}" rx="{{h*0.46}}" fill="url(#tog-bg)" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="{{w-52}}" y="{{h*0.24}}" width="40" height="{{h*0.48}}" rx="{{h*0.24}}" fill="url(#tog-on)" stroke="#5C341A" stroke-width="2.2"/>
  <circle cx="{{w-24}}" cy="{{h*0.48}}" r="{{h*0.20}}" fill="#FFFFFF" stroke="#5C341A" stroke-width="2.2"/>
</svg>
"""))

    # 32. Cocoa Quantity Pill (`×5`, `×3`, `×2`)
    created.append(write_skin("qty_pill_cocoa.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="{{h*0.46}}" fill="#522E16" stroke="#FFFBF0" stroke-width="2.0"/>
</svg>
"""))

    # 33. Sun Icon + Dashed Meta Divider
    created.append(write_skin("meta_sun_divider.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g transform="translate(13, 13)">
    <g stroke="#E89218" stroke-width="2.2" stroke-linecap="round">
      <line x1="0" y1="-11" x2="0" y2="-8"/>
      <line x1="0" y1="8" x2="0" y2="11"/>
      <line x1="-11" y1="0" x2="-8" y2="0"/>
      <line x1="8" y1="0" x2="11" y2="0"/>
      <line x1="-7.8" y1="-7.8" x2="-5.6" y2="-5.6"/>
      <line x1="5.6" y1="5.6" x2="7.8" y2="7.8"/>
      <line x1="7.8" y1="-7.8" x2="5.6" y2="-5.6"/>
      <line x1="-5.6" y1="5.6" x2="-7.8" y2="7.8"/>
    </g>
    <circle cx="0" cy="0" r="6.4" fill="#FFDC52" stroke="#5C341A" stroke-width="1.8"/>
    <circle cx="-1.8" cy="-1.8" r="2" fill="#FFF9D2" opacity="0.90"/>
  </g>
  <line x1="2" y1="{{h-2}}" x2="{{w-2}}" y2="{{h-2}}" stroke="#C89E6C" stroke-width="2.2" stroke-dasharray="6,5" stroke-linecap="round"/>
</svg>
"""))

    # 34. Affinity Gold Pill (`Lv.5 桃源挚友`)
    created.append(write_skin("affinity_pill_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="aff-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFEE96"/>
      <stop offset="100%" stop-color="#FAC23E"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5.5}}" rx="{{h*0.46}}" fill="#C07C1B" stroke="#5C341A" stroke-width="2.4"/>
  <rect x="2" y="1.5" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.46}}" fill="url(#aff-g)" stroke="#5C341A" stroke-width="2.4"/>
  <path d="M 14,5 L {{w-14}},5" stroke="#FFFCE0" stroke-width="2.0" stroke-linecap="round" opacity="0.86"/>
</svg>
"""))

    # 35. Settings Gear Icon Button
    created.append(write_skin("settings_gear_btn.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="gear-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF6"/>
      <stop offset="100%" stop-color="#F4DFC0"/>
    </linearGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.54}}" r="{{w*0.43}}" fill="#BE9260" stroke="#5C341A" stroke-width="2.6"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.48}}" r="{{w*0.43}}" fill="url(#gear-bg)" stroke="#5C341A" stroke-width="2.6"/>
  <g transform="translate({{w*0.5}}, {{h*0.48}})" fill="#965E2E" stroke="#5C341A" stroke-width="1.6">
    <rect x="-3" y="-12" width="6" height="24" rx="2"/>
    <rect x="-12" y="-3" width="24" height="6" rx="2"/>
    <rect x="-3" y="-12" width="6" height="24" rx="2" transform="rotate(45)"/>
    <rect x="-3" y="-12" width="6" height="24" rx="2" transform="rotate(-45)"/>
    <circle cx="0" cy="0" r="7.5" fill="#C48046"/>
    <circle cx="0" cy="0" r="3.4" fill="#FFFBF0"/>
  </g>
</svg>
"""))

    # ==================== NEW FULL-ROLLOUT SKINS FOR BACKPACK / SETTINGS / HOME / HUD / RITUAL ====================

    # 36. Backpack & Hotbar Item Slot — IDLE (CRISP #6E411E 2.4px outline + warm 2.5D lip!)
    created.append(write_skin("item_slot_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="islot-i" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFD"/>
      <stop offset="70%" stop-color="#FFF8EA"/>
      <stop offset="100%" stop-color="#F4E4C8"/>
    </linearGradient>
  </defs>
  <rect x="2.5" y="5" width="{{w-5}}" height="{{h-6.5}}" rx="15" fill="#C69E70" stroke="#6E411E" stroke-width="2.4"/>
  <rect x="2.5" y="2" width="{{w-5}}" height="{{h-7.5}}" rx="15" fill="url(#islot-i)" stroke="#6E411E" stroke-width="2.4"/>
  <rect x="6.5" y="6" width="{{w-13}}" height="{{h-15}}" rx="11" fill="none" stroke="#FFFFFF" stroke-width="1.8" opacity="0.86"/>
</svg>
"""))

    # 37. Backpack & Hotbar Item Slot — SELECTED (Sunlit Golden Glow + CRISP #5C341A 2.8px outline!)
    created.append(write_skin("item_slot_selected.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="islot-s" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFCE4"/>
      <stop offset="55%" stop-color="#FFEBA0"/>
      <stop offset="100%" stop-color="#FCD252"/>
    </linearGradient>
  </defs>
  <rect x="2.5" y="5.5" width="{{w-5}}" height="{{h-7}}" rx="15" fill="#C88212" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="2.5" y="2" width="{{w-5}}" height="{{h-8}}" rx="15" fill="url(#islot-s)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="7" y="6.5" width="{{w-14}}" height="{{h-16}}" rx="11" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.90"/>
</svg>
"""))

    # 38. Settings / Home Toggle Row Card (CRISP #7A4C24 2.4px outline!)
    created.append(write_skin("setting_row_card.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="srow-f" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFD"/>
      <stop offset="100%" stop-color="#FAF0DC"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4.5" width="{{w-4}}" height="{{h-6}}" rx="14" fill="#CEAA7E" stroke="#6E411E" stroke-width="2.2"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6.5}}" rx="14" fill="url(#srow-f)" stroke="#6E411E" stroke-width="2.4"/>
  <path d="M 14,5.5 L {{w-14}},5.5" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" opacity="0.86"/>
</svg>
"""))

    # 39. Slider Knob — Honey Gold Gem (CRISP #5C341A 2.8px outline!)
    created.append(write_skin("slider_knob_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <radialGradient id="sknob" cx="38%" cy="32%" r="65%">
      <stop offset="0%" stop-color="#FFFBE0"/>
      <stop offset="55%" stop-color="#FFDA52"/>
      <stop offset="100%" stop-color="#E29E10"/>
    </radialGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.55}}" r="{{w*0.40}}" fill="#B67608" stroke="#5C341A" stroke-width="2.8"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.48}}" r="{{w*0.40}}" fill="url(#sknob)" stroke="#5C341A" stroke-width="2.8"/>
  <ellipse cx="{{w*0.42}}" cy="{{h*0.34}}" rx="{{w*0.14}}" ry="{{h*0.09}}" fill="#FFFFFF" opacity="0.86"/>
</svg>
"""))

    # 40-41. Tactile Toggle Switch OFF & ON (CRISP #5C341A 2.4px outline!)
    created.append(write_skin("toggle_switch_off.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="toff-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#E6D2B4"/>
      <stop offset="100%" stop-color="#F4E6CE"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="{{h*0.48}}" fill="url(#toff-bg)" stroke="#5C341A" stroke-width="2.4"/>
  <circle cx="{{h*0.50}}" cy="{{h*0.50}}" r="{{h*0.34}}" fill="#FFFDF8" stroke="#5C341A" stroke-width="2.4"/>
  <circle cx="{{h*0.45}}" cy="{{h*0.43}}" r="{{h*0.11}}" fill="#FFFFFF" opacity="0.85"/>
</svg>
"""))

    created.append(write_skin("toggle_switch_on.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="ton-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A4F464"/>
      <stop offset="100%" stop-color="#5ED43A"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="{{h*0.48}}" fill="url(#ton-bg)" stroke="#5C341A" stroke-width="2.4"/>
  <circle cx="{{w-h*0.50}}" cy="{{h*0.50}}" r="{{h*0.34}}" fill="#FFFFFF" stroke="#5C341A" stroke-width="2.4"/>
  <circle cx="{{w-h*0.55}}" cy="{{h*0.43}}" r="{{h*0.11}}" fill="#FFFCE6" opacity="0.90"/>
</svg>
"""))

    # 42. Sunlit HUD Pill / 3D Interaction Bubble / Slow-Life Ritual Banner (CRISP #5C341A 2.8px outline!)
    created.append(write_skin("hud_pill_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="hpill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFD"/>
      <stop offset="68%" stop-color="#FFF8EA"/>
      <stop offset="100%" stop-color="#F6E6CA"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="{{h*0.46}}" fill="#C29460" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.45}}" fill="url(#hpill)" stroke="#5C341A" stroke-width="2.8"/>
  <path d="M 18,6.5 L {{w-18}},6.5" stroke="#FFFFFF" stroke-width="2.2" stroke-linecap="round" opacity="0.90"/>
</svg>
"""))

    # 43-44. Circular Tool Wheel Nodes — IDLE & ACTIVE (CRISP #5C341A 3.0px outline!)
    created.append(write_skin("wheel_node_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="wn-i" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFD"/>
      <stop offset="72%" stop-color="#FFF7E8"/>
      <stop offset="100%" stop-color="#F4E2C4"/>
    </linearGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.54}}" r="{{w*0.44}}" fill="#BE9260" stroke="#5C341A" stroke-width="3.0"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.49}}" r="{{w*0.44}}" fill="url(#wn-i)" stroke="#5C341A" stroke-width="3.0"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.49}}" r="{{w*0.38}}" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.86"/>
</svg>
"""))

    created.append(write_skin("wheel_node_active.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="wn-a" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFBE0"/>
      <stop offset="52%" stop-color="#FFE684"/>
      <stop offset="100%" stop-color="#FBC638"/>
    </linearGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.54}}" r="{{w*0.44}}" fill="#C68410" stroke="#5C341A" stroke-width="3.2"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.49}}" r="{{w*0.44}}" fill="url(#wn-a)" stroke="#5C341A" stroke-width="3.2"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.49}}" r="{{w*0.38}}" fill="none" stroke="#FFFFFF" stroke-width="2.4" opacity="0.90"/>
</svg>
"""))

    # 45-47. Life / Home Status Meter Fills (Energy Sakura / Hunger Honey / Mood Aqua — crisp outlines!)
    created.append(write_skin("stat_fill_energy.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sf-e" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFB6D2"/>
      <stop offset="100%" stop-color="#FF78AC"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="{{h*0.48}}" fill="url(#sf-e)" stroke="#A22C5C" stroke-width="1.8"/>
  <rect x="8" y="3.5" width="{{w-16}}" height="4.5" rx="2.2" fill="#FFEAF2" opacity="0.72"/>
</svg>
"""))

    created.append(write_skin("stat_fill_hunger.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sf-h" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE878"/>
      <stop offset="100%" stop-color="#F8BA28"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="{{h*0.48}}" fill="url(#sf-h)" stroke="#A46808" stroke-width="1.8"/>
  <rect x="8" y="3.5" width="{{w-16}}" height="4.5" rx="2.2" fill="#FFFBE0" opacity="0.76"/>
</svg>
"""))

    created.append(write_skin("stat_fill_mood.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sf-m" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#76F0FA"/>
      <stop offset="100%" stop-color="#2ACCE2"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="{{h*0.48}}" fill="url(#sf-m)" stroke="#08728C" stroke-width="1.8"/>
  <rect x="8" y="3.5" width="{{w-16}}" height="4.5" rx="2.2" fill="#E0FDFF" opacity="0.74"/>
</svg>
"""))

    # 48. Narrow Vertical Wood Board (Title Card & Home/Life Drawer — clean corner ropes only, no stray center ropes!)
    created.append(write_skin("title_wood_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cedar-v" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFC682"/>
      <stop offset="18%" stop-color="#EBA45C"/>
      <stop offset="82%" stop-color="#D28440"/>
      <stop offset="100%" stop-color="#B66024"/>
    </linearGradient>
    <linearGradient id="parch-v" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF7"/>
      <stop offset="62%" stop-color="#FFF6E6"/>
      <stop offset="100%" stop-color="#FAECD0"/>
    </linearGradient>
    <linearGradient id="ocean-v" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#AEF0FA" stop-opacity="0.72"/>
      <stop offset="50%" stop-color="#60D4EA" stop-opacity="0.92"/>
      <stop offset="100%" stop-color="#30B4D2" stop-opacity="0.98"/>
    </linearGradient>
    <clipPath id="cav-v">
      <rect x="24" y="24" width="{{w-48}}" height="{{h-48}}" rx="18"/>
    </clipPath>
  </defs>
  <rect x="8" y="13" width="{{w-14}}" height="{{h-13}}" rx="26" fill="#2B180B" opacity="0.26"/>
  <rect x="4" y="10" width="{{w-8}}" height="{{h-12}}" rx="24" fill="#A04C1A" stroke="#5C341A" stroke-width="3.6"/>
  <rect x="4" y="4" width="{{w-8}}" height="{{h-16}}" rx="24" fill="url(#cedar-v)" stroke="#5C341A" stroke-width="3.6"/>
  <path d="M 28,9 L {{w-28}},9" stroke="#FFE0AC" stroke-width="3.2" stroke-linecap="round" opacity="0.88"/>
  <rect x="22" y="22" width="{{w-44}}" height="{{h-44}}" rx="20" fill="#9A5828" stroke="#5C341A" stroke-width="2.8"/>
  <g clip-path="url(#cav-v)">
    <rect x="24" y="24" width="{{w-48}}" height="{{h-48}}" fill="url(#parch-v)"/>
    <path d="M 24,{{h-62}} Q {{w*0.35}},{{h-78}} {{w*0.65}},{{h-60}} T {{w-24}},{{h-64}} L {{w-24}},{{h-24}} L 24,{{h-24}} Z" fill="url(#ocean-v)"/>
    <path d="M 52,{{h-54}} Q {{w*0.35}},{{h-64}} {{w*0.65}},{{h-52}}" fill="none" stroke="#FFFFFF" stroke-width="3.0" stroke-linecap="round" opacity="0.88"/>
  </g>
  <rect x="24" y="24" width="{{w-48}}" height="{{h-48}}" rx="18" fill="none" stroke="#5C341A" stroke-width="2.8"/>
</svg>
"""))

    return created


def main() -> int:
    skins = build_all_skins()
    print(f"Generated {len(skins)} parametric CraftSVG skins in {SKINS_DIR}")
    failed = 0
    for p in skins:
        size_kb = p.stat().st_size / 1024.0
        res = subprocess.run(
            [str(CRAFT_STUDIO), "svg", "validate", "--in", str(p)],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        ok = (res.returncode == 0) and (size_kb < 16.0)
        if not ok:
            failed += 1
            print(f"  [FAIL] {p.name} ({size_kb:.2f} KiB): {res.stdout.strip()} {res.stderr.strip()}")
    if failed:
        print(f"ERROR: {failed} SVG skin(s) failed validation!")
        return 1
    print(f"ALL {len(skins)}/{len(skins)} CraftSVG skins PASSED 0-warning validation (<16 KiB)!")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
