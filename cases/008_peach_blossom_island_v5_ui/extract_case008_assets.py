#!/usr/bin/env python3
"""
Step 1 of `game-ui-design` SKILL v5 for Case 008 (`008_peach_blossom_island_v5_ui`):
Extract all 18 cohesive master-anchored painterly assets from the 3 generated sheets via:
  1) Exterior flood-fill (+ targeted enclosed-hole punch for wreath center, palette thumb hole,
     backpack strap loops, lantern ring loop — NEVER punching interior cream/highlights),
  2) W3C white-matte un-premultiplication on anti-aliased fringe pixels,
  3) EDT nearest-core color pull to eliminate residual white halos on dark & colored surfaces.
Also composes:
  - `title_logo_plaque.png` (crisp sculpted "桃花岛" calligraphy centered on the hand-painted signboard)
  - `tl_avatar_medallion.png` (chibi player portrait framed inside the hand-painted sakura-wave wreath)
  - `qa_all18_sprites_3backdrops.png` (mandatory 3-backdrop QA contact sheet: #FFFFFF / #12141E / #F7E7CE)
"""

from pathlib import Path
import shutil
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\ebbcbf91-cf0d-413e-8f1a-83fac7e28a43")
CASE_DIR = ROOT / "cases" / "008_peach_blossom_island_v5_ui"
RAW_DIR = CASE_DIR / "raw_sheets"
ASSET_DIR = CASE_DIR / "asset_kit"
V31_SPRITES = ROOT / "benchmarks" / "full_hud_v3_1" / "sprites"
OLD_AVATAR = ROOT / "cases" / "007_peach_blossom_lagoon_ui" / "asset_kit" / "hud" / "tl_avatar_medallion.png"
TITLE_FONT = Path(r"e:\YYeGame\GodotGame\桃花岛(1)\UI\fonts\ui_title.ttf")

RAW_DIR.mkdir(parents=True, exist_ok=True)
ASSET_DIR.mkdir(parents=True, exist_ok=True)

SHEET1 = BRAIN / "sheet1_ornaments_1795662281808.jpg"
SHEET2 = BRAIN / "sheet2_hud_frames_1795662124728.jpg"
SHEET3 = BRAIN / "sheet3_icons_1795662129260.jpg"


