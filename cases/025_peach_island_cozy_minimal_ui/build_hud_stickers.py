import os
import json
import hashlib
import numpy as np
from PIL import Image, ImageFilter
from scipy.ndimage import distance_transform_edt

CASE_DIR = r"E:\YYeGame\Github\PhotoCraft\cases\025_peach_island_cozy_minimal_ui"
MANIFEST_PATH = os.path.join(CASE_DIR, "asset_kit", "manifest.json")
STICKER_DIR = os.path.join(CASE_DIR, "asset_kit", "hud_stickers")
GODOT_STICKER_DIR = os.path.join(CASE_DIR, "godot_pack", "hud_stickers")

os.makedirs(STICKER_DIR, exist_ok=True)
os.makedirs(GODOT_STICKER_DIR, exist_ok=True)

HUD_ICONS = [
    "badge_journal_book",
    "item_woven_satchel",
    "badge_island_cottage",
    "badge_peach_heart",
    "badge_wood_gear",
    "badge_cook_pot",
    "badge_wood_chest",
    "item_wood_mallet",
    "item_fishing_rod",
    "item_retro_camera",
    "dish_fruit_tea",
    "dish_peach_tart",
    "dish_sea_bream",
    "item_fresh_bream",
    "item_cedar_planks",
]


def make_diecut_sticker(src_path: str, out_path: str, outline_px: float = 7.0, shadow_dy: int = 8):
    """Add crisp warm-cream sticker rim + soft warm drop shadow so bare HUD icons pop boldly over sky/sea."""
    im = Image.open(src_path).convert("RGBA")
    # Put into padded 300x300 canvas so outline + shadow never clip
    pad = 22
    w, h = im.size
    canvas = Image.new("RGBA", (w + pad * 2, h + pad * 2), (0, 0, 0, 0))
    canvas.paste(im, (pad, pad), im)

    arr = np.array(canvas, dtype=np.float32)
    alpha = arr[..., 3] / 255.0
    solid = alpha > 0.35

    # Exact Euclidean distance outside the icon silhouette
    dist_out = distance_transform_edt(~solid)

    # Smooth anti-aliased warm-cream sticker outline (matching Figure 2 crisp plump floating icon feel)
    rim_alpha = np.clip((outline_px + 1.2 - dist_out) / 2.0, 0.0, 1.0)
    rim_rgba = np.zeros_like(arr)
    rim_rgba[..., 0] = 255.0  # #FFFDF7 warm cream-white rim
    rim_rgba[..., 1] = 252.0
    rim_rgba[..., 2] = 242.0
    rim_rgba[..., 3] = rim_alpha * 248.0
    rim_img = Image.fromarray(rim_rgba.astype(np.uint8), "RGBA")

    # Soft warm shadow below the rim silhouette
    sh_arr = np.zeros_like(arr)
    sh_arr[..., 0] = 48.0
    sh_arr[..., 1] = 40.0
    sh_arr[..., 2] = 30.0
    sh_arr[..., 3] = rim_alpha * 115.0
    sh_img = Image.fromarray(sh_arr.astype(np.uint8), "RGBA").filter(ImageFilter.GaussianBlur(radius=6.5))

    out = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    out.alpha_composite(sh_img, (0, shadow_dy))
    out.alpha_composite(rim_img, (0, 0))
    out.alpha_composite(canvas, (0, 0))

    # Tight crop to non-zero alpha + small margin, square resize to 256x256
    oa = np.array(out)
    ys, xs = np.where(oa[..., 3] > 6)
    y0, y1 = max(0, int(ys.min()) - 4), min(out.height, int(ys.max()) + 5)
    x0, x1 = max(0, int(xs.min()) - 4), min(out.width, int(xs.max()) + 5)
    crop = out.crop((x0, y0, x1, y1))
    side = max(crop.width, crop.height)
    sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    sq.paste(crop, ((side - crop.width) // 2, (side - crop.height) // 2), crop)
    final = sq.resize((256, 256), Image.Resampling.LANCZOS)
    final.save(out_path, "PNG")


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    mf = json.load(open(MANIFEST_PATH, encoding="utf-8"))
    for key in HUD_ICONS:
        src = mf[key]["path"]
        skey = f"sticker_{key}"
        out_p = os.path.join(STICKER_DIR, f"{skey}.png")
        make_diecut_sticker(src, out_p, outline_px=8.0, shadow_dy=7)
        Image.open(out_p).save(os.path.join(GODOT_STICKER_DIR, f"{skey}.png"), "PNG")
        sha = sha256_file(out_p)
        mf[skey] = {
            "path": out_p.replace("\\", "/"),
            "rel_path": f"asset_kit/hud_stickers/{skey}.png",
            "sha256": sha,
        }
        print(f"[ok] sticker -> {skey} ({sha[:12]})")

    with open(MANIFEST_PATH, "w", encoding="utf-8") as f:
        json.dump(mf, f, ensure_ascii=False, indent=2)
    print(f"[ok] Updated manifest with {len(HUD_ICONS)} die-cut HUD stickers.")


if __name__ == "__main__":
    main()
