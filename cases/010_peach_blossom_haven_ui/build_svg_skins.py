#!/usr/bin/env python3
"""
Author & validate all 24 Bright, Fresh-Sunlit Storybook Outlined CraftSVG skins
for Case 010 (`010_peach_blossom_haven_ui` — 《桃花岛 · 晴日手账》清新描边绘本精修版):
  - Single unified razor-clean outer contour (描边) per component with 2.5D bevel INSIDE
    the silhouette (zero awkward double horizontal bottom stroke!)
  - Clear visual stroke hierarchy referencing Fig 2:
      * Tier 1 Hero (Outer frame, title plaque, close btn, primary/secondary CTAs, progress bar):
        crisp warm espresso #542812 / #4A240E (2.4–3.2px)
      * Tier 2 Primary Structure (Tabs, detail sheet, quest cards, resource pills, ribbons):
        crisp warm cocoa #784828–#986C4A (1.8–2.4px), selected card bright gold #CF8014 (2.6px)
      * Tier 3 Light Internal Supports (Left trough, checklist row, reward card backing):
        airy whisper-soft warm rim #C8A27E (1.3–1.5px) so icons & status badges shine!
"""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

CASE_DIR = Path(r"e:\YYeGame\Github\PhotoCraft\cases\010_peach_blossom_haven_ui")
SKINS_DIR = CASE_DIR / "svg_kit" / "skins"
SKINS_DIR.mkdir(parents=True, exist_ok=True)
CRAFT_STUDIO = Path(r"e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe")

SKINS: dict[str, str] = {}

