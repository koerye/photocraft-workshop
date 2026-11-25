#!/usr/bin/env python3
"""
Extract & W3C-decontaminate the 4 bonus Shop/Reward/Victory painterly assets for Case 005
from tropical_shop_reward_hero_sheet_v2_1795599552794.jpg + verify on 3-backdrop QA sheet.
"""

from pathlib import Path
import time
import numpy as np
from PIL import Image
from scipy import ndimage

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\31c66ea5-2c56-40cb-b431-b77d6f55aff2")
CASE_DIR = ROOT / "cases" / "005_tiki_sandstone_island_ui"
ASSET_DIR = CASE_DIR / "asset_kit"
SHEET = BRAIN / "tropical_shop_reward_hero_sheet_v2_1795599552794.jpg"


def remove_white_bg_w3c(cell_rgb: Image.Image, thresh_bg: float = 238.0,
                        soft_band: float = 28.0, pad: int = 6) -> Image.Image:
    arr = np.asarray(cell_rgb.convert("RGB"), dtype=np.float32)
    h, w, _ = arr.shape
    min_ch = arr.min(axis=2)
    sat = arr.max(axis=2) - min_ch
    cand_bg = (min_ch >= thresh_bg) & (sat <= 24.0)

    # Exterior flood-fill
    seed = np.zeros((h, w), dtype=bool)
    seed[0, :] = cand_bg[0, :]
    seed[-1, :] = cand_bg[-1, :]
    seed[:, 0] = cand_bg[:, 0]
    seed[:, -1] = cand_bg[:, -1]
    ext_bg = ndimage.binary_propagation(seed, mask=cand_bg)

    # Punch out clean enclosed pure-white background holes (e.g. inside trophy handles & sailboat mast/pennant gap)
    inner_white = (min_ch >= 245.0) & (sat <= 12.0) & (~ext_bg)
    lbl, num = ndimage.label(inner_white)
    if num > 0:
        counts = np.bincount(lbl.ravel())
        for idx in range(1, num + 1):
            if counts[idx] >= 180:
                dil = ndimage.binary_dilation(lbl == idx, iterations=3) & (lbl != idx)
                nbr_lum = arr[dil].mean()
                if nbr_lum < 220.0:
                    ext_bg[lbl == idx] = True

    fg_hard = ~ext_bg
    dist_in = ndimage.distance_transform_edt(fg_hard)
    dist_white = np.sqrt(((255.0 - arr) ** 2).sum(axis=2)) / np.sqrt(3.0)
    alpha = np.where(fg_hard, 1.0, 0.0).astype(np.float32)
    rim = fg_hard & (dist_in <= 2.2)
    rim_alpha = np.clip((dist_white - 6.0) / max(1.0, soft_band), 0.0, 1.0)
    alpha = np.where(rim, np.minimum(1.0, rim_alpha), alpha)
    alpha = np.where(alpha < 0.14, 0.0, alpha)

    a_safe = np.maximum(alpha, 0.08)[:, :, None]
    unmat = np.clip((arr - 255.0 * (1.0 - alpha[:, :, None])) / a_safe, 0.0, 255.0)
    solid_core = alpha >= 0.80
    if solid_core.any():
        _, (iy, ix) = ndimage.distance_transform_edt(~solid_core, return_indices=True)
        core_rgb = arr[iy, ix]
        blend = np.clip((alpha - 0.15) / 0.65, 0.0, 1.0)[:, :, None]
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


def main() -> None:
    t0 = time.perf_counter()
    im = Image.open(SHEET).convert("RGB")
    w, h = im.size
    y_left = int(h * 0.455)
    y_right = int(h * 0.510)
    specs = [
        ("crest_victory_horns", (0, 0, w // 2, y_left)),
        ("icon_treasure_bundle", (w // 2, 0, w, y_right)),
        ("icon_explorer_sailboat", (0, y_left, w // 2, h)),
        ("icon_victory_trophy", (w // 2, y_right, w, h)),
    ]
    extracted = []
    for name, box in specs:
        spr = remove_white_bg_w3c(im.crop(box))
        spr.save(ASSET_DIR / f"{name}.png")
        extracted.append((name, spr))

    # Build 3-backdrop QA contact sheet for these 4 new sprites
    cell_w, cell_h = 370, 136
    sheet = Image.new("RGB", (2 * cell_w + 20, 2 * cell_h + 20), (20, 22, 32))
    bgs = [(255, 255, 255), (18, 20, 30), (248, 188, 139)]
    for i, (name, spr) in enumerate(extracted):
        r, c = divmod(i, 2)
        ox, oy = 10 + c * cell_w, 10 + r * cell_h
        sc = min(100.0 / spr.width, 100.0 / spr.height)
        thumb = spr.resize((max(1, int(spr.width * sc)), max(1, int(spr.height * sc))), Image.Resampling.LANCZOS)
        for bi, bg in enumerate(bgs):
            tile = Image.new("RGBA", (114, 114), (*bg, 255))
            tile.alpha_composite(thumb, ((114 - thumb.width) // 2, (114 - thumb.height) // 2))
            sheet.paste(tile.convert("RGB"), (ox + bi * 120, oy + 11))
    qa_out = CASE_DIR / "qa_bonus4_sprites_3backdrops.png"
    sheet.save(qa_out)
    print(f"Extracted 4 bonus RGBA sprites in {(time.perf_counter()-t0)*1000:.1f} ms -> {qa_out}")
    for n, s in extracted:
        print(f"  {n:26s}: {s.width:4d}x{s.height:4d}")


if __name__ == "__main__":
    main()
