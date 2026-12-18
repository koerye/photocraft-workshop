import os
import json
import subprocess

CASE_DIR = r"E:\YYeGame\Github\PhotoCraft\cases\025_peach_island_cozy_minimal_ui"
SKINS_DIR = os.path.join(CASE_DIR, "svg_kit", "skins")
GODOT_NS_DIR = os.path.join(CASE_DIR, "godot_pack", "nine_slice_skins")
CRAFT_STUDIO = r"E:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe"

os.makedirs(SKINS_DIR, exist_ok=True)
os.makedirs(GODOT_NS_DIR, exist_ok=True)

SKINS = {
    # 1. Caramel warm-wood top-left ribbon banner with soft organic right cut
    "ribbon_header_bar.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="caramel" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#C8863C"/>
      <stop offset="55%" stop-color="#B97832"/>
      <stop offset="100%" stop-color="#A66524"/>
    </linearGradient>
    <linearGradient id="topgloss" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFE7B8" stop-opacity="0.34"/>
      <stop offset="100%" stop-color="#FFE7B8" stop-opacity="0.0"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <path d="M 0,4 L {{w-6}},4 L {{w-16}},{{h*0.52}} L {{w-2}},{{h-2}} L 0,{{h-2}} Z" fill="#393328" opacity="0.22"/>
  </g>
  <g id="base">
    <path d="M 0,0 L {{w-8}},0 L {{w-18}},{{h*0.50}} L {{w-4}},{{h-4}} L 0,{{h-4}} Z" fill="url(#caramel)"/>
    <path d="M 0,0 L {{w-8}},0 L {{w-12}},{{h*0.24}} L 0,{{h*0.24}} Z" fill="url(#topgloss)"/>
    <rect x="0" y="{{h-7}}" width="{{w-6}}" height="3" fill="#8C5219" opacity="0.40"/>
  </g>
</svg>
''',

    # 2. Active warm-gold ribbon tab segment
    "ribbon_active_tab.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="goldtab" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F8D583"/>
      <stop offset="100%" stop-color="#EBB954"/>
    </linearGradient>
  </defs>
  <g id="base">
    <rect x="0" y="0" width="{{w}}" height="{{h-3}}" rx="16" fill="url(#goldtab)"/>
    <rect x="3" y="2" width="{{w-6}}" height="{{h*0.36}}" rx="12" fill="#FFF7DC" opacity="0.42"/>
    <rect x="0" y="{{h-6}}" width="{{w}}" height="3" rx="2" fill="#D39424" opacity="0.45"/>
  </g>
</svg>
''',

    # 3. Signature thick-white-framed mist-blue vertical recipe card
    "grid_card_blue.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bluewell" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A1C5C4"/>
      <stop offset="68%" stop-color="#90B7B7"/>
      <stop offset="100%" stop-color="#84AEB1"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="2" y="5" width="{{w-4}}" height="{{h-5}}" rx="18" fill="#393328" opacity="0.16"/>
  </g>
  <g id="frame">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="17" fill="#FAFBF4"/>
    <rect x="7" y="7" width="{{w-14}}" height="{{h-17}}" rx="12" fill="url(#bluewell)"/>
    <ellipse cx="{{w*0.50}}" cy="{{h*0.44}}" rx="{{w*0.35}}" ry="{{w*0.33}}" fill="#DDF0ED" opacity="0.34"/>
    <rect x="12" y="{{h-34}}" width="{{w-24}}" height="20" rx="10" fill="#EDF4EE" opacity="0.88"/>
  </g>
</svg>
''',

    # 4. Thick-white-framed pastel lilac vertical card
    "grid_card_lilac.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="lilacwell" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#CCC0D0"/>
      <stop offset="68%" stop-color="#BEAEC2"/>
      <stop offset="100%" stop-color="#B09DB5"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="2" y="5" width="{{w-4}}" height="{{h-5}}" rx="18" fill="#393328" opacity="0.16"/>
  </g>
  <g id="frame">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="17" fill="#FAFBF4"/>
    <rect x="7" y="7" width="{{w-14}}" height="{{h-17}}" rx="12" fill="url(#lilacwell)"/>
    <ellipse cx="{{w*0.50}}" cy="{{h*0.44}}" rx="{{w*0.35}}" ry="{{w*0.33}}" fill="#F3EAF5" opacity="0.36"/>
    <rect x="12" y="{{h-34}}" width="{{w-24}}" height="20" rx="10" fill="#F2EDF3" opacity="0.88"/>
  </g>
</svg>
''',

    # 5. Thick-white-framed pastel sage vertical card
    "grid_card_sage.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sagewell" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#ACC9B8"/>
      <stop offset="68%" stop-color="#9BBEA9"/>
      <stop offset="100%" stop-color="#8BB09A"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="2" y="5" width="{{w-4}}" height="{{h-5}}" rx="18" fill="#393328" opacity="0.16"/>
  </g>
  <g id="frame">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="17" fill="#FAFBF4"/>
    <rect x="7" y="7" width="{{w-14}}" height="{{h-17}}" rx="12" fill="url(#sagewell)"/>
    <ellipse cx="{{w*0.50}}" cy="{{h*0.44}}" rx="{{w*0.35}}" ry="{{w*0.33}}" fill="#E4F2E9" opacity="0.34"/>
    <rect x="12" y="{{h-34}}" width="{{w-24}}" height="20" rx="10" fill="#EEF5F0" opacity="0.88"/>
  </g>
</svg>
''',

    # 6. Signature SELECTED grid card (crisp warm caramel-amber outer rim + clean white inner frame, zero noisy rays)
    "grid_card_selected.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="selrim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F6C763"/>
      <stop offset="50%" stop-color="#DC9532"/>
      <stop offset="100%" stop-color="#C57B20"/>
    </linearGradient>
    <linearGradient id="selwell" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A6CCC9"/>
      <stop offset="100%" stop-color="#8BB6B8"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="1" y="5" width="{{w-2}}" height="{{h-5}}" rx="19" fill="#994F00" opacity="0.28"/>
  </g>
  <g id="frame">
    <rect x="0" y="0" width="{{w}}" height="{{h-4}}" rx="19" fill="url(#selrim)"/>
    <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="15" fill="#FFFDF6"/>
    <rect x="10" y="10" width="{{w-20}}" height="{{h-24}}" rx="11" fill="url(#selwell)"/>
    <ellipse cx="{{w*0.50}}" cy="{{h*0.44}}" rx="{{w*0.34}}" ry="{{w*0.32}}" fill="#E7F6F3" opacity="0.45"/>
    <rect x="14" y="{{h-36}}" width="{{w-28}}" height="20" rx="10" fill="#FBF8EB" opacity="0.94"/>
  </g>
</svg>
''',

    # 7. Signature floating cream detail card (pure serene borderless minimal cream card)
    "detail_float_card.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="creamcard" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FAF7E8"/>
      <stop offset="100%" stop-color="#F3EEDC"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="4" y="8" width="{{w-8}}" height="{{h-8}}" rx="22" fill="#393328" opacity="0.16"/>
  </g>
  <g id="surface">
    <rect x="2" y="2" width="{{w-4}}" height="{{h-8}}" rx="22" fill="url(#creamcard)"/>
    <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="20" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.85"/>
  </g>
</svg>
''',

    # 8. Signature top-breakout circular medallion for floating detail card
    "detail_medallion_ring.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="medwell" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#A8CCCA"/>
      <stop offset="100%" stop-color="#8AB3B4"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <circle cx="{{w*0.50}}" cy="{{h*0.53}}" r="{{w*0.46}}" fill="#393328" opacity="0.16"/>
  </g>
  <g id="ring">
    <circle cx="{{w*0.50}}" cy="{{h*0.50}}" r="{{w*0.46}}" fill="#FAF7E8"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.50}}" r="{{w*0.36}}" fill="url(#medwell)"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.50}}" r="{{w*0.36}}" fill="none" stroke="#FFFFFF" stroke-width="2.2" opacity="0.72"/>
  </g>
</svg>
''',

    # 9. Signature deep warm charcoal-espresso anchor capsule bar
    "dark_capsule_bar.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="charcoal" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#443D32"/>
      <stop offset="100%" stop-color="#352F25"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="22" fill="#1F1B14" opacity="0.28"/>
  </g>
  <g id="pill">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="22" fill="url(#charcoal)"/>
    <rect x="3" y="2" width="{{w-6}}" height="{{h-8}}" rx="20" fill="none" stroke="#645B4D" stroke-width="1.2" opacity="0.55"/>
  </g>
</svg>
''',

    # 10. Deep warm charcoal circular button (blank mount for HUD icons)
    "dark_circle_btn.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="cbtn" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#463F34"/>
      <stop offset="100%" stop-color="#352F25"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <circle cx="{{w*0.50}}" cy="{{h*0.54}}" r="{{w*0.44}}" fill="#1F1B14" opacity="0.28"/>
  </g>
  <g id="btn">
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.44}}" fill="url(#cbtn)"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.41}}" fill="none" stroke="#685F50" stroke-width="1.4" opacity="0.55"/>
  </g>
</svg>
''',

    # 11. Exact replica of reference top-right dark charcoal circle back/return button with plump cream arrow
    "dark_back_btn.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="bbtn" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#463F34"/>
      <stop offset="100%" stop-color="#352F25"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <circle cx="{{w*0.50}}" cy="{{h*0.54}}" r="{{w*0.44}}" fill="#1F1B14" opacity="0.28"/>
  </g>
  <g id="btn">
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.44}}" fill="url(#bbtn)"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.41}}" fill="none" stroke="#685F50" stroke-width="1.4" opacity="0.55"/>
    <path d="M {{w*0.53}},{{h*0.30}} L {{w*0.31}},{{h*0.48}} L {{w*0.53}},{{h*0.66}} L {{w*0.53}},{{h*0.56}} L {{w*0.69}},{{h*0.56}} L {{w*0.69}},{{h*0.40}} L {{w*0.53}},{{h*0.40}} Z" fill="#FAF6E6" stroke="#FAF6E6" stroke-width="2.2" stroke-linejoin="round"/>
  </g>
</svg>
''',

    # 12. Signature plump honey-gold Primary CTA button
    "gold_cta_btn.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="goldcta" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FBD577"/>
      <stop offset="55%" stop-color="#F4BF4E"/>
      <stop offset="100%" stop-color="#E7A935"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="2" y="5" width="{{w-4}}" height="{{h-5}}" rx="22" fill="#8C540B" opacity="0.28"/>
  </g>
  <g id="body">
    <rect x="1" y="3" width="{{w-2}}" height="{{h-6}}" rx="22" fill="#D39424"/>
    <rect x="1" y="0" width="{{w-2}}" height="{{h-8}}" rx="21" fill="url(#goldcta)"/>
    <rect x="5" y="3" width="{{w-10}}" height="{{h*0.34}}" rx="14" fill="#FFF8DC" opacity="0.48"/>
  </g>
</svg>
''',

    # 13. Soft cream secondary CTA button
    "cream_cta_btn.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="creambtn" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FFFDF5"/>
      <stop offset="100%" stop-color="#F2ECDA"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="20" fill="#393328" opacity="0.16"/>
  </g>
  <g id="body">
    <rect x="1" y="2" width="{{w-2}}" height="{{h-5}}" rx="20" fill="#DDD4BC"/>
    <rect x="1" y="0" width="{{w-2}}" height="{{h-7}}" rx="19" fill="url(#creambtn)"/>
    <rect x="4" y="2" width="{{w-8}}" height="{{h-11}}" rx="17" fill="none" stroke="#FFFFFF" stroke-width="1.6" opacity="0.85"/>
  </g>
</svg>
''',

    # 14. Reference bottom dark charcoal slider bar with integrated golden fill + round handle + minus/plus
    # Pure single-op CraftSVG expressions (h=54 canonical)
    "gold_slider_capsule.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} 54" width="{{w}}" height="54">
  <defs>
    <linearGradient id="slbg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#433C31"/>
      <stop offset="100%" stop-color="#342E24"/>
    </linearGradient>
    <linearGradient id="slgold" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FBD578"/>
      <stop offset="100%" stop-color="#EEB540"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="2" y="5" width="{{w-4}}" height="48" rx="24" fill="#1F1B14" opacity="0.28"/>
  </g>
  <g id="capsule">
    <rect x="1" y="1" width="{{w-2}}" height="48" rx="24" fill="url(#slbg)"/>
    <circle cx="28" cy="25" r="15" fill="#FAF6E6"/>
    <rect x="20" y="23" width="16" height="4" rx="2" fill="#393328"/>
    <rect x="54" y="17" width="{{w-108}}" height="16" rx="8" fill="#252018"/>
    <rect x="56" y="19" width="{{w*0.58}}" height="12" rx="6" fill="url(#slgold)"/>
    <circle cx="{{w*0.75}}" cy="25" r="11" fill="#FBD578" stroke="#FFFDF5" stroke-width="2.8"/>
    <circle cx="{{w-28}}" cy="25" r="15" fill="#5A5245"/>
    <rect x="{{w-36}}" y="23" width="16" height="4" rx="2" fill="#FAF6E6"/>
    <rect x="{{w-30}}" y="17" width="4" height="16" rx="2" fill="#FAF6E6"/>
  </g>
</svg>
''',

    # 14b. Settings volume slider 88% (clean charcoal track + golden fill + plump thumb)
    "setting_slider_88.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} 42" width="{{w}}" height="42">
  <defs>
    <linearGradient id="ssgold88" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FBD578"/>
      <stop offset="100%" stop-color="#EEB540"/>
    </linearGradient>
  </defs>
  <g id="slider">
    <rect x="2" y="12" width="{{w-4}}" height="18" rx="9" fill="#393328"/>
    <rect x="5" y="15" width="{{w*0.84}}" height="12" rx="6" fill="url(#ssgold88)"/>
    <circle cx="{{w*0.86}}" cy="21" r="13" fill="#FBD578" stroke="#FFFFFF" stroke-width="3.2"/>
  </g>
</svg>
''',

    # 14c. Settings ambient slider 76%
    "setting_slider_76.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} 42" width="{{w}}" height="42">
  <defs>
    <linearGradient id="ssgold76" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FBD578"/>
      <stop offset="100%" stop-color="#EEB540"/>
    </linearGradient>
  </defs>
  <g id="slider">
    <rect x="2" y="12" width="{{w-4}}" height="18" rx="9" fill="#393328"/>
    <rect x="5" y="15" width="{{w*0.72}}" height="12" rx="6" fill="url(#ssgold76)"/>
    <circle cx="{{w*0.74}}" cy="21" r="13" fill="#FBD578" stroke="#FFFFFF" stroke-width="3.2"/>
  </g>
</svg>
''',

    # 15. Slim golden progress track (for Lv.6 XP bar & friendship meter, safe at h=10..16px)
    "gold_progress_slim.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="track">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="5" fill="#28231B"/>
    <rect x="1" y="1" width="{{w*0.72}}" height="{{h-2}}" rx="4" fill="#F6C763"/>
  </g>
</svg>
''',

    # 16. Floating ceramic white ingredient / reward orb slot
    "float_orb_slot.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="orbwell" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F2EFE7"/>
      <stop offset="100%" stop-color="#E3DDD4"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <circle cx="{{w*0.50}}" cy="{{h*0.53}}" r="{{w*0.45}}" fill="#393328" opacity="0.22"/>
  </g>
  <g id="orb">
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.45}}" fill="#FCFBF5"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.38}}" fill="url(#orbwell)"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.45}}" fill="none" stroke="#FFFFFF" stroke-width="2.0" opacity="0.90"/>
  </g>
</svg>
''',

    # 17. Mini warm sand tag pill (flavor / category tag inside detail card)
    "mini_tag_pill.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="pill">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="13" fill="#EAE5D0"/>
  </g>
</svg>
''',

    # 18. Mini warm charcoal pill badge (5/5, MAX 5, count badge)
    "mini_dark_chip.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="chip">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="11" fill="#3B352A"/>
  </g>
</svg>
''',

    # 19. Mini honey-gold pill badge (MAX / active / new)
    "mini_gold_chip.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="chip">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="11" fill="#F6C763"/>
  </g>
</svg>
''',

    # 20. Calm HUD cream frosted pill (location / weather / soft prompt)
    "hud_cream_pill.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="22" fill="#393328" opacity="0.18"/>
  </g>
  <g id="pill">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="21" fill="#FAF7EA" opacity="0.96"/>
    <rect x="2" y="2" width="{{w-4}}" height="{{h-7}}" rx="20" fill="none" stroke="#FFFFFF" stroke-width="2.6"/>
  </g>
</svg>
''',

    # 20b. Featherlight translucent charcoal label pill beneath bare floating HUD icons (Figure 2 readability over bright sky/sea)
    "hud_label_scrim.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="pill">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="13" fill="#2D271E" opacity="0.72"/>
  </g>
</svg>
''',

    # 20c. Crisp warm-charcoal rounded keycap badge for top-left of bare HUD icons (J / I / H / T / Esc)
    "hud_keycap_dark.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="cap">
    <rect x="1" y="2" width="{{w-2}}" height="{{h-2}}" rx="9" fill="#1E1A13" opacity="0.35"/>
    <rect x="1" y="0" width="{{w-2}}" height="{{h-2}}" rx="9" fill="#3C352A" stroke="#FAF6E6" stroke-width="1.4" opacity="0.96"/>
  </g>
</svg>
''',

    # 20d. Playful coral-vermilion alert exclamation dot badge (WCAG >= 5.3:1 on #FFFFFF)
    "hud_alert_badge.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="alert">
    <circle cx="{{w*0.50}}" cy="{{h*0.52}}" r="{{w*0.44}}" fill="#78200A" opacity="0.32"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.44}}" fill="#C23B17" stroke="#FFFDF5" stroke-width="2.2"/>
  </g>