def remove_white_bg_w3c(
    cell_rgb: Image.Image,
    thresh_bg: float = 238.0,
    soft_band: float = 26.0,
    pad: int = 8,
    punch_holes: bool = False,
    punch_min_area: int = 60,
    punch_center_circle: bool = False,
) -> Image.Image:
    arr = np.asarray(cell_rgb.convert("RGB"), dtype=np.float32)
    h, w, _ = arr.shape
    min_ch = arr.min(axis=2)
    sat = arr.max(axis=2) - min_ch
    cand_bg = (min_ch >= thresh_bg) & (sat <= 22.0)

    seed = np.zeros((h, w), dtype=bool)
    seed[0, :] = cand_bg[0, :]
    seed[-1, :] = cand_bg[-1, :]
    seed[:, 0] = cand_bg[:, 0]
    seed[:, -1] = cand_bg[:, -1]
    if punch_center_circle:
        seed[h // 2, w // 2] = True
    ext_bg = ndimage.binary_propagation(seed, mask=cand_bg)

    if punch_holes:
        inner_white = (min_ch >= 244.0) & (sat <= 12.0) & (~ext_bg)
        lbl, num = ndimage.label(inner_white)
        if num > 0:
            counts = np.bincount(lbl.ravel())
            for idx in range(1, num + 1):
                if counts[idx] >= punch_min_area:
                    mask_i = lbl == idx
                    dil = ndimage.binary_dilation(mask_i, iterations=3) & (~mask_i)
                    if dil.any() and arr[dil].mean() < 205.0:
                        ext_bg[mask_i] = True

    fg_hard = ~ext_bg
    dist_in = ndimage.distance_transform_edt(fg_hard)
    dist_white = np.sqrt(((255.0 - arr) ** 2).sum(axis=2)) / np.sqrt(3.0)

    alpha = np.where(fg_hard, 1.0, 0.0).astype(np.float32)
    rim = fg_hard & (dist_in <= 2.4)
    rim_alpha = np.clip((dist_white - 6.0) / max(1.0, soft_band), 0.0, 1.0)
    alpha = np.where(rim, np.minimum(1.0, rim_alpha), alpha)
    alpha = np.where(alpha < 0.14, 0.0, alpha)

    # W3C white-matte un-premultiplication
    a_safe = np.maximum(alpha, 0.08)[:, :, None]
    unmat = np.clip((arr - 255.0 * (1.0 - alpha[:, :, None])) / a_safe, 0.0, 255.0)

    # EDT nearest-core color pull to purge pale halos
    solid_core = alpha >= 0.82
    if solid_core.any():
        _, (iy, ix) = ndimage.distance_transform_edt(~solid_core, return_indices=True)
        core_rgb = arr[iy, ix]
        blend = np.clip((alpha - 0.14) / 0.68, 0.0, 1.0)[:, :, None]
        clean_rgb = np.where(
            (alpha > 0.0)[:, :, None] & (~solid_core)[:, :, None],
            unmat * blend + core_rgb * (1.0 - blend),
            arr,
        )
    else:
        clean_rgb = unmat

    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[:, :, :3] = np.clip(clean_rgb, 0, 255).astype(np.uint8)
    rgba[:, :, 3] = np.clip(alpha * 255.0, 0, 255).astype(np.uint8)
    out = Image.fromarray(rgba, mode="RGBA")

    bbox = out.getbbox()
    if bbox is None:
        return out
    x0, y0, x1, y1 = bbox
    cropped = out.crop((x0, y0, x1, y1))
    canvas = Image.new("RGBA", (cropped.width + pad * 2, cropped.height + pad * 2), (0, 0, 0, 0))
    canvas.paste(cropped, (pad, pad))
    return canvas


def build_title_plaque(base_rgba: Image.Image, out_path: Path) -> Image.Image:
    """Composite bold sunlit cream calligraphy '桃花岛' with warm chestnut 3D extrusion onto the painted signboard."""
    w = 760
    h = int(round(base_rgba.height * (w / base_rgba.width)))
    canvas = base_rgba.resize((w, h), Image.Resampling.LANCZOS).copy()
    draw = ImageDraw.Draw(canvas)

    font_path = str(TITLE_FONT) if TITLE_FONT.exists() else r"C:\Windows\Fonts\STHUPO.TTF"
    font = ImageFont.truetype(font_path, 114)
    txt = "桃花岛"
    # Wood plank center sits around x=47.5%, y=46% of the signboard sprite
    cx = int(w * 0.475)
    cy = int(h * 0.455)

    # Warm carved mahogany 3D extrusion drop shadow
    for dy in range(9, 0, -1):
        col = (88, 42, 16, 255) if dy >= 4 else (106, 52, 20, 255)
        draw.text(
            (cx, cy + dy), txt, font=font, anchor="mm",
            fill=col, stroke_width=10, stroke_fill=(82, 38, 14, 255),
        )
    # Crisp luminous cream-ivory face with soft blush-gold top sheen
    draw.text(
        (cx, cy), txt, font=font, anchor="mm",
        fill=(255, 252, 240, 255), stroke_width=7, stroke_fill=(96, 46, 18, 255),
    )
    canvas.save(out_path)
    return canvas


def build_avatar_medallion(wreath_rgba: Image.Image, out_path: Path) -> Image.Image:
    """Composite the chibi player portrait cleanly inside the painted sakura-wave wreath ring."""
    size = 320
    wr = wreath_rgba.resize((size, int(round(size * wreath_rgba.height / wreath_rgba.width))), Image.Resampling.LANCZOS)
    cw, ch = wr.size
    canvas = Image.new("RGBA", (cw, ch), (0, 0, 0, 0))

    # Locate the empty circular hole center/radius inside wreath alpha
    a = np.asarray(wr)[:, :, 3]
    cy_guess, cx_guess = int(ch * 0.50), int(cw * 0.55)
    # Use distance transform inside transparent pixels to find exact center of the portrait hole
    hole_mask = a < 40
    # Restrict to central 70% box so exterior transparent corners don't win
    sub = np.zeros_like(hole_mask)
    sub[int(ch * 0.16):int(ch * 0.84), int(cw * 0.22):int(cw * 0.88)] = hole_mask[int(ch * 0.16):int(ch * 0.84), int(cw * 0.22):int(cw * 0.88)]
    dist = ndimage.distance_transform_edt(sub)
    iy, ix = np.unravel_index(np.argmax(dist), dist.shape)
    rad = int(dist[iy, ix]) + 16
    # Use elliptical sizing so portrait fills every millimeter underneath the oval wreath rim
    rx = int(rad * 1.06)
    ry = int(rad * 1.12)

    # Extract circular portrait face from existing avatar medallion (center 74% circle)
    old_av = Image.open(OLD_AVATAR).convert("RGBA")
    ow, oh = old_av.size
    face_box = (int(ow * 0.16), int(oh * 0.15), int(ow * 0.84), int(oh * 0.83))
    face = old_av.crop(face_box).resize((rx * 2, ry * 2), Image.Resampling.LANCZOS)

    mask = Image.new("L", (rx * 2, ry * 2), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, rx * 2 - 1, ry * 2 - 1), fill=255)
    backing = Image.new("RGBA", (rx * 2, ry * 2), (255, 248, 236, 255))
    backing.alpha_composite(face)
    canvas.paste(backing, (int(ix - rx), int(iy - ry)), mask)
    canvas.alpha_composite(wr)
    canvas.save(out_path)
    return canvas


