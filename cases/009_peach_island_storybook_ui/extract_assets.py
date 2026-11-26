#!/usr/bin/env python3
"""
Extract all 22 cohesive Storybook Island painterly sprites for Case 009:
  `009_peach_island_storybook_ui`
Applies exterior-only BFS flood-fill (preserving interior white eyes, milk, stamp cream & clouds)
+ connected-component enclosed-hole punching for handle cutouts + W3C white-matte
un-premultiplication + EDT nearest-core color pull, then renders a mandatory
3-Backdrop QA Contact Sheet (`#FFFFFF` pure white | `#12141E` obsidian dark | `#F7E8CC` parchment).
"""

from __future__ import annotations

import shutil
from collections import deque
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt, label as cc_label

ROOT = Path(r"e:\YYeGame\Github\PhotoCraft")
BRAIN = Path(r"C:\Users\ronal\.gemini\antigravity\brain\31c66ea5-2c56-40cb-b431-b77d6f55aff2")
CASE_DIR = ROOT / "cases" / "009_peach_island_storybook_ui"
RAW_DIR = CASE_DIR / "raw_gen"
ASSET_DIR = CASE_DIR / "asset_kit"
REF_DIR = CASE_DIR / "reference"

for d in [RAW_DIR, ASSET_DIR, REF_DIR]:
    d.mkdir(parents=True, exist_ok=True)


def extract_sprite_w3c(
    cell_rgb: Image.Image,
    white_thresh: float = 236.0,
    feather_lo: float = 198.0,
    punch_white_holes: bool = False,
    min_hole_area: int = 80,
) -> Image.Image:
    """
    Exterior BFS flood-fill + optional connected-component interior pure-white handle-hole punch
    + W3C white-matte un-premultiplication + EDT nearest-core color pull.
    Protects interior white eyes, cream stamp paper, milk liquid, and wave foam!
    """
    arr = np.asarray(cell_rgb.convert("RGB"), dtype=np.float32)
    h, w, _ = arr.shape
    min_ch = arr.min(axis=2)
    max_ch = arr.max(axis=2)
    chroma = max_ch - min_ch
    is_bg_cand = (min_ch >= white_thresh) & (chroma <= 22.0)

    visited = np.zeros((h, w), dtype=bool)
    q: deque[tuple[int, int]] = deque()
    for x in range(w):
        for y in (0, h - 1):
            if is_bg_cand[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if is_bg_cand[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))

    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not visited[ny, nx] and is_bg_cand[ny, nx]:
                visited[ny, nx] = True
                q.append((ny, nx))

    bg = visited.copy()

    if punch_white_holes:
        # Punch only true enclosed pure-white background holes (e.g. lantern loop, watering can / teacup handles)
        pure_white = (min_ch >= 242.0) & (chroma <= 12.0) & (~bg)
        labeled, num_feat = cc_label(pure_white)
        for comp_id in range(1, num_feat + 1):
            mask = labeled == comp_id
            if int(mask.sum()) >= min_hole_area:
                bg |= mask

    # Soft distance-based feather ONLY in a 2.4px halo adjacent to exterior background
    dist_from_bg = distance_transform_edt(~bg)
    alpha = np.where(bg, 0.0, 1.0).astype(np.float32)

    fringe = (~bg) & (dist_from_bg <= 2.4)
    luma = 0.299 * arr[:, :, 0] + 0.587 * arr[:, :, 1] + 0.114 * arr[:, :, 2]
    bright_fringe = fringe & (luma > feather_lo) & (chroma < 48.0)
    a_est = np.clip((255.0 - luma) / max(1.0, 255.0 - feather_lo), 0.0, 1.0)
    alpha = np.where(bright_fringe, np.minimum(alpha, a_est), alpha)
    alpha = np.where(alpha < 0.04, 0.0, alpha)

    # W3C white-matte un-premultiplication: rgb_true = (rgb_obs - (1 - a) * 255) / a
    rgb_out = arr.copy()
    semi = (alpha > 0.04) & (alpha < 0.99)
    a3 = np.maximum(alpha[:, :, None], 0.08)
    unmult = np.clip((arr - (1.0 - alpha[:, :, None]) * 255.0) / a3, 0.0, 255.0)
    rgb_out = np.where(semi[:, :, None], unmult, rgb_out)

    # EDT nearest-core color pull for very thin low-alpha fringe (< 0.52) to purge any residual white halo
    core = alpha >= 0.72
    if np.any(core):
        _, indices = distance_transform_edt(~core, return_indices=True)
        nearest_rgb = rgb_out[indices[0], indices[1]]
        weak = (alpha > 0.0) & (alpha < 0.52)
        blend_w = np.clip((0.52 - alpha) / 0.52, 0.0, 1.0)[:, :, None]
        rgb_out = np.where(weak[:, :, None], rgb_out * (1.0 - blend_w) + nearest_rgb * blend_w, rgb_out)

    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[:, :, :3] = np.clip(np.round(rgb_out), 0, 255).astype(np.uint8)
    rgba[:, :, 3] = np.clip(np.round(alpha * 255.0), 0, 255).astype(np.uint8)

    # Tight non-zero alpha bounding box + 4px clean transparent margin
    ys, xs = np.where(rgba[:, :, 3] > 8)
    if len(xs) == 0:
        return Image.fromarray(rgba, mode="RGBA")
    pad = 4
    x0 = max(0, int(xs.min()) - pad)
    y0 = max(0, int(ys.min()) - pad)
    x1 = min(w, int(xs.max()) + 1 + pad)
    y1 = min(h, int(ys.max()) + 1 + pad)
    return Image.fromarray(rgba[y0:y1, x0:x1], mode="RGBA")