</svg>
''',

    # 20e. Figure 2 left-side cream checklist capsule icon button (plump cream pill with crisp dark checklist)
    "hud_task_toggle_pill.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="22" fill="#393328" opacity="0.22"/>
  </g>
  <g id="pill">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="22" fill="#FAF7E8" stroke="#FFFFFF" stroke-width="2.6"/>
    <rect x="27" y="10" width="28" height="30" rx="6" fill="#393328"/>
    <circle cx="34" cy="18" r="2.2" fill="#F6C763"/>
    <rect x="39" y="16" width="11" height="3.5" rx="1.8" fill="#FAF6E6"/>
    <circle cx="34" cy="25" r="2.2" fill="#F6C763"/>
    <rect x="39" y="23" width="11" height="3.5" rx="1.8" fill="#FAF6E6"/>
    <circle cx="34" cy="32" r="2.2" fill="#F6C763"/>
    <rect x="39" y="30" width="11" height="3.5" rx="1.8" fill="#FAF6E6"/>
  </g>
</svg>
''',

    # 20f. Figure 2 golden quest beacon ring icon (yellow glowing target circle with dark core)
    "hud_quest_dot.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="dot">
    <circle cx="{{w*0.50}}" cy="{{h*0.50}}" r="{{w*0.44}}" fill="#F6C763" stroke="#FFFFFF" stroke-width="2.2"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.50}}" r="{{w*0.20}}" fill="#393328"/>
  </g>