# 1. Master Sunlit Honey-Maple & Milk-Cream Washi Scroll Board — SINGLE CLEAN OUTER CONTOUR!
SKINS["peach_haven_scroll_panel.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cedar-bezel" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F6C186"/>
      <stop offset="30%" stop-color="#E59F62"/>
      <stop offset="82%" stop-color="#D28549"/>
      <stop offset="100%" stop-color="#BA6E36"/>
    </linearGradient>
    <linearGradient id="washi-body" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="46%" stop-color="#FFFBF4"/>
      <stop offset="86%" stop-color="#FDF5EA"/>
      <stop offset="100%" stop-color="#F8E9D5"/>
    </linearGradient>
    <linearGradient id="top-cast" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#B87644" stop-opacity="0.14"/>
      <stop offset="55%" stop-color="#DDA272" stop-opacity="0.04"/>
      <stop offset="100%" stop-color="#DDA272" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="curl-sheen" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.92"/>
      <stop offset="100%" stop-color="#F5DFC4" stop-opacity="0.45"/>
    </linearGradient>
    <clipPath id="board-outer-clip">
      <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="28"/>
    </clipPath>
    <clipPath id="washi-clip">
      <rect x="20" y="20" width="{{w-40}}" height="{{h-42}}" rx="18"/>
    </clipPath>
  </defs>

  <!-- Soft breezy drop shadow -->
  <rect x="10" y="14" width="{{w-20}}" height="{{h-14}}" rx="30" fill="#1C3448" opacity="0.28"/>

  <!-- Single unified wooden board body (bevel lip INSIDE the single outer contour!) -->
  <g clip-path="url(#board-outer-clip)">
    <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" fill="#A45824"/>
    <rect x="4" y="4" width="{{w-8}}" height="{{h-18}}" rx="26" fill="url(#cedar-bezel)"/>
    <!-- Bright morning sunlight top & left bevel highlight -->
    <path d="M 32,8.5 L {{w-32}},8.5" stroke="#FFF5DA" stroke-width="3.2" stroke-linecap="round" opacity="0.94"/>
    <path d="M 8.5,32 L 8.5,{{h-42}}" stroke="#FDE6C4" stroke-width="2.2" stroke-linecap="round" opacity="0.72"/>
    <!-- Subtle crisp wood plank seams -->
    <line x1="210" y1="5" x2="210" y2="20" stroke="#7A3E1D" stroke-width="1.8" opacity="0.48"/>
    <line x1="{{w-210}}" y1="5" x2="{{w-210}}" y2="20" stroke="#7A3E1D" stroke-width="1.8" opacity="0.48"/>
    <line x1="290" y1="{{h-24}}" x2="290" y2="{{h-8}}" stroke="#6E3618" stroke-width="1.8" opacity="0.44"/>
    <line x1="{{w-290}}" y1="{{h-24}}" x2="{{w-290}}" y2="{{h-8}}" stroke="#6E3618" stroke-width="1.8" opacity="0.44"/>
  </g>
  <!-- Single crisp outer #542812 storybook outline -->
  <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="28" fill="none" stroke="#542812" stroke-width="3.2"/>

  <!-- Bright sunlit milk-cream paper canvas -->
  <g clip-path="url(#washi-clip)">
    <rect x="19" y="19" width="{{w-38}}" height="{{h-40}}" fill="url(#washi-body)"/>
    <ellipse cx="{{w*0.52}}" cy="{{h*0.36}}" rx="{{w*0.42}}" ry="{{h*0.30}}" fill="#FFFFFF" opacity="0.70"/>
    <ellipse cx="64" cy="{{h-54}}" rx="110" ry="56" fill="#FFC2D6" opacity="0.16"/>
    <ellipse cx="{{w-64}}" cy="{{h-54}}" rx="124" ry="58" fill="#9EE5FF" opacity="0.18"/>
    <ellipse cx="{{w-80}}" cy="92" rx="90" ry="48" fill="#FFE6B8" opacity="0.18"/>
    <rect x="19" y="19" width="{{w-38}}" height="34" fill="url(#top-cast)"/>
    <ellipse cx="{{w-110}}" cy="{{h-112}}" rx="16" ry="9" fill="#FF98BC" opacity="0.14" transform="rotate(-24 {{w-110}} {{h-112}})"/>
    <ellipse cx="{{w-84}}" cy="{{h-134}}" rx="11" ry="6" fill="#FF98BC" opacity="0.12" transform="rotate(18 {{w-84}} {{h-134}})"/>
    <ellipse cx="98" cy="118" rx="12" ry="6.5" fill="#FF98BC" opacity="0.11" transform="rotate(-18 98 118)"/>
    <path d="M 24,{{h-32}} Q {{w*0.5}},{{h-36}} {{w-24}},{{h-32}} L {{w-20}},{{h-22}} L 20,{{h-22}} Z" fill="url(#curl-sheen)" opacity="0.72"/>
  </g>
  <!-- Crisp inner wood-to-paper storybook outline -->
  <rect x="20" y="20" width="{{w-40}}" height="{{h-42}}" rx="18" fill="none" stroke="#703B1D" stroke-width="2.4"/>
  <path d="M 40,22.5 L {{w-40}},22.5" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" opacity="0.88"/>
</svg>"""

# 2. Sunlit Honey-Caramel Carved Title Plaque — SINGLE CLEAN #542812 CONTOUR!
SKINS["peach_title_plaque.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="plq-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F6B872"/>
      <stop offset="50%" stop-color="#E29350"/>
      <stop offset="100%" stop-color="#C87438"/>
    </linearGradient>
    <clipPath id="plq-clip">
      <rect x="4" y="3" width="{{w-8}}" height="{{h-9}}" rx="22"/>
    </clipPath>
  </defs>
  <rect x="8" y="9" width="{{w-16}}" height="{{h-9}}" rx="22" fill="#3D1C08" opacity="0.22"/>
  <g clip-path="url(#plq-clip)">
    <rect x="4" y="3" width="{{w-8}}" height="{{h-9}}" fill="#9E5220"/>
    <rect x="4" y="3" width="{{w-8}}" height="{{h-14}}" rx="20" fill="url(#plq-face)"/>
    <path d="M 28,7.2 L {{w-28}},7.2" stroke="#FFF5D4" stroke-width="3.2" stroke-linecap="round" opacity="0.92"/>
    <rect x="11" y="9" width="{{w-22}}" height="{{h-24}}" rx="15" fill="none" stroke="#FFE8BE" stroke-width="1.5" opacity="0.62"/>
  </g>
  <rect x="4" y="3" width="{{w-8}}" height="{{h-9}}" rx="22" fill="none" stroke="#542812" stroke-width="2.8"/>
  <circle cx="24" cy="{{h*0.44}}" r="4.6" fill="#FFF3CE" stroke="#6E3516" stroke-width="1.6"/>
  <circle cx="22.8" cy="{{h*0.40}}" r="1.4" fill="#FFFFFF"/>
  <circle cx="{{w-24}}" cy="{{h*0.44}}" r="4.6" fill="#FFF3CE" stroke="#6E3516" stroke-width="1.6"/>
  <circle cx="{{w-25.2}}" cy="{{h*0.40}}" r="1.4" fill="#FFFFFF"/>
</svg>"""

# 3. Fresh Coral-Peach Close Button — SINGLE CRISP #542812 OUTER RING (FIG 2!)
SKINS["peach_close_btn.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cl-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FF9098"/>
      <stop offset="52%" stop-color="#F26070"/>
      <stop offset="100%" stop-color="#D64054"/>
    </linearGradient>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.55}}" r="{{w*0.43}}" fill="#381822" opacity="0.24"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.48}}" r="{{w*0.43}}" fill="#FFFFFF" stroke="#542812" stroke-width="2.8"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.48}}" r="{{w*0.35}}" fill="url(#cl-face)" stroke="#B02C40" stroke-width="1.4"/>
  <ellipse cx="{{w*0.44}}" cy="{{h*0.31}}" rx="{{w*0.16}}" ry="{{h*0.09}}" fill="#FFE4E8" opacity="0.82"/>
  <path d="M {{w*0.35}},{{h*0.35}} L {{w*0.65}},{{h*0.63}} M {{w*0.65}},{{h*0.35}} L {{w*0.35}},{{h*0.63}}"
        stroke="#A42438" stroke-width="6.0" stroke-linecap="round" opacity="0.42"/>
  <path d="M {{w*0.35}},{{h*0.34}} L {{w*0.65}},{{h*0.62}} M {{w*0.65}},{{h*0.34}} L {{w*0.35}},{{h*0.62}}"
        stroke="#FFFFFF" stroke-width="4.6" stroke-linecap="round"/>