def slice_grid(
    sheet_path: Path,
    cols: int,
    rows: int,
    names: list[str],
    punch_set: set[str] | None = None,
) -> list[tuple[str, Path]]:
    im = Image.open(sheet_path).convert("RGB")
    w, h = im.size
    cw = w / cols
    ch = h / rows
    punch_set = punch_set or set()
    out: list[tuple[str, Path]] = []
    idx = 0
    for r in range(rows):
        for c in range(cols):
            if idx >= len(names):
                break
            name = names[idx]
            idx += 1
            x0 = int(round(c * cw))
            y0 = int(round(r * ch))
            x1 = int(round((c + 1) * cw))
            y1 = int(round((r + 1) * ch))
            cell = im.crop((x0, y0, x1, y1))
            sprite = extract_sprite_w3c(cell, punch_white_holes=(name in punch_set))
            dest = ASSET_DIR / f"{name}.png"
            sprite.save(dest)
            out.append((name, dest))
    return out


def make_qa_3backdrops(sprites: list[tuple[str, Path]], out_path: Path) -> None:
    cell = 128
    pad = 10
    hdr = 44
    cols = 4
    rows = (len(sprites) + cols - 1) // cols
    band_w = cols * (cell + pad) + pad
    w = band_w * 3 + 20
    h = hdr + rows * (cell + 22 + pad) + pad
    canvas = Image.new("RGB", (w, h), (22, 24, 30))
    draw = ImageDraw.Draw(canvas)
    try:
        font = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 13)
        ftitle = ImageFont.truetype(r"C:\Windows\Fonts\msyhbd.ttc", 18)
    except Exception:
        font = ImageFont.load_default()
        ftitle = font

    draw.rectangle([0, 0, w, hdr], fill=(30, 34, 42))
    draw.text(
        (14, 10),
        f"Case 009 Peach Island Storybook AssetKit — 3-Backdrop W3C Decontamination QA ({len(sprites)} Sprites)",
        fill=(240, 244, 250),
        font=ftitle,
    )

    bgs = [
        ("WHITE #FFFFFF", (255, 255, 255), (40, 40, 40)),
        ("DARK #12141E", (18, 20, 30), (220, 226, 236)),
        ("PARCHMENT #F7E8CC", (247, 232, 204), (92, 52, 26)),
    ]
    for bi, (blbl, bg_col, txt_col) in enumerate(bgs):
        bx0 = bi * (band_w + 10)
        draw.rectangle([bx0, hdr, bx0 + band_w, h], fill=bg_col)
        draw.text((bx0 + 10, hdr + 4), blbl, fill=txt_col, font=font)
        for i, (name, p) in enumerate(sprites):
            r = i // cols
            c = i % cols
            sx = bx0 + pad + c * (cell + pad)
            sy = hdr + 24 + r * (cell + 22 + pad)
            sp = Image.open(p).convert("RGBA")
            sp.thumbnail((cell - 10, cell - 10), Image.Resampling.LANCZOS)
            ox = sx + (cell - sp.width) // 2
            oy = sy + (cell - sp.height) // 2
            canvas.paste(sp, (ox, oy), sp)
            draw.text((sx + 4, sy + cell + 2), name[:16], fill=txt_col, font=font)

    canvas.save(out_path)