</svg>
''',

    # 21. Calm Settings / Journal cream surface card (thick white outer border, ultra clean)
    "setting_card_cream.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="scard" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#FAF7EA"/>
      <stop offset="100%" stop-color="#F4EFE0"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="3" y="7" width="{{w-6}}" height="{{h-7}}" rx="24" fill="#393328" opacity="0.16"/>
  </g>
  <g id="card">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-7}}" rx="23" fill="#FFFFFF"/>
    <rect x="5" y="5" width="{{w-10}}" height="{{h-15}}" rx="19" fill="url(#scard)"/>
  </g>
</svg>
''',

    # 22. Soft warm linen recessed setting row / checklist card
    "setting_row_recess.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="row">
    <rect x="0" y="0" width="{{w}}" height="{{h}}" rx="14" fill="#EEE9D7"/>
  </g>
</svg>
''',

    # 23. Cozy chat bubble (Xiaotao - warm cream with thick white rim)
    "chat_bubble_xiaotao.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="18" fill="#393328" opacity="0.14"/>
  </g>
  <g id="bubble">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="18" fill="#FFFFFF"/>
    <rect x="4" y="4" width="{{w-8}}" height="{{h-11}}" rx="15" fill="#FAF7E8"/>
  </g>
</svg>
''',

    # 24. Cozy chat bubble (Player - calm mist-teal with thick white rim)
    "chat_bubble_player.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="18" fill="#393328" opacity="0.14"/>
  </g>
  <g id="bubble">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="18" fill="#FFFFFF"/>
    <rect x="4" y="4" width="{{w-8}}" height="{{h-11}}" rx="15" fill="#DDECEB"/>
  </g>
