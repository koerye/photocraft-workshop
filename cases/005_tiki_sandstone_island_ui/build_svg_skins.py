#!/usr/bin/env python3
"""
Generate & validate the complete Tiki-Sandstone Island Adventure Parametric SVG Skin Kit
for Case 005 (`cases/005_tiki_sandstone_island_ui/svg_kit/skins/`).

100% calibrated to the user's reference craft grammar:
- Zero dark black outlines; volume built from bold warm tonal steps, bright apricot-gold
  top specular bevels, and chunky 6-9px mahogany/burnt-sienna 3D bottom extrusions.
- Organic tattered sandy papyrus scrolls with crisp V-cut edge notches, subtle aging blotches,
  overhanging top drop shadows, and sunlit curled bottom edges.
- Signature alternating Sunny Gold (#FFD026) + Electric Turquoise (#18C2FF) + Coral (#E63946)
  mosaic enamel inlay borders (toggles, selected slots, compass, profile ring).
- Carved debossed terracotta square buttons & glossy turquoise sliders with golden sphere knobs.
"""

from pathlib import Path
import subprocess
import sys

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
CASE_DIR = ROOT / "cases" / "005_tiki_sandstone_island_ui"
SKINS_DIR = CASE_DIR / "svg_kit" / "skins"
CRAFT_STUDIO = ROOT / "craft-studio" / "target" / "release" / "craft-studio.exe"

SKINS_DIR.mkdir(parents=True, exist_ok=True)


def write_skin(name: str, svg: str) -> Path:
    path = SKINS_DIR / name
    path.write_text(svg.strip() + "\n", encoding="utf-8")
    return path


