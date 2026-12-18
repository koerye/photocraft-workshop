import os
import json
import hashlib
from collections import deque
from PIL import Image, ImageDraw, ImageFilter, ImageEnhance
import numpy as np
from scipy.ndimage import distance_transform_edt

CASE_DIR = r"E:\YYeGame\Github\PhotoCraft\cases\025_peach_island_cozy_minimal_ui"
BRAIN_DIR = os.environ.get("BRAIN_DIR", ".")

SHEETS = [
    (
        os.path.join(BRAIN_DIR, "sheet_dishes_1797241500966.jpg"),
        "icons",
        [
            "dish_fruit_tea", "dish_sea_bream", "dish_tomato_soup",
            "dish_peach_tart", "dish_pumpkin_soup", "dish_island_salad",
            "dish_red_crab", "dish_coconut_pudding", "dish_berry_pancake",
        ],
    ),
    (
        os.path.join(BRAIN_DIR, "sheet_items_tools_1797241499318.jpg"),
        "icons",
        [
            "item_cherry_berry", "item_peach_blossom", "item_fresh_bream",
            "item_cedar_planks", "item_wood_mallet", "item_fishing_rod",
            "item_watering_can", "item_woven_satchel", "item_retro_camera",
        ],
    ),
    (
        os.path.join(BRAIN_DIR, "sheet_badges_1797241500069.jpg"),
        "badges",
        [
            "badge_level_crest", "badge_chef_hat", "badge_cook_pot",
            "badge_fork_spoon", "badge_journal_book", "badge_island_cottage",
            "badge_peach_heart", "badge_wood_gear", "badge_wood_chest",
        ],
    ),
]

# Icons that genuinely contain enclosed pure-white background holes (handles, straps, gear center, fishing line loop)
HOLLOW_HOLE_ICONS = {
    "dish_fruit_tea",
    "item_cherry_berry",
    "item_fishing_rod",
    "item_watering_can",
    "item_woven_satchel",
    "badge_cook_pot",
    "badge_wood_gear",
}