</svg>
''',

    # 25. Minimalist Toggle ON & OFF
    "toggle_on.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="toggle">
    <rect x="0" y="1" width="{{w}}" height="{{h-2}}" rx="15" fill="#F2BC4D"/>
    <circle cx="{{w-16}}" cy="{{h*0.50}}" r="12" fill="#FFFFFF"/>
  </g>
</svg>
''',
    "toggle_off.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="toggle">
    <rect x="0" y="1" width="{{w}}" height="{{h-2}}" rx="15" fill="#C9C2B1"/>
    <circle cx="16" cy="{{h*0.50}}" r="12" fill="#FFFFFF"/>
  </g>
</svg>
''',

    # 26. Square pastel inventory slot (idle & selected)
    "slot_square_blue.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="16" fill="#393328" opacity="0.15"/>
  </g>
  <g id="slot">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="15" fill="#FAFBF4"/>
    <rect x="6" y="6" width="{{w-12}}" height="{{h-15}}" rx="11" fill="#9BBFBE"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.32}}" fill="#E3F2EF" opacity="0.34"/>
  </g>
</svg>
''',
    "slot_square_lilac.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="16" fill="#393328" opacity="0.15"/>
  </g>
  <g id="slot">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="15" fill="#FAFBF4"/>
    <rect x="6" y="6" width="{{w-12}}" height="{{h-15}}" rx="11" fill="#C3B3C6"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.32}}" fill="#F4ECF6" opacity="0.36"/>
  </g>
