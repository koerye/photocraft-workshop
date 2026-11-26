#!/usr/bin/env python3
"""
Generate & validate the complete Peach Island Storybook UI Parametric CraftSVG Skin Kit
for Case 009 (`cases/009_peach_island_storybook_ui/svg_kit/skins/`).

100% calibrated to Reference Image 2 (`晴日手账 · 海岛委托`) craft grammar:
- Unified warm storybook espresso comic ink outline (`#5C341A`, 2.5–3.5px) on every shape
- Hand-carved cedar wood-plank outer board with plank joints, woodgrain curves, sunlit bevel,
  chunky 4-corner hemp-rope lashings, top-left golden straw thatch eave, and soft ocean-wave footer strip
- Hand-torn ivory parchment storybook page with scalloped/notched bottom edges & soft warm speckles
- Glossy 2.5D ocean-teal (`#18A4B8` -> `#0D7A90`), honey-gold (`#FFD354` -> `#E89B20`),
  forest-leaf (`#4EC03F` -> `#2B8A2E`), and coral-red (`#EC5542` -> `#C53123`) interactive controls
- Dedicated thin progress bar templates, peach portrait frame, storybook speech bubbles,
  tactile quill input strip, and warm wooden voice toggle.
"""

from __future__ import annotations

from pathlib import Path
import subprocess
import sys

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
CASE_DIR = ROOT / "cases" / "009_peach_island_storybook_ui"
SKINS_DIR = CASE_DIR / "svg_kit" / "skins"
CRAFT_STUDIO = ROOT / "craft-studio" / "target" / "release" / "craft-studio.exe"

SKINS_DIR.mkdir(parents=True, exist_ok=True)


def write_skin(name: str, svg: str) -> Path:
    path = SKINS_DIR / name
    path.write_text(svg.strip() + "\n", encoding="utf-8")
    return path