def extract_w3c_rgba(cell_img: Image.Image, punch_holes: bool = False) -> Image.Image:
    rgb = np.array(cell_img.convert("RGB"), dtype=np.float32)
    h, w, _ = rgb.shape
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    maxc = np.maximum(np.maximum(r, g), b)
    minc = np.minimum(np.minimum(r, g), b)
    chroma = maxc - minc
    luma = 0.299 * r + 0.587 * g + 0.114 * b

    # Background candidate mask: near-white & very low chroma
    bg_cand = (luma > 242.0) & (chroma < 16.0) & (minc > 234.0)

    # 1. Exterior BFS flood-fill from borders
    visited = np.zeros((h, w), dtype=bool)
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if bg_cand[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if bg_cand[y, x] and not visited[y, x]:
                visited[y, x] = True
                q.append((y, x))

    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not visited[ny, nx] and bg_cand[ny, nx]:
                visited[ny, nx] = True
                q.append((ny, nx))

    bg_mask = visited.copy()

    # Optional enclosed pure-white hole punching for handle/gear/strap loops
    if punch_holes:
        pure_white = (minc >= 247.0) & (chroma <= 7.0) & (~bg_mask)
        seen_h = np.zeros((h, w), dtype=bool)
        for y in range(h):
            for x in range(w):
                if pure_white[y, x] and not seen_h[y, x]:
                    comp = []
                    hq = deque([(y, x)])
                    seen_h[y, x] = True
                    while hq:
                        cy, cx = hq.popleft()
                        comp.append((cy, cx))
                        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
                            if 0 <= ny < h and 0 <= nx < w and not seen_h[ny, nx] and pure_white[ny, nx]:
                                seen_h[ny, nx] = True
                                hq.append((ny, nx))
                    # Only punch genuine background holes (area >= 45px, not tiny 2-15px specular highlights)
                    if len(comp) >= 45:
                        for cy, cx in comp:
                            bg_mask[cy, cx] = True

    # 2. Compute smooth alpha along 2.5px fringe outside/inside solid core
    # Distance from exterior bg
    dist_from_bg = distance_transform_edt(~bg_mask)
    # Anti-aliased fringe pixels: within 2.5px of bg_mask and relatively bright
    alpha = np.where(bg_mask, 0.0, 1.0).astype(np.float32)

    fringe = (~bg_mask) & (dist_from_bg <= 2.4)
    # Estimate alpha on fringe by whiteness distance from #FFFFFF
    # For pixels close to white, alpha = clamp((255 - min_channel) / 48, 0, 1) boosted by chroma
    darkness = np.maximum(255.0 - luma, chroma * 1.45)
    est_a = np.clip(darkness / 42.0, 0.0, 1.0)
    # Keep darker outline pixels completely opaque
    alpha = np.where(fringe, np.where(darkness >= 40.0, 1.0, est_a), alpha)

    # Zero out micro-alpha dust
    alpha = np.where(alpha < 0.06, 0.0, alpha)

    # 3. W3C white-matte un-premultiplication + EDT nearest solid-core color pull
    solid_core = alpha >= 0.96
    if np.any(solid_core):
        _, indices = distance_transform_edt(~solid_core, return_indices=True)
        nearest_rgb = rgb[indices[0], indices[1]]
    else:
        nearest_rgb = rgb

    out_rgb = rgb.copy()
    semi = (alpha > 0.0) & (alpha < 0.96)
    if np.any(semi):
        a3 = alpha[semi][..., None]
        unprem = np.clip((rgb[semi] - (1.0 - a3) * 255.0) / np.maximum(a3, 0.15), 0.0, 255.0)
        # Blend unpremultiplied with nearest solid core color weighted by (1 - alpha) to eliminate JPEG white ringing
        blend_w = np.clip(1.0 - a3, 0.0, 0.85)
        out_rgb[semi] = unprem * (1.0 - blend_w) + nearest_rgb[semi] * blend_w

    # Transparent pixels take nearest solid RGB for clean bilinear mip sampling
    out_rgb[alpha == 0.0] = nearest_rgb[alpha == 0.0]

    rgba = np.dstack([
        np.clip(out_rgb, 0, 255).astype(np.uint8),
        np.clip(alpha * 255.0, 0, 255).astype(np.uint8),
    ])

    # Tight crop to alpha bbox + 8px clean transparent padding, then square-pad
    ys, xs = np.where(rgba[..., 3] > 12)
    if len(ys) == 0:
        return Image.fromarray(rgba, "RGBA")
    y0, y1 = max(0, int(ys.min()) - 4), min(h, int(ys.max()) + 5)
    x0, x1 = max(0, int(xs.min()) - 4), min(w, int(xs.max()) + 5)
    cropped = Image.fromarray(rgba[y0:y1, x0:x1], "RGBA")

    cw, ch = cropped.size
    side = int(max(cw, ch) * 1.08)
    sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    sq.paste(cropped, ((side - cw) // 2, (side - ch) // 2), cropped)
    return sq.resize((256, 256), Image.Resampling.LANCZOS)


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def main():
    os.makedirs(os.path.join(CASE_DIR, "asset_kit", "icons"), exist_ok=True)
    os.makedirs(os.path.join(CASE_DIR, "asset_kit", "badges"), exist_ok=True)
    os.makedirs(os.path.join(CASE_DIR, "asset_kit", "raw"), exist_ok=True)
    os.makedirs(os.path.join(CASE_DIR, "asset_kit", "backdrops"), exist_ok=True)

    manifest = {}
    extracted_list = []

    for sheet_src, subdir, names in SHEETS:
        im = Image.open(sheet_src).convert("RGB")
        # Copy raw sheet into case archive
        raw_dst = os.path.join(CASE_DIR, "asset_kit", "raw", os.path.basename(sheet_src))
        im.save(raw_dst, quality=96)
        w, h = im.size
        cw, ch = w / 3.0, h / 3.0

        for idx, name in enumerate(names):
            row, col = divmod(idx, 3)
            x0 = int(round(col * cw))
            y0 = int(round(row * ch))
            x1 = int(round((col + 1) * cw))
            y1 = int(round((row + 1) * ch))
            cell = im.crop((x0, y0, x1, y1))
            rgba = extract_w3c_rgba(cell, punch_holes=(name in HOLLOW_HOLE_ICONS))
            out_path = os.path.join(CASE_DIR, "asset_kit", subdir, f"{name}.png")
            rgba.save(out_path, "PNG")
            # Also copy into godot_pack
            gp_dir = os.path.join(CASE_DIR, "godot_pack", subdir)
            os.makedirs(gp_dir, exist_ok=True)
            rgba.save(os.path.join(gp_dir, f"{name}.png"), "PNG")

            sha = sha256_file(out_path)
            manifest[name] = {
                "path": out_path.replace("\\", "/"),
                "rel_path": f"asset_kit/{subdir}/{name}.png",
                "sha256": sha,
            }
            extracted_list.append((name, rgba))
            print(f"[ok] {name:22s} -> {out_path} ({sha[:12]})")

    # Build 3-Backdrop QA Contact Sheet (White #FFFFFF | Obsidian #12141E | Mist-Blue #94B9B8 & Charcoal #393328)
    # 27 items, 9 rows x 3 items per row; each item shown on 4 strips -> make clean 3-column-group layout:
    # Each row = 3 items, each item has 3 tiles (White, Obsidian, UI Mist-Blue)
    tile = 84
    pad = 8
    item_w = tile * 3 + 6
    cols = 3
    rows = 9
    header_h = 56
    canvas_w = cols * (item_w + 18) + 24
    canvas_h = header_h + rows * (tile + 22) + 24
    qa = Image.new("RGB", (canvas_w, canvas_h), (242, 238, 226))
    draw = ImageDraw.Draw(qa)
    draw.rectangle([0, 0, canvas_w, header_h], fill=(57, 51, 40))
    draw.text((20, 18), "Case 025 NanoBanana3 W3C 3-Backdrop QA (27 Assets: #FFFFFF | #12141E | #94B9B8)", fill=(247, 244, 223))

    bgs = [(255, 255, 255), (18, 20, 30), (148, 185, 184)]
    for i, (name, spr) in enumerate(extracted_list):
        r, c = divmod(i, cols)
        bx = 16 + c * (item_w + 18)
        by = header_h + 10 + r * (tile + 22)
        thumb = spr.resize((tile - 10, tile - 10), Image.Resampling.LANCZOS)
        for bi, bg_col in enumerate(bgs):
            tx = bx + bi * (tile + 2)
            bg_tile = Image.new("RGBA", (tile, tile), bg_col + (255,))
            bg_tile.alpha_composite(thumb, (5, 5))
            qa.paste(bg_tile.convert("RGB"), (tx, by))
        draw.text((bx + 2, by + tile + 3), name, fill=(70, 60, 43))

    qa_path = os.path.join(CASE_DIR, "qa_025_3backdrops.png")
    qa.save(qa_path, "PNG")
    print(f"[ok] 3-Backdrop QA saved -> {qa_path}")

    # Prepare clean Peach Island 3D Backdrops (1280x720)
    bd_dir = os.path.join(CASE_DIR, "asset_kit", "backdrops")

    # 1. Clean overhead island (HUD)
    src_island = r"E:\YYeGame\Github\PhotoCraft\cases\012_peach_island_breeze_journal_cut1\asset_kit\backdrop_island_clean.png"
    im_island = Image.open(src_island).convert("RGB").resize((1280, 720), Image.Resampling.LANCZOS)
    im_island.save(os.path.join(bd_dir, "backdrop_hud_island.png"), "PNG")

    # 2. Clean 3D duo (Title & Companion Chat — zero UI!)
    src_duo = r"e:\YYeGame\GodotGame\桃花岛(1)\output\acnh_v5_anim_review_v2\godot_d3d12_shots\08_boy_sit_xiaotao_stand_end_upright.png"
    im_duo = Image.open(src_duo).convert("RGB")
    # Center-crop to 16:9
    dw, dh = im_duo.size
    target_h = int(dw * 9 / 16)
    cy0 = max(0, (dh - target_h) // 2)
    im_duo_169 = im_duo.crop((0, cy0, dw, cy0 + target_h)).resize((1280, 720), Image.Resampling.LANCZOS)
    im_duo_169.save(os.path.join(bd_dir, "backdrop_title_duo.png"), "PNG")

    # 3. Companion focus backdrop (shift duo subtly right so left/center UI cards leave Xiaotao clearly visible on right)
    # Create a softly bokeh-blurred warm sunlit left side + crisp right side (HighKeySunlit stage!)
    im_duo_blur = im_duo_169.filter(ImageFilter.GaussianBlur(radius=4.5))
    im_duo_warm = Image.blend(im_duo_blur, Image.new("RGB", (1280, 720), (246, 238, 218)), 0.16)
    # Horizontal soft mask: left half gently blurred bokeh, right half crisp 3D characters
    grad = np.linspace(0.0, 1.0, 1280, dtype=np.float32)
    mask_x = np.clip((grad - 0.36) / 0.24, 0.0, 1.0)
    mask_img = Image.fromarray((np.tile(mask_x, (720, 1)) * 255).astype(np.uint8), "L")
    im_chat_bg = Image.composite(im_duo_169, im_duo_warm, mask_img)
    im_chat_bg.save(os.path.join(bd_dir, "backdrop_companion_stage.png"), "PNG")

    # 4. Soft sunlit island bokeh for Inventory / Journal / Settings (HighKeySunlit cream veil + gentle bokeh)
    im_isl_blur = im_island.filter(ImageFilter.GaussianBlur(radius=5.0))
    im_isl_veil = Image.blend(im_isl_blur, Image.new("RGB", (1280, 720), (247, 241, 224)), 0.22)
    im_isl_veil.save(os.path.join(bd_dir, "backdrop_sunlit_bokeh.png"), "PNG")

    # 5. Also create a clean 3D tool-action shot (dig/mallet) for Bag/Satchel right stage
    src_tools = r"e:\YYeGame\GodotGame\桃花岛(1)\output\acnh_v5_anim_review_v2\godot_d3d12_shots\07_dig_shovel_hammer_readable_face.png"
    im_tools = Image.open(src_tools).convert("RGB")
    tw, th = im_tools.size
    th16 = int(tw * 9 / 16)
    ty0 = max(0, (th - th16) // 2)
    im_tools_169 = im_tools.crop((0, ty0, tw, ty0 + th16)).resize((1280, 720), Image.Resampling.LANCZOS)
    im_tools_blur = im_tools_169.filter(ImageFilter.GaussianBlur(radius=5.0))
    im_tools_warm = Image.blend(im_tools_blur, Image.new("RGB", (1280, 720), (247, 241, 224)), 0.18)
    im_bag_bg = Image.composite(im_tools_169, im_tools_warm, mask_img)
    im_bag_bg.save(os.path.join(bd_dir, "backdrop_bag_stage.png"), "PNG")

    # Also record backdrop hashes
    for fn in os.listdir(bd_dir):
        if fn.endswith(".png"):
            p = os.path.join(bd_dir, fn)
            manifest[os.path.splitext(fn)[0]] = {
                "path": p.replace("\\", "/"),
                "rel_path": f"asset_kit/backdrops/{fn}",
                "sha256": sha256_file(p),
            }

    manifest_path = os.path.join(CASE_DIR, "asset_kit", "manifest.json")
    with open(manifest_path, "w", encoding="utf-8") as f:
        json.dump(manifest, f, ensure_ascii=False, indent=2)
    print(f"[ok] Manifest written ({len(manifest)} entries) -> {manifest_path}")


if __name__ == "__main__":
    main()