</svg>
''',
    "slot_square_sage.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="shadow">
    <rect x="2" y="4" width="{{w-4}}" height="{{h-4}}" rx="16" fill="#393328" opacity="0.15"/>
  </g>
  <g id="slot">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="15" fill="#FAFBF4"/>
    <rect x="6" y="6" width="{{w-12}}" height="{{h-15}}" rx="11" fill="#A0C2AE"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.32}}" fill="#E8F4EC" opacity="0.36"/>
  </g>
</svg>
''',
    "slot_square_selected.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <linearGradient id="sqsel" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F6C763"/>
      <stop offset="100%" stop-color="#CF8627"/>
    </linearGradient>
  </defs>
  <g id="shadow">
    <rect x="1" y="4" width="{{w-2}}" height="{{h-4}}" rx="17" fill="#994F00" opacity="0.26"/>
  </g>
  <g id="slot">
    <rect x="0" y="0" width="{{w}}" height="{{h-4}}" rx="17" fill="url(#sqsel)"/>
    <rect x="4" y="4" width="{{w-8}}" height="{{h-12}}" rx="13" fill="#FFFDF6"/>
    <rect x="9" y="9" width="{{w-18}}" height="{{h-22}}" rx="9" fill="#9BBFBE"/>
    <circle cx="{{w*0.50}}" cy="{{h*0.48}}" r="{{w*0.30}}" fill="#EBF7F5" opacity="0.44"/>
  </g>