def build_all_skins() -> list[Path]:
    created: list[Path] = []

    # 1. Master Storybook Cedar Wood-Plank Board Frame (with hemp-rope lashings & ocean wave base!)
    created.append(write_skin("storybook_wood_frame.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cedar-outer" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FCB874"/>
      <stop offset="16%" stop-color="#E29B58"/>
      <stop offset="82%" stop-color="#C87A3B"/>
      <stop offset="100%" stop-color="#AE5620"/>
    </linearGradient>
    <linearGradient id="parchment-cav" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF9EC"/>
      <stop offset="55%" stop-color="#FDF2DC"/>
      <stop offset="100%" stop-color="#F6E5C5"/>
    </linearGradient>
    <linearGradient id="ocean-strip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#9BE2EE" stop-opacity="0.65"/>
      <stop offset="50%" stop-color="#5AC4DA" stop-opacity="0.88"/>
      <stop offset="100%" stop-color="#35A2BE" stop-opacity="0.96"/>
    </linearGradient>
    <linearGradient id="rope-grad" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#F5D9A6"/>
      <stop offset="52%" stop-color="#D8AA6B"/>
      <stop offset="100%" stop-color="#A6743D"/>
    </linearGradient>
    <clipPath id="inner-cav-clip">
      <rect x="26" y="26" width="{{w-52}}" height="{{h-52}}" rx="18"/>
    </clipPath>
  </defs>

  <!-- Grounded soft ambient drop shadow -->
  <rect x="10" y="14" width="{{w-16}}" height="{{h-14}}" rx="28" fill="#1D120A" opacity="0.34"/>

  <!-- 2.5D Bottom cedar thickness lip (Rust OKLCH wood-cedar shade_oklch) -->
  <rect x="4" y="10" width="{{w-8}}" height="{{h-12}}" rx="26" fill="#984516" stroke="#5C341A" stroke-width="3.5"/>

  <!-- Main hand-carved cedar wood board -->
  <rect x="4" y="4" width="{{w-8}}" height="{{h-16}}" rx="26" fill="url(#cedar-outer)" stroke="#5C341A" stroke-width="3.5"/>

  <!-- Sunlit top & left wood bevel highlight -->
  <path d="M 30,9 L {{w-30}},9" stroke="#F4BE82" stroke-width="3.2" stroke-linecap="round" opacity="0.78"/>
  <path d="M 9,30 L 9,{{h-40}}" stroke="#EBAD6C" stroke-width="2.4" stroke-linecap="round" opacity="0.55"/>

  <!-- Subtle hand-drawn wood plank seams & warm grain strokes -->
  <line x1="250" y1="5" x2="250" y2="26" stroke="#6E3B19" stroke-width="2.2" opacity="0.65"/>
  <line x1="{{w-250}}" y1="5" x2="{{w-250}}" y2="26" stroke="#6E3B19" stroke-width="2.2" opacity="0.65"/>
  <line x1="340" y1="{{h-28}}" x2="340" y2="{{h-12}}" stroke="#6E3B19" stroke-width="2.2" opacity="0.65"/>
  <line x1="{{w-340}}" y1="{{h-28}}" x2="{{w-340}}" y2="{{h-12}}" stroke="#6E3B19" stroke-width="2.2" opacity="0.65"/>
  <path d="M 62,15 Q 140,12 215,16" fill="none" stroke="#8F4F23" stroke-width="1.6" stroke-linecap="round" opacity="0.5"/>
  <path d="M {{w-215}},15 Q {{w-140}},18 {{w-62}},14" fill="none" stroke="#8F4F23" stroke-width="1.6" stroke-linecap="round" opacity="0.5"/>
  <path d="M 15,140 Q 12,240 16,350" fill="none" stroke="#8F4F23" stroke-width="1.6" stroke-linecap="round" opacity="0.45"/>
  <path d="M {{w-15}},170 Q {{w-12}},280 {{w-16}},390" fill="none" stroke="#8F4F23" stroke-width="1.6" stroke-linecap="round" opacity="0.45"/>

  <!-- Recessed warm cream parchment cavity -->
  <rect x="24" y="24" width="{{w-48}}" height="{{h-48}}" rx="20" fill="#8C4E22" stroke="#5C341A" stroke-width="2.8"/>
  <g clip-path="url(#inner-cav-clip)">
    <rect x="26" y="26" width="{{w-52}}" height="{{h-52}}" fill="url(#parchment-cav)"/>
    <!-- Subtle top wood-beam cast shadow onto parchment -->
    <rect x="26" y="26" width="{{w-52}}" height="16" fill="#B5753C" opacity="0.16"/>
    <!-- Subtle sunlit cream glow in upper-left -->
    <ellipse cx="260" cy="180" rx="280" ry="180" fill="#FFFDF6" opacity="0.52"/>
    <!-- Decorative coastal ocean wave band peeking at very bottom (signature Image 2 detail!) -->
    <path d="M 26,{{h-64}} Q 140,{{h-80}} 260,{{h-62}} T 510,{{h-66}} T 760,{{h-60}} T 1010,{{h-68}} L {{w-26}},{{h-62}} L {{w-26}},{{h-26}} L 26,{{h-26}} Z" fill="url(#ocean-strip)"/>
    <path d="M 26,{{h-54}} Q 160,{{h-68}} 300,{{h-52}} T 590,{{h-55}} T 880,{{h-50}} L {{w-26}},{{h-54}} L {{w-26}},{{h-26}} L 26,{{h-26}} Z" fill="#BCECF5" opacity="0.48"/>
    <path d="M 76,{{h-56}} Q 130,{{h-65}} 195,{{h-55}}" fill="none" stroke="#FFFFFF" stroke-width="3" stroke-linecap="round" opacity="0.82"/>
    <path d="M 390,{{h-53}} Q 455,{{h-62}} 520,{{h-52}}" fill="none" stroke="#FFFFFF" stroke-width="2.6" stroke-linecap="round" opacity="0.78"/>
  </g>
  <!-- Crisp inner recessed frame ink stroke -->
  <rect x="26" y="26" width="{{w-52}}" height="{{h-52}}" rx="18" fill="none" stroke="#5C341A" stroke-width="2.5"/>

  <!-- Top-left & Top-right Twin Hemp Rope Lashings (wrapping upper beam like Image 2!) -->
  <g stroke="#5C341A" stroke-width="2.4" stroke-linejoin="round">
    <!-- Left-center rope wrap -->
    <rect x="284" y="1" width="14" height="31" rx="6" fill="url(#rope-grad)"/>
    <rect x="296" y="1" width="13" height="31" rx="6" fill="url(#rope-grad)"/>
    <path d="M 288,30 Q 290,46 284,54" fill="none" stroke="#D8AA6B" stroke-width="6.5" stroke-linecap="round"/>
    <path d="M 288,30 Q 290,46 284,54" fill="none" stroke="#5C341A" stroke-width="2.2" stroke-linecap="round"/>
    <!-- Right-center rope wrap -->
    <rect x="{{w-310}}" y="1" width="13" height="31" rx="6" fill="url(#rope-grad)"/>
    <rect x="{{w-298}}" y="1" width="14" height="31" rx="6" fill="url(#rope-grad)"/>
    <path d="M {{w-290}},30 Q {{w-292}},44 {{w-286}},52" fill="none" stroke="#D8AA6B" stroke-width="6.5" stroke-linecap="round"/>
    <path d="M {{w-290}},30 Q {{w-292}},44 {{w-286}},52" fill="none" stroke="#5C341A" stroke-width="2.2" stroke-linecap="round"/>
    <!-- Outer corner rope bands (TR, BL, BR) -->
    <rect x="{{w-42}}" y="20" width="38" height="11" rx="5" fill="url(#rope-grad)" transform="rotate(35 {{w-24}} 26)"/>
    <rect x="6" y="{{h-38}}" width="36" height="11" rx="5" fill="url(#rope-grad)" transform="rotate(38 24 {{h-32}})"/>
    <rect x="{{w-42}}" y="{{h-38}}" width="36" height="11" rx="5" fill="url(#rope-grad)" transform="rotate(-38 {{w-24}} {{h-32}})"/>
  </g>
</svg>
"""))

    # 2. Golden Straw Thatch Roof Eave Overhang (top-left corner signature of Image 2!)
    created.append(write_skin("thatch_roof_eave.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="straw-top" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE68C"/>
      <stop offset="48%" stop-color="#F6C34C"/>
      <stop offset="100%" stop-color="#D99028"/>
    </linearGradient>
    <linearGradient id="straw-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#D48822"/>
      <stop offset="100%" stop-color="#A65E18"/>
    </linearGradient>
  </defs>
  <!-- Cast shadow onto cedar board -->
  <path d="M 10,{{h-8}} L {{w-6}},{{h-14}} L {{w-16}},{{h-2}} L 16,{{h-1}} Z" fill="#4A240D" opacity="0.34"/>
  <!-- Chunky lower straw overhang lip -->
  <path d="M 10,{{h-16}} L 32,{{h-10}} L 56,{{h-16}} L 84,{{h-9}} L 112,{{h-15}} L 144,{{h-9}} L 176,{{h-15}} L 208,{{h-10}} L {{w-8}},{{h-18}} L {{w-14}},{{h-26}} L 16,{{h-24}} Z"
        fill="url(#straw-lip)" stroke="#5C341A" stroke-width="3" stroke-linejoin="round"/>
  <!-- Main sloped straw roof bundle -->
  <path d="M 38,10 Q {{w*0.5}},4 {{w-26}},18 L {{w-6}},{{h-22}} L {{w-28}},{{h-16}} L {{w-54}},{{h-22}} L {{w-84}},{{h-15}} L {{w-116}},{{h-22}} L {{w-148}},{{h-15}} L {{w-180}},{{h-22}} L 34,{{h-15}} L 8,{{h-22}} Z"
        fill="url(#straw-top)" stroke="#5C341A" stroke-width="3.2" stroke-linejoin="round"/>
  <!-- Hand-drawn straw bundle flutes -->
  <g stroke="#B8711D" stroke-width="2.2" stroke-linecap="round" opacity="0.82">
    <line x1="56" y1="14" x2="36" y2="{{h-20}}"/>
    <line x1="86" y1="13" x2="70" y2="{{h-18}}"/>
    <line x1="118" y1="13" x2="108" y2="{{h-19}}"/>
    <line x1="150" y1="15" x2="146" y2="{{h-18}}"/>
    <line x1="180" y1="17" x2="184" y2="{{h-19}}"/>
    <line x1="208" y1="20" x2="216" y2="{{h-20}}"/>
  </g>
  <!-- Sunlit golden highlight streaks -->
  <path d="M 48,17 Q 108,12 186,20" fill="none" stroke="#FFF4BE" stroke-width="3" stroke-linecap="round" opacity="0.82"/>
</svg>
"""))

    # 3. Carved Storybook Cedar Title Plaque (straddling top center of wooden board!)
    created.append(write_skin("wood_title_plaque.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="plaque-wood" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FBB771"/>
      <stop offset="28%" stop-color="#E19A55"/>
      <stop offset="82%" stop-color="#C77938"/>
      <stop offset="100%" stop-color="#AD541C"/>
    </linearGradient>
    <linearGradient id="plaque-inlay" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#E19A55"/>
      <stop offset="100%" stop-color="#C77938"/>
    </linearGradient>
    <linearGradient id="leaf-g" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#76CF4E"/>
      <stop offset="100%" stop-color="#3A9632"/>
    </linearGradient>
  </defs>

  <!-- Subtle leaf tufts peeking behind left & right edges -->
  <path d="M 18,30 Q 2,14 22,6 Q 44,12 46,30 Z" fill="url(#leaf-g)" stroke="#5C341A" stroke-width="2.6"/>
  <path d="M {{w-18}},30 Q {{w-2}},14 {{w-22}},6 Q {{w-44}},12 {{w-46}},30 Z" fill="url(#leaf-g)" stroke="#5C341A" stroke-width="2.6"/>

  <!-- Grounded cast shadow -->
  <path d="M 28,22 Q {{w*0.5}},12 {{w-28}},22 Q {{w-12}},{{h*0.56}} {{w-28}},{{h-2}} Q {{w*0.5}},{{h-10}} 28,{{h-2}} Q 12,{{h*0.56}} 28,22 Z"
        fill="#2C1406" opacity="0.34"/>

  <!-- 2.5D Bottom carved wood thickness (Rust OKLCH wood-cedar) -->
  <path d="M 24,18 Q {{w*0.5}},8 {{w-24}},18 Q {{w-8}},{{h*0.55}} {{w-24}},{{h-5}} Q {{w*0.5}},{{h-13}} 24,{{h-5}} Q 8,{{h*0.55}} 24,18 Z"
        fill="#964314" stroke="#5C341A" stroke-width="3.5" stroke-linejoin="round"/>

  <!-- Main gently arched hand-carved cedar signboard -->
  <path d="M 24,13 Q {{w*0.5}},3 {{w-24}},13 Q {{w-8}},{{h*0.50}} {{w-24}},{{h-11}} Q {{w*0.5}},{{h-19}} 24,{{h-11}} Q 8,{{h*0.50}} 24,13 Z"
        fill="url(#plaque-wood)" stroke="#5C341A" stroke-width="3.5" stroke-linejoin="round"/>

  <!-- Inner carved warm inset channel -->
  <path d="M 38,20 Q {{w*0.5}},12 {{w-38}},20 Q {{w-24}},{{h*0.50}} {{w-38}},{{h-18}} Q {{w*0.5}},{{h-25}} 38,{{h-18}} Q 24,{{h*0.50}} 38,20 Z"
        fill="url(#plaque-inlay)" stroke="#7D4118" stroke-width="1.8" opacity="0.88"/>

  <!-- Sunlit upper carved rim highlight -->
  <path d="M 36,15 Q {{w*0.5}},6 {{w-36}},15" fill="none" stroke="#F8CB8B" stroke-width="3.2" stroke-linecap="round" opacity="0.84"/>

  <!-- Carved wood corner pegs -->
  <circle cx="34" cy="{{h*0.48}}" r="4.5" fill="#F2C07A" stroke="#5C341A" stroke-width="2"/>
  <circle cx="{{w-34}}" cy="{{h*0.48}}" r="4.5" fill="#F2C07A" stroke="#5C341A" stroke-width="2"/>

  <!-- Signature small wave curl crest centered at bottom edge (from Image 2!) -->
  <path d="M {{w*0.5-30}},{{h-12}} Q {{w*0.5-10}},{{h-26}} {{w*0.5+6}},{{h-13}} Q {{w*0.5+18}},{{h-20}} {{w*0.5+30}},{{h-11}} Q {{w*0.5}},{{h-3}} {{w*0.5-30}},{{h-12}} Z"
        fill="#53CBE0" stroke="#5C341A" stroke-width="2.4" stroke-linejoin="round"/>
  <path d="M {{w*0.5-18}},{{h-14}} Q {{w*0.5-4}},{{h-20}} {{w*0.5+10}},{{h-13}}" fill="none" stroke="#E9FAFD" stroke-width="2.2" stroke-linecap="round"/>
</svg>
"""))

    # 4. Hand-Torn Ivory Storybook Detail Page (Right-hand journal / conversation sheet!)
    created.append(write_skin("torn_parchment_page.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="page-paper" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFCF5"/>
      <stop offset="68%" stop-color="#FFF8EA"/>
      <stop offset="100%" stop-color="#F9ECCF"/>
    </linearGradient>
    <linearGradient id="page-water" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#C8F0F8" stop-opacity="0"/>
      <stop offset="100%" stop-color="#89D9EC" stop-opacity="0.28"/>
    </linearGradient>
  </defs>

  <!-- Soft warm paper drop shadow -->
  <path d="M 18,12 L {{w-18}},12 Q {{w-4}},12 {{w-4}},26 L {{w-5}},{{h-20}} Q {{w-5}},{{h-5}} {{w-20}},{{h-6}}
           Q {{w*0.78}},{{h-2}} {{w*0.62}},{{h-7}} Q {{w*0.44}},{{h-2}} {{w*0.26}},{{h-8}} Q 48,{{h-3}} 20,{{h-7}}
           Q 6,{{h-8}} 7,{{h-24}} L 6,26 Q 6,12 18,12 Z"
        fill="#9A6633" opacity="0.22"/>

  <!-- Main organic hand-torn storybook paper sheet -->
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
        fill="url(#page-paper)" stroke="#D9B684" stroke-width="2.4" stroke-linejoin="round"/>

  <!-- Subtle sunlit ivory top sheen & delicate paper fiber flecks -->
  <path d="M 22,10 L {{w-24}},10" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round" opacity="0.9"/>
  <circle cx="48" cy="36" r="2.2" fill="#E3C498" opacity="0.42"/>
  <circle cx="{{w-44}}" cy="112" r="2.6" fill="#E3C498" opacity="0.36"/>
  <circle cx="34" cy="{{h-128}}" r="2.0" fill="#E3C498" opacity="0.4"/>
  <circle cx="{{w-38}}" cy="{{h-92}}" r="2.4" fill="#E3C498" opacity="0.38"/>

  <!-- Faint watercolor coastal mist along lower margin -->
  <path d="M 14,{{h-74}} Q {{w*0.28}},{{h-92}} {{w*0.54}},{{h-70}} T {{w-14}},{{h-78}} L {{w-14}},{{h-16}} L 14,{{h-16}} Z"
        fill="url(#page-water)"/>
</svg>
"""))

    # 5. Filter Tab Pill — ACTIVE (Sunlit Glossy Ocean-Teal 2.5D pill, Rust OKLCH V3a!)
    created.append(write_skin("tab_pill_active.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="teal-tab" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#51DFEE"/>
      <stop offset="46%" stop-color="#22C3D6"/>
      <stop offset="100%" stop-color="#00A2B9"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="{{h*0.44}}" fill="#00809B" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.42}}" fill="url(#teal-tab)" stroke="#5C341A" stroke-width="2.8"/>
  <rect x="14" y="6.5" width="{{w-28}}" height="7" rx="3.5" fill="#C4FAFF" opacity="0.52"/>
</svg>
"""))

    # 6. Filter Tab Pill — IDLE (Warm Sunlit Cream 2.5D pill!)
    created.append(write_skin("tab_pill_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cream-tab" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFBF0"/>
      <stop offset="68%" stop-color="#F7E8CC"/>
      <stop offset="100%" stop-color="#E7CEAA"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="{{h*0.44}}" fill="#BA9364" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.42}}" fill="url(#cream-tab)" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="14" y="6" width="{{w-28}}" height="6" rx="3" fill="#FFFFFF" opacity="0.72"/>
</svg>
"""))

    # 7. Coral Notification Dot (for `可领奖 1`)
    created.append(write_skin("notif_dot_coral.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <circle cx="{{w*0.5}}" cy="{{h*0.5}}" r="{{w*0.42}}" fill="#E84B3C" stroke="#5C341A" stroke-width="2.4"/>
  <circle cx="{{w*0.38}}" cy="{{h*0.36}}" r="{{w*0.14}}" fill="#FFC4BA" opacity="0.88"/>
</svg>
"""))

    # 8. Warm Section Ribbon Banner (`今日手账目录`, `完成奖励`, `聊点什么好呢`)
    created.append(write_skin("ribbon_banner_warm.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rib-warm" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#FAD496"/>
      <stop offset="60%" stop-color="#F6C87E"/>
      <stop offset="100%" stop-color="#EBB462"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-7}}" rx="{{h*0.44}}" fill="#BD8644" stroke="#7A4920" stroke-width="2"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="{{h*0.44}}" fill="url(#rib-warm)" stroke="#7A4920" stroke-width="2"/>
  <path d="M 14,6 L {{w-14}},6" stroke="#FFF4DC" stroke-width="2" stroke-linecap="round" opacity="0.75"/>
</svg>
"""))

    # 9. Leaf Section Ribbon Banner (`手账清单`)
    created.append(write_skin("ribbon_banner_leaf.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rib-leaf" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#F9DF9F"/>
      <stop offset="100%" stop-color="#F0C873"/>
    </linearGradient>
  </defs>
  <rect x="10" y="5" width="{{w-12}}" height="{{h-7}}" rx="{{h*0.44}}" fill="#BF8A44" stroke="#7A4920" stroke-width="2"/>
  <rect x="10" y="2" width="{{w-12}}" height="{{h-7}}" rx="{{h*0.44}}" fill="url(#rib-leaf)" stroke="#7A4920" stroke-width="2"/>
  <!-- Little storybook twin leaf sprout on left -->
  <path d="M 16,{{h*0.54}} Q 2,{{h*0.20}} 8,4 Q 24,10 22,{{h*0.48}} Z" fill="#68C842" stroke="#5C341A" stroke-width="2"/>
  <path d="M 19,{{h*0.62}} Q 3,{{h*0.66}} 7,{{h-4}} Q 22,{{h-4}} 23,{{h*0.58}} Z" fill="#4DA632" stroke="#5C341A" stroke-width="2"/>
</svg>
"""))

    # 10. Quest / Topic List Card — SELECTED (Warm Butter-Gold Sunlit Glow!)
    created.append(write_skin("quest_card_selected.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="qsel-fill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFBE0"/>
      <stop offset="52%" stop-color="#FFF1B6"/>
      <stop offset="100%" stop-color="#FDE391"/>
    </linearGradient>
  </defs>
  <!-- Warm amber glow outer halo -->
  <rect x="1" y="2" width="{{w-2}}" height="{{h-2}}" rx="18" fill="#F2B138" opacity="0.32"/>
  <!-- 2.5D bottom amber thickness -->
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="16" fill="#C97F1E" stroke="#854916" stroke-width="2.6"/>
  <!-- Main sunlit butter-gold card -->
  <rect x="3" y="3" width="{{w-6}}" height="{{h-10}}" rx="16" fill="url(#qsel-fill)" stroke="#9A5618" stroke-width="2.8"/>
  <!-- Inner warm crisp rim -->
  <rect x="7" y="7" width="{{w-14}}" height="{{h-18}}" rx="12" fill="none" stroke="#FFFDF2" stroke-width="2" opacity="0.88"/>
</svg>
"""))

    # 11. Quest / Topic List Card — IDLE (Warm Cream Parchment 2.5D Card!)
    created.append(write_skin("quest_card_idle.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="qidle-fill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDFA"/>
      <stop offset="72%" stop-color="#FCF3E2"/>
      <stop offset="100%" stop-color="#F4E3C8"/>
    </linearGradient>
  </defs>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="16" fill="#C9A87E" stroke="#A67E52" stroke-width="2"/>
  <rect x="3" y="3" width="{{w-6}}" height="{{h-10}}" rx="16" fill="url(#qidle-fill)" stroke="#B88E5E" stroke-width="2.2"/>
  <path d="M 18,7 L {{w-18}},7" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" opacity="0.88"/>
</svg>
"""))

    # 12. Status Badge Pill — Sunlit Ocean Teal (`0/1`, `0/3`, `2/3`, Rust OKLCH V3a!)
    created.append(write_skin("pill_teal_badge.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="badge-teal" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#51D3DE"/>
      <stop offset="100%" stop-color="#26B7C6"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="3" width="{{w-3}}" height="{{h-4}}" rx="{{h*0.46}}" fill="#00758C"/>
  <rect x="1.5" y="1" width="{{w-3}}" height="{{h-5}}" rx="{{h*0.46}}" fill="url(#badge-teal)" stroke="#00758C" stroke-width="1.6"/>
  <path d="M 10,4.5 L {{w-10}},4.5" stroke="#C8FAFF" stroke-width="1.8" stroke-linecap="round" opacity="0.52"/>
</svg>
"""))

    # 12b. Status Badge Pill — Sunlit Sky Blue (`进行中`, Rust OKLCH V3a!)
    created.append(write_skin("pill_blue_badge.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="badge-blue" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#6FD3FF"/>
      <stop offset="100%" stop-color="#3CB8EC"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="3" width="{{w-3}}" height="{{h-4}}" rx="{{h*0.46}}" fill="#0078AB"/>
  <rect x="1.5" y="1" width="{{w-3}}" height="{{h-5}}" rx="{{h*0.46}}" fill="url(#badge-blue)" stroke="#0078AB" stroke-width="1.6"/>
  <path d="M 10,4.5 L {{w-10}},4.5" stroke="#D8F4FF" stroke-width="1.8" stroke-linecap="round" opacity="0.54"/>
</svg>
"""))

    # 13. Status Badge Pill — Sunlit Leaf Green (`✓ 已完成`, Rust OKLCH V3a!)
    created.append(write_skin("pill_green_done.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="badge-green" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A1EB65"/>
      <stop offset="100%" stop-color="#7ED04C"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="3" width="{{w-3}}" height="{{h-4}}" rx="{{h*0.46}}" fill="#00961E"/>
  <rect x="1.5" y="1" width="{{w-3}}" height="{{h-5}}" rx="{{h*0.46}}" fill="url(#badge-green)" stroke="#00961E" stroke-width="1.6"/>
  <path d="M 10,4.5 L {{w-10}},4.5" stroke="#E4FFC8" stroke-width="1.8" stroke-linecap="round" opacity="0.56"/>
</svg>
"""))

    # 14. Checklist Row Strip (`手账清单` individual objective rows)
    created.append(write_skin("checklist_row_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1.5" y="2" width="{{w-3}}" height="{{h-4}}" rx="12" fill="#F9EEDB" stroke="#DEC299" stroke-width="1.8"/>
  <path d="M 14,5 L {{w-14}},5" stroke="#FFFFFF" stroke-width="1.6" stroke-linecap="round" opacity="0.65"/>
</svg>
"""))

    # 15. Dedicated Thin Progress Bar Track (Sunlit Sand-Cream Trough for Hybrid V1 dark-ink legibility across 0..100%!)
    created.append(write_skin("progress_track_wood.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="prog-trough" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#DFC6A2"/>
      <stop offset="50%" stop-color="#EBD6B7"/>
      <stop offset="100%" stop-color="#F2E2C6"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="{{h*0.46}}" fill="url(#prog-trough)" stroke="#7A4C26" stroke-width="2.2"/>
  <rect x="5" y="5" width="{{w-10}}" height="3.5" rx="1.8" fill="#B58E62" opacity="0.28"/>
</svg>
"""))

    # 16. Dedicated Thin Progress Bar Fill (Sunlit Lush Leaf-Green, Rust OKLCH V3a!)
    created.append(write_skin("progress_fill_leaf.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="prog-leaf" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#B5EE52"/>
      <stop offset="48%" stop-color="#94D333"/>
      <stop offset="100%" stop-color="#70B500"/>
    </linearGradient>
  </defs>
  <rect x="1" y="1" width="{{w-2}}" height="{{h-2}}" rx="{{h*0.48}}" fill="url(#prog-leaf)" stroke="#4B9600" stroke-width="1.6"/>
  <rect x="8" y="3.5" width="{{w-16}}" height="5" rx="2.5" fill="#ECFFC2" opacity="0.64"/>
</svg>
"""))

    # 17. Reward Item Slot — Warm Gold (`种子袋`)
    created.append(write_skin("reward_slot_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rslot-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFBE4"/>
      <stop offset="100%" stop-color="#FCE498"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="18" fill="#C78A2C" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="18" fill="url(#rslot-g)" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="8" y="7" width="{{w-16}}" height="{{h-18}}" rx="13" fill="none" stroke="#FFFFFF" stroke-width="2" opacity="0.72"/>
</svg>
"""))

    # 18. Reward Item Slot — Coastal Sky Teal (`海岛鲜奶`)
    created.append(write_skin("reward_slot_teal.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rslot-t" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F0FCFF"/>
      <stop offset="100%" stop-color="#BCE9F5"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="18" fill="#5CA2B8" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="18" fill="url(#rslot-t)" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="8" y="7" width="{{w-16}}" height="{{h-18}}" rx="13" fill="none" stroke="#FFFFFF" stroke-width="2" opacity="0.78"/>
</svg>
"""))

    # 19. Reward Item Slot — Soft Peach-Lavender (`海景木窗`)
    created.append(write_skin("reward_slot_lavender.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rslot-l" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FAF4FF"/>
      <stop offset="100%" stop-color="#DFC8F2"/>
    </linearGradient>
  </defs>
  <rect x="3" y="6" width="{{w-6}}" height="{{h-8}}" rx="18" fill="#9A7CB5" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-9}}" rx="18" fill="url(#rslot-l)" stroke="#5C341A" stroke-width="2.6"/>
  <rect x="8" y="7" width="{{w-16}}" height="{{h-18}}" rx="13" fill="none" stroke="#FFFFFF" stroke-width="2" opacity="0.75"/>
</svg>
"""))

    # 20. Secondary 2.5D Glossy CTA Button — Sunlit Ocean Teal (`取消追踪` / `歇一会`, Rust OKLCH V3a!)
    created.append(write_skin("cta_btn_teal.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cta-t" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#4BDDEE"/>
      <stop offset="46%" stop-color="#16C1D6"/>
      <stop offset="100%" stop-color="#00A0B8"/>
    </linearGradient>
  </defs>
  <!-- Drop shadow -->
  <rect x="4" y="9" width="{{w-8}}" height="{{h-10}}" rx="{{h*0.44}}" fill="#2C160A" opacity="0.28"/>
  <!-- Chunky 2.5D bottom lip (Rust OKLCH cool sapphire shift +11.66deg) -->
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.44}}" fill="#007E9A" stroke="#5C341A" stroke-width="3"/>
  <!-- Main glossy body -->
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-10}}" rx="{{h*0.43}}" fill="url(#cta-t)" stroke="#5C341A" stroke-width="3"/>
  <!-- Crisp top specular highlight pill -->
  <rect x="16" y="7" width="{{w-32}}" height="8" rx="4" fill="#C4FAFF" opacity="0.55"/>
</svg>
"""))

    # 21. Primary 2.5D Glossy CTA Button — Sunlit Honey Gold (`前往木工台` / `发送心意`, Rust OKLCH V3a!)
    created.append(write_skin("cta_btn_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cta-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF4D1"/>
      <stop offset="48%" stop-color="#FCD54A"/>
      <stop offset="100%" stop-color="#E3B300"/>
    </linearGradient>
  </defs>
  <rect x="4" y="9" width="{{w-8}}" height="{{h-10}}" rx="{{h*0.44}}" fill="#2C160A" opacity="0.28"/>
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="{{h*0.44}}" fill="#C59100" stroke="#5C341A" stroke-width="3"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-10}}" rx="{{h*0.43}}" fill="url(#cta-g)" stroke="#5C341A" stroke-width="3"/>
  <rect x="16" y="7" width="{{w-32}}" height="8" rx="4" fill="#FFFBE0" opacity="0.74"/>
</svg>
"""))

    # 22. Glossy Coral Close [×] Badge (straddling top-right of wood frame!)
    created.append(write_skin("close_btn_coral.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="coral-x" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FF7664"/>
      <stop offset="50%" stop-color="#E84B3C"/>
      <stop offset="100%" stop-color="#C22D21"/>
    </linearGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.54}}" r="{{w*0.43}}" fill="#2E120A" opacity="0.32"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.50}}" r="{{w*0.43}}" fill="#FFF8EC" stroke="#5C341A" stroke-width="3.2"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.50}}" r="{{w*0.35}}" fill="url(#coral-x)" stroke="#5C341A" stroke-width="2.2"/>
  <ellipse cx="{{w*0.44}}" cy="{{h*0.32}}" rx="{{w*0.16}}" ry="{{h*0.09}}" fill="#FFD1C9" opacity="0.65"/>
  <path d="M {{w*0.36}},{{h*0.36}} L {{w*0.64}},{{h*0.64}} M {{w*0.64}},{{h*0.36}} L {{w*0.36}},{{h*0.64}}"
        stroke="#FFFFFF" stroke-width="5.6" stroke-linecap="round"/>