def build_all_skins() -> list[Path]:
    created: list[Path] = []

    # 1. Tattered Sandy Papyrus Scroll Panel (Modal body — Backpack & Settings)
    created.append(write_skin("parchment_scroll_panel.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="papyrus-body" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFD4A6"/>
      <stop offset="32%" stop-color="#FBC090"/>
      <stop offset="76%" stop-color="#F2AA78"/>
      <stop offset="100%" stop-color="#E59360"/>
    </linearGradient>
    <linearGradient id="papyrus-curl" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF0D6"/>
      <stop offset="55%" stop-color="#FAD0A3"/>
      <stop offset="100%" stop-color="#D98352"/>
    </linearGradient>
    <linearGradient id="papyrus-top-shade" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#9A3615" stop-opacity="0.46"/>
      <stop offset="55%" stop-color="#B95026" stop-opacity="0.18"/>
      <stop offset="100%" stop-color="#B95026" stop-opacity="0"/>
    </linearGradient>
    <clipPath id="papyrus-clip">
      <path d="
        M 26,8
        L {{w-26}},8
        Q {{w-10}},8 {{w-12}},26
        L {{w-14}},{{h*0.24}}
        L {{w-26}},{{h*0.265}}
        L {{w-13}},{{h*0.295}}
        L {{w-14}},{{h*0.64}}
        L {{w-23}},{{h*0.665}}
        L {{w-12}},{{h*0.69}}
        L {{w-9}},{{h-28}}
        Q {{w-6}},{{h-10}} {{w-24}},{{h-10}}
        L 24,{{h-10}}
        Q 6,{{h-10}} 9,{{h-28}}
        L 12,{{h*0.76}}
        L 24,{{h*0.735}}
        L 13,{{h*0.71}}
        L 14,{{h*0.37}}
        L 25,{{h*0.345}}
        L 13,{{h*0.32}}
        L 12,26
        Q 10,8 26,8 Z"/>
    </clipPath>
  </defs>

  <!-- Warm drop shadow behind scroll -->
  <path d="
    M 28,16 L {{w-24}},16 Q {{w-6}},16 {{w-8}},34
    L {{w-6}},{{h-20}} Q {{w-4}},{{h-2}} {{w-22}},{{h-2}}
    L 26,{{h-2}} Q 8,{{h-2}} 10,{{h-20}}
    L 12,34 Q 10,16 28,16 Z"
    fill="#240D08" opacity="0.44"/>

  <!-- Subtle curled thickness lip underneath bottom edge -->
  <path d="
    M 14,{{h-20}} Q 10,{{h-4}} 28,{{h-4}}
    L {{w-28}},{{h-4}} Q {{w-10}},{{h-4}} {{w-14}},{{h-20}} Z"
    fill="#B8562C"/>

  <!-- Main tattered papyrus body -->
  <g clip-path="url(#papyrus-clip)">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" fill="url(#papyrus-body)"/>

    <!-- Soft organic sandy-ochre parchment aging blotches (zero mud, pure warm style match) -->
    <ellipse cx="44" cy="{{h*0.18}}" rx="56" ry="34" fill="#DC8350" opacity="0.22"/>
    <ellipse cx="{{w-42}}" cy="{{h*0.48}}" rx="64" ry="48" fill="#D97C4A" opacity="0.20"/>
    <ellipse cx="64" cy="{{h-60}}" rx="76" ry="38" fill="#D47644" opacity="0.24"/>
    <ellipse cx="{{w-72}}" cy="{{h-50}}" rx="68" ry="32" fill="#DE8452" opacity="0.20"/>
    <ellipse cx="{{w*0.5}}" cy="{{h*0.42}}" rx="{{w*0.34}}" ry="{{h*0.26}}" fill="#FFE5C4" opacity="0.26"/>

    <!-- Top cast shadow directly beneath overhanging terracotta title plaque -->
    <rect x="0" y="8" width="{{w}}" height="44" fill="url(#papyrus-top-shade)"/>

    <!-- Subtle warm edge shading around left/right torn perimeter -->
    <rect x="8" y="8" width="12" height="{{h-20}}" fill="#D87E4B" opacity="0.22"/>
    <rect x="{{w-20}}" y="8" width="12" height="{{h-20}}" fill="#D87E4B" opacity="0.22"/>

    <!-- Sunlit bottom curled papyrus fold highlight -->
    <path d="
      M 12,{{h-22}}
      Q {{w*0.25}},{{h-27}} {{w*0.5}},{{h-23}}
      Q {{w*0.75}},{{h-20}} {{w-12}},{{h-23}}
      L {{w-10}},{{h-10}} L 10,{{h-10}} Z"
      fill="url(#papyrus-curl)" opacity="0.82"/>
    <path d="
      M 20,{{h-21}}
      Q {{w*0.5}},{{h-25}} {{w-20}},{{h-21}}"
      fill="none" stroke="#FFF4DF" stroke-width="2.2" stroke-linecap="round" opacity="0.72"/>

    <!-- Tiny carved tear micro-shadows near side notches -->
    <polygon points="{{w-14}},{{h*0.24}} {{w-28}},{{h*0.265}} {{w-14}},{{h*0.275}}" fill="#B6542B" opacity="0.35"/>
    <polygon points="14,{{h*0.32}} 27,{{h*0.345}} 14,{{h*0.355}}" fill="#B6542B" opacity="0.35"/>
    <polygon points="14,{{h*0.71}} 26,{{h*0.735}} 14,{{h*0.745}}" fill="#B6542B" opacity="0.35"/>
  </g>

  <!-- Crisp sunlit warm rim stroke along top/left edges (NO dark outline!) -->
  <path d="M 28,9.5 L {{w-28}},9.5" stroke="#FFE7C8" stroke-width="2.2" stroke-linecap="round" opacity="0.78"/>
</svg>
"""))

    # 2. Compact Tattered Papyrus Mini-Scroll (HUD Quest Card & Event Card)
    created.append(write_skin("parchment_mini_scroll.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="mini-papyrus" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFD7AC"/>
      <stop offset="55%" stop-color="#F9BC8B"/>
      <stop offset="100%" stop-color="#E89A68"/>
    </linearGradient>
    <clipPath id="mini-clip">
      <path d="
        M 18,6 L {{w-18}},6 Q {{w-6}},6 {{w-8}},18
        L {{w-9}},{{h*0.44}} L {{w-17}},{{h*0.49}} L {{w-8}},{{h*0.54}}
        L {{w-6}},{{h-18}} Q {{w-5}},{{h-8}} {{w-17}},{{h-8}}
        L 17,{{h-8}} Q 5,{{h-8}} 6,{{h-18}}
        L 8,{{h*0.66}} L 16,{{h*0.61}} L 8,{{h*0.56}}
        L 8,18 Q 6,6 18,6 Z"/>
    </clipPath>
  </defs>
  <path d="
    M 18,12 L {{w-16}},12 Q {{w-4}},12 {{w-6}},24
    L {{w-4}},{{h-13}} Q {{w-3}},{{h-2}} {{w-15}},{{h-2}}
    L 19,{{h-2}} Q 7,{{h-2}} 8,{{h-13}} L 10,24 Q 8,12 18,12 Z"
    fill="#2A1109" opacity="0.38"/>
  <path d="M 10,{{h-15}} Q 8,{{h-4}} 20,{{h-4}} L {{w-20}},{{h-4}} Q {{w-8}},{{h-4}} {{w-10}},{{h-15}} Z" fill="#B65229"/>
  <g clip-path="url(#mini-clip)">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" fill="url(#mini-papyrus)"/>
    <ellipse cx="26" cy="{{h-22}}" rx="36" ry="20" fill="#DA7E4B" opacity="0.22"/>
    <ellipse cx="{{w-24}}" cy="28" rx="34" ry="20" fill="#DE8350" opacity="0.20"/>
    <rect x="0" y="6" width="{{w}}" height="22" fill="#A9421B" opacity="0.18"/>
    <path d="M 12,{{h-14}} Q {{w*0.5}},{{h-17}} {{w-12}},{{h-14}} L {{w-8}},{{h-8}} L 8,{{h-8}} Z" fill="#FFE8C8" opacity="0.65"/>
  </g>
</svg>
"""))

    # 3. Chunky Carved Terracotta Header Plaque (Exact reference OPTION / SHOP / REWARD / LEVEL 1)
    created.append(write_skin("terracotta_header_plaque.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tc-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F27A35"/>
      <stop offset="48%" stop-color="#DC5B23"/>
      <stop offset="100%" stop-color="#C14116"/>
    </linearGradient>
    <linearGradient id="tc-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A63212"/>
      <stop offset="100%" stop-color="#7D200B"/>
    </linearGradient>
    <clipPath id="tc-clip">
      <path d="
        M 18,4
        L {{w*0.26}},4 L {{w*0.285}},9 L {{w*0.31}},4
        L {{w-18}},4
        Q {{w-4}},4 {{w-4}},18
        L {{w-4}},{{h-24}}
        L {{w-9}},{{h-20}}
        L {{w-4}},{{h-16}}
        Q {{w-4}},{{h-10}} {{w-18}},{{h-10}}
        L {{w*0.74}},{{h-10}} L {{w*0.72}},{{h-15}} L {{w*0.70}},{{h-10}}
        L 18,{{h-10}}
        Q 4,{{h-10}} 4,{{h-24}}
        L 4,18
        Q 4,4 18,4 Z"/>
    </clipPath>
  </defs>
  <!-- Contact shadow on scroll below -->
  <rect x="6" y="13" width="{{w-12}}" height="{{h-13}}" rx="16" fill="#591808" opacity="0.34"/>
  <!-- Chunky 3D mahogany sandstone bottom extrusion lip -->
  <rect x="4" y="10" width="{{w-8}}" height="{{h-12}}" rx="15" fill="url(#tc-lip)"/>
  <!-- Main carved terracotta body -->
  <g clip-path="url(#tc-clip)">
    <rect x="4" y="4" width="{{w-8}}" height="{{h-14}}" fill="url(#tc-face)"/>
    <!-- Warm sunlit brushed center highlight -->
    <ellipse cx="{{w*0.5}}" cy="{{h*0.36}}" rx="{{w*0.38}}" ry="{{h*0.24}}" fill="#FF9C52" opacity="0.28"/>
    <!-- Crisp bright apricot top specular bevel -->
    <path d="M 16,6.5 L {{w*0.255}},6.5 M {{w*0.315}},6.5 L {{w-16}},6.5" stroke="#FFB766" stroke-width="3.2" stroke-linecap="round" opacity="0.88"/>
    <!-- Subtle carved clay crack lines with warm catchlight -->
    <path d="M 22,{{h-18}} L 30,{{h-25}} L 38,{{h-23}}" fill="none" stroke="#8C260E" stroke-width="1.8" stroke-linecap="round" opacity="0.52"/>
    <path d="M 22,{{h-16.5}} L 30,{{h-23.5}} L 38,{{h-21.5}}" fill="none" stroke="#FA9250" stroke-width="1.2" stroke-linecap="round" opacity="0.52"/>
    <path d="M {{w-26}},12 L {{w-34}},19" fill="none" stroke="#8C260E" stroke-width="1.8" stroke-linecap="round" opacity="0.46"/>
    <!-- Subtle lower bevel shading just above 3D lip -->
    <rect x="4" y="{{h-16}}" width="{{w-8}}" height="6" fill="#9E2F12" opacity="0.32"/>
  </g>
</svg>
"""))

    # 4. Primary Hero CTA Terracotta Button (GET / OK / 保存设置 / 立即装备 / 开始探险)
    created.append(write_skin("terracotta_cta_btn.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cta-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F77F34"/>
      <stop offset="45%" stop-color="#E25A20"/>
      <stop offset="100%" stop-color="#C43D14"/>
    </linearGradient>
    <linearGradient id="cta-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#9E2D10"/>
      <stop offset="100%" stop-color="#761C09"/>
    </linearGradient>
    <clipPath id="cta-clip">
      <path d="
        M 15,3
        L {{w-15}},3
        Q {{w-3}},3 {{w-3}},15
        L {{w-3}},{{h-18}}
        Q {{w-3}},{{h-9}} {{w-15}},{{h-9}}
        L {{w*0.26}},{{h-9}} L {{w*0.235}},{{h-13.5}} L {{w*0.21}},{{h-9}}
        L 15,{{h-9}}
        Q 3,{{h-9}} 3,{{h-18}}
        L 3,15
        Q 3,3 15,3 Z"/>
    </clipPath>
  </defs>
  <rect x="5" y="11" width="{{w-10}}" height="{{h-11}}" rx="14" fill="#3B1106" opacity="0.36"/>
  <rect x="3" y="9" width="{{w-6}}" height="{{h-11}}" rx="14" fill="url(#cta-lip)"/>
  <g clip-path="url(#cta-clip)">
    <rect x="3" y="3" width="{{w-6}}" height="{{h-12}}" fill="url(#cta-face)"/>
    <!-- Glossy sunlit golden-amber top bevel -->
    <rect x="8" y="4.5" width="{{w-16}}" height="5.5" rx="3" fill="#FFC168" opacity="0.72"/>
    <ellipse cx="{{w*0.5}}" cy="{{h*0.36}}" rx="{{w*0.36}}" ry="{{h*0.24}}" fill="#FFA252" opacity="0.28"/>
    <!-- Carved right stone chip -->
    <polygon points="{{w-3}},{{h*0.36}} {{w-8.5}},{{h*0.42}} {{w-3}},{{h*0.48}}" fill="#8A250D" opacity="0.65"/>
    <path d="M 16,{{h-17}} L 23,{{h-22}}" stroke="#8A250D" stroke-width="1.6" stroke-linecap="round" opacity="0.45"/>
  </g>
</svg>
"""))

    # 5. Secondary Carved Sandstone Button (一键整理 / 出售)
    created.append(write_skin("terracotta_secondary_btn.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sec-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#E78344"/>
      <stop offset="52%" stop-color="#CE5F28"/>
      <stop offset="100%" stop-color="#B0461A"/>
    </linearGradient>
  </defs>
  <rect x="4" y="10" width="{{w-8}}" height="{{h-10}}" rx="13" fill="#4B1709" opacity="0.30"/>
  <rect x="3" y="8" width="{{w-6}}" height="{{h-10}}" rx="13" fill="#8B2D12"/>
  <rect x="3" y="3" width="{{w-6}}" height="{{h-11}}" rx="13" fill="url(#sec-face)"/>
  <line x1="15" y1="6" x2="{{w-15}}" y2="6" stroke="#FFB874" stroke-width="2.6" stroke-linecap="round" opacity="0.78"/>
  <polygon points="3,{{h*0.42}} 7.5,{{h*0.48}} 3,{{h*0.54}}" fill="#8B2D12" opacity="0.55"/>
</svg>
"""))

    # 6. Hero Turquoise-Gold Enamel Winged CTA Button (Main HUD Bottom-Right "开始探险")
    created.append(write_skin("hero_enamel_cta_btn.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="hcta-gold" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE14D"/>
      <stop offset="50%" stop-color="#F7A916"/>
      <stop offset="100%" stop-color="#CC6808"/>
    </linearGradient>
    <linearGradient id="hcta-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F57B30"/>
      <stop offset="48%" stop-color="#DC531D"/>
      <stop offset="100%" stop-color="#B83611"/>
    </linearGradient>
    <pattern id="hcta-mosaic" width="28" height="28" patternUnits="userSpaceOnUse" patternTransform="rotate(28)">
      <rect x="0" y="0" width="14" height="28" fill="#FFD326"/>
      <rect x="14" y="0" width="14" height="28" fill="#18C2FF"/>
    </pattern>
    <clipPath id="hcta-frame-clip">
      <rect x="2" y="2" width="{{w-4}}" height="{{h-10}}" rx="18"/>
    </clipPath>
  </defs>
  <!-- Deep drop shadow -->
  <rect x="5" y="12" width="{{w-10}}" height="{{h-12}}" rx="18" fill="#1D0A06" opacity="0.48"/>
  <!-- Chunky 3D bottom extrusion -->
  <rect x="2" y="10" width="{{w-4}}" height="{{h-12}}" rx="18" fill="#8D260E"/>
  <!-- Signature Gold & Turquoise Mosaic Enamel Outer Rim -->
  <g clip-path="url(#hcta-frame-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-10}}" fill="url(#hcta-mosaic)"/>
    <rect x="2" y="2" width="{{w-4}}" height="5" fill="#FFF2A8" opacity="0.45"/>
    <rect x="2" y="{{h-14}}" width="{{w-4}}" height="6" fill="#0B5F9E" opacity="0.28"/>
  </g>
  <!-- Inner carved terracotta core -->
  <rect x="8" y="8" width="{{w-16}}" height="{{h-22}}" rx="13" fill="url(#hcta-face)"/>
  <line x1="22" y1="11.5" x2="{{w-22}}" y2="11.5" stroke="#FFBE6B" stroke-width="3" stroke-linecap="round" opacity="0.82"/>
  <!-- Small jewel accent diamonds on left & right shoulders -->
  <polygon points="14,{{h*0.44}} 20,{{h*0.35}} 26,{{h*0.44}} 20,{{h*0.53}}" fill="#23D0FF"/>
  <polygon points="{{w-26}},{{h*0.44}} {{w-20}},{{h*0.35}} {{w-14}},{{h*0.44}} {{w-20}},{{h*0.53}}" fill="#23D0FF"/>
</svg>
"""))

    # 7. Straddling Carved Terracotta Close [X] Button (Exact OPTION [X])
    created.append(write_skin("terracotta_close_btn.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="close-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F27532"/>
      <stop offset="55%" stop-color="#D95420"/>
      <stop offset="100%" stop-color="#BA3B14"/>
    </linearGradient>
  </defs>
  <rect x="3" y="9" width="{{w-6}}" height="{{h-9}}" rx="11" fill="#471307" opacity="0.38"/>
  <rect x="2" y="7" width="{{w-4}}" height="{{h-9}}" rx="11" fill="#8C250D"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-10}}" rx="11" fill="url(#close-face)"/>
  <line x1="11" y1="5" x2="{{w-11}}" y2="5" stroke="#FFB566" stroke-width="2.6" stroke-linecap="round" opacity="0.85"/>
  <!-- Carved notch on top-left -->
  <polygon points="2,14 6,17 2,20" fill="#8C250D" opacity="0.65"/>
  <!-- Debossed carved-into-clay X (catchlight below + recessed dark terracotta core) -->
  <g stroke-linecap="round" stroke-width="5.6" fill="none">
    <path d="M {{w*0.32}},{{h*0.30}} L {{w*0.68}},{{h*0.64}} M {{w*0.68}},{{h*0.30}} L {{w*0.32}},{{h*0.64}}"
          stroke="#FA9452" transform="translate(0,1.8)" opacity="0.72"/>
    <path d="M {{w*0.32}},{{h*0.30}} L {{w*0.68}},{{h*0.64}} M {{w*0.68}},{{h*0.30}} L {{w*0.32}},{{h*0.64}}"
          stroke="#8E280F"/>
  </g>
</svg>
"""))

    # 8. Carved Debossed Terracotta Square Icon Buttons (Direct match to reference's bottom-left 8 stone buttons!)
    def make_square_stone_btn(filename: str, glyph_svg: str, red_dot: bool = False) -> Path:
        dot_svg = ""
        if red_dot:
            dot_svg = r"""
  <circle cx="{{w-9}}" cy="10" r="8.5" fill="#9E1A1F"/>
  <circle cx="{{w-9}}" cy="9" r="7.5" fill="#FF3B47"/>
  <circle cx="{{w-11}}" cy="6.8" r="2.2" fill="#FFADB3" opacity="0.85"/>
"""
        svg = f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{{{w}}}} {{{{h}}}}" width="{{{{w}}}}" height="{{{{h}}}}">
  <defs>
    <linearGradient id="sq-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F47D36"/>
      <stop offset="52%" stop-color="#DE5D23"/>
      <stop offset="100%" stop-color="#BE4016"/>
    </linearGradient>
  </defs>
  <rect x="4" y="10" width="{{{{w-8}}}}" height="{{{{h-10}}}}" rx="13" fill="#2A0C05" opacity="0.40"/>
  <rect x="2" y="7" width="{{{{w-4}}}}" height="{{{{h-9}}}}" rx="13" fill="#8F280E"/>
  <rect x="2" y="2" width="{{{{w-4}}}}" height="{{{{h-10}}}}" rx="13" fill="url(#sq-face)"/>
  <line x1="12" y1="5.2" x2="{{{{w-12}}}}" y2="5.2" stroke="#FFBC6B" stroke-width="2.8" stroke-linecap="round" opacity="0.85"/>
  <polygon points="{{{{w-2}}}},{{{{h*0.62}}}} {{{{w-6.5}}}},{{{{h*0.68}}}} {{{{w-2}}}},{{{{h*0.74}}}}" fill="#8F280E" opacity="0.65"/>
  <!-- Subtle inset catchlight + recessed terracotta stamped icon -->
  <g transform="translate(0,1.7)" opacity="0.72" fill="#FB9552" stroke="#FB9552">{glyph_svg}</g>
  <g fill="#8F2910" stroke="#8F2910">{glyph_svg}</g>
  {dot_svg}
</svg>
"""
        return write_skin(filename, svg)

    # Gear (Settings)
    created.append(make_square_stone_btn(
        "btn_stone_gear.svg",
        r"""
    <circle cx="{{w*0.5}}" cy="{{h*0.46}}" r="11" fill="none" stroke-width="5.2"/>
    <g stroke-width="5.4" stroke-linecap="round">
      <line x1="{{w*0.5}}" y1="{{h*0.21}}" x2="{{w*0.5}}" y2="{{h*0.27}}"/>
      <line x1="{{w*0.5}}" y1="{{h*0.65}}" x2="{{w*0.5}}" y2="{{h*0.71}}"/>
      <line x1="{{w*0.25}}" y1="{{h*0.46}}" x2="{{w*0.31}}" y2="{{h*0.46}}"/>
      <line x1="{{w*0.69}}" y1="{{h*0.46}}" x2="{{w*0.75}}" y2="{{h*0.46}}"/>
      <line x1="{{w*0.32}}" y1="{{h*0.29}}" x2="{{w*0.37}}" y2="{{h*0.34}}"/>
      <line x1="{{w*0.63}}" y1="{{h*0.58}}" x2="{{w*0.68}}" y2="{{h*0.63}}"/>
      <line x1="{{w*0.68}}" y1="{{h*0.29}}" x2="{{w*0.63}}" y2="{{h*0.34}}"/>
      <line x1="{{w*0.37}}" y1="{{h*0.58}}" x2="{{w*0.32}}" y2="{{h*0.63}}"/>
    </g>
    <circle cx="{{w*0.5}}" cy="{{h*0.46}}" r="4.2" stroke="none"/>
"""
    ))

    # Mail / Notice (with coral alert dot)
    created.append(make_square_stone_btn(
        "btn_stone_mail.svg",
        r"""
    <rect x="{{w*0.24}}" y="{{h*0.29}}" width="{{w*0.52}}" height="{{h*0.34}}" rx="4" fill="none" stroke-width="4.2"/>
    <path d="M {{w*0.26}},{{h*0.32}} L {{w*0.5}},{{h*0.49}} L {{w*0.74}},{{h*0.32}}" fill="none" stroke-width="4.0" stroke-linecap="round" stroke-linejoin="round"/>
""",
        red_dot=True,
    ))

    # Help '?' (Direct match to reference's '?' stone button!)
    created.append(make_square_stone_btn(
        "btn_stone_help.svg",
        r"""
    <path d="M {{w*0.36}},{{h*0.33}} C {{w*0.36}},{{h*0.20}} {{w*0.64}},{{h*0.20}} {{w*0.64}},{{h*0.35}} C {{w*0.64}},{{h*0.45}} {{w*0.50}},{{h*0.45}} {{w*0.50}},{{h*0.54}}"
          fill="none" stroke-width="6.2" stroke-linecap="round"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.67}}" r="3.6" stroke="none"/>
"""
    ))

    # Reset / Undo curved arrow (Direct match to reference's curved arrow stone button!)
    created.append(make_square_stone_btn(
        "btn_stone_reset.svg",
        r"""
    <path d="M {{w*0.36}},{{h*0.34}} A 13,13 0 1,1 {{w*0.34}},{{h*0.57}}" fill="none" stroke-width="5.2" stroke-linecap="round"/>
    <polygon points="{{w*0.23}},{{h*0.33}} {{w*0.41}},{{h*0.24}} {{w*0.41}},{{h*0.43}}" stroke="none"/>
"""
    ))

    # Graphics Quality Bars (Direct match to reference's 3-bar chart stone button!)
    created.append(make_square_stone_btn(
        "btn_stone_bars.svg",
        r"""
    <rect x="{{w*0.25}}" y="{{h*0.47}}" width="7.5" height="{{h*0.20}}" rx="2.5" stroke="none"/>
    <rect x="{{w*0.44}}" y="{{h*0.25}}" width="7.5" height="{{h*0.42}}" rx="2.5" stroke="none"/>
    <rect x="{{w*0.63}}" y="{{h*0.36}}" width="7.5" height="{{h*0.31}}" rx="2.5" stroke="none"/>
"""
    ))

    # Globe / Language
    created.append(make_square_stone_btn(
        "btn_stone_globe.svg",
        r"""
    <circle cx="{{w*0.5}}" cy="{{h*0.46}}" r="14" fill="none" stroke-width="3.6"/>
    <ellipse cx="{{w*0.5}}" cy="{{h*0.46}}" rx="6.5" ry="14" fill="none" stroke-width="2.8"/>
    <line x1="{{w*0.26}}" y1="{{h*0.46}}" x2="{{w*0.74}}" y2="{{h*0.46}}" stroke-width="2.8"/>
    <line x1="{{w*0.30}}" y1="{{h*0.35}}" x2="{{w*0.70}}" y2="{{h*0.35}}" stroke-width="2.4"/>
    <line x1="{{w*0.30}}" y1="{{h*0.57}}" x2="{{w*0.70}}" y2="{{h*0.57}}" stroke-width="2.4"/>
"""
    ))

    # Backpack Satchel (HUD bottom-right nav)
    created.append(make_square_stone_btn(
        "btn_stone_bag.svg",
        r"""
    <path d="M {{w*0.38}},{{h*0.29}} C {{w*0.38}},{{h*0.18}} {{w*0.62}},{{h*0.18}} {{w*0.62}},{{h*0.29}}" fill="none" stroke-width="4.2" stroke-linecap="round"/>
    <rect x="{{w*0.26}}" y="{{h*0.29}}" width="{{w*0.48}}" height="{{h*0.40}}" rx="7" stroke="none"/>
    <rect x="{{w*0.33}}" y="{{h*0.44}}" width="{{w*0.34}}" height="4.2" rx="2" fill="#E36226" stroke="none"/>
    <rect x="{{w*0.46}}" y="{{h*0.41}}" width="6.5" height="9" rx="2" fill="#E36226" stroke="none"/>
""",
        red_dot=True,
    ))

    # Island Build Hammer (HUD bottom-right nav)
    created.append(make_square_stone_btn(
        "btn_stone_build.svg",
        r"""
    <rect x="{{w*0.27}}" y="{{h*0.25}}" width="{{w*0.46}}" height="11" rx="4" stroke="none"/>
    <rect x="{{w*0.44}}" y="{{h*0.35}}" width="9.5" height="{{h*0.34}}" rx="3.5" stroke="none"/>
"""
    ))

    # Island Codex / Book (HUD bottom-right nav)
    created.append(make_square_stone_btn(
        "btn_stone_codex.svg",
        r"""
    <rect x="{{w*0.28}}" y="{{h*0.24}}" width="{{w*0.44}}" height="{{h*0.44}}" rx="5" stroke="none"/>
    <line x1="{{w*0.37}}" y1="{{h*0.27}}" x2="{{w*0.37}}" y2="{{h*0.65}}" stroke="#E36226" stroke-width="3"/>
    <line x1="{{w*0.44}}" y1="{{h*0.38}}" x2="{{w*0.64}}" y2="{{h*0.38}}" stroke="#E36226" stroke-width="3" stroke-linecap="round"/>
    <line x1="{{w*0.44}}" y1="{{h*0.48}}" x2="{{w*0.61}}" y2="{{h*0.48}}" stroke="#E36226" stroke-width="3" stroke-linecap="round"/>
"""
    ))

    # 9. EXACT Reference Mosaic-Striped Toggle Switches (ON / OFF)
    def make_mosaic_toggle(filename: str, is_on: bool) -> Path:
        knob_cx = "{{w-22}}" if is_on else "22"
        label_txt = "开" if is_on else "关"
        track_fill = r"""
    <rect x="7" y="7" width="{{w-14}}" height="{{h-18}}" rx="13" fill="#9E3112"/>
    <rect x="7" y="10" width="{{w-14}}" height="{{h-21}}" rx="11" fill="#C4481B"/>
""" + (
            r"""<rect x="10" y="11" width="{{w-36}}" height="{{h-24}}" rx="10" fill="#14B3F5" opacity="0.88"/>
    <rect x="13" y="13" width="{{w-44}}" height="4" rx="2" fill="#9AF0FF" opacity="0.72"/>"""
            if is_on else
            r"""<rect x="10" y="11" width="{{w-20}}" height="{{h-24}}" rx="10" fill="#A63816" opacity="0.65"/>"""
        )
        knob_grad = (
            '<stop offset="0%" stop-color="#FFA54F"/><stop offset="55%" stop-color="#E66424"/><stop offset="100%" stop-color="#BE3F15"/>'
            if is_on else
            '<stop offset="0%" stop-color="#E87A3F"/><stop offset="55%" stop-color="#C95221"/><stop offset="100%" stop-color="#A13613"/>'
        )
        svg = f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{{{w}}}} {{{{h}}}}" width="{{{{w}}}}" height="{{{{h}}}}">
  <defs>
    <pattern id="tog-mosaic" width="22" height="22" patternUnits="userSpaceOnUse" patternTransform="rotate(24)">
      <rect x="0" y="0" width="11" height="22" fill="#FFD326"/>
      <rect x="11" y="0" width="11" height="22" fill="#18C2FF"/>
    </pattern>
    <linearGradient id="knob-grad" x1="0" y1="0" x2="0" y2="1">{knob_grad}</linearGradient>
    <clipPath id="tog-clip"><rect x="2" y="2" width="{{{{w-4}}}}" height="{{{{h-8}}}}" rx="18"/></clipPath>
  </defs>
  <!-- Bottom terracotta 3D lip -->
  <rect x="2" y="7" width="{{{{w-4}}}}" height="{{{{h-9}}}}" rx="18" fill="#8C280F"/>
  <!-- Gold & Turquoise Mosaic Enamel Outer Frame (EXACT reference toggle!) -->
  <g clip-path="url(#tog-clip)">
    <rect x="2" y="2" width="{{{{w-4}}}}" height="{{{{h-8}}}}" fill="url(#tog-mosaic)"/>
    <rect x="2" y="2" width="{{{{w-4}}}}" height="4" fill="#FFF4AE" opacity="0.45"/>
  </g>
  <!-- Recessed terracotta inner trough -->
  {track_fill}
  <!-- Chunky circular sliding terracotta knob -->
  <circle cx="{knob_cx}" cy="{{{{h*0.50}}}}" r="16.5" fill="#7D200B"/>
  <circle cx="{knob_cx}" cy="{{{{h*0.46}}}}" r="16.0" fill="url(#knob-grad)"/>
  <ellipse cx="{knob_cx}" cy="{{{{h*0.26}}}}" rx="8.0" ry="2.6" fill="#FFD59E" opacity="0.52"/>
  <!-- Bold crisp Chinese ON/OFF indicator dead-centered on knob -->
  <text x="{knob_cx}" y="{{{{h*0.495}}}}" text-anchor="middle" dominant-baseline="central" font-family="Microsoft YaHei, SimHei" font-size="15.5" font-weight="700" fill="#781E09">{label_txt}</text>
  <text x="{knob_cx}" y="{{{{h*0.46}}}}" text-anchor="middle" dominant-baseline="central" font-family="Microsoft YaHei, SimHei" font-size="15.5" font-weight="700" fill="#FFFDF8">{label_txt}</text>
</svg>
"""
        return write_skin(filename, svg)

    created.append(make_mosaic_toggle("mosaic_toggle_on.svg", True))
    created.append(make_mosaic_toggle("mosaic_toggle_off.svg", False))

    # 10. EXACT Reference Glossy Turquoise Sliders + Golden Spherical Knob
    def make_turquoise_slider(filename: str, pct: float) -> Path:
        f_ratio = max(0.08, min(0.95, pct))
        svg = f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{{{w}}}} {{{{h}}}}" width="{{{{w}}}}" height="{{{{h}}}}">
  <defs>
    <linearGradient id="sl-housing" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#EE7231"/>
      <stop offset="55%" stop-color="#D4531E"/>
      <stop offset="100%" stop-color="#AE3814"/>
    </linearGradient>
    <linearGradient id="sl-aqua" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#4AE2FF"/>
      <stop offset="42%" stop-color="#14B9FA"/>
      <stop offset="100%" stop-color="#057DD1"/>
    </linearGradient>
    <radialGradient id="gold-knob" cx="38%" cy="30%" r="65%">
      <stop offset="0%" stop-color="#FFF58C"/>
      <stop offset="42%" stop-color="#FFD426"/>
      <stop offset="84%" stop-color="#F2940A"/>
      <stop offset="100%" stop-color="#C85D06"/>
    </radialGradient>
  </defs>
  <!-- Outer carved terracotta slider frame -->
  <rect x="2" y="7" width="{{{{w-4}}}}" height="{{{{h-9}}}}" rx="11" fill="#8F280E"/>
  <rect x="2" y="3" width="{{{{w-4}}}}" height="{{{{h-10}}}}" rx="11" fill="url(#sl-housing)"/>
  <line x1="12" y1="5.5" x2="{{{{w-12}}}}" y2="5.5" stroke="#FFB566" stroke-width="2" stroke-linecap="round" opacity="0.72"/>
  <!-- Deep recessed slot trough -->
  <rect x="8" y="8" width="{{{{w-16}}}}" height="{{{{h-18}}}}" rx="7" fill="#7D230D"/>
  <rect x="8" y="10" width="{{{{w-16}}}}" height="{{{{h-20}}}}" rx="6" fill="#A63816"/>
  <!-- Vivid glossy turquoise fill bar -->
  <rect x="9" y="9" width="{{{{w*{f_ratio:.3f}}}}}" height="{{{{h-20}}}}" rx="6" fill="url(#sl-aqua)"/>
  <rect x="12" y="10.5" width="{{{{w*{max(0.05, f_ratio - 0.04):.3f}}}}}" height="4.5" rx="2.2" fill="#B5F6FF" opacity="0.82"/>
  <!-- Glossy golden spherical knob (EXACT reference Music/Effect slider!) -->
  <circle cx="{{{{w*{f_ratio:.3f}}}}}" cy="{{{{h*0.52}}}}" r="14.0" fill="#8C280E" opacity="0.58"/>
  <circle cx="{{{{w*{f_ratio:.3f}}}}}" cy="{{{{h*0.47}}}}" r="13.5" fill="url(#gold-knob)"/>
  <circle cx="{{{{w*{f_ratio:.3f}}}}}" cy="{{{{h*0.47}}}}" r="10.5" fill="none" stroke="#FFE97A" stroke-width="1.4" opacity="0.58"/>
  <ellipse cx="{{{{w*{f_ratio:.3f}}}}}" cy="{{{{h*0.32}}}}" rx="5.5" ry="3.0" fill="#FFFBE0" opacity="0.84"/>
</svg>
"""
        return write_skin(filename, svg)

    # 10b. Dedicated Juicy Glossy Turquoise Progress Bars (for compact 20-28px XP / Quest / Durability bars!)
    def make_mini_progress_bar(filename: str, pct: float) -> Path:
        f_ratio = max(0.08, min(0.96, pct))
        svg = f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{{{w}}}} {{{{h}}}}" width="{{{{w}}}}" height="{{{{h}}}}">
  <defs>
    <linearGradient id="pb-frame" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#E6692B"/>
      <stop offset="100%" stop-color="#B13914"/>
    </linearGradient>
    <linearGradient id="pb-aqua" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#52E5FF"/>
      <stop offset="46%" stop-color="#14BAFA"/>
      <stop offset="100%" stop-color="#057AD0"/>
    </linearGradient>
  </defs>
  <!-- Carved terracotta trough outer housing -->
  <rect x="1" y="3" width="{{{{w-2}}}}" height="{{{{h-3}}}}" rx="9" fill="#89250D"/>
  <rect x="1" y="1" width="{{{{w-2}}}}" height="{{{{h-4}}}}" rx="9" fill="url(#pb-frame)"/>
  <!-- Recessed inner bed -->
  <rect x="4" y="4" width="{{{{w-8}}}}" height="{{{{h-10}}}}" rx="6" fill="#7D220D"/>
  <rect x="4" y="5.5" width="{{{{w-8}}}}" height="{{{{h-11.5}}}}" rx="5" fill="#9E3314"/>
  <!-- Full-height glossy turquoise progress fill -->
  <rect x="5" y="4.5" width="{{{{w*{f_ratio:.3f}}}}}" height="{{{{h-11}}}}" rx="5" fill="url(#pb-aqua)"/>
  <rect x="8" y="6" width="{{{{w*{max(0.05, f_ratio - 0.04):.3f}}}}}" height="3.6" rx="1.8" fill="#BDF7FF" opacity="0.82"/>