def main() -> int:
    ref_chat = BRAIN / ".user_uploaded" / "media_1795668725938_24ea48ae.jpg"
    ref_journal = BRAIN / ".user_uploaded" / "media_1795668735618_0dff2e40.jpg"
    if ref_chat.exists():
        shutil.copy2(ref_chat, REF_DIR / "ref_02_xiaotao_chat_before.jpg")
    if ref_journal.exists():
        shutil.copy2(ref_journal, REF_DIR / "ref_01_sunny_island_journal.jpg")

    bg_src = sorted(BRAIN.glob("coastal_lagoon_backdrop_*.jpg"))[-1]
    props_src = sorted(BRAIN.glob("storybook_props_and_portrait_sheet_clean_*.jpg"))[-1]
    icons12_src = sorted(BRAIN.glob("storybook_12icons_sheet_*.jpg"))[-1]
    icons4_src = sorted(BRAIN.glob("cozy_ui_icons_2x2_*.jpg"))[-1]

    # Save 2560x1440 (2K Retina) daytime coastal lagoon backdrop + soft-scrimmed modal backdrop
    from PIL import ImageFilter
    bg_im = (
        Image.open(bg_src)
        .convert("RGB")
        .resize((2560, 1440), Image.Resampling.LANCZOS)
        .filter(ImageFilter.UnsharpMask(radius=1.2, percent=75, threshold=3))
    )
    bg_im.save(ASSET_DIR / "coastal_lagoon_backdrop.png")

    # Warm coastal evening/focus scrim so modal pops like a commercial storybook focus screen!
    # Also softly vignette the outer corners for strong focal hierarchy.
    w, h = 2560, 1440
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    nx = (xx - w * 0.5) / (w * 0.5)
    ny = (yy - h * 0.5) / (h * 0.5)
    rad = np.clip(np.sqrt(nx * nx + ny * ny), 0.0, 1.45)
    scrim_a = np.clip(0.18 + 0.24 * np.power(rad / 1.45, 1.4), 0.0, 0.48)
    bg_arr = np.asarray(bg_im, dtype=np.float32)
    tint = np.array([12.0, 26.0, 38.0], dtype=np.float32)
    scrimmed = bg_arr * (1.0 - scrim_a[:, :, None]) + tint[None, None, :] * scrim_a[:, :, None]
    Image.fromarray(np.clip(np.round(scrimmed), 0, 255).astype(np.uint8), mode="RGB").save(
        ASSET_DIR / "coastal_lagoon_scrimmed.png"
    )

    shutil.copy2(bg_src, RAW_DIR / "coastal_lagoon_backdrop.jpg")
    shutil.copy2(props_src, RAW_DIR / "storybook_props_and_portrait_sheet.jpg")
    shutil.copy2(icons12_src, RAW_DIR / "storybook_12icons_sheet.jpg")
    shutil.copy2(icons4_src, RAW_DIR / "cozy_ui_icons_2x2.jpg")

    extracted: list[tuple[str, Path]] = []
    extracted += slice_grid(
        props_src, 3, 2,
        [
            "prop_barrel_hibiscus",
            "prop_surfboard_starfish",
            "prop_hanging_lantern",
            "portrait_xiaotao",
            "crest_palm_hibiscus_wave",
            "stamp_lighthouse",
        ],
        punch_set={"prop_hanging_lantern"},
    )
    extracted += slice_grid(
        icons12_src, 4, 3,
        [
            "icon_hibiscus",
            "icon_heart",
            "icon_seafood_stew",
            "icon_journal_book",
            "icon_seed_bag",
            "icon_milk_bottle",
            "icon_wood_window",
            "icon_pine_logs",
            "icon_cottage",
            "icon_starfish",
            "icon_gift_box",
            "icon_hammer",
        ],
    )
    extracted += slice_grid(
        icons4_src, 2, 2,
        [
            "icon_palm_mini",
            "icon_camera",
            "icon_watering_can",
            "icon_teacup",
        ],
        punch_set={"icon_watering_can", "icon_teacup"},
    )

    qa_path = CASE_DIR / "qa_storybook_sprites_3backdrops.png"
    make_qa_3backdrops(extracted, qa_path)
    shutil.copy2(qa_path, BRAIN / "case009_qa_sprites_3backdrops.png")
    print(f"Extracted {len(extracted)} sprites cleanly -> {qa_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