def make_3slice_wide(src: Image.Image, target_w: int, target_h: int, left_frac: float, right_frac: float, out_path: Path) -> Image.Image:
    """
    3-Slice Natural Stem-Ratio stretch (game-ui-design SKILL v5):
    Preserves left & right hand-painted end-caps (waves, shell, starfish, sakura) at 1:1 aspect ratio
    while smoothly extending only the horizontal middle rail to exact target_w x target_h!
    """
    scale = target_h / float(src.height)
    sw = max(1, int(round(src.width * scale)))
    rs = src.resize((sw, target_h), Image.Resampling.LANCZOS)
    lx = int(round(sw * left_frac))
    rx = int(round(sw * right_frac))
    rw = sw - rx
    mid_target = max(1, target_w - lx - rw)

    left_cap = rs.crop((0, 0, lx, target_h))
    mid_src = rs.crop((lx, 0, rx, target_h)).resize((mid_target, target_h), Image.Resampling.LANCZOS)
    right_cap = rs.crop((rx, 0, sw, target_h))

    out = Image.new("RGBA", (target_w, target_h), (0, 0, 0, 0))
    out.paste(left_cap, (0, 0))
    out.paste(mid_src, (lx, 0))
    out.paste(right_cap, (lx + mid_target, 0))
    out.save(out_path)
    return out