</svg>
''',
    "slot_square_empty.svg": '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <g id="slot">
    <rect x="1" y="1" width="{{w-2}}" height="{{h-5}}" rx="15" fill="#FAFBF4" opacity="0.65"/>
    <rect x="6" y="6" width="{{w-12}}" height="{{h-15}}" rx="11" fill="#DED8C5" opacity="0.72"/>
  </g>
</svg>
''',
}

# Godot 9-slice specs: (filename_stem, render_w, render_h, margins [L, T, R, B])
GODOT_NINE_SLICE = [
    ("ribbon_header_bar", 560, 78, [22, 14, 42, 14]),
    ("ribbon_active_tab", 252, 64, [20, 12, 20, 12]),
    ("grid_card_blue", 120, 152, [20, 20, 20, 38]),
    ("grid_card_lilac", 120, 152, [20, 20, 20, 38]),
    ("grid_card_sage", 120, 152, [20, 20, 20, 38]),
    ("grid_card_selected", 120, 152, [22, 22, 22, 40]),
    ("detail_float_card", 260, 380, [26, 26, 26, 28]),
    ("detail_medallion_ring", 112, 112, [0, 0, 0, 0]),
    ("dark_capsule_bar", 260, 54, [25, 0, 25, 0]),
    ("dark_circle_btn", 56, 56, [0, 0, 0, 0]),
    ("dark_back_btn", 56, 56, [0, 0, 0, 0]),
    ("gold_cta_btn", 220, 56, [24, 14, 24, 16]),
    ("cream_cta_btn", 220, 52, [22, 14, 22, 14]),
    ("gold_slider_capsule", 326, 54, [48, 0, 48, 0]),
    ("setting_slider_88", 380, 42, [16, 0, 16, 0]),
    ("setting_slider_76", 380, 42, [16, 0, 16, 0]),
    ("gold_progress_slim", 180, 12, [6, 0, 6, 0]),
    ("float_orb_slot", 94, 94, [0, 0, 0, 0]),
    ("mini_tag_pill", 130, 28, [14, 0, 14, 0]),
    ("mini_dark_chip", 80, 24, [12, 0, 12, 0]),
    ("mini_gold_chip", 80, 24, [12, 0, 12, 0]),
    ("hud_cream_pill", 280, 52, [24, 0, 24, 0]),
    ("hud_label_scrim", 104, 26, [13, 0, 13, 0]),
    ("hud_keycap_dark", 38, 26, [9, 0, 9, 0]),
    ("hud_alert_badge", 28, 28, [0, 0, 0, 0]),
    ("hud_task_toggle_pill", 82, 52, [22, 0, 22, 0]),
    ("hud_quest_dot", 28, 28, [0, 0, 0, 0]),
    ("setting_card_cream", 480, 360, [28, 28, 28, 28]),
    ("setting_row_recess", 420, 56, [16, 12, 16, 12]),
    ("chat_bubble_xiaotao", 320, 88, [20, 16, 20, 18]),
    ("chat_bubble_player", 320, 88, [20, 16, 20, 18]),
    ("toggle_on", 60, 32, [0, 0, 0, 0]),
    ("toggle_off", 60, 32, [0, 0, 0, 0]),
    ("slot_square_blue", 92, 92, [18, 18, 18, 18]),
    ("slot_square_lilac", 92, 92, [18, 18, 18, 18]),
    ("slot_square_sage", 92, 92, [18, 18, 18, 18]),
    ("slot_square_selected", 92, 92, [20, 20, 20, 20]),
    ("slot_square_empty", 92, 92, [18, 18, 18, 18]),
]