</svg>"""

# 4. Active Tab — FIG 2 SIGNATURE DOUBLE-RING: SINGLE #5C3018 OUTER CONTOUR -> WHITE RING -> SKY-AZURE!
SKINS["tab_active_lagoon.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tl-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#60D2FF"/>
      <stop offset="48%" stop-color="#29ABEC"/>
      <stop offset="100%" stop-color="#1A92DE"/>
    </linearGradient>
    <clipPath id="tl-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="16.5"/>
    </clipPath>
  </defs>
  <rect x="3" y="5" width="{{w-6}}" height="{{h-5}}" rx="16.5" fill="#4A240E" opacity="0.14"/>
  <g clip-path="url(#tl-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" fill="#DEC09E"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-8}}" rx="15" fill="#FFFFFF"/>
    <rect x="5" y="4.8" width="{{w-10}}" height="{{h-13.5}}" rx="13" fill="url(#tl-face)" stroke="#1572B8" stroke-width="1.2"/>
    <path d="M 18,7.8 L {{w-18}},7.8" stroke="#CCF4FF" stroke-width="2.2" stroke-linecap="round" opacity="0.90"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="16.5" fill="none" stroke="#5C3018" stroke-width="2.2"/>
</svg>"""

# 5. Idle Tab — SINGLE CLEAN #784828 CONTOUR WITH INTERNAL 2.5D BEVEL!
SKINS["tab_idle_washi.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="ti-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="60%" stop-color="#FDF6EC"/>
      <stop offset="100%" stop-color="#F2E2CE"/>
    </linearGradient>
    <clipPath id="ti-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="16.5"/>
    </clipPath>
  </defs>
  <rect x="3" y="5" width="{{w-6}}" height="{{h-5}}" rx="16.5" fill="#5C3018" opacity="0.10"/>
  <g clip-path="url(#ti-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" fill="#D8B692"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-8}}" rx="15" fill="url(#ti-bed)"/>
    <path d="M 16,5 L {{w-16}},5" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" opacity="0.95"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="16.5" fill="none" stroke="#784828" stroke-width="2.1"/>
</svg>"""

# 6. Resource Pill — SINGLE CLEAN #784828 CONTOUR + LUMINOUS CREAM-HONEY FILL!
SKINS["enamel_pill_warm.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="en-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="60%" stop-color="#FDF6EA"/>
      <stop offset="100%" stop-color="#F5E4CC"/>
    </linearGradient>
    <clipPath id="en-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-4.5}}" rx="{{h*0.44}}"/>
    </clipPath>
  </defs>
  <rect x="3" y="4.5" width="{{w-6}}" height="{{h-4.5}}" rx="{{h*0.44}}" fill="#5C3018" opacity="0.10"/>
  <g clip-path="url(#en-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-4.5}}" fill="#D8B692"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="{{h*0.42}}" fill="url(#en-bg)"/>
    <path d="M 16,4.8 L {{w-16}},4.8" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" opacity="0.92"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4.5}}" rx="{{h*0.44}}" fill="none" stroke="#784828" stroke-width="2.0"/>
</svg>"""

# 7. Left Column Recessed Trough — Airy Soft Bed (gentle #CCA886 rim so quest cards pop crisply!)
SKINS["recessed_trough_bed.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tr-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F3E5D4"/>
      <stop offset="18%" stop-color="#F8EFE2"/>
      <stop offset="100%" stop-color="#FCF6EC"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="22" fill="url(#tr-bed)" stroke="#CCA886" stroke-width="1.5"/>
  <path d="M 24,5 L {{w-24}},5" stroke="#DEC2A2" stroke-width="2.0" stroke-linecap="round" opacity="0.40"/>
</svg>"""

# 8. Active Quest Card — FIG 2 STANDOUT GOLDEN-AMBER SINGLE CONTOUR + BUTTERCREAM WASH!
SKINS["quest_card_active_glow.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="qa-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF2"/>
      <stop offset="62%" stop-color="#FFF8D8"/>
      <stop offset="100%" stop-color="#FFEFB8"/>
    </linearGradient>
    <linearGradient id="qa-bar" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#48C8FF"/>
      <stop offset="100%" stop-color="#FF84B0"/>
    </linearGradient>
    <clipPath id="qa-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="17"/>
    </clipPath>
  </defs>
  <rect x="4" y="6" width="{{w-8}}" height="{{h-6}}" rx="18" fill="#B57A2A" opacity="0.16"/>
  <g clip-path="url(#qa-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" fill="#E8AE3E"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-9}}" rx="15.5" fill="url(#qa-bg)"/>
    <rect x="5" y="5" width="{{w-10}}" height="{{h-15}}" rx="13.5" fill="none" stroke="#FFE996" stroke-width="1.8" opacity="0.92"/>
    <rect x="9.5" y="14" width="5.5" height="{{h-34}}" rx="3" fill="url(#qa-bar)"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="17" fill="none" stroke="#CF8014" stroke-width="2.6"/>
</svg>"""

# 9. Idle Quest Card — SINGLE CLEAN #9A6E4A CONTOUR WITH SOFT INTERNAL BEVEL!
SKINS["quest_card_idle_soft.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="qi-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="74%" stop-color="#FFFDF8"/>
      <stop offset="100%" stop-color="#FAF0E2"/>
    </linearGradient>
    <clipPath id="qi-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="17"/>
    </clipPath>
  </defs>
  <rect x="4" y="6" width="{{w-8}}" height="{{h-6}}" rx="17" fill="#7A5230" opacity="0.10"/>
  <g clip-path="url(#qi-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" fill="#DEC2A2"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-8.5}}" rx="15.5" fill="url(#qi-bg)"/>
    <path d="M 18,4.8 L {{w-18}},4.8" stroke="#FFFFFF" stroke-width="2.0" stroke-linecap="round" opacity="0.96"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="17" fill="none" stroke="#9A6E4A" stroke-width="2.0"/>
</svg>"""

# 10. Right Column Elevated Milk-Cream Detail Sheet — SINGLE CLEAN #845330 SEPIA-COCOA BORDER!
SKINS["detail_washi_sheet.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="ds-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="74%" stop-color="#FFFDF8"/>
      <stop offset="100%" stop-color="#FAF0E2"/>
    </linearGradient>
    <clipPath id="ds-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="22"/>
    </clipPath>
  </defs>
  <rect x="4" y="7" width="{{w-8}}" height="{{h-7}}" rx="22" fill="#7A4F2E" opacity="0.12"/>
  <g clip-path="url(#ds-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" fill="#DFC3A2"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-8.5}}" rx="20.5" fill="url(#ds-bg)"/>
    <path d="M 26,5 L {{w-26}},5" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round" opacity="0.95"/>
    <ellipse cx="{{w-44}}" cy="{{h-52}}" rx="15" ry="8" fill="#FFA4C4" opacity="0.16" transform="rotate(-26 {{w-44}} {{h-52}})"/>
    <ellipse cx="{{w-72}}" cy="{{h-34}}" rx="10" ry="5.5" fill="#7AD8FF" opacity="0.14" transform="rotate(20 {{w-72}} {{h-34}})"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="22" fill="none" stroke="#845330" stroke-width="2.2"/>
</svg>"""

# 11. Section Header Ribbon Pill (FIG 2 `手账清单` / `完成赠礼` single-outline honey-cream ribbon!)
SKINS["section_ribbon_pill.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sr-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF9E6"/>
      <stop offset="56%" stop-color="#FDEBC0"/>
      <stop offset="100%" stop-color="#F6D594"/>
    </linearGradient>
    <clipPath id="sr-clip">
      <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.42}}"/>
    </clipPath>
  </defs>
  <g clip-path="url(#sr-clip)">
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" fill="#D8A662"/>
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-5.8}}" rx="{{h*0.40}}" fill="url(#sr-bg)"/>
    <path d="M 12,3.8 L {{w-12}},3.8" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" opacity="0.92"/>
  </g>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.42}}" fill="none" stroke="#845026" stroke-width="1.8"/>