def build_qa_sheet(sprites: list[tuple[str, Image.Image]], out_path: Path) -> None:
    cols = 4
    rows = (len(sprites) + cols - 1) // cols
    cell_w, cell_h = 336, 134
    sheet = Image.new("RGB", (cols * cell_w + 24, rows * cell_h + 62), (20, 24, 34))
    draw = ImageDraw.Draw(sheet)
    try:
        title_f = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 20)
        lbl_f = ImageFont.truetype(r"C:\Windows\Fonts\msyh.ttc", 12)
    except Exception:
        title_f = lbl_f = ImageFont.load_default()
    draw.text(
        (16, 14),
        "Case 008 · 桃花岛 V5 手绘母版素材三底照妖镜 QA（白底 #FFFFFF / 深暗底 #12141E / 暖羊皮底 #F7E7CE）",
        fill=(255, 246, 232), font=title_f,
    )
    bg_colors = [(255, 255, 255), (18, 20, 30), (247, 231, 206)]
    sw, sh = 102, 92
    for i, (name, im) in enumerate(sprites):
        r, c = divmod(i, cols)
        ox = 12 + c * cell_w
        oy = 54 + r * cell_h
        scale = min((sw - 12) / max(1, im.width), (sh - 12) / max(1, im.height))
        nw, nh = max(1, int(im.width * scale)), max(1, int(im.height * scale))
        thumb = im.resize((nw, nh), Image.Resampling.LANCZOS)
        for bi, bg in enumerate(bg_colors):
            bx = ox + bi * (sw + 5)
            by = oy + 22
            tile = Image.new("RGBA", (sw, sh), (*bg, 255))
            tile.alpha_composite(thumb, ((sw - nw) // 2, (sh - nh) // 2))
            sheet.paste(tile.convert("RGB"), (bx, by))
        draw.text((ox + 2, oy + 4), name, fill=(214, 224, 236), font=lbl_f)
    sheet.save(out_path)


def main():
    # Archive raw sheets inside Case 008
    for src, dst_name in [
        (SHEET1, "sheet1_ornaments.jpg"),
        (SHEET2, "sheet2_hud_frames.jpg"),
        (SHEET3, "sheet3_icons.jpg"),
    ]:
        shutil.copy2(src, RAW_DIR / dst_name)

    extracted: list[tuple[str, Image.Image]] = []

    # 1) Sheet 1: 3x2 Ornaments (exact whitespace valley splits)
    s1 = Image.open(SHEET1).convert("RGB")
    w1, h1 = s1.size
    s1_specs = [
        ("crest_peach_blossom_crown", (0, 0, int(w1 * 0.39), int(h1 * 0.49)), False, 60),
        ("orn_tl_peach_branch", (int(w1 * 0.39), 0, int(w1 * 0.69), int(h1 * 0.49)), True, 90),
        ("orn_tr_lantern_branch", (int(w1 * 0.69), 0, w1, int(h1 * 0.49)), True, 40),
        ("orn_bl_wave_blossom_pebbles", (0, int(h1 * 0.49), int(w1 * 0.36), h1), False, 60),
        ("orn_br_starfish_shell_wave", (int(w1 * 0.36), int(h1 * 0.49), int(w1 * 0.69), h1), False, 60),
        ("stamp_peach_lighthouse", (int(w1 * 0.69), int(h1 * 0.49), w1, h1), False, 60),
    ]
    for name, box, punch, min_a in s1_specs:
        spr = remove_white_bg_w3c(s1.crop(box), thresh_bg=238.0, soft_band=26.0, pad=6, punch_holes=punch, punch_min_area=min_a)
        spr.save(ASSET_DIR / f"{name}.png")
        extracted.append((name, spr))

    # 2) Sheet 2: 2x2 Hero HUD & Title Frames
    s2 = Image.open(SHEET2).convert("RGB")
    w2, h2 = s2.size
    # Exact split coordinates (clean white gutter around center)
    s2_specs = [
        ("title_logo_base", (0, 0, int(w2 * 0.56), int(h2 * 0.54)), False, False),
        ("hud_avatar_wreath", (int(w2 * 0.56), 0, w2, int(h2 * 0.57)), False, True),
        ("hud_dock_wave_banner", (0, int(h2 * 0.54), int(w2 * 0.52), h2), False, False),
        ("hud_hotbar_shell_wave", (int(w2 * 0.52), int(h2 * 0.57), w2, h2), False, False),
    ]
    s2_imgs = {}
    for name, box, punch, center_c in s2_specs:
        spr = remove_white_bg_w3c(
            s2.crop(box), thresh_bg=236.0, soft_band=26.0, pad=6,
            punch_holes=punch, punch_center_circle=center_c,
        )
        spr.save(ASSET_DIR / f"{name}.png")
        s2_imgs[name] = spr
        extracted.append((name, spr))

    # Compose Title Plaque with calligraphy & Avatar Medallion with chibi face
    tp = build_title_plaque(s2_imgs["title_logo_base"], ASSET_DIR / "title_logo_plaque.png")
    av = build_avatar_medallion(s2_imgs["hud_avatar_wreath"], ASSET_DIR / "tl_avatar_medallion.png")
    # 3-Slice wide zero-distortion painted HUD docks (6-tab wave ribbon + 9-slot shell/starfish hotbar)
    make_3slice_wide(s2_imgs["hud_dock_wave_banner"], 760, 152, 0.30, 0.70, ASSET_DIR / "hud_dock_wave_wide.png")
    make_3slice_wide(s2_imgs["hud_hotbar_shell_wave"], 980, 168, 0.34, 0.78, ASSET_DIR / "hud_hotbar_tray_wide.png")
    extracted.append(("title_logo_plaque", tp))
    extracted.append(("tl_avatar_medallion", av))

    # 3) Sheet 3: 4x2 Painterly Navigation & Action Icons (exact whitespace valley splits)
    s3 = Image.open(SHEET3).convert("RGB")
    w3, h3 = s3.size
    col_x = [0, int(w3 * 0.275), int(w3 * 0.505), int(w3 * 0.745), w3]
    row_y = [0, int(h3 * 0.49), h3]
    s3_specs = [
        ("icon_nav_journal", 0, 0, False),
        ("icon_nav_backpack", 0, 1, True),
        ("icon_nav_homestead", 0, 2, False),
        ("icon_nav_xiaotao", 0, 3, False),
        ("icon_nav_style", 1, 0, True),
        ("icon_nav_settings", 1, 1, True),
        ("icon_title_sprout", 1, 2, False),
        ("icon_title_sailboat", 1, 3, False),
    ]
    for name, r, c, punch in s3_specs:
        box = (col_x[c], row_y[r], col_x[c + 1], row_y[r + 1])
        spr = remove_white_bg_w3c(s3.crop(box), thresh_bg=238.0, soft_band=26.0, pad=6, punch_holes=punch, punch_min_area=55)
        spr.save(ASSET_DIR / f"{name}.png")
        extracted.append((name, spr))

    # 4) Also copy cohesive V3.1 painterly mini-icons & item sprites into asset_kit/v31_icons/
    v31_dst = ASSET_DIR / "v31_icons"
    v31_dst.mkdir(exist_ok=True)
    for f in V31_SPRITES.glob("*.png"):
        shutil.copy2(f, v31_dst / f.name)

    # 5) Mandatory 3-Backdrop QA Contact Sheet
    qa_path = CASE_DIR / "qa_all20_sprites_3backdrops.png"
    build_qa_sheet(extracted, qa_path)
    print(f"[OK] Extracted {len(extracted)} studio painterly RGBA sprites -> {ASSET_DIR}")
    for name, im in extracted:
        print(f"  {name:30s}: {im.width:4d}x{im.height:4d}")
    print(f"[OK] 3-Backdrop QA sheet saved: {qa_path}")


if __name__ == "__main__":
    main()