</svg>
"""
        return write_skin(filename, svg)

    created.append(make_turquoise_slider("turquoise_slider_82.svg", 0.80))
    created.append(make_turquoise_slider("turquoise_slider_65.svg", 0.64))
    created.append(make_turquoise_slider("turquoise_slider_90.svg", 0.88))
    created.append(make_mini_progress_bar("turquoise_bar_78.svg", 0.76))
    created.append(make_mini_progress_bar("turquoise_bar_92.svg", 0.89))
    created.append(make_mini_progress_bar("turquoise_bar_65.svg", 0.60))

    # 11. Carved Sandstone Item Slots (Normal & Turquoise-Gold Mosaic Selected!)
    created.append(write_skin("slot_card_normal.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="slot-rim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#D47442"/>
      <stop offset="100%" stop-color="#EFA272"/>
    </linearGradient>
    <linearGradient id="slot-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#E79868"/>
      <stop offset="30%" stop-color="#F6BA8A"/>
      <stop offset="100%" stop-color="#FFD6AC"/>
    </linearGradient>
  </defs>
  <!-- Subtle bottom sunlit catchlight rim under recessed slot -->
  <rect x="2" y="3" width="{{w-4}}" height="{{h-3}}" rx="15" fill="#FFE6C4" opacity="0.72"/>
  <!-- Outer recessed stone bezel -->
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="15" fill="url(#slot-rim)"/>
  <!-- Inner warm sand-parchment bed -->
  <rect x="6" y="6" width="{{w-12}}" height="{{h-13}}" rx="11" fill="url(#slot-bed)"/>
  <!-- Inner top recessed shadow -->
  <path d="M 16,6.5 L {{w-16}},6.5" stroke="#B6552C" stroke-width="2.6" stroke-linecap="round" opacity="0.48"/>
  <!-- Small carved stone corner nick -->
  <polygon points="{{w-2}},16 {{w-6}},19 {{w-2}},22" fill="#B6552C" opacity="0.42"/>
</svg>
"""))

    created.append(write_skin("slot_card_selected.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <pattern id="sel-mosaic" width="24" height="24" patternUnits="userSpaceOnUse" patternTransform="rotate(30)">
      <rect x="0" y="0" width="12" height="24" fill="#FFD626"/>
      <rect x="12" y="0" width="12" height="24" fill="#18C4FF"/>
    </pattern>
    <radialGradient id="sel-glow" cx="50%" cy="46%" r="58%">
      <stop offset="0%" stop-color="#FFFDF0"/>
      <stop offset="68%" stop-color="#FFE4A8"/>
      <stop offset="100%" stop-color="#F7B779"/>
    </radialGradient>
    <clipPath id="sel-clip"><rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="16"/></clipPath>
  </defs>
  <!-- Extruded golden-terracotta bottom lip -->
  <rect x="2" y="6" width="{{w-4}}" height="{{h-8}}" rx="16" fill="#A63A12"/>
  <!-- Turquoise-Gold Mosaic Enamel Frame -->
  <g clip-path="url(#sel-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" fill="url(#sel-mosaic)"/>
    <rect x="2" y="2" width="{{w-4}}" height="4" fill="#FFF7BA" opacity="0.52"/>
  </g>
  <!-- Bright sunlit hero slot interior -->
  <rect x="8" y="8" width="{{w-16}}" height="{{h-18}}" rx="11" fill="url(#sel-glow)"/>
  <rect x="8" y="8" width="{{w-16}}" height="{{h-18}}" rx="11" fill="none" stroke="#FFF9E0" stroke-width="2" opacity="0.85"/>
</svg>
"""))

    # 12. HUD Quickbar Slot & Dock Rail
    created.append(write_skin("hud_dock_rail.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="dock-stone" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#EC7535"/>
      <stop offset="45%" stop-color="#D25220"/>
      <stop offset="100%" stop-color="#B03A14"/>
    </linearGradient>
    <pattern id="dock-mosaic" width="22" height="22" patternUnits="userSpaceOnUse" patternTransform="rotate(24)">
      <rect x="0" y="0" width="11" height="22" fill="#FFD326"/>
      <rect x="11" y="0" width="11" height="22" fill="#18C2FF"/>
    </pattern>
    <clipPath id="dock-clip"><rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="20"/></clipPath>
  </defs>
  <rect x="8" y="13" width="{{w-16}}" height="{{h-13}}" rx="20" fill="#1E0B05" opacity="0.44"/>
  <rect x="4" y="10" width="{{w-8}}" height="{{h-12}}" rx="20" fill="#84240D"/>
  <g clip-path="url(#dock-clip)">
    <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" fill="url(#dock-stone)"/>
    <!-- Signature Gold & Turquoise Mosaic Trim Caps on Left & Right ends -->
    <rect x="4" y="4" width="18" height="{{h-12}}" fill="url(#dock-mosaic)"/>
    <rect x="{{w-22}}" y="4" width="18" height="{{h-12}}" fill="url(#dock-mosaic)"/>
    <rect x="22" y="4" width="3" height="{{h-12}}" fill="#8A260D" opacity="0.55"/>
    <rect x="{{w-25}}" y="4" width="3" height="{{h-12}}" fill="#8A260D" opacity="0.55"/>
    <!-- Inner recessed parchment bed -->
    <rect x="27" y="10" width="{{w-54}}" height="{{h-24}}" rx="14" fill="#F8BC8B"/>
    <line x1="28" y1="6.8" x2="{{w-28}}" y2="6.8" stroke="#FFB766" stroke-width="2.5" stroke-linecap="round" opacity="0.82"/>
  </g>
</svg>
"""))

    # 13. HUD Resource Currency Pill (Gold / Gem / Energy)
    created.append(write_skin("enamel_resource_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="pill-body" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#D95D26"/>
      <stop offset="55%" stop-color="#B94118"/>
      <stop offset="100%" stop-color="#9A2E11"/>
    </linearGradient>
    <linearGradient id="pill-plus" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#3FE0FF"/>
      <stop offset="100%" stop-color="#0789DF"/>
    </linearGradient>
  </defs>
  <rect x="18" y="10" width="{{w-20}}" height="{{h-12}}" rx="18" fill="#1F0B06" opacity="0.40"/>
  <rect x="16" y="8" width="{{w-18}}" height="{{h-12}}" rx="18" fill="#7C210B"/>
  <rect x="16" y="4" width="{{w-18}}" height="{{h-12}}" rx="18" fill="url(#pill-body)"/>
  <!-- Inner recessed dark mahogany value trough -->
  <rect x="24" y="9" width="{{w-56}}" height="{{h-22}}" rx="13" fill="#7D230E" opacity="0.72"/>
  <line x1="32" y1="6.5" x2="{{w-32}}" y2="6.5" stroke="#FFA857" stroke-width="2.2" stroke-linecap="round" opacity="0.76"/>
  <!-- Glossy turquoise + add button on right end -->
  <circle cx="{{w-19}}" cy="{{h*0.48}}" r="13" fill="#04599E"/>
  <circle cx="{{w-19}}" cy="{{h*0.44}}" r="12.5" fill="url(#pill-plus)"/>
  <path d="M {{w-24}},{{h*0.44}} L {{w-14}},{{h*0.44}} M {{w-19}},{{h*0.33}} L {{w-19}},{{h*0.55}}"
        stroke="#FFFFFF" stroke-width="3.2" stroke-linecap="round"/>
</svg>
"""))

    # 14. HUD Player Profile Status Ribbon + Mosaic Avatar Ring
    created.append(write_skin("hud_profile_plate.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="prof-stone" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#EF7734"/>
      <stop offset="52%" stop-color="#D4531F"/>
      <stop offset="100%" stop-color="#B03A14"/>
    </linearGradient>
    <linearGradient id="prof-parch" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFD8AE"/>
      <stop offset="100%" stop-color="#F2AA78"/>
    </linearGradient>
    <pattern id="prof-mosaic" width="20" height="20" patternUnits="userSpaceOnUse" patternTransform="rotate(25)">
      <rect x="0" y="0" width="10" height="20" fill="#FFD426"/>
      <rect x="10" y="0" width="10" height="20" fill="#18C4FF"/>
    </pattern>
    <clipPath id="ring-clip"><circle cx="48" cy="48" r="44"/></clipPath>
  </defs>
  <!-- Right status ribbon shadow & 3D extrusion -->
  <rect x="64" y="19" width="{{w-68}}" height="{{h-26}}" rx="18" fill="#1F0B06" opacity="0.40"/>
  <rect x="62" y="16" width="{{w-66}}" height="{{h-26}}" rx="18" fill="#8A260E"/>
  <rect x="62" y="10" width="{{w-66}}" height="{{h-26}}" rx="18" fill="url(#prof-stone)"/>
  <!-- Inner parchment nameplate panel -->
  <rect x="78" y="16" width="{{w-90}}" height="{{h-38}}" rx="12" fill="url(#prof-parch)"/>
  <line x1="88" y1="13" x2="{{w-24}}" y2="13" stroke="#FFBC6B" stroke-width="2.4" stroke-linecap="round" opacity="0.80"/>
  <!-- Left circular gold-turquoise mosaic avatar frame -->
  <circle cx="48" cy="53" r="45" fill="#1F0B06" opacity="0.42"/>
  <circle cx="48" cy="51" r="45" fill="#8C260E"/>
  <g clip-path="url(#ring-clip)">
    <circle cx="48" cy="48" r="44" fill="url(#prof-mosaic)"/>
  </g>
  <!-- Warm sunlit interior medallion behind explorer portrait -->
  <circle cx="48" cy="48" r="36" fill="#C44619"/>
  <circle cx="48" cy="48" r="33.5" fill="#FFE6BD"/>
</svg>
"""))

    # 15. HUD Mini Island Compass Disc (Bottom-Left)
    created.append(write_skin("hud_compass_disc.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <pattern id="cmp-mosaic" width="22" height="22" patternUnits="userSpaceOnUse" patternTransform="rotate(20)">
      <rect x="0" y="0" width="11" height="22" fill="#FFD326"/>
      <rect x="11" y="0" width="11" height="22" fill="#18C2FF"/>
    </pattern>
    <radialGradient id="cmp-sea" cx="45%" cy="40%" r="60%">
      <stop offset="0%" stop-color="#3AE0FF"/>
      <stop offset="68%" stop-color="#0E9CE0"/>
      <stop offset="100%" stop-color="#0A64A6"/>
    </radialGradient>
    <clipPath id="cmp-outer"><circle cx="{{w*0.5}}" cy="{{h*0.47}}" r="{{w*0.44}}"/></clipPath>
    <clipPath id="cmp-inner"><circle cx="{{w*0.5}}" cy="{{h*0.47}}" r="{{w*0.36}}"/></clipPath>
  </defs>
  <circle cx="{{w*0.5}}" cy="{{h*0.53}}" r="{{w*0.45}}" fill="#1D0A06" opacity="0.46"/>
  <circle cx="{{w*0.5}}" cy="{{h*0.51}}" r="{{w*0.45}}" fill="#8C260E"/>
  <g clip-path="url(#cmp-outer)">
    <circle cx="{{w*0.5}}" cy="{{h*0.47}}" r="{{w*0.44}}" fill="url(#cmp-mosaic)"/>
  </g>
  <circle cx="{{w*0.5}}" cy="{{h*0.47}}" r="{{w*0.38}}" fill="#B63F15"/>
  <!-- Stylized Mini Island Lagoon Map inside compass -->
  <g clip-path="url(#cmp-inner)">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" fill="url(#cmp-sea)"/>
    <!-- Stylized sandy island cove & palm patch -->
    <path d="M 10,{{h*0.52}} Q 38,{{h*0.34}} 58,{{h*0.45}} Q 74,{{h*0.58}} 46,{{h*0.76}} L 10,{{h*0.78}} Z" fill="#F8C587"/>
    <path d="M 18,{{h*0.56}} Q 36,{{h*0.44}} 50,{{h*0.52}} Q 54,{{h*0.64}} 32,{{h*0.70}} Z" fill="#2BA866"/>
    <ellipse cx="{{w*0.72}}" cy="{{h*0.30}}" rx="16" ry="10" fill="#F8C587"/>
    <ellipse cx="{{w*0.72}}" cy="{{h*0.29}}" rx="10" ry="6" fill="#2BA866"/>
    <!-- Dashed golden treasure trail -->
    <path d="M {{w*0.44}},{{h*0.52}} Q {{w*0.56}},{{h*0.40}} {{w*0.70}},{{h*0.30}}"
          fill="none" stroke="#FFE45C" stroke-width="2.4" stroke-dasharray="4,4" stroke-linecap="round"/>
    <!-- Red X treasure spot -->
    <path d="M {{w*0.68}},{{h*0.26}} L {{w*0.75}},{{h*0.33}} M {{w*0.75}},{{h*0.26}} L {{w*0.68}},{{h*0.33}}"
          stroke="#FF3B47" stroke-width="2.8" stroke-linecap="round"/>
    <!-- Player golden arrow marker -->
    <polygon points="{{w*0.46}},{{h*0.44}} {{w*0.53}},{{h*0.56}} {{w*0.46}},{{h*0.53}} {{w*0.39}},{{h*0.56}}" fill="#FFF8D0" stroke="#A63512" stroke-width="1.6"/>
  </g>
  <!-- Compass N/E/S/W golden pips -->
  <polygon points="{{w*0.5}},4 {{w*0.56}},13 {{w*0.44}},13" fill="#FFD833"/>
</svg>
"""))

    # 16. Tabs (Active Terracotta + Turquoise Enamel Stripe vs. Recessed Parchment Inactive)
    created.append(write_skin("tab_active_terracotta.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tab-act" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F27632"/>
      <stop offset="55%" stop-color="#D75420"/>
      <stop offset="100%" stop-color="#B83B14"/>
    </linearGradient>
    <clipPath id="tab-clip"><rect x="2" y="2" width="{{w-4}}" height="{{h-8}}" rx="11"/></clipPath>
  </defs>
  <rect x="2" y="6" width="{{w-4}}" height="{{h-8}}" rx="11" fill="#8C260E"/>
  <g clip-path="url(#tab-clip)">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-8}}" fill="url(#tab-act)"/>
    <!-- Signature turquoise enamel cap bar -->
    <rect x="2" y="2" width="{{w-4}}" height="6.5" fill="#1BC5FF"/>
    <rect x="12" y="3" width="{{w-24}}" height="2.2" rx="1" fill="#AEF5FF" opacity="0.78"/>
  </g>
</svg>
"""))

    created.append(write_skin("tab_inactive_parchment.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="tab-inact" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#DF8958"/>
      <stop offset="100%" stop-color="#ECA070"/>
    </linearGradient>
  </defs>
  <rect x="2" y="4" width="{{w-4}}" height="{{h-6}}" rx="11" fill="#FFE6C4" opacity="0.58"/>
  <rect x="2" y="3" width="{{w-4}}" height="{{h-7}}" rx="11" fill="url(#tab-inact)"/>
  <line x1="12" y1="5.5" x2="{{w-12}}" y2="5.5" stroke="#B6542B" stroke-width="2" stroke-linecap="round" opacity="0.38"/>
</svg>
"""))

    # 17. Recessed Parchment Detail Subcard (Right Column of Backpack + Settings Sections)
    created.append(write_skin("detail_subcard_parchment.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sub-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#EBA070"/>
      <stop offset="22%" stop-color="#F7BC8E"/>
      <stop offset="100%" stop-color="#FFD4A8"/>
    </linearGradient>
  </defs>
  <rect x="2" y="3" width="{{w-4}}" height="{{h-3}}" rx="18" fill="#FFEBCE" opacity="0.72"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-5}}" rx="18" fill="#CF6D3D"/>
  <rect x="6" y="6" width="{{w-12}}" height="{{h-13}}" rx="14" fill="url(#sub-bed)"/>
  <line x1="20" y1="8.5" x2="{{w-20}}" y2="8.5" stroke="#B6542B" stroke-width="2.4" stroke-linecap="round" opacity="0.40"/>
</svg>
"""))

    # 18. Reference LEVEL-1 Chunky Bevelled 3-Star Rows (3/3 Gold & 2/3 Gold)
    def make_star_row(filename: str, lit_count: int) -> Path:
        star_path = "M 0,-15 L 4.4,-5.4 L 15,-4.2 L 7.1,2.8 L 9.2,13.2 L 0,8.0 L -9.2,13.2 L -7.1,2.8 L -15,-4.2 L -4.4,-5.4 Z"
        stars = []
        positions = [(-32, 2, 0.92), (0, -4, 1.12), (32, 2, 0.92)]
        for idx, (dx, dy, sc) in enumerate(positions):
            if idx < lit_count:
                stars.append(f"""
    <g transform="translate({dx},{dy}) scale({sc})">
      <path d="{star_path}" transform="translate(0,3.2)" fill="#9E3110"/>
      <path d="{star_path}" fill="url(#star-lit)"/>
      <path d="M 0,-11 L 2.8,-4.5 L 10,-3.5 L 4.6,1.2 L -4.6,1.2 L -10,-3.5 L -2.8,-4.5 Z" fill="#FFF29C" opacity="0.58"/>
    </g>""")
            else:
                stars.append(f"""
    <g transform="translate({dx},{dy}) scale({sc})">
      <path d="{star_path}" transform="translate(0,2.2)" fill="#F9BD8E" opacity="0.65"/>
      <path d="{star_path}" fill="#A64622"/>
    </g>""")
        svg = f"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{{{w}}}} {{{{h}}}}" width="{{{{w}}}}" height="{{{{h}}}}">
  <defs>
    <linearGradient id="star-lit" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE447"/>
      <stop offset="52%" stop-color="#FFA918"/>
      <stop offset="100%" stop-color="#E2640E"/>
    </linearGradient>
  </defs>
  <g transform="translate({{{{w*0.5}}}},{{{{h*0.54}}}})">
    {"".join(stars)}
  </g>
</svg>
"""
        return write_skin(filename, svg)

    created.append(make_star_row("stars_3_of_3.svg", 3))
    created.append(make_star_row("stars_2_of_3.svg", 2))

    # 19. Turquoise Rarity Pill & Gold Level Badge
    created.append(write_skin("badge_turquoise_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="aq-pill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#35D7FF"/>
      <stop offset="55%" stop-color="#0CA1EA"/>
      <stop offset="100%" stop-color="#0570BA"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-6}}" rx="12" fill="#064A82"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="12" fill="url(#aq-pill)"/>
  <line x1="12" y1="5" x2="{{w-12}}" y2="5" stroke="#B6F6FF" stroke-width="2.2" stroke-linecap="round" opacity="0.80"/>
</svg>
"""))

    created.append(write_skin("badge_gold_pill.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="gd-pill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE24D"/>
      <stop offset="55%" stop-color="#F5A114"/>
      <stop offset="100%" stop-color="#CE650A"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-6}}" rx="11" fill="#8C280E"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="11" fill="url(#gd-pill)"/>
  <line x1="10" y1="5" x2="{{w-10}}" y2="5" stroke="#FFF7BE" stroke-width="2.2" stroke-linecap="round" opacity="0.82"/>
