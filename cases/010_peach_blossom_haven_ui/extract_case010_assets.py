#!/usr/bin/env python3
"""
Extract, W3C-decontaminate, hole-punch, and 3-backdrop QA-verify all 12 painterly
sprites + real Peach Island atmospheric backdrop for Case 010 (`010_peach_blossom_haven_ui`).
"""

from __future__ import annotations

from collections import deque
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from scipy.ndimage import distance_transform_edt, label as cc_label

CASE_DIR = Path(r"e:\YYeGame\Github\PhotoCraft\cases\010_peach_blossom_haven_ui")
ASSET_DIR = CASE_DIR / "asset_kit"
REF_DIR = CASE_DIR / "reference"
ASSET_DIR.mkdir(parents=True, exist_ok=True)
REF_DIR.mkdir(parents=True, exist_ok=True)

BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\ebbcbf91-cf0d-413e-8f1a-83fac7e28a43")
ORN_SHEET = BRAIN / "peach_island_ui_ornaments_sheet_1795676108976.jpg"
ICN_SHEET = BRAIN / "peach_island_ui_icons_3x3_1795676109259.jpg"
ISLAND_RAW = Path(r"e:\YYeGame\GodotGame\桃花岛(1)\output\v67_01_peach_tree_hero.png")


def remove_white_bg_w3c(
    im_rgb: Image.Image,
    white_thresh: float = 240.0,
    soft_band: float = 28.0,
    punch_interior_white: bool = False,
    interior_thresh: float = 244.0,
    interior_min_area: int = 35,
    interior_max_sat: float = 16.0,
    protect_center_box: tuple[float, float, float, float] | None = None,
) -> Image.Image:
    """
    3-Step PhotoCraft W3C White-Matte Decontamination:
      1) Exterior BFS flood-fill from borders (preserves interior white eyes/foam/fur);
      2) Optional selective interior pure-white hole punching (woodwork loops / rod loop / handle);
      3) Soft anti-aliased fringe alpha ramp + W3C un-premultiplication + EDT nearest-core color pull.
    """
    arr = np.asarray(im_rgb.convert("RGB"), dtype=np.float32)
    h, w, _ = arr.shape
    cmax = arr.max(axis=2)
    cmin = arr.min(axis=2)
    sat = cmax - cmin
    # Luminance-based "near white" test
    near_white = (cmin >= white_thresh) & (sat <= 24.0)

    bg_mask = np.zeros((h, w), dtype=bool)
    q: deque[tuple[int, int]] = deque()
    for x in range(w):
        if near_white[0, x] and not bg_mask[0, x]:
            bg_mask[0, x] = True
            q.append((0, x))
        if near_white[h - 1, x] and not bg_mask[h - 1, x]:
            bg_mask[h - 1, x] = True
            q.append((h - 1, x))
    for y in range(h):
        if near_white[y, 0] and not bg_mask[y, 0]:
            bg_mask[y, 0] = True
            q.append((y, 0))
        if near_white[y, w - 1] and not bg_mask[y, w - 1]:
            bg_mask[y, w - 1] = True
            q.append((y, w - 1))

    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not bg_mask[ny, nx] and near_white[ny, nx]:
                bg_mask[ny, nx] = True
                q.append((ny, nx))

    if punch_interior_white:
        pure_w = (cmin >= interior_thresh) & (sat <= interior_max_sat) & (~bg_mask)
        if protect_center_box is not None:
            x0, y0, x1, y1 = protect_center_box
            pure_w[int(h * y0):int(h * y1), int(w * x0):int(w * x1)] = False
        lbls, ncomp = cc_label(pure_w)
        if ncomp > 0:
            counts = np.bincount(lbls.ravel())
            for cid in range(1, ncomp + 1):
                if counts[cid] >= interior_min_area:
                    bg_mask |= (lbls == cid)

    # Distance from background to create clean anti-aliased fringe band
    dist_fg = distance_transform_edt(~bg_mask)
    alpha = np.where(bg_mask, 0.0, 1.0).astype(np.float32)

    # Anti-aliased outer 2.5px fringe pixels that are bright/low-sat get smooth un-premultiplied alpha
    fringe = (~bg_mask) & (dist_fg <= 2.6)
    whiteness = np.clip((cmin - (white_thresh - soft_band)) / max(1.0, soft_band), 0.0, 1.0)
    low_sat = np.clip(1.0 - (sat / 48.0), 0.0, 1.0)
    matte_frac = whiteness * low_sat
    alpha_fringe = np.clip(1.0 - matte_frac * 0.92, 0.0, 1.0)
    alpha = np.where(fringe, np.minimum(alpha, alpha_fringe), alpha)
    alpha = np.where(alpha < 0.06, 0.0, alpha)

    # W3C un-premultiplication against #FFFFFF matte
    safe_a = np.maximum(alpha, 0.12)[..., None]
    rgb_unpremul = np.clip((arr - (1.0 - alpha[..., None]) * 255.0) / safe_a, 0.0, 255.0)

    # EDT nearest solid-core color pull for any semi-transparent edge pixel (0 < alpha < 0.88)
    core_mask = alpha >= 0.88
    if np.any(core_mask):
        _, nearest_idx = distance_transform_edt(~core_mask, return_indices=True)
        core_rgb = arr[nearest_idx[0], nearest_idx[1]]
        blend_w = np.clip((0.88 - alpha) / 0.88, 0.0, 1.0)[..., None]
        # Pull strongly toward nearest core color near outer feather so zero white halo survives dark backgrounds!
        rgb_final = rgb_unpremul * (1.0 - blend_w * 0.85) + core_rgb * (blend_w * 0.85)
    else:
        rgb_final = rgb_unpremul

    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[..., :3] = np.clip(rgb_final, 0, 255).astype(np.uint8)
    rgba[..., 3] = np.clip(alpha * 255.0, 0, 255).astype(np.uint8)
    out = Image.fromarray(rgba, mode="RGBA")
    bbox = out.getbbox()
    if bbox:
        pad = 4
        x0 = max(0, bbox[0] - pad)
        y0 = max(0, bbox[1] - pad)
        x1 = min(w, bbox[2] + pad)
        y1 = min(h, bbox[3] + pad)
        out = out.crop((x0, y0, x1, y1))
    return out