</svg>
"""))

    # 23. Companion Portrait Medallion Card (Screen 02 — 小桃 sunlit peach-sky wooden frame!)
    created.append(write_skin("portrait_card_peach.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="peach-card" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF7EC"/>
      <stop offset="58%" stop-color="#FFEBD2"/>
      <stop offset="100%" stop-color="#FAD9B2"/>
    </linearGradient>
    <radialGradient id="portrait-halo" cx="50%" cy="34%" r="44%">
      <stop offset="0%" stop-color="#FFFDF5"/>
      <stop offset="68%" stop-color="#FFE0E8"/>
      <stop offset="100%" stop-color="#F7C2D0"/>
    </radialGradient>
  </defs>
  <!-- 2.5D Warm wood-amber bottom lip -->
  <rect x="3" y="8" width="{{w-6}}" height="{{h-10}}" rx="22" fill="#B67A44" stroke="#5C341A" stroke-width="2.8"/>
  <!-- Main peach-cream companion card -->
  <rect x="3" y="3" width="{{w-6}}" height="{{h-11}}" rx="22" fill="url(#peach-card)" stroke="#5C341A" stroke-width="2.8"/>
  <!-- Inner decorative stitched line -->
  <rect x="9" y="9" width="{{w-18}}" height="{{h-23}}" rx="16" fill="none" stroke="#E0B17E" stroke-width="1.6" stroke-dasharray="6,5"/>
  <!-- Sunlit pastel-blossom medallion circle behind 小桃 bust -->
  <circle cx="{{w*0.5}}" cy="82" r="64" fill="url(#portrait-halo)" stroke="#5C341A" stroke-width="2.8"/>
  <circle cx="{{w*0.5}}" cy="82" r="59" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.82"/>
  <!-- Tiny floating sakura petals -->
  <ellipse cx="44" cy="42" rx="6" ry="3.5" fill="#F99EB2" stroke="#5C341A" stroke-width="1.3" transform="rotate(-24 44 42)"/>
  <ellipse cx="{{w-42}}" cy="52" rx="5.5" ry="3.2" fill="#F99EB2" stroke="#5C341A" stroke-width="1.3" transform="rotate(28 {{w-42}} 52)"/>
  <ellipse cx="{{w-52}}" cy="126" rx="5" ry="3" fill="#FFB8C8" stroke="#5C341A" stroke-width="1.2" transform="rotate(-15 {{w-52}} 126)"/>
</svg>
"""))

    # 24. Storybook Dialogue Bubble — 小桃 (Warm Honey-Cream with left tail!)
    created.append(write_skin("bubble_xiaotao.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bub-xt" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFBF0"/>
      <stop offset="100%" stop-color="#FDE9C4"/>
    </linearGradient>
  </defs>
  <!-- 2.5D Warm bottom lip -->
  <rect x="14" y="7" width="{{w-17}}" height="{{h-9}}" rx="18" fill="#CCA26D" stroke="#7A4C23" stroke-width="2.2"/>
  <!-- Main honey-cream bubble -->
  <rect x="14" y="2.5" width="{{w-17}}" height="{{h-10}}" rx="18" fill="url(#bub-xt)" stroke="#6B3D1A" stroke-width="2.4"/>
  <!-- Cute left speech tail seamlessly merged -->
  <path d="M 15,24 L 3,32 L 15,40 Z" fill="#FEF4DE" stroke="#6B3D1A" stroke-width="2.4" stroke-linejoin="round"/>
  <rect x="14" y="22" width="5" height="20" fill="#FEF4DE"/>
  <path d="M 28,6.5 L {{w-22}},6.5" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" opacity="0.82"/>
</svg>
"""))

    # 25. Storybook Dialogue Bubble — 玩家 (Soft Coastal Seafoam-Cream with right tail!)
    created.append(write_skin("bubble_player.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bub-pl" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F2FCFC"/>
      <stop offset="100%" stop-color="#D7F2F5"/>
    </linearGradient>
  </defs>
  <!-- 2.5D Coastal bottom lip -->
  <rect x="3" y="7" width="{{w-17}}" height="{{h-9}}" rx="18" fill="#8CC5CE" stroke="#366E78" stroke-width="2.2"/>
  <!-- Main seafoam bubble -->
  <rect x="3" y="2.5" width="{{w-17}}" height="{{h-10}}" rx="18" fill="url(#bub-pl)" stroke="#2F6B75" stroke-width="2.4"/>
  <!-- Cute right speech tail seamlessly merged -->
  <path d="M {{w-15}},22 L {{w-3}},30 L {{w-15}},38 Z" fill="#E4F7F9" stroke="#2F6B75" stroke-width="2.4" stroke-linejoin="round"/>
  <rect x="{{w-19}}" y="20" width="5" height="20" fill="#E4F7F9"/>
  <path d="M 18,6.5 L {{w-28}},6.5" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" opacity="0.86"/>
</svg>
"""))

    # 26. Tactile Quill Writing Input Bar + Warm Wooden Voice Toggle Pill
    created.append(write_skin("chat_input_quill_bar.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="inp-rec" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F3E4CB"/>
      <stop offset="22%" stop-color="#FFFBF2"/>
      <stop offset="100%" stop-color="#FFFDF8"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="16" fill="url(#inp-rec)" stroke="#6E411E" stroke-width="2.6"/>
  <!-- Subtle recessed inner top lip shadow -->
  <path d="M 16,6 L {{w-16}},6" stroke="#D9BE96" stroke-width="2" stroke-linecap="round" opacity="0.72"/>
  <!-- Hand-drawn miniature cozy feather quill icon on left -->
  <g transform="translate(15, 11)">
    <path d="M 22,2 Q 10,4 5,18 L 2,26 L 10,23 Q 22,18 24,5 Z" fill="#F8C654" stroke="#5C341A" stroke-width="2" stroke-linejoin="round"/>
    <path d="M 4,24 L 20,6" stroke="#5C341A" stroke-width="1.8" stroke-linecap="round"/>
    <path d="M 11,13 L 16,13 M 14,9 L 19,9" stroke="#FFF4D0" stroke-width="1.4" stroke-linecap="round"/>
  </g>
</svg>
"""))

    created.append(write_skin("toggle_pill_warm.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tog-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFBF0"/>
      <stop offset="100%" stop-color="#F2DFC0"/>
    </linearGradient>
    <linearGradient id="tog-on" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#58C446"/>
      <stop offset="100%" stop-color="#2E8A2E"/>
    </linearGradient>
  </defs>
  <!-- Outer pill frame -->
  <rect x="2" y="5" width="{{w-4}}" height="{{h-7}}" rx="{{h*0.46}}" fill="#BC9364" stroke="#5C341A" stroke-width="2.4"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-8}}" rx="{{h*0.46}}" fill="url(#tog-bg)" stroke="#5C341A" stroke-width="2.4"/>
  <!-- Mini tactile leaf-green ON switch track on right side -->
  <rect x="{{w-52}}" y="{{h*0.24}}" width="40" height="{{h*0.48}}" rx="{{h*0.24}}" fill="url(#tog-on)" stroke="#5C341A" stroke-width="2"/>
  <circle cx="{{w-24}}" cy="{{h*0.48}}" r="{{h*0.20}}" fill="#FFFDF6" stroke="#5C341A" stroke-width="2"/>
</svg>
"""))

    # 28. Dark Cocoa Quantity Pill (`×5`, `×3`, `×2` on reward slots)
    created.append(write_skin("qty_pill_cocoa.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="1" y="1.5" width="{{w-2}}" height="{{h-3}}" rx="{{h*0.46}}" fill="#4F2C16" stroke="#FFF9EC" stroke-width="1.8"/>
</svg>
"""))

    # 29. Sun Icon + Warm Dotted Meta Strip Divider (for Screen 01 & Screen 02 headers!)
    created.append(write_skin("meta_sun_divider.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <!-- Hand-drawn sunlit golden sun on left -->
  <g transform="translate(13, 13)">
    <g stroke="#E38B17" stroke-width="2.1" stroke-linecap="round">
      <line x1="0" y1="-11" x2="0" y2="-8"/>
      <line x1="0" y1="8" x2="0" y2="11"/>
      <line x1="-11" y1="0" x2="-8" y2="0"/>
      <line x1="8" y1="0" x2="11" y2="0"/>
      <line x1="-7.8" y1="-7.8" x2="-5.6" y2="-5.6"/>
      <line x1="5.6" y1="5.6" x2="7.8" y2="7.8"/>
      <line x1="7.8" y1="-7.8" x2="5.6" y2="-5.6"/>
      <line x1="-5.6" y1="5.6" x2="-7.8" y2="7.8"/>
    </g>
    <circle cx="0" cy="0" r="6.2" fill="#FFD34E" stroke="#7A4416" stroke-width="1.6"/>
    <circle cx="-1.8" cy="-1.8" r="2" fill="#FFF7C8" opacity="0.85"/>
  </g>
  <!-- Soft warm dashed divider along bottom -->
  <line x1="2" y1="{{h-2}}" x2="{{w-2}}" y2="{{h-2}}" stroke="#D8B88C" stroke-width="2" stroke-dasharray="6,5" stroke-linecap="round"/>
</svg>
"""))

    # 30. Warm Honey-Gold Affinity Badge (`Lv.5 桃源挚友`)
    created.append(write_skin("affinity_pill_gold.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="aff-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE684"/>
      <stop offset="100%" stop-color="#F2B43A"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5.5}}" rx="{{h*0.46}}" fill="#B6721B" stroke="#5C341A" stroke-width="2.2"/>
  <rect x="2" y="1.5" width="{{w-4}}" height="{{h-6}}" rx="{{h*0.46}}" fill="url(#aff-g)" stroke="#5C341A" stroke-width="2.2"/>
  <path d="M 14,5 L {{w-14}},5" stroke="#FFF9D6" stroke-width="1.8" stroke-linecap="round" opacity="0.78"/>