</svg>
"""))

    # 20. Dark Ocean-Dusk Vignette Dimmer (Modal Overlay Backdrop over Live Island Scene)
    created.append(write_skin("modal_dusk_dimmer.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <radialGradient id="dusk-vig" cx="50%" cy="48%" r="70%">
      <stop offset="0%" stop-color="#13192B" stop-opacity="0.62"/>
      <stop offset="65%" stop-color="#0E1222" stop-opacity="0.78"/>
      <stop offset="100%" stop-color="#090B15" stop-opacity="0.88"/>
    </radialGradient>
  </defs>
  <rect x="0" y="0" width="{{w}}" height="{{h}}" fill="url(#dusk-vig)"/>
</svg>
"""))

    # 21. Reference SHOP Glossy Turquoise Left & Right Carousel Arrows
    created.append(write_skin("arrow_turquoise_left.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="arr-l-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#5CEAFF"/>
      <stop offset="46%" stop-color="#14BAFF"/>
      <stop offset="100%" stop-color="#057AD4"/>
    </linearGradient>
    <linearGradient id="arr-l-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#075DA8"/>
      <stop offset="100%" stop-color="#043D75"/>
    </linearGradient>
  </defs>
  <!-- Drop shadow -->
  <path d="M {{w*0.78}},{{h*0.16}} Q {{w*0.92}},{{h*0.14}} {{w*0.92}},{{h*0.28}} L {{w*0.92}},{{h*0.78}} Q {{w*0.92}},{{h*0.92}} {{w*0.78}},{{h*0.90}} L {{w*0.16}},{{h*0.61}} Q {{w*0.04}},{{h*0.54}} {{w*0.16}},{{h*0.47}} Z"
        fill="#0B1628" opacity="0.48"/>
  <!-- Chunky 3D deep ocean-blue extrusion lip -->
  <path d="M {{w*0.78}},{{h*0.14}} Q {{w*0.92}},{{h*0.12}} {{w*0.92}},{{h*0.26}} L {{w*0.92}},{{h*0.76}} Q {{w*0.92}},{{h*0.90}} {{w*0.78}},{{h*0.88}} L {{w*0.15}},{{h*0.59}} Q {{w*0.03}},{{h*0.52}} {{w*0.15}},{{h*0.45}} Z"
        fill="url(#arr-l-lip)"/>
  <!-- Glossy electric turquoise arrow body -->
  <path d="M {{w*0.78}},{{h*0.08}} Q {{w*0.92}},{{h*0.06}} {{w*0.92}},{{h*0.20}} L {{w*0.92}},{{h*0.70}} Q {{w*0.92}},{{h*0.84}} {{w*0.78}},{{h*0.82}} L {{w*0.15}},{{h*0.53}} Q {{w*0.03}},{{h*0.46}} {{w*0.15}},{{h*0.39}} Z"
        fill="url(#arr-l-face)"/>
  <!-- Bright aqua specular catchlight along top slope -->
  <path d="M {{w*0.22}},{{h*0.42}} L {{w*0.78}},{{h*0.14}}" stroke="#C6FAFF" stroke-width="4.2" stroke-linecap="round" opacity="0.88"/>
  <ellipse cx="{{w*0.76}}" cy="{{h*0.26}}" rx="4.5" ry="9" fill="#B5F6FF" opacity="0.42"/>
</svg>
"""))

    created.append(write_skin("arrow_turquoise_right.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="arr-r-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#5CEAFF"/>
      <stop offset="46%" stop-color="#14BAFF"/>
      <stop offset="100%" stop-color="#057AD4"/>
    </linearGradient>
    <linearGradient id="arr-r-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#075DA8"/>
      <stop offset="100%" stop-color="#043D75"/>
    </linearGradient>
  </defs>
  <!-- Drop shadow -->
  <path d="M {{w*0.22}},{{h*0.16}} Q {{w*0.08}},{{h*0.14}} {{w*0.08}},{{h*0.28}} L {{w*0.08}},{{h*0.78}} Q {{w*0.08}},{{h*0.92}} {{w*0.22}},{{h*0.90}} L {{w*0.84}},{{h*0.61}} Q {{w*0.96}},{{h*0.54}} {{w*0.84}},{{h*0.47}} Z"
        fill="#0B1628" opacity="0.48"/>
  <!-- Chunky 3D deep ocean-blue extrusion lip -->
  <path d="M {{w*0.22}},{{h*0.14}} Q {{w*0.08}},{{h*0.12}} {{w*0.08}},{{h*0.26}} L {{w*0.08}},{{h*0.76}} Q {{w*0.08}},{{h*0.90}} {{w*0.22}},{{h*0.88}} L {{w*0.85}},{{h*0.59}} Q {{w*0.97}},{{h*0.52}} {{w*0.85}},{{h*0.45}} Z"
        fill="url(#arr-r-lip)"/>
  <!-- Glossy electric turquoise arrow body -->
  <path d="M {{w*0.22}},{{h*0.08}} Q {{w*0.08}},{{h*0.06}} {{w*0.08}},{{h*0.20}} L {{w*0.08}},{{h*0.70}} Q {{w*0.08}},{{h*0.84}} {{w*0.22}},{{h*0.82}} L {{w*0.85}},{{h*0.53}} Q {{w*0.97}},{{h*0.46}} {{w*0.85}},{{h*0.39}} Z"
        fill="url(#arr-r-face)"/>
  <!-- Bright aqua specular catchlight along top slope -->
  <path d="M {{w*0.22}},{{h*0.14}} L {{w*0.78}},{{h*0.42}}" stroke="#C6FAFF" stroke-width="4.2" stroke-linecap="round" opacity="0.88"/>
  <ellipse cx="{{w*0.24}}" cy="{{h*0.26}}" rx="4.5" ry="9" fill="#B5F6FF" opacity="0.42"/>
</svg>
"""))

    # 22. Warm Coral Sale / Hot Ribbon Pill (Shop Deals & Victory "New Record!")
    created.append(write_skin("badge_coral_sale.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="coral-pill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FF656D"/>
      <stop offset="52%" stop-color="#E63946"/>
      <stop offset="100%" stop-color="#B81E2E"/>
    </linearGradient>
  </defs>
  <rect x="2" y="5" width="{{w-4}}" height="{{h-6}}" rx="11" fill="#7C1320"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="11" fill="url(#coral-pill)"/>
  <line x1="11" y1="5" x2="{{w-11}}" y2="5" stroke="#FFB8BE" stroke-width="2.2" stroke-linecap="round" opacity="0.84"/>
</svg>
"""))

    # 23. Claimed Checkmark Stamp Seal (Daily Reward Day 1-3 Claimed Overlay)
    created.append(write_skin("stamp_claimed_check.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="chk-disc" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#3FE695"/>
      <stop offset="55%" stop-color="#19B56B"/>
      <stop offset="100%" stop-color="#0E844C"/>
    </linearGradient>
    <linearGradient id="chk-ring" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE666"/>
      <stop offset="100%" stop-color="#E58910"/>
    </linearGradient>
  </defs>
  <!-- Soft warm translucent scrim over claimed card -->
  <rect x="6" y="6" width="{{w-12}}" height="{{h-12}}" rx="11" fill="#8E3818" opacity="0.14"/>
  <!-- Top-right crisp gold-rimmed jade checkmark medal -->
  <g transform="translate({{w-26}},26)">
    <circle cx="0" cy="3.5" r="19" fill="#7D240C" opacity="0.52"/>
    <circle cx="0" cy="0" r="19" fill="url(#chk-ring)"/>
    <circle cx="0" cy="0" r="15.2" fill="url(#chk-disc)"/>
    <ellipse cx="0" cy="-7.8" rx="8.5" ry="3.2" fill="#C4FFE2" opacity="0.58"/>
    <path d="M -7.0,0.6 L -2.0,5.8 L 8.0,-5.6" fill="none" stroke="#085932" stroke-width="5.0" stroke-linecap="round" stroke-linejoin="round" transform="translate(0,1.6)"/>
    <path d="M -7.0,0.6 L -2.0,5.8 L 8.0,-5.6" fill="none" stroke="#FFFDF5" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round"/>
  </g>
</svg>
"""))

    # 24. Grand 3-Star Golden Victory Arc (Direct tribute to reference LEVEL 1 3-star motif!)
    created.append(write_skin("stars_3_victory_arc.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="vstar-face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF066"/>
      <stop offset="44%" stop-color="#FFB61A"/>
      <stop offset="100%" stop-color="#E0630D"/>
    </linearGradient>
    <linearGradient id="vstar-lip" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A8350E"/>
      <stop offset="100%" stop-color="#761F09"/>
    </linearGradient>
    <radialGradient id="vstar-aura" cx="50%" cy="54%" r="50%">
      <stop offset="0%" stop-color="#FFF8BA" stop-opacity="0.72"/>
      <stop offset="55%" stop-color="#FFD452" stop-opacity="0.26"/>
      <stop offset="100%" stop-color="#FFD452" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <!-- Warm sunlit golden victory aura behind stars -->
  <ellipse cx="{{w*0.5}}" cy="{{h*0.56}}" rx="{{w*0.46}}" ry="{{h*0.48}}" fill="url(#vstar-aura)"/>
  <!-- Left Star (tilted -14 deg, sculpted arch) -->
  <g transform="translate({{w*0.25}},{{h*0.60}}) rotate(-14) scale(2.35)">
    <path d="M 0,-16 L 4.8,-5.8 L 16,-4.4 L 7.6,3.1 L 9.8,14.2 L 0,8.6 L -9.8,14.2 L -7.6,3.1 L -16,-4.4 L -4.8,-5.8 Z"
          transform="translate(0,3.2)" fill="url(#vstar-lip)"/>
    <path d="M 0,-16 L 4.8,-5.8 L 16,-4.4 L 7.6,3.1 L 9.8,14.2 L 0,8.6 L -9.8,14.2 L -7.6,3.1 L -16,-4.4 L -4.8,-5.8 Z"
          fill="url(#vstar-face)"/>
    <path d="M 0,-12 L 3.2,-4.6 L 11.2,-3.5 L 5.0,1.4 L -5.0,1.4 L -11.2,-3.5 L -3.2,-4.6 Z"
          fill="#FFF8B8" opacity="0.68"/>
  </g>
  <!-- Right Star (tilted +14 deg, sculpted arch) -->
  <g transform="translate({{w*0.75}},{{h*0.60}}) rotate(14) scale(2.35)">
    <path d="M 0,-16 L 4.8,-5.8 L 16,-4.4 L 7.6,3.1 L 9.8,14.2 L 0,8.6 L -9.8,14.2 L -7.6,3.1 L -16,-4.4 L -4.8,-5.8 Z"
          transform="translate(0,3.2)" fill="url(#vstar-lip)"/>
    <path d="M 0,-16 L 4.8,-5.8 L 16,-4.4 L 7.6,3.1 L 9.8,14.2 L 0,8.6 L -9.8,14.2 L -7.6,3.1 L -16,-4.4 L -4.8,-5.8 Z"
          fill="url(#vstar-face)"/>
    <path d="M 0,-12 L 3.2,-4.6 L 11.2,-3.5 L 5.0,1.4 L -5.0,1.4 L -11.2,-3.5 L -3.2,-4.6 Z"
          fill="#FFF8B8" opacity="0.68"/>
  </g>
  <!-- Giant Hero Center Star (elevated & regal!) -->
  <g transform="translate({{w*0.50}},{{h*0.46}}) scale(2.88)">
    <path d="M 0,-16 L 4.8,-5.8 L 16,-4.4 L 7.6,3.1 L 9.8,14.2 L 0,8.6 L -9.8,14.2 L -7.6,3.1 L -16,-4.4 L -4.8,-5.8 Z"
          transform="translate(0,3.4)" fill="url(#vstar-lip)"/>
    <path d="M 0,-16 L 4.8,-5.8 L 16,-4.4 L 7.6,3.1 L 9.8,14.2 L 0,8.6 L -9.8,14.2 L -7.6,3.1 L -16,-4.4 L -4.8,-5.8 Z"
          fill="url(#vstar-face)"/>
    <path d="M 0,-12.5 L 3.3,-4.8 L 11.6,-3.6 L 5.2,1.6 L -5.2,1.6 L -11.6,-3.6 L -3.3,-4.8 Z"
          fill="#FFFBE0" opacity="0.74"/>
  </g>
  <!-- Crisp 4-point warm cream victory sparkles -->
  <path d="M {{w*0.12}},{{h*0.24}} L {{w*0.128}},{{h*0.32}} L {{w*0.152}},{{h*0.35}} L {{w*0.128}},{{h*0.38}} L {{w*0.12}},{{h*0.46}} L {{w*0.112}},{{h*0.38}} L {{w*0.088}},{{h*0.35}} L {{w*0.112}},{{h*0.32}} Z" fill="#FFFDF0" opacity="0.92"/>
  <path d="M {{w*0.88}},{{h*0.24}} L {{w*0.888}},{{h*0.32}} L {{w*0.912}},{{h*0.35}} L {{w*0.888}},{{h*0.38}} L {{w*0.88}},{{h*0.46}} L {{w*0.872}},{{h*0.38}} L {{w*0.848}},{{h*0.35}} L {{w*0.872}},{{h*0.32}} Z" fill="#FFFDF0" opacity="0.92"/>
  <circle cx="{{w*0.38}}" cy="{{h*0.16}}" r="3.4" fill="#FFFBE0" opacity="0.88"/>
  <circle cx="{{w*0.62}}" cy="{{h*0.18}}" r="3.0" fill="#FFFBE0" opacity="0.88"/>
</svg>
"""))

    # 25. Featured Shop Spotlight Card (Gold-Turquoise Mosaic Framed Hero Card)
    created.append(write_skin("shop_featured_card.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <pattern id="sf-mosaic" width="26" height="26" patternUnits="userSpaceOnUse" patternTransform="rotate(28)">
      <rect x="0" y="0" width="13" height="26" fill="#FFD326"/>
      <rect x="13" y="0" width="13" height="26" fill="#18C2FF"/>
    </pattern>
    <linearGradient id="sf-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF5D6"/>
      <stop offset="48%" stop-color="#FFE0AE"/>
      <stop offset="100%" stop-color="#F7BC84"/>
    </linearGradient>
    <radialGradient id="sf-sun" cx="50%" cy="40%" r="48%">
      <stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.84"/>
      <stop offset="65%" stop-color="#FFEBA8" stop-opacity="0.34"/>
      <stop offset="100%" stop-color="#FFEBA8" stop-opacity="0"/>
    </radialGradient>
    <clipPath id="sf-clip"><rect x="3" y="3" width="{{w-6}}" height="{{h-9}}" rx="18"/></clipPath>
  </defs>
  <!-- Bottom terracotta 3D extrusion -->
  <rect x="3" y="8" width="{{w-6}}" height="{{h-10}}" rx="18" fill="#9E3110"/>
  <!-- Mosaic enamel border -->
  <g clip-path="url(#sf-clip)">
    <rect x="3" y="3" width="{{w-6}}" height="{{h-9}}" fill="url(#sf-mosaic)"/>
    <rect x="3" y="3" width="{{w-6}}" height="5" fill="#FFF9C4" opacity="0.55"/>
  </g>
  <!-- Warm sunlit parchment showcase interior -->
  <rect x="10" y="10" width="{{w-20}}" height="{{h-23}}" rx="13" fill="url(#sf-bed)"/>
  <ellipse cx="{{w*0.5}}" cy="{{h*0.40}}" rx="{{w*0.40}}" ry="{{h*0.32}}" fill="url(#sf-sun)"/>
  <rect x="10" y="10" width="{{w-20}}" height="{{h-23}}" rx="13" fill="none" stroke="#FFF9E6" stroke-width="2" opacity="0.88"/>
</svg>
"""))

    # 26. Day 7 Grand Treasure Reward Card (Gold-Coral-Turquoise Tri-Mosaic Hero Frame)
    created.append(write_skin("reward_day7_grand_card.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <pattern id="d7-mosaic" width="36" height="36" patternUnits="userSpaceOnUse" patternTransform="rotate(28)">
      <rect x="0" y="0" width="12" height="36" fill="#FFD326"/>
      <rect x="12" y="0" width="12" height="36" fill="#18C2FF"/>
      <rect x="24" y="0" width="12" height="36" fill="#F04552"/>
    </pattern>
    <linearGradient id="d7-bed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFF7DA"/>
      <stop offset="50%" stop-color="#FFE0A6"/>
      <stop offset="100%" stop-color="#F4B276"/>
    </linearGradient>
    <radialGradient id="d7-glow" cx="50%" cy="42%" r="48%">
      <stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.90"/>
      <stop offset="60%" stop-color="#FFEA99" stop-opacity="0.38"/>
      <stop offset="100%" stop-color="#FFEA99" stop-opacity="0"/>
    </radialGradient>
    <clipPath id="d7-clip"><rect x="3" y="3" width="{{w-6}}" height="{{h-9}}" rx="18"/></clipPath>
  </defs>
  <rect x="3" y="8" width="{{w-6}}" height="{{h-10}}" rx="18" fill="#9A2D10"/>
  <g clip-path="url(#d7-clip)">
    <rect x="3" y="3" width="{{w-6}}" height="{{h-9}}" fill="url(#d7-mosaic)"/>
    <rect x="3" y="3" width="{{w-6}}" height="5" fill="#FFFAD0" opacity="0.58"/>
  </g>
  <rect x="11" y="11" width="{{w-22}}" height="{{h-25}}" rx="13" fill="url(#d7-bed)"/>
  <ellipse cx="{{w*0.5}}" cy="{{h*0.42}}" rx="{{w*0.42}}" ry="{{h*0.32}}" fill="url(#d7-glow)"/>
  <!-- Subtle golden decorative corner diamonds -->
  <polygon points="24,24 29,19 34,24 29,29" fill="#F7A816" opacity="0.65"/>
  <polygon points="{{w-34}},24 {{w-29}},19 {{w-24}},24 {{w-29}},29" fill="#F7A816" opacity="0.65"/>
  <rect x="11" y="11" width="{{w-22}}" height="{{h-25}}" rx="13" fill="none" stroke="#FFF9E6" stroke-width="2" opacity="0.88"/>
</svg>
"""))

    # 27. Carousel 3-Pip Pagination Indicator (Active Glowing Turquoise + 2 Recessed Sandstone)
    created.append(write_skin("carousel_dots_3.svg", r"""
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="dot-act" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#5CEAFF"/>
      <stop offset="100%" stop-color="#0789DF"/>
    </linearGradient>
  </defs>
  <!-- Active left pill -->
  <rect x="6" y="{{h*0.26}}" width="26" height="{{h*0.54}}" rx="6" fill="#065394"/>
  <rect x="6" y="{{h*0.20}}" width="26" height="{{h*0.52}}" rx="6" fill="url(#dot-act)"/>
  <line x1="12" y1="{{h*0.32}}" x2="26" y2="{{h*0.32}}" stroke="#C6FAFF" stroke-width="2" stroke-linecap="round" opacity="0.82"/>
  <!-- Inactive middle & right dots -->
  <circle cx="48" cy="{{h*0.48}}" r="6" fill="#B6542B" opacity="0.72"/>
  <circle cx="68" cy="{{h*0.48}}" r="6" fill="#B6542B" opacity="0.72"/>
</svg>
"""))

    return created


def main() -> int:
    import re
    skins = build_all_skins()
    print(f"Generated {len(skins)} parametric SVG skins in {SKINS_DIR}")
    failed = 0

    def repl_expr(m: re.Match[str]) -> str:
        w, h = 240.0, 120.0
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

    for p in skins:
        raw = p.read_text(encoding="utf-8")
        concrete = re.sub(r"\{\{([^}]+)\}\}", repl_expr, raw)
        size_kb = len(raw.encode("utf-8")) / 1024.0
        if size_kb > 16.0:
            print(f"FAIL size > 16 KiB: {p.name} ({size_kb:.1f} KiB)")
            failed += 1
        tmp = SKINS_DIR / f"_val_{p.name}"
        tmp.write_text(concrete, encoding="utf-8")
        res = subprocess.run([str(CRAFT_STUDIO), "svg", "validate", "--in", str(tmp)],
                             capture_output=True, text=True)
        tmp.unlink(missing_ok=True)
        if res.returncode != 0:
            print(f"FAIL validate {p.name}: {res.stdout} {res.stderr}")
            failed += 1
    print(f"Validation summary: {len(skins) - failed}/{len(skins)} PASS")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