def extract_all() -> list[tuple[str, Path]]:
    saved: list[tuple[str, Path]] = []

    # 1. Extract 3 ornaments from Sheet A
    orn = Image.open(ORN_SHEET).convert("RGB")
    ow, oh = orn.size
    orn_specs = [
        # (name, crop_box_frac, punch_interior, protect_center_box)
        # Protect center pearl+wave highlight on hero crown while punching woodwork curls!
        ("crest_peach_lagoon_crown", (0.04, 0.02, 0.96, 0.48), True, (0.43, 0.42, 0.57, 0.82)),
        ("corner_peach_wave_spray",  (0.05, 0.48, 0.54, 0.98), True, (0.60, 0.48, 0.95, 0.95)),
        ("orn_peach_lantern",        (0.58, 0.48, 0.95, 0.98), False, None),
    ]
    for name, (x0, y0, x1, y1), punch, prot in orn_specs:
        crop = orn.crop((int(ow * x0), int(oh * y0), int(ow * x1), int(oh * y1)))
        sp = remove_white_bg_w3c(
            crop,
            white_thresh=238.0,
            soft_band=30.0,
            punch_interior_white=punch,
            interior_thresh=240.0,
            interior_min_area=28,
            interior_max_sat=18.0,
            protect_center_box=prot,
        )
        p = ASSET_DIR / f"{name}.png"
        sp.save(p)
        saved.append((name, p))
        print(f"[OK] {name}: {sp.size}")

    # Also save horizontally flipped corner spray for bottom-right symmetry!
    bl_im = Image.open(ASSET_DIR / "corner_peach_wave_spray.png").convert("RGBA")
    br_p = ASSET_DIR / "corner_peach_wave_spray_flip.png"
    bl_im.transpose(Image.Transpose.FLIP_LEFT_RIGHT).save(br_p)

    # 2. Extract 9 icons from 3x3 Sheet B
    icn = Image.open(ICN_SHEET).convert("RGB")
    iw, ih = icn.size
    icon_grid = [
        ("portrait_xiaotao_painterly", False, None),
        ("icon_peach_cottage",         False, None),
        ("icon_bamboo_fishing",        True,  (0.55, 0.40, 0.95, 0.95)),
        ("icon_peach_mint_tea",        True,  (0.05, 0.05, 0.72, 0.95)),
        ("icon_peach_pastries",        False, None),
        ("icon_pearl_scallop",         False, None),
        ("icon_lagoon_watering_can",   True,  (0.28, 0.15, 0.95, 0.95)),
        ("icon_fluffy_lamb",           False, None),
        ("icon_blossom_seed_pouch",    False, None),
    ]
    for idx, (name, punch, prot) in enumerate(icon_grid):
        r, c = divmod(idx, 3)
        x0 = int(iw * (c / 3.0))
        y0 = int(ih * (r / 3.0))
        x1 = int(iw * ((c + 1) / 3.0))
        y1 = int(ih * ((r + 1) / 3.0))
        crop = icn.crop((x0, y0, x1, y1))
        sp = remove_white_bg_w3c(
            crop,
            white_thresh=238.0,
            soft_band=28.0,
            punch_interior_white=punch,
            interior_thresh=242.0,
            interior_min_area=30,
            interior_max_sat=16.0,
            protect_center_box=prot,
        )
        p = ASSET_DIR / f"{name}.png"
        sp.save(p)
        saved.append((name, p))
        print(f"[OK] {name}: {sp.size}")

    # 3. Build bright breezy coastal daylight bokeh backdrop from real 3D Peach Island
    raw_bg = Image.open(ISLAND_RAW).convert("RGB")
    rw, rh = raw_bg.size
    crop_bg = raw_bg.crop((0, int(rh * 0.13), rw, rh))
    bg_1280 = crop_bg.resize((1280, 720), Image.Resampling.LANCZOS)
    bg_blur = bg_1280.filter(ImageFilter.GaussianBlur(radius=4.5))
    arr_bg = np.asarray(bg_blur, dtype=np.float32)
    # Bright airy seaside mist veil (keep sunlit blue sky & pink blossoms luminous, soft edge calm!)
    yy, xx = np.mgrid[0:720, 0:1280]
    nx = (xx - 640.0) / 640.0
    ny = (yy - 360.0) / 360.0
    vig = np.clip(0.24 + 0.14 * (nx * nx + ny * ny), 0.20, 0.42)[..., None]
    scrim_col = np.array([28.0, 62.0, 88.0], dtype=np.float32)
    comp = arr_bg * (1.0 - vig) + scrim_col * vig
    bg_out = Image.fromarray(np.clip(comp, 0, 255).astype(np.uint8), mode="RGB")
    bg_path = ASSET_DIR / "peach_island_scrimmed_backdrop.png"
    bg_out.save(bg_path)
    print(f"[OK] peach_island_scrimmed_backdrop.png (bright coastal daylight): {bg_out.size}")

    # Save reference copies
    Image.open(ISLAND_RAW).save(REF_DIR / "ref_peach_island_3d_scene.png")
    return saved


