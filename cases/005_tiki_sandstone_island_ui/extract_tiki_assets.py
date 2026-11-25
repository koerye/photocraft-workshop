#!/usr/bin/env python3
"""
Extract, W3C white-matte decontaminate, and 3-backdrop QA verify all 16 painterly PNG assets
+ 1280x720 Daylight Island Cove viewport & Ocean-Dusk Modal backdrop for Case 005.
"""

from pathlib import Path
import shutil
import time
import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\31c66ea5-2c56-40cb-b431-b77d6f55aff2")
CASE_DIR = ROOT / "cases" / "005_tiki_sandstone_island_ui"
ASSET_DIR = CASE_DIR / "asset_kit"
REF_DIR = CASE_DIR / "reference"

ASSET_DIR.mkdir(parents=True, exist_ok=True)
REF_DIR.mkdir(parents=True, exist_ok=True)

USER_REF = BRAIN / ".user_uploaded" / "media_1795597757894_d9b1978f.jpg"
BG_SRC = BRAIN / "tropical_cove_bg_1795597982306.jpg"
CREST_SHEET = BRAIN / "tropical_ui_ornaments_sheet_v2_1795598065051.jpg"
ICON_SHEET = BRAIN / "tropical_island_icons_sheet_v2_1795598012831.jpg"


def remove_white_bg_w3c(cell_rgb: Image.Image, thresh_bg: float = 240.0,
                        soft_band: float = 26.0, pad: int = 8) -> Image.Image:
    """
    Flood-fill exterior near-white background ONLY (preserving pure white inner highlights
    such as teeth, pearls, and specular glints), compute smooth soft alpha edge, then apply
    W3C white-matte color decontamination + EDT nearest-core pull for zero white halos on
    both dark obsidian and warm terracotta/parchment backdrops.
    """
    arr = np.asarray(cell_rgb.convert("RGB"), dtype=np.float32)
    h, w, _ = arr.shape
    min_ch = arr.min(axis=2)
    sat = arr.max(axis=2) - min_ch
    # Near-white candidate mask (very bright & very low saturation)
    cand_bg = (min_ch >= thresh_bg) & (sat <= 24.0)

    # Exterior flood-fill seeded from all 4 border edges
    seed = np.zeros((h, w), dtype=bool)
    seed[0, :] = cand_bg[0, :]
    seed[-1, :] = cand_bg[-1, :]
    seed[:, 0] = cand_bg[:, 0]
    seed[:, -1] = cand_bg[:, -1]
    ext_bg = ndimage.binary_propagation(seed, mask=cand_bg)

    # Also treat enclosed pure-white holes ONLY if very large & connected? No — keep safe,
    # except check large crisp holes inside closed loops? None of our 16 items have outer holes
    # except tiny space between explorer feather & hat (already open to exterior) or scepter crossing.
    # Let's safely detect pure-white enclosed pockets between crossed scepter handles (>60 px, min_ch>248, sat<8):
    inner_white = (min_ch >= 249.0) & (sat <= 8.0) & (~ext_bg)
    lbl, num = ndimage.label(inner_white)
    if num > 0:
        counts = np.bincount(lbl.ravel())
        for idx in range(1, num + 1):
            # Only punch out if medium-large enclosed pure white pocket AND not near center of pearl/teeth
            # Check bounding box: skip small glints (< 180 px)
            if counts[idx] >= 280:
                ys, xs = np.where(lbl == idx)
                # Ensure not pearl glow (pearl center is bright cyan-tinted, sat > 8, so already safe)
                # Check if neighbors are bright (e.g. pearl highlight) vs warm/terracotta edge
                dil = ndimage.binary_dilation(lbl == idx, iterations=3) & (lbl != idx)
                nbr_lum = arr[dil].mean()
                if nbr_lum < 215.0:
                    ext_bg[lbl == idx] = True

    fg_hard = ~ext_bg
    # Smooth anti-aliased transition strictly within 2px of exterior background boundary
    dist_in = ndimage.distance_transform_edt(fg_hard)
    # Near border (dist_in <= 2.2), feather alpha based on distance from white
    dist_white = np.sqrt(((255.0 - arr) ** 2).sum(axis=2)) / np.sqrt(3.0)
    alpha = np.where(fg_hard, 1.0, 0.0).astype(np.float32)
    rim = fg_hard & (dist_in <= 2.2)
    rim_alpha = np.clip((dist_white - 6.0) / max(1.0, soft_band), 0.0, 1.0)
    alpha = np.where(rim, np.minimum(1.0, rim_alpha), alpha)

    # Slightly erode 0.5px extreme fringe where alpha < 0.14
    alpha = np.where(alpha < 0.14, 0.0, alpha)

    # W3C white-matte un-premultiplication for semi-transparent edge pixels
    a_safe = np.maximum(alpha, 0.08)[:, :, None]
    unmat = np.clip((arr - 255.0 * (1.0 - alpha[:, :, None])) / a_safe, 0.0, 255.0)

    # Nearest solid-core color pull via EDT for low-alpha fringe (< 0.72) so zero pale fringe survives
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

    # Tight bbox crop with clean padding
    bbox = out.getbbox()
    if bbox is None:
        return out
    x0, y0, x1, y1 = bbox
    cw, ch = x1 - x0, y1 - y0
    cropped = out.crop((x0, y0, x1, y1))
    canvas = Image.new("RGBA", (cw + pad * 2, ch + pad * 2), (0, 0, 0, 0))
    canvas.paste(cropped, (pad, pad))
    return canvas