def eval_simple_svg(tpl: str, w: int, h: int) -> str:
    import re
    def repl(m):
        expr = m.group(1).strip()
        if expr == "w": return f"{w}"
        if expr == "h": return f"{h}"
        if expr == "r": return f"{min(w, h) * 0.5:.2f}"
        # Simple arithmetic on w / h
        safe = expr.replace("w", str(float(w))).replace("h", str(float(h)))
        val = eval(safe, {"__builtins__": {}}, {})
        return f"{val:.2f}".rstrip("0").rstrip(".")
    return re.sub(r"\{\{([^}]+)\}\}", repl, tpl)


def main():
    failures = 0
    for fname, content in SKINS.items():
        fpath = os.path.join(SKINS_DIR, fname)
        with open(fpath, "w", encoding="utf-8", newline="\n") as f:
            f.write(content)
        res = subprocess.run(
            [CRAFT_STUDIO, "svg", "validate", "--in", fpath, "--profile", "template"],
            capture_output=True, text=True, encoding="utf-8", errors="replace"
        )
        ok = (res.returncode == 0)
        status = "PASS" if ok else "FAIL"
        if not ok:
            failures += 1
            print(f"[{status}] {fname}: {res.stdout} {res.stderr}")
        else:
            print(f"[{status}] {fname} ({len(content)} B)")

    if failures > 0:
        raise SystemExit(f"SVG validation failed for {failures} files!")

    # Render Godot 9-slice skin pack via resvg (craft-studio svg render)
    tmp_dir = os.path.join(CASE_DIR, "svg_kit", "instances")
    os.makedirs(tmp_dir, exist_ok=True)
    manifest = {}
    for stem, rw, rh, margins in GODOT_NINE_SLICE:
        tpl = SKINS[f"{stem}.svg"]
        inst_svg = eval_simple_svg(tpl, rw, rh)
        inst_path = os.path.join(tmp_dir, f"{stem}_{rw}x{rh}.svg")
        with open(inst_path, "w", encoding="utf-8", newline="\n") as f:
            f.write(inst_svg)
        out_png = os.path.join(GODOT_NS_DIR, f"{stem}.png")
        res = subprocess.run(
            [CRAFT_STUDIO, "svg", "render", "--in", inst_path, "--out", out_png],
            capture_output=True, text=True, encoding="utf-8", errors="replace"
        )
        if res.returncode != 0:
            raise SystemExit(f"Render failed for {stem}: {res.stderr}")
        manifest[stem] = {
            "file": f"nine_slice_skins/{stem}.png",
            "logical_size": [rw, rh],
            "pixel_size": [rw, rh],
            "margins": margins,
        }

    mf_path = os.path.join(CASE_DIR, "godot_pack", "godot_stylebox_manifest.json")
    with open(mf_path, "w", encoding="utf-8") as f:
        json.dump(manifest, f, ensure_ascii=False, indent=2)
    print(f"[ok] All {len(SKINS)} SVG templates validated 0 errors/0 warnings, {len(GODOT_NINE_SLICE)} Godot 9-slice PNGs rendered -> {mf_path}")


if __name__ == "__main__":
    main()