def build_3backdrop_qa(saved: list[tuple[str, Path]]) -> Path:
    """Render mandatory 3-Backdrop W3C QA Contact Sheet (#FFFFFF / #12141E / #F9ECDA)."""
    cols = 4
    rows = (len(saved) + cols - 1) // cols
    cell_w, cell_h = 330, 150
    pad, hdr = 14, 52
    W = cols * cell_w + (cols + 1) * pad
    H = hdr + rows * cell_h + (rows + 1) * pad
    sheet = Image.new("RGB", (W, H), (26, 30, 38))
    draw = ImageDraw.Draw(sheet)
    font_h = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 20)
    font_s = ImageFont.truetype(r"C:\Windows\Fonts\msyh.ttc", 12)
    draw.text((pad, 14), "Case 010 · Peach Blossom Haven 12 Painterly Sprites — 3-Backdrop W3C QA (#FFF / #12141E / #F9ECDA)", fill=(255, 246, 232), font=font_h)

    bgs = [(255, 255, 255), (18, 20, 30), (249, 236, 218)]
    for i, (name, path) in enumerate(saved):
        r, c = divmod(i, cols)
        x = pad + c * (cell_w + pad)
        y = hdr + pad + r * (cell_h + pad)
        sp = Image.open(path).convert("RGBA")
        strip_w = cell_w // 3
        thumb_h = cell_h - 24
        for bi, col in enumerate(bgs):
            bx = x + bi * strip_w
            draw.rectangle([bx, y, bx + strip_w, y + thumb_h], fill=col)
            scale = min((strip_w - 14) / max(1, sp.width), (thumb_h - 14) / max(1, sp.height))
            tw = max(1, int(round(sp.width * scale)))
            th = max(1, int(round(sp.height * scale)))
            rs = sp.resize((tw, th), Image.Resampling.LANCZOS)
            sheet.paste(rs, (bx + (strip_w - tw) // 2, y + (thumb_h - th) // 2), rs)
        draw.rectangle([x, y + thumb_h, x + cell_w, y + cell_h], fill=(38, 44, 54))
        draw.text((x + 8, y + thumb_h + 4), name, fill=(235, 224, 208), font=font_s)

    out = CASE_DIR / "qa_all12_sprites_3backdrops.png"
    sheet.save(out)
    print(f"[OK] QA sheet saved: {out}")
    return out


if __name__ == "__main__":
    items = extract_all()
    build_3backdrop_qa(items)