</svg>"""

# 12. Xiaotao Handwritten Blush Note Strip — SINGLE SOFT ROSE-COCOA CONTOUR!
SKINS["xiaotao_note_strip.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="xn-bg" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#FFF0F5"/>
      <stop offset="55%" stop-color="#FFF6F9"/>
      <stop offset="100%" stop-color="#FFFAF5"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="14" fill="url(#xn-bg)" stroke="#D47A9A" stroke-width="1.7"/>
  <rect x="7" y="7" width="4.5" height="{{h-14}}" rx="2.5" fill="#FF7CA8"/>
  <ellipse cx="{{w-20}}" cy="13" rx="6" ry="3.2" fill="#FFA8C4" opacity="0.55" transform="rotate(-20 {{w-20}} 13)"/>
</svg>"""

# 13. Airy Clean Checklist Row (subtle warm tint + whisper-clean soft rim like Fig 2, zero heavy clutter!)
SKINS["checklist_trough.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="ct-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF8"/>
      <stop offset="100%" stop-color="#F9EFE2"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="12" fill="url(#ct-bg)" stroke="#CEAA86" stroke-width="1.4"/>
</svg>"""

# 14. HIGH-LUMINANCE FRESH STATUS BADGES — SINGLE CLEAN CONTOUR + INTERNAL 2.5D BEVEL (FIG 2!)
SKINS["badge_lagoon.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bl-g" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#60D2FF"/><stop offset="52%" stop-color="#29ABEC"/><stop offset="100%" stop-color="#1A92DE"/></linearGradient>
    <clipPath id="bl-clip"><rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.44}}"/></clipPath>
  </defs>
  <g clip-path="url(#bl-clip)">
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" fill="#136BB0"/>
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-5.8}}" rx="{{h*0.42}}" fill="url(#bl-g)"/>
    <path d="M 12,4.0 L {{w-12}},4.0" stroke="#D2F4FF" stroke-width="1.8" stroke-linecap="round" opacity="0.90"/>
  </g>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.44}}" fill="none" stroke="#125994" stroke-width="1.8"/>
</svg>"""

SKINS["badge_blossom.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bb-g" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#FFE0EC"/><stop offset="55%" stop-color="#FFB9D4"/><stop offset="100%" stop-color="#FF9CC2"/></linearGradient>
    <clipPath id="bb-clip"><rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.44}}"/></clipPath>
  </defs>
  <g clip-path="url(#bb-clip)">
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" fill="#DC729A"/>
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-5.8}}" rx="{{h*0.42}}" fill="url(#bb-g)"/>
    <path d="M 12,4.0 L {{w-12}},4.0" stroke="#FFF6F9" stroke-width="1.8" stroke-linecap="round" opacity="0.94"/>
  </g>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.44}}" fill="none" stroke="#B84874" stroke-width="1.8"/>