def build_qa_sheet(sprites: list[tuple[str, Image.Image]], out_path: Path) -> None:
    cols = 4
    rows = (len(sprites) + cols - 1) // cols
    cell_w, cell_h = 310, 128
    sheet = Image.new("RGB", (cols * cell_w + 20, rows * cell_h + 20), (22, 24, 34))
    bg_colors = [(255, 255, 255), (18, 20, 30), (248, 188, 139)]  # White / Ref Obsidian / Parchment
    sw = 96
    for i, (name, im) in enumerate(sprites):
        r, c = divmod(i, cols)
        ox = 10 + c * cell_w
        oy = 10 + r * cell_h
        # Fit sprite inside 86x86
        scale = min(84.0 / im.width, 84.0 / im.height)
        nw, nh = max(1, int(im.width * scale)), max(1, int(im.height * scale))
        thumb = im.resize((nw, nh), Image.Resampling.LANCZOS)
        for bi, bg in enumerate(bg_colors):
            bx = ox + bi * (sw + 4)
            by = oy + 12
            tile = Image.new("RGBA", (sw, 96), (*bg, 255))
            tile.alpha_composite(thumb, ((sw - nw) // 2, (96 - nh) // 2))
            sheet.paste(tile.convert("RGB"), (bx, by))
    sheet.save(out_path)


def main() -> None:
    t0 = time.perf_counter()
    # 1. Archive reference image
    if USER_REF.exists():
        shutil.copy2(USER_REF, REF_DIR / "user_reference_sandstone_ui.jpg")

    # 2. Prepare 1280x720 Tropical Cove Daylight Viewport & Dimmed Ocean-Dusk Modal Backdrop
    bg = Image.open(BG_SRC).convert("RGB").resize((1280, 720), Image.Resampling.LANCZOS)
    bg.save(ASSET_DIR / "island_cove_viewport_1280x720.png")

    # Ocean-dusk blurred & vignetted modal backdrop (preserves island mood while giving exact reference dark punch!)
    blur_bg = bg.filter(ImageFilter.GaussianBlur(radius=6.5))
    arr = np.asarray(blur_bg, dtype=np.float32)
    yy, xx = np.mgrid[0:720, 0:1280]
    nx = (xx - 640.0) / 640.0
    ny = (yy - 360.0) / 360.0
    rad = np.sqrt(nx * nx * 0.85 + ny * ny)
    # Dark deep-indigo navy tint matching reference #121521
    tint = np.array([17.0, 21.0, 35.0], dtype=np.float32)[None, None, :]
    mix = np.clip(0.68 + 0.24 * rad, 0.66, 0.92)[:, :, None]
    dusk = np.clip(arr * (1.0 - mix) + tint * mix, 0, 255).astype(np.uint8)
    Image.fromarray(dusk, mode="RGB").save(ASSET_DIR / "island_modal_dusk_1280x720.png")

    extracted: list[tuple[str, Image.Image]] = []

    # 3. Extract 2x2 Crests & Explorer Portrait
    cs = Image.open(CREST_SHEET).convert("RGB")
    cw, ch = cs.size
    crest_names = [
        ("crest_tiki_winged", (0, 0, cw // 2, ch // 2)),
        ("crest_wave_gem", (cw // 2, 0, cw, ch // 2)),
        ("crest_sun_fan", (0, ch // 2, cw // 2, ch)),
        ("explorer_avatar", (cw // 2, ch // 2, cw, ch)),
    ]
    for name, box in crest_names:
        spr = remove_white_bg_w3c(cs.crop(box), thresh_bg=238.0, soft_band=28.0, pad=6)
        spr.save(ASSET_DIR / f"{name}.png")
        extracted.append((name, spr))

    # 4. Extract 4x3 = 12 Island Adventure Item & Currency Icons
    ics = Image.open(ICON_SHEET).convert("RGB")
    iw, ih = ics.size
    icon_names = [
        "icon_gold_coins", "icon_ocean_gem", "icon_sun_energy", "icon_tiki_mask",
        "icon_totem_staff", "icon_treasure_map", "icon_golden_compass", "icon_pearl_shell",
        "icon_coconut_brew", "icon_treasure_chest", "icon_starfish_relic", "icon_driftwood_timber",
    ]
    col_w = iw / 4.0
    row_h = ih / 3.0
    for idx, name in enumerate(icon_names):
        r, c = divmod(idx, 4)
        box = (int(c * col_w), int(r * row_h), int((c + 1) * col_w), int((r + 1) * row_h))
        spr = remove_white_bg_w3c(ics.crop(box), thresh_bg=238.0, soft_band=28.0, pad=6)
        spr.save(ASSET_DIR / f"{name}.png")
        extracted.append((name, spr))

    # 5. Build 3-backdrop QA contact sheet
    qa_path = CASE_DIR / "qa_all16_sprites_3backdrops.png"
    build_qa_sheet(extracted, qa_path)
    dt = (time.perf_counter() - t0) * 1000.0
    print(f"Extracted {len(extracted)} RGBA sprites + 2 viewports in {dt:.1f} ms")
    for name, im in extracted:
        print(f"  {name:24s}: {im.width:4d}x{im.height:4d}")
    print(f"QA sheet: {qa_path}")


if __name__ == "__main__":
    main()