</svg>
"""))

    # 31. Subtle Themed Wooden Settings Gear Icon Button (replaces ugly raw `API` text button!)
    created.append(write_skin("settings_gear_btn.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="gear-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFBF0"/>
      <stop offset="100%" stop-color="#EED7B4"/>
    </linearGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.54}}" r="{{w*0.43}}" fill="#B88E5E" stroke="#5C341A" stroke-width="2.4"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.48}}" r="{{w*0.43}}" fill="url(#gear-bg)" stroke="#5C341A" stroke-width="2.4"/>
  <g transform="translate({{w*0.5}}, {{h*0.48}})" fill="#8C562C" stroke="#5C341A" stroke-width="1.5">
    <rect x="-3" y="-12" width="6" height="24" rx="2"/>
    <rect x="-12" y="-3" width="24" height="6" rx="2"/>
    <rect x="-3" y="-12" width="6" height="24" rx="2" transform="rotate(45)"/>
    <rect x="-3" y="-12" width="6" height="24" rx="2" transform="rotate(-45)"/>
    <circle cx="0" cy="0" r="7.5" fill="#B67642"/>
    <circle cx="0" cy="0" r="3.4" fill="#FFF8E8"/>
  </g>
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
        status = "PASS" if ok else "FAIL"
        if not ok:
            failed += 1
            print(f"  [{status}] {p.name} ({size_kb:.2f} KiB): {res.stdout.strip()} {res.stderr.strip()}")
        else:
            print(f"  [{status}] {p.name} ({size_kb:.2f} KiB)")
    if failed:
        print(f"ERROR: {failed} SVG skin(s) failed validation!")
        return 1
    print(f"ALL {len(skins)}/{len(skins)} CraftSVG skins PASSED 0-warning validation (<16 KiB)!")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