</svg>"""

SKINS["badge_leaf.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bg-g" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#DCFAAC"/><stop offset="52%" stop-color="#BFE892"/><stop offset="100%" stop-color="#A0DC68"/></linearGradient>
    <clipPath id="bg-clip"><rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.44}}"/></clipPath>
  </defs>
  <g clip-path="url(#bg-clip)">
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" fill="#74BA42"/>
    <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-5.8}}" rx="{{h*0.42}}" fill="url(#bg-g)"/>
    <path d="M 12,4.0 L {{w-12}},4.0" stroke="#F4FFE4" stroke-width="1.8" stroke-linecap="round" opacity="0.94"/>
  </g>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3.5}}" rx="{{h*0.44}}" fill="none" stroke="#468828" stroke-width="1.8"/>
</svg>"""

# 15. Progress Bar — FIG 2 BOLD #5C3016 DARK-COCOA OUTLINED CAPSULE + GLOSSY SKY-AZURE FILL!
SKINS["progress_trough.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="pt-bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#BC8E64"/>
      <stop offset="48%" stop-color="#D4AA82"/>
      <stop offset="100%" stop-color="#E4C09C"/>
    </linearGradient>
  </defs>
  <rect x="1.5" y="1.5" width="{{w-3}}" height="{{h-3}}" rx="{{h*0.46}}" fill="url(#pt-bg)" stroke="#5C3016" stroke-width="2.4"/>
  <path d="M 14,4.5 L {{w-14}},4.5" stroke="#9A6C44" stroke-width="1.8" stroke-linecap="round" opacity="0.38"/>
</svg>"""

SKINS["progress_fill_lagoon.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="pf-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#78DCFF"/>
      <stop offset="48%" stop-color="#2FB5F2"/>
      <stop offset="100%" stop-color="#1A92DE"/>
    </linearGradient>
  </defs>
  <rect x="0.8" y="0.8" width="{{w-1.6}}" height="{{h-1.6}}" rx="{{h*0.46}}" fill="url(#pf-g)" stroke="#14629E" stroke-width="1.4"/>
  <path d="M 10,4.2 L {{w-10}},4.2" stroke="#E4FAFF" stroke-width="2.2" stroke-linecap="round" opacity="0.92"/>
</svg>"""

# 16. Outlined Sunlit Ceramic & Harmonious Pastel Reward Slots (FIG 2 gem-like icon frames!)
SKINS["reward_slot_ceramic.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rc-rim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F6DFC4"/>
      <stop offset="100%" stop-color="#E4BF96"/>
    </linearGradient>
    <linearGradient id="rc-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF8"/>
      <stop offset="100%" stop-color="#F8EBD8"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="15" fill="url(#rc-rim)" stroke="#8A5630" stroke-width="2.0"/>
  <rect x="5" y="5" width="{{w-10}}" height="{{h-10}}" rx="12" fill="url(#rc-bed)" stroke="#FFFFFF" stroke-width="1.4"/>
</svg>"""

SKINS["reward_slot_featured.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rf-rim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE688"/>
      <stop offset="100%" stop-color="#F8BC54"/>
    </linearGradient>
    <linearGradient id="rf-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="100%" stop-color="#FFF3D4"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="16" fill="url(#rf-rim)" stroke="#A86016" stroke-width="2.2"/>
  <rect x="5.5" y="5.5" width="{{w-11}}" height="{{h-11}}" rx="12.5" fill="url(#rf-bed)" stroke="#FFFFFF" stroke-width="1.5"/>
</svg>"""

SKINS["reward_slot_sky.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rs-rim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#B8EEFF"/>
      <stop offset="100%" stop-color="#76D0FA"/>
    </linearGradient>
    <linearGradient id="rs-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="100%" stop-color="#E4F7FF"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="15" fill="url(#rs-rim)" stroke="#286E9E" stroke-width="2.1"/>
  <rect x="5" y="5" width="{{w-10}}" height="{{h-10}}" rx="12" fill="url(#rs-bed)" stroke="#FFFFFF" stroke-width="1.5"/>
</svg>"""

SKINS["reward_slot_sakura.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="rk-rim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFDCE9"/>
      <stop offset="100%" stop-color="#FFAEC9"/>
    </linearGradient>
    <linearGradient id="rk-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="100%" stop-color="#FFF0F5"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="15" fill="url(#rk-rim)" stroke="#AD4B74" stroke-width="2.1"/>
  <rect x="5" y="5" width="{{w-10}}" height="{{h-10}}" rx="12" fill="url(#rk-bed)" stroke="#FFFFFF" stroke-width="1.5"/>
</svg>"""

# 17. Bright Fresh 2.5D CTAs — FIG 2 SINGLE RAZOR-CLEAN #4A240E CONTOUR + INTERNAL 2.5D LIP + GLOSS RIM!
SKINS["cta_secondary_lagoon.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="clg-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#68D6FF"/>
      <stop offset="48%" stop-color="#29ABEC"/>
      <stop offset="100%" stop-color="#1A90DC"/>
    </linearGradient>
    <linearGradient id="clg-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#1372B8"/>
      <stop offset="100%" stop-color="#0E568E"/>
    </linearGradient>
    <clipPath id="clg-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="20"/>
    </clipPath>
  </defs>
  <rect x="5" y="7" width="{{w-10}}" height="{{h-7}}" rx="20" fill="#103A5C" opacity="0.22"/>
  <g clip-path="url(#clg-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" fill="url(#clg-lip)"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-11}}" rx="18" fill="url(#clg-face)"/>
    <rect x="5.5" y="5" width="{{w-11}}" height="{{h-17}}" rx="15" fill="none" stroke="#CEF6FF" stroke-width="1.8" opacity="0.82"/>
    <rect x="18" y="6.2" width="{{w-36}}" height="4.8" rx="2.4" fill="#EBFCFF" opacity="0.88"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="20" fill="none" stroke="#4A240E" stroke-width="2.8"/>
</svg>"""

SKINS["cta_primary_gold.svg"] = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cgd-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF090"/>
      <stop offset="48%" stop-color="#FFCA42"/>
      <stop offset="100%" stop-color="#F2AA24"/>
    </linearGradient>
    <linearGradient id="cgd-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#D28212"/>
      <stop offset="100%" stop-color="#AC640A"/>
    </linearGradient>
    <clipPath id="cgd-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="20"/>
    </clipPath>
  </defs>
  <rect x="5" y="7" width="{{w-10}}" height="{{h-7}}" rx="20" fill="#5A2E08" opacity="0.22"/>
  <g clip-path="url(#cgd-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" fill="url(#cgd-lip)"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-11}}" rx="18" fill="url(#cgd-face)"/>
    <rect x="5.5" y="5" width="{{w-11}}" height="{{h-17}}" rx="15" fill="none" stroke="#FFFAD6" stroke-width="1.8" opacity="0.88"/>
    <rect x="18" y="6.2" width="{{w-36}}" height="4.8" rx="2.4" fill="#FFFDF2" opacity="0.92"/>
  </g>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="20" fill="none" stroke="#4A240E" stroke-width="2.8"/>
</svg>"""


def eval_sample(body: str, w: float = 320.0, h: float = 120.0) -> str:
    def repl(m: re.Match[str]) -> str:
        expr = m.group(1).strip()
        if expr == "w":
            return f"{w:.2f}"
        if expr == "h":
            return f"{h:.2f}"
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
    return re.sub(r"\{\{([^}]+)\}\}", repl, body)


def main() -> None:
    ok_n = 0
    for fname, body in SKINS.items():
        p = SKINS_DIR / fname
        p.write_text(body.strip() + "\n", encoding="utf-8")
        sample = eval_sample(body, 320.0, 120.0)
        tmp = SKINS_DIR / f"_val_{fname}"
        tmp.write_text(sample, encoding="utf-8")
        res = subprocess.run([str(CRAFT_STUDIO), "svg", "validate", "--in", str(tmp)], capture_output=True, text=True)
        tmp.unlink(missing_ok=True)
        if res.returncode != 0 or '"warnings": []' not in res.stdout:
            raise RuntimeError(f"svg validate failed for {fname}:\n{res.stdout}\n{res.stderr}")
        ok_n += 1
    print(f"[OK] All {ok_n}/{len(SKINS)} Polished Single-Contour Outlined CraftSVG skins validated with 0 warnings!")


if __name__ == "__main__":
    main()
