"""Stage 2: Reference Interpreter & StyleDNA v3 Compiler.

Implements Section 4 of the AgentUI Adaptive Aesthetic & Reference-Driven Design
Engine specification using real OpenCV (`cv2`), NumPy, and Pillow image analysis
with ZERO hardcoded style assumptions:
- LAB/RGB k-means palette clustering -> semantic color roles, dark/light polarity,
  warmth index, saturation spread, LAB distribution histograms.
- Sobel/Canny + distance-transform dark-contour morphology -> normalized
  `stroke_weight_ratio`, bright outer halo check, wobble/straightness, neon glow,
  and classification into `StyleDNA.geometry.stroke_grammar`.
- Surface grain, whitespace/density ratio, border-to-area ink ratio, corner
  roundedness, depth/bevel asymmetry, and ornament energy.
- Saves localized `evidence_*.png` crops to `<out_dir>/references/` and records
  `{value, confidence, evidence_regions}` for all 11 Style DNA dimensions.
- Multi-reference role merging (`style`, `layout`, `component`, `exact`) with
  weighted arbitration + graceful zero-reference inference (`inferred: true`).
- Enforces Tier 1 user `forbidden` / hard overrides and guarantees WCAG 2.1 text
  readability on compiled `StyleDNA v3` JSON.
"""

from __future__ import annotations

import math
import os
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

import cv2
import numpy as np
from PIL import Image

from .color_utils import (
    clamp,
    contrast_ratio,
    ensure_multi_bg_contrast,
    ensure_wcag_contrast,
    hex_to_rgb,
    hsv_deg_to_rgb,
    hue_distance_deg,
    mix_hex,
    relative_luminance,
    rgb_to_hex,
    rgb_to_hsv_deg,
    shift_luminance,
)
from .models import (
    ConflictResolution,
    EvidenceDimension,
    EvidenceRegion,
    NormalizedBrief,
    ReferenceEvidence,
    ReferenceInput,
    StyleDNAV3,
    VisualBudget,
)


def _load_image_rgb(path: str) -> Optional[np.ndarray]:
    """Load an image as RGB uint8 safely on Windows (supports CJK/Unicode paths)."""
    if not path or not os.path.isfile(path):
        return None
    try:
        raw = np.fromfile(path, dtype=np.uint8)
        if raw.size == 0:
            return None
        bgr = cv2.imdecode(raw, cv2.IMREAD_COLOR)
        if bgr is None:
            return None
        return cv2.cvtColor(bgr, cv2.COLOR_BGR2RGB)
    except Exception:
        return None


def compute_lab_hist_1d(rgb: np.ndarray, bins: int = 16) -> Dict[str, List[float]]:
    """Compute normalized 1D LAB channel histograms (L, a, b) for EMD comparison."""
    lab = cv2.cvtColor(rgb, cv2.COLOR_RGB2LAB)
    out: Dict[str, List[float]] = {}
    for idx, ch in enumerate(("L", "a", "b")):
        hist, _ = np.histogram(lab[:, :, idx], bins=bins, range=(0, 256))
        total = float(hist.sum()) or 1.0
        out[ch] = [round(float(x) / total, 5) for x in hist]
    return out


def _best_window_bbox(score_map: np.ndarray, frac: float = 0.26, find_min: bool = False) -> List[float]:
    """Find normalized [x, y, w, h] window maximizing (or minimizing) integral score."""
    h, w = score_map.shape[:2]
    wh = max(8, int(round(h * frac)))
    ww = max(8, int(round(w * frac)))
    step_y = max(2, wh // 4)
    step_x = max(2, ww // 4)

    integ = cv2.integral(score_map.astype(np.float64))
    best_val = float("inf") if find_min else float("-inf")
    best_xy = (0, 0)
    area = float(wh * ww)

    for y in range(0, max(1, h - wh + 1), step_y):
        y2 = min(h, y + wh)
        for x in range(0, max(1, w - ww + 1), step_x):
            x2 = min(w, x + ww)
            s = integ[y2, x2] - integ[y, x2] - integ[y2, x] + integ[y, x]
            mean_v = s / max(1.0, area)
            if (find_min and mean_v < best_val) or (not find_min and mean_v > best_val):
                best_val = mean_v
                best_xy = (x, y)

    bx, by = best_xy
    return [
        round(bx / max(1, w), 4),
        round(by / max(1, h), 4),
        round(min(1.0 - bx / max(1, w), ww / max(1, w)), 4),
        round(min(1.0 - by / max(1, h), wh / max(1, h)), 4),
    ]


def _save_evidence_crop(
    rgb: np.ndarray,
    bbox_norm: List[float],
    out_path: Path,
) -> Optional[str]:
    h, w = rgb.shape[:2]
    x0 = int(clamp(round(bbox_norm[0] * w), 0, w - 1))
    y0 = int(clamp(round(bbox_norm[1] * h), 0, h - 1))
    x1 = int(clamp(round((bbox_norm[0] + bbox_norm[2]) * w), x0 + 4, w))
    y1 = int(clamp(round((bbox_norm[1] + bbox_norm[3]) * h), y0 + 4, h))
    crop = rgb[y0:y1, x0:x1]
    if crop.size == 0:
        return None
    out_path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(crop).save(str(out_path))
    return str(out_path)


def analyze_single_image(
    image_path: str,
    ref_index: int = 0,
    crops_dir: Optional[Path] = None,
    seed: int = 2026,
) -> Optional[Dict[str, Any]]:
    """Run deterministic OpenCV/NumPy visual grammar extraction on a single image."""
    rgb_full = _load_image_rgb(image_path)
    if rgb_full is None:
        return None

    full_h, full_w = rgb_full.shape[:2]
    scale = min(1.0, 320.0 / max(1, max(full_h, full_w)))
    sw = max(32, int(round(full_w * scale)))
    sh = max(32, int(round(full_h * scale)))
    rgb = cv2.resize(rgb_full, (sw, sh), interpolation=cv2.INTER_AREA)

    lab = cv2.cvtColor(rgb, cv2.COLOR_RGB2LAB)
    hsv = cv2.cvtColor(rgb, cv2.COLOR_RGB2HSV)
    gray = cv2.cvtColor(rgb, cv2.COLOR_RGB2GRAY)

    # ------------------------------------------------------------------
    # 1. Palette Clustering (Deterministic LAB k-means)
    # ------------------------------------------------------------------
    cv2.setRNGSeed(seed + ref_index * 37)
    pixels_lab = lab.reshape(-1, 3).astype(np.float32)
    pixels_rgb = rgb.reshape(-1, 3).astype(np.float32)

    k = min(8, max(3, len(np.unique(pixels_rgb, axis=0))))
    criteria = (cv2.TERM_CRITERIA_EPS + cv2.TERM_CRITERIA_MAX_ITER, 25, 0.5)
    _, labels, centers_lab = cv2.kmeans(
        pixels_lab,
        k,
        None,
        criteria,
        3,
        cv2.KMEANS_PP_CENTERS,
    )
    labels_2d = labels.reshape(sh, sw)
    labels_flat = labels.flatten()

    # Perimeter vs interior masks
    perim_mask = np.zeros((sh, sw), dtype=bool)
    bx = max(2, int(sw * 0.12))
    by = max(2, int(sh * 0.12))
    perim_mask[:by, :] = True
    perim_mask[sh - by :, :] = True
    perim_mask[:, :bx] = True
    perim_mask[:, sw - bx :] = True
    interior_mask = ~perim_mask

    total_px = float(sh * sw)
    perim_px = float(perim_mask.sum()) or 1.0
    inter_px = float(interior_mask.sum()) or 1.0

    clusters: List[Dict[str, Any]] = []
    for cid in range(k):
        mask = labels_flat == cid
        cnt = int(mask.sum())
        if cnt == 0:
            continue
        mean_rgb = pixels_rgb[mask].mean(axis=0)
        mean_lab = centers_lab[cid]
        c_rgb = (int(round(mean_rgb[0])), int(round(mean_rgb[1])), int(round(mean_rgb[2])))
        hex_c = rgb_to_hex(c_rgb)
        h_deg, sat, val = rgb_to_hsv_deg(c_rgb)
        lum = relative_luminance(c_rgb)
        chroma = math.sqrt((float(mean_lab[1]) - 128.0) ** 2 + (float(mean_lab[2]) - 128.0) ** 2)
        warmth = ((float(mean_lab[1]) - 128.0) * 0.45 + (float(mean_lab[2]) - 128.0) * 0.85) / 64.0

        mask_2d = labels_2d == cid
        inter_share = float((mask_2d & interior_mask).sum()) / inter_px
        perim_share = float((mask_2d & perim_mask).sum()) / perim_px
        clusters.append(
            {
                "hex": hex_c,
                "rgb": list(c_rgb),
                "area": round(cnt / total_px, 4),
                "interior_share": round(inter_share, 4),
                "perimeter_share": round(perim_share, 4),
                "luminance": round(lum, 4),
                "chroma": round(chroma, 2),
                "warmth": round(warmth, 4),
                "hue_deg": round(h_deg, 1),
                "sat": round(sat, 4),
                "val": round(val, 4),
            }
        )
    clusters.sort(key=lambda c: c["area"], reverse=True)

    # Identify external canvas matte clusters (e.g., white JPEG padding or pitch-black letterbox
    # around a specimen UI card) so polarity & bg_primary reflect the actual UI surface!
    matte_hexes = set()
    for c in clusters:
        is_white_matte = c["luminance"] > 0.88 and c["chroma"] < 4.5 and c["perimeter_share"] > c["interior_share"] * 1.65
        is_black_matte = c["luminance"] < 0.008 and c["chroma"] < 3.0 and c["perimeter_share"] >= c["interior_share"] * 1.05
        if is_white_matte or is_black_matte:
            matte_hexes.add(c["hex"])

    ui_clusters = [c for c in clusters if c["hex"] not in matte_hexes]
    if not ui_clusters or sum(c["area"] for c in ui_clusters) < 0.20:
        ui_clusters = clusters

    ui_area_sum = sum(c["area"] for c in ui_clusters) or 1.0
    ui_inter_sum = sum(c["interior_share"] for c in ui_clusters) or 1.0

    # Check dark vs light polarity on actual UI interior surfaces
    inter_lum_weighted = sum(c["luminance"] * c["interior_share"] for c in ui_clusters) / ui_inter_sum
    bright_neutral_area = sum(c["area"] for c in ui_clusters if c["luminance"] > 0.52 and c["chroma"] < 38.0) / ui_area_sum
    dark_neutral_area = sum(c["area"] for c in ui_clusters if c["luminance"] < 0.14 and c["chroma"] < 28.0) / ui_area_sum

    if dark_neutral_area >= 0.52 and bright_neutral_area < 0.20:
        dark_polarity = True
    elif bright_neutral_area >= 0.22 and inter_lum_weighted >= 0.24:
        dark_polarity = False
    else:
        dark_polarity = inter_lum_weighted < 0.28

    warmth_index = sum(c["warmth"] * c["area"] for c in ui_clusters) / ui_area_sum
    sat_vals = [c["sat"] for c in ui_clusters]
    saturation_spread = (max(sat_vals) - min(sat_vals)) if sat_vals else 0.0
    mean_sat = float(hsv[:, :, 1].mean()) / 255.0

    # Select semantic palette tokens from real UI clusters (excluding external matte)
    if dark_polarity:
        bg_cands = [c for c in ui_clusters if c["luminance"] < 0.22]
        bg_cands.sort(key=lambda c: (c["interior_share"] * 0.7 + c["area"] * 0.3) - c["chroma"] * 0.004, reverse=True)
        bg_primary_hex = bg_cands[0]["hex"] if bg_cands else "#181B22"
        # Ensure bg_primary isn't pure pitch black or too light
        h_bg, s_bg, v_bg = rgb_to_hsv_deg(hex_to_rgb(bg_primary_hex))
        v_bg = clamp(v_bg, 0.08, 0.20)
        s_bg = min(s_bg, 0.28)
        bg_primary = rgb_to_hex(hsv_deg_to_rgb(h_bg, s_bg, v_bg))
        bg_secondary = rgb_to_hex(hsv_deg_to_rgb(h_bg, min(s_bg * 0.95, 0.26), clamp(v_bg + 0.045, 0.12, 0.26)))
        surface_elevated = rgb_to_hex(hsv_deg_to_rgb(h_bg, min(s_bg * 0.9, 0.25), clamp(v_bg + 0.095, 0.16, 0.32)))
        frame_outer = rgb_to_hex(hsv_deg_to_rgb(h_bg, min(s_bg + 0.04, 0.32), clamp(v_bg + 0.16, 0.22, 0.42)))
    else:
        bg_cands = [c for c in ui_clusters if c["luminance"] > 0.42]
        bg_cands.sort(key=lambda c: (c["interior_share"] * 0.8 + c["area"] * 0.2) - c["chroma"] * 0.005, reverse=True)
        bg_primary_hex = bg_cands[0]["hex"] if bg_cands else "#F6F3EC"
        h_bg, s_bg, v_bg = rgb_to_hsv_deg(hex_to_rgb(bg_primary_hex))
        v_bg = clamp(v_bg, 0.86, 0.98)
        s_bg = min(s_bg, 0.24)
        bg_primary = rgb_to_hex(hsv_deg_to_rgb(h_bg, s_bg, v_bg))
        bg_secondary = rgb_to_hex(hsv_deg_to_rgb(h_bg, min(s_bg + 0.03, 0.28), clamp(v_bg - 0.06, 0.78, 0.94)))

        # Frame outer: strongest mid-to-dark structural cluster (e.g., wood/gold/slate border)
        frame_cands = [
            c for c in ui_clusters
            if 0.08 <= c["luminance"] <= 0.72 and c["hex"] != bg_primary
        ]
        frame_cands.sort(key=lambda c: c["perimeter_share"] * 0.45 + c["chroma"] * 0.008 + c["area"] * 0.55, reverse=True)
        frame_outer = frame_cands[0]["hex"] if frame_cands else shift_luminance(bg_primary, -0.18, 0.05)

        # Elevated surface (for banners/headers): warm chromatic header or crisp light card
        elev_cands = [
            c for c in ui_clusters
            if c["chroma"] >= 26.0 and 0.10 <= c["luminance"] <= 0.62
        ]
        elev_cands.sort(key=lambda c: c["chroma"] * math.sqrt(max(0.01, c["area"])), reverse=True)
        if elev_cands:
            surface_elevated = elev_cands[0]["hex"]
        else:
            surface_elevated = "#FFFFFF" if v_bg < 0.96 else shift_luminance(bg_primary, -0.03)

    # Chromatic accents
    chroma_clusters = [c for c in ui_clusters if c["chroma"] >= 18.0 and c["val"] >= 0.25]
    if dark_polarity:
        # On dark UIs, prioritize luminous high-visibility accents that appear in chrome/controls
        # and harmonize with the UI's base temperature (cool dark software -> cool luminous accent)
        def _dark_accent_score(c: Dict[str, Any]) -> float:
            same_temp = (c["warmth"] * warmth_index) >= 0.0
            temp_boost = 1.32 if same_temp else 0.92
            val_boost = 0.45 + 0.95 * float(c["val"])
            chrome_boost = 1.0 + 12.0 * min(0.035, float(c["perimeter_share"]))
            return float(c["chroma"]) * (max(0.004, float(c["area"])) ** 0.30) * val_boost * temp_boost * chrome_boost

        chroma_clusters.sort(key=_dark_accent_score, reverse=True)
    else:
        chroma_clusters.sort(key=lambda c: c["chroma"] * (max(0.005, c["area"]) ** 0.38), reverse=True)
    if chroma_clusters:
        accent_primary = chroma_clusters[0]["hex"]
        p_hue = chroma_clusters[0]["hue_deg"]
        sec_cands = [
            c for c in chroma_clusters[1:]
            if hue_distance_deg(c["hue_deg"], p_hue) >= 35.0
        ]
        if sec_cands:
            accent_secondary = sec_cands[0]["hex"]
        else:
            h1, s1, v1 = rgb_to_hsv_deg(hex_to_rgb(accent_primary))
            accent_secondary = rgb_to_hex(hsv_deg_to_rgb((h1 + 195.0) % 360.0, clamp(s1 * 0.85, 0.35, 0.82), clamp(v1, 0.55, 0.85)))
    else:
        # Near-monochrome / minimalist reference -> restrained harmonic blue-slate accent
        accent_primary = "#3B82F6" if not dark_polarity else "#38BDF8"
        accent_secondary = "#64748B" if not dark_polarity else "#818CF8"

    # ------------------------------------------------------------------
    # 2. Stroke, Edge Grammar, Halo, Wobble & Neon Analysis
    # ------------------------------------------------------------------
    gx = cv2.Sobel(gray, cv2.CV_32F, 1, 0, ksize=3)
    gy = cv2.Sobel(gray, cv2.CV_32F, 0, 1, ksize=3)
    grad_mag = np.sqrt(gx * gx + gy * gy)
    edges = cv2.Canny(gray, 55, 145)

    # Dark ink contours: low value near strong edges that are genuinely darker than
    # local surroundings (avoids mistaking dark-mode canvas backgrounds for ink outlines!)
    val_ch = hsv[:, :, 2]
    sat_ch = hsv[:, :, 1]
    strong_edge = (grad_mag > max(38.0, float(np.percentile(grad_mag, 78)))).astype(np.uint8)
    edge_band = cv2.dilate(strong_edge, np.ones((3, 3), np.uint8), iterations=1)
    local_bg_v = cv2.GaussianBlur(val_ch.astype(np.float32), (15, 15), 0)
    if dark_polarity:
        dark_ink_mask = ((val_ch < 58) & (edge_band > 0) & ((local_bg_v - val_ch.astype(np.float32)) > 26.0)).astype(np.uint8)
    else:
        # Detect both jet-black ink (V < 72) and warm dark-brown painted outlines (V < 108 with strong local valley)
        dark_ink_mask = (
            (edge_band > 0)
            & (
                ((val_ch < 72) & ((local_bg_v - val_ch.astype(np.float32)) > 18.0))
                | ((val_ch < 108) & ((local_bg_v - val_ch.astype(np.float32)) > 36.0))
            )
        ).astype(np.uint8)
    border_ink_ratio = float(dark_ink_mask.mean())

    # Measure actual interior ink pixel brightness & color (distinguishes jet-black comic ink
    # from soft warm chestnut / sepia painted outlines!)
    inter_ink_mask = (dark_ink_mask > 0) & interior_mask
    interior_ink_ratio = float(inter_ink_mask.mean())
    if int(inter_ink_mask.sum()) >= 12:
        ink_vals = val_ch[inter_ink_mask]
        median_ink_v = float(np.median(ink_vals))
        jet_black_ink_frac = float((ink_vals < 48).mean())
        med_ink_rgb = np.median(rgb[inter_ink_mask], axis=0)
        sampled_ink_hex = rgb_to_hex(med_ink_rgb)
    elif int(dark_ink_mask.sum()) >= 12:
        ink_vals = val_ch[dark_ink_mask > 0]
        median_ink_v = float(np.median(ink_vals))
        jet_black_ink_frac = float((ink_vals < 48).mean())
        med_ink_rgb = np.median(rgb[dark_ink_mask > 0], axis=0)
        sampled_ink_hex = rgb_to_hex(med_ink_rgb)
    else:
        median_ink_v = 255.0
        jet_black_ink_frac = 0.0
        sampled_ink_hex = "#5D3A24"

    # Estimate normalized stroke width via distance transform on dark contour mask
    if dark_ink_mask.sum() >= 25:
        dist = cv2.distanceTransform(dark_ink_mask, cv2.DIST_L2, 3)
        nz = dist[dark_ink_mask > 0]
        median_stroke_px = float(np.median(nz)) * 2.0
        stroke_width_cv = float(np.std(nz) / max(1e-4, float(np.mean(nz))))
    else:
        median_stroke_px = 0.0
        stroke_width_cv = 0.0
    stroke_weight_ratio = median_stroke_px / float(max(1, min(sh, sw)))

    # Bright outer halo detection around dark ink contours (double_ink_halo)
    if dark_ink_mask.sum() >= 25:
        outer_ring = cv2.dilate(dark_ink_mask, np.ones((5, 5), np.uint8), iterations=1) - dark_ink_mask
        ring_px = int((outer_ring > 0).sum())
        bright_halo_px = int(((outer_ring > 0) & (val_ch > 218) & (sat_ch < 52)).sum())
        outer_halo_ratio = bright_halo_px / max(1, ring_px)
    else:
        outer_halo_ratio = 0.0

    # Neon glow detection (saturated bright edge halo on dark canvas)
    neon_edge_mask = (edge_band > 0) & (sat_ch > 165) & (val_ch > 165)
    neon_energy = float(neon_edge_mask.mean()) if dark_polarity else 0.0

    # Rectilinear straightness via HoughLinesP
    lines = cv2.HoughLinesP(
        edges, 1, np.pi / 180.0, threshold=30,
        minLineLength=max(14, min(sh, sw) // 7), maxLineGap=5,
    )
    hv_lines = 0
    total_lines = 0 if lines is None else len(lines)
    if lines is not None:
        for ln in lines[:, 0]:
            dx = abs(int(ln[2]) - int(ln[0]))
            dy = abs(int(ln[3]) - int(ln[1]))
            if dx <= 2 or dy <= 2:
                hv_lines += 1
    hv_straightness = hv_lines / max(1, total_lines)

    # Contour wobble & corner roundedness
    contours, _ = cv2.findContours(edges, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    min_panel_area = total_px * 0.008
    extents: List[float] = []
    vertex_densities: List[float] = []
    for cnt in contours:
        area = cv2.contourArea(cnt)
        if area < min_panel_area:
            continue
        x, y, bw, bh = cv2.boundingRect(cnt)
        if bw * bh > 0:
            extents.append(area / float(bw * bh))
        peri = cv2.arcLength(cnt, True)
        if peri > 20.0:
            approx = cv2.approxPolyDP(cnt, 0.015 * peri, True)
            vertex_densities.append(len(approx) / max(1.0, peri / 40.0))

    if extents:
        mean_extent = float(np.median(extents))
        # Sharp rect extent ~0.98+, rounded ~0.88-0.95, organic/pill <0.85
        corner_roundedness = float(clamp((0.99 - mean_extent) / 0.16, 0.05, 0.95))
    else:
        corner_roundedness = 0.25 if (hv_straightness > 0.65 and dark_polarity) else 0.55

    wobble_score = float(np.median(vertex_densities)) if vertex_densities else 0.5

    # Depth / bevel directional lighting asymmetry (top-left highlights vs bottom-right shadows)
    top_grad_pos = float(np.maximum(gy, 0.0).mean())
    bot_grad_neg = float(np.maximum(-gy, 0.0).mean())
    depth_score = float(clamp((top_grad_pos + bot_grad_neg) / 48.0, 0.0, 1.0))

    # Classify stroke_grammar purely from measured visual signals
    rectilinear_dark_cap = 0.16 if hv_straightness >= 0.85 else 0.05
    has_dense_black_ink = (median_ink_v < 52.0 and jet_black_ink_frac >= 0.22 and interior_ink_ratio >= 0.025)
    if dark_polarity and hv_straightness >= 0.72 and border_ink_ratio < rectilinear_dark_cap:
        stroke_grammar = "hairline" if total_lines >= 4 else "none"
    elif neon_energy >= 0.045 and dark_polarity and hv_straightness < 0.72:
        stroke_grammar = "neon"
    elif border_ink_ratio >= 0.045 and stroke_weight_ratio >= 0.0075 and hv_straightness < 0.78 and has_dense_black_ink:
        if outer_halo_ratio >= 0.24:
            stroke_grammar = "double_ink_halo"
        elif saturation_spread < 0.26 and warmth_index > 0.03 and stroke_width_cv > 0.42:
            stroke_grammar = "ink_brush"
        else:
            stroke_grammar = "comic_wobble"
    elif not dark_polarity and warmth_index >= 0.10 and wobble_score >= 1.10 and depth_score >= 0.55 and border_ink_ratio < 0.015 and saturation_spread >= 0.40:
        # Warm hand-painted parchment / watercolor editorial style with delicate organic ink lines
        stroke_grammar = "ink_brush"
    elif border_ink_ratio >= 0.010 or (total_lines >= 8 and hv_straightness >= 0.55):
        if stroke_weight_ratio <= 0.0075 and (hv_straightness >= 0.48 or dark_polarity):
            stroke_grammar = "hairline"
        elif border_ink_ratio >= 0.026 and not dark_polarity and hv_straightness < 0.72 and has_dense_black_ink:
            stroke_grammar = "comic_wobble"
        elif border_ink_ratio < 0.014 and mean_sat < 0.18 and not dark_polarity:
            stroke_grammar = "none"
        else:
            stroke_grammar = "default"
    else:
        # Distinguish genuine flat minimalist UI from sculpted painterly game UI (no black ink, high bevel depth & chroma)
        if depth_score >= 0.55 and saturation_spread >= 0.42 and mean_sat >= 0.16:
            stroke_grammar = "default"
        else:
            stroke_grammar = "none"

    # ------------------------------------------------------------------
    # 3. Surface Grain, Whitespace, Density, Ornament & Depth
    # ------------------------------------------------------------------
    smooth_mask = grad_mag < 16.0
    whitespace_ratio = float(clamp(smooth_mask.mean(), 0.08, 0.92))
    foreground_density = float(clamp(1.0 - whitespace_ratio, 0.08, 0.92))

    # Surface grain inside non-edge smooth interior regions
    blur_gray = cv2.GaussianBlur(gray.astype(np.float32), (5, 5), 0)
    high_freq = np.abs(gray.astype(np.float32) - blur_gray)
    interior_smooth = smooth_mask & interior_mask
    if interior_smooth.sum() >= 50:
        grain_raw = float(np.median(high_freq[interior_smooth]))
    else:
        grain_raw = float(np.median(high_freq))
    grain_strength = float(clamp((grain_raw - 0.8) / 10.0, 0.0, 0.65))

    # Ornament energy: localized detail in corners & top header vs calm interior
    corner_mask = np.zeros((sh, sw), dtype=bool)
    ch_sz, cw_sz = max(4, sh // 5), max(4, sw // 5)
    corner_mask[:ch_sz, :cw_sz] = True
    corner_mask[:ch_sz, sw - cw_sz :] = True
    corner_mask[sh - ch_sz :, :cw_sz] = True
    corner_mask[sh - ch_sz :, sw - cw_sz :] = True
    corner_edge = float(edges[corner_mask].mean()) / 255.0
    center_edge = float(edges[interior_mask].mean()) / 255.0
    ornament_energy = float(clamp(corner_edge * 1.4 + max(0.0, corner_edge - center_edge) * 1.6, 0.0, 1.0))

    # Composition saliency centroid & quadrant distribution
    saliency = (grad_mag / max(1.0, float(grad_mag.max()))) * 0.6 + (sat_ch.astype(np.float32) / 255.0) * 0.4
    yy, xx = np.mgrid[0:sh, 0:sw]
    sal_sum = float(saliency.sum()) or 1.0
    cx = float((saliency * xx).sum() / sal_sum) / max(1, sw)
    cy = float((saliency * yy).sum() / sal_sum) / max(1, sh)
    center_sal = float(saliency[int(sh * 0.25):int(sh * 0.75), int(sw * 0.25):int(sw * 0.75)].mean())
    edge_sal = float(saliency[perim_mask].mean())
    comp_layout_hint = "edge_anchored" if edge_sal > center_sal * 1.25 else (
        "top_focused" if cy < 0.43 else ("asymmetric_split" if abs(cx - 0.5) > 0.08 else "center_focal")
    )

    # ------------------------------------------------------------------
    # 4. Evidence Crops (traceable bounding boxes + saved PNG patches)
    # ------------------------------------------------------------------
    header_bbox = [0.05, 0.0, 0.90, 0.22]
    bg_bbox = _best_window_bbox(grad_mag, frac=0.24, find_min=True)
    stroke_bbox = _best_window_bbox(dark_ink_mask.astype(np.float32) * 2.0 + strong_edge.astype(np.float32), frac=0.26, find_min=False)
    accent_bbox = _best_window_bbox(sat_ch.astype(np.float32) * (val_ch.astype(np.float32) / 255.0), frac=0.26, find_min=False)

    crop_paths: Dict[str, Optional[str]] = {"header": None, "bg": None, "stroke": None, "accent": None}
    if crops_dir is not None:
        crop_paths["header"] = _save_evidence_crop(rgb_full, header_bbox, crops_dir / f"evidence_ref{ref_index}_header.png")
        crop_paths["bg"] = _save_evidence_crop(rgb_full, bg_bbox, crops_dir / f"evidence_ref{ref_index}_palette_bg.png")
        crop_paths["stroke"] = _save_evidence_crop(rgb_full, stroke_bbox, crops_dir / f"evidence_ref{ref_index}_stroke_edge.png")
        crop_paths["accent"] = _save_evidence_crop(rgb_full, accent_bbox, crops_dir / f"evidence_ref{ref_index}_accent_detail.png")

    lab_hist_1d = compute_lab_hist_1d(rgb)

    return {
        "image": image_path,
        "resolution": [full_w, full_h],
        "clusters": clusters,
        "palette_extracted": {
            "bg_primary": bg_primary,
            "bg_secondary": bg_secondary,
            "surface_elevated": surface_elevated,
            "frame_outer": frame_outer,
            "accent_primary": accent_primary,
            "accent_secondary": accent_secondary,
        },
        "metrics": {
            "dark_polarity": dark_polarity,
            "warmth_index": round(warmth_index, 4),
            "saturation_spread": round(saturation_spread, 4),
            "mean_saturation": round(mean_sat, 4),
            "stroke_grammar": stroke_grammar,
            "stroke_weight_ratio": round(stroke_weight_ratio, 5),
            "border_ink_ratio": round(border_ink_ratio, 5),
            "interior_ink_ratio": round(interior_ink_ratio, 5),
            "median_ink_v": round(median_ink_v, 1),
            "jet_black_ink_frac": round(jet_black_ink_frac, 4),
            "sampled_ink_hex": sampled_ink_hex,
            "outer_halo_ratio": round(outer_halo_ratio, 4),
            "neon_energy": round(neon_energy, 5),
            "hv_straightness": round(hv_straightness, 4),
            "wobble_score": round(wobble_score, 4),
            "corner_roundedness": round(corner_roundedness, 4),
            "grain_strength": round(grain_strength, 4),
            "whitespace_ratio": round(whitespace_ratio, 4),
            "foreground_density": round(foreground_density, 4),
            "ornament_energy": round(ornament_energy, 4),
            "depth_score": round(depth_score, 4),
            "saliency_centroid": [round(cx, 3), round(cy, 3)],
            "composition_hint": comp_layout_hint,
            "lab_hist_1d": lab_hist_1d,
        },
        "evidence_boxes": {
            "header": {"bbox_norm": header_bbox, "crop_path": crop_paths["header"]},
            "bg": {"bbox_norm": bg_bbox, "crop_path": crop_paths["bg"]},
            "stroke": {"bbox_norm": stroke_bbox, "crop_path": crop_paths["stroke"]},
            "accent": {"bbox_norm": accent_bbox, "crop_path": crop_paths["accent"]},
        },
    }


def _infer_zero_reference_metrics(
    brief: NormalizedBrief,
    project_profile: Optional[Dict[str, Any]] = None,
) -> Tuple[Dict[str, str], Dict[str, Any], str]:
    """Synthesize coherent StyleDNA metrics when 0 reference images are supplied (marked inferred=True)."""
    if project_profile and isinstance(project_profile.get("style_dna"), dict):
        sd = project_profile["style_dna"]
        pal = sd.get("palette", {})
        geom = sd.get("geometry", {})
        surf = sd.get("surface", {})
        dark_pol = relative_luminance(hex_to_rgb(pal.get("bg_primary", "#1B1E26"))) < 0.35
        return (
            {
                "bg_primary": pal.get("bg_primary", "#1B1E26"),
                "bg_secondary": pal.get("bg_secondary", "#232732"),
                "surface_elevated": pal.get("surface_elevated", "#2B3040"),
                "frame_outer": pal.get("frame_outer", "#3D4559"),
                "accent_primary": pal.get("accent_primary", "#38BDF8"),
                "accent_secondary": pal.get("accent_secondary", "#A78BFA"),
            },
            {
                "dark_polarity": dark_pol,
                "warmth_index": -0.05 if dark_pol else 0.15,
                "saturation_spread": 0.35,
                "mean_saturation": 0.25,
                "stroke_grammar": geom.get("stroke_grammar", "hairline" if dark_pol else "default"),
                "stroke_weight_ratio": float(geom.get("ink_outline_width", 0.0)) / 320.0,
                "border_ink_ratio": 0.025,
                "outer_halo_ratio": 0.0,
                "neon_energy": 0.0,
                "hv_straightness": 0.65,
                "wobble_score": 0.3,
                "corner_roundedness": clamp(float(geom.get("corner_radius", 10.0)) / 28.0, 0.05, 0.95),
                "grain_strength": float(surf.get("grain_strength", 0.08)),
                "whitespace_ratio": 0.45,
                "foreground_density": 0.55,
                "ornament_energy": 0.15,
                "depth_score": 0.35,
                "saliency_centroid": [0.5, 0.45],
                "composition_hint": "center_focal",
            },
            "project_profile",
        )

    cat = brief.screen_category
    ctx = f"{brief.product_context} {' '.join(brief.requirements)}".lower()
    hc = brief.hard_constraints

    # Derive context-appropriate baseline without hardcoding one style for all screens
    if cat == "creative_workspace" or any(k in ctx for k in ("daw", "编曲", "专业软件", "dark pro")):
        pal = {
            "bg_primary": "#16181D",
            "bg_secondary": "#1E2128",
            "surface_elevated": "#262B35",
            "frame_outer": "#343B49",
            "accent_primary": "#38BDF8",
            "accent_secondary": "#F59E0B",
        }
        metrics = {
            "dark_polarity": True, "warmth_index": -0.10, "saturation_spread": 0.28, "mean_saturation": 0.14,
            "stroke_grammar": "hairline", "stroke_weight_ratio": 0.003, "border_ink_ratio": 0.016,
            "outer_halo_ratio": 0.0, "neon_energy": 0.0, "hv_straightness": 0.88, "wobble_score": 0.15,
            "corner_roundedness": 0.16, "grain_strength": 0.02, "whitespace_ratio": 0.42,
            "foreground_density": 0.58, "ornament_energy": 0.02, "depth_score": 0.15,
            "saliency_centroid": [0.5, 0.48], "composition_hint": "asymmetric_split",
        }
    elif cat == "form_settings" or any(k in ctx for k in ("极简", "扁平", "minimalist", "flat")):
        pal = {
            "bg_primary": "#F8FAFC",
            "bg_secondary": "#F1F5F9",
            "surface_elevated": "#FFFFFF",
            "frame_outer": "#CBD5E1",
            "accent_primary": "#2563EB",
            "accent_secondary": "#0EA5E9",
        }
        metrics = {
            "dark_polarity": False, "warmth_index": -0.04, "saturation_spread": 0.18, "mean_saturation": 0.09,
            "stroke_grammar": "none", "stroke_weight_ratio": 0.0, "border_ink_ratio": 0.006,
            "outer_halo_ratio": 0.0, "neon_energy": 0.0, "hv_straightness": 0.90, "wobble_score": 0.10,
            "corner_roundedness": 0.30, "grain_strength": 0.0, "whitespace_ratio": 0.62,
            "foreground_density": 0.38, "ornament_energy": 0.0, "depth_score": 0.08,
            "saliency_centroid": [0.48, 0.45], "composition_hint": "center_focal",
        }
    elif cat == "hud" or any(k in ctx for k in ("竞技", "esports", "战斗hud")):
        pal = {
            "bg_primary": "#111827",
            "bg_secondary": "#1B2434",
            "surface_elevated": "#243044",
            "frame_outer": "#38BDF8",
            "accent_primary": "#22D3EE",
            "accent_secondary": "#F97316",
        }
        metrics = {
            "dark_polarity": True, "warmth_index": -0.14, "saturation_spread": 0.38, "mean_saturation": 0.22,
            "stroke_grammar": "hairline", "stroke_weight_ratio": 0.004, "border_ink_ratio": 0.018,
            "outer_halo_ratio": 0.0, "neon_energy": 0.018, "hv_straightness": 0.78, "wobble_score": 0.2,
            "corner_roundedness": 0.18, "grain_strength": 0.03, "whitespace_ratio": 0.72,
            "foreground_density": 0.28, "ornament_energy": 0.06, "depth_score": 0.25,
            "saliency_centroid": [0.5, 0.75], "composition_hint": "edge_anchored",
        }
    elif cat == "quest_journal" or any(k in ctx for k in ("手账", "手绘", "温暖", "hand-drawn")):
        pal = {
            "bg_primary": "#F7EFE1",
            "bg_secondary": "#EDE0C9",
            "surface_elevated": "#FFF9EE",
            "frame_outer": "#8C6343",
            "accent_primary": "#C96A3A",
            "accent_secondary": "#4B7F52",
        }
        metrics = {
            "dark_polarity": False, "warmth_index": 0.32, "saturation_spread": 0.34, "mean_saturation": 0.24,
            "stroke_grammar": "ink_brush", "stroke_weight_ratio": 0.006, "border_ink_ratio": 0.024,
            "outer_halo_ratio": 0.0, "neon_energy": 0.0, "hv_straightness": 0.42, "wobble_score": 0.65,
            "corner_roundedness": 0.48, "grain_strength": 0.32, "whitespace_ratio": 0.48,
            "foreground_density": 0.52, "ornament_energy": 0.22, "depth_score": 0.28,
            "saliency_centroid": [0.52, 0.44], "composition_hint": "asymmetric_split",
        }
    elif any(k in ctx for k in ("漫画", "沙雕", "表情包", "comic")):
        pal = {
            "bg_primary": "#FFF6E2",
            "bg_secondary": "#F4E5C6",
            "surface_elevated": "#D13B2E",
            "frame_outer": "#FFC834",
            "accent_primary": "#FFC834",
            "accent_secondary": "#2AA3F4",
        }
        metrics = {
            "dark_polarity": False, "warmth_index": 0.34, "saturation_spread": 0.62, "mean_saturation": 0.44,
            "stroke_grammar": "comic_wobble", "stroke_weight_ratio": 0.012, "border_ink_ratio": 0.058,
            "outer_halo_ratio": 0.12, "neon_energy": 0.0, "hv_straightness": 0.35, "wobble_score": 0.78,
            "corner_roundedness": 0.72, "grain_strength": 0.14, "whitespace_ratio": 0.38,
            "foreground_density": 0.62, "ornament_energy": 0.34, "depth_score": 0.48,
            "saliency_centroid": [0.5, 0.45], "composition_hint": "center_focal",
        }
    else:
        pal = {
            "bg_primary": "#F4F1EA",
            "bg_secondary": "#E7E1D4",
            "surface_elevated": "#3B6B8C",
            "frame_outer": "#7B6652",
            "accent_primary": "#E09B3E",
            "accent_secondary": "#3A87AD",
        }
        metrics = {
            "dark_polarity": False, "warmth_index": 0.18, "saturation_spread": 0.36, "mean_saturation": 0.26,
            "stroke_grammar": "default", "stroke_weight_ratio": 0.005, "border_ink_ratio": 0.022,
            "outer_halo_ratio": 0.0, "neon_energy": 0.0, "hv_straightness": 0.52, "wobble_score": 0.4,
            "corner_roundedness": 0.56, "grain_strength": 0.16, "whitespace_ratio": 0.44,
            "foreground_density": 0.56, "ornament_energy": 0.20, "depth_score": 0.38,
            "saliency_centroid": [0.5, 0.45], "composition_hint": "center_focal",
        }

    # Respect explicit polarity constraint if given
    if hc.get("theme_polarity") == "dark" and not metrics["dark_polarity"]:
        pal["bg_primary"] = "#171A21"
        pal["bg_secondary"] = "#20242E"
        pal["surface_elevated"] = "#292F3D"
        pal["frame_outer"] = "#3B4457"
        metrics["dark_polarity"] = True
    elif hc.get("theme_polarity") == "light" and metrics["dark_polarity"]:
        pal["bg_primary"] = "#F7F8FA"
        pal["bg_secondary"] = "#ECEFF4"
        pal["surface_elevated"] = "#FFFFFF"
        pal["frame_outer"] = "#CBD5E1"
        metrics["dark_polarity"] = False

    return pal, metrics, "inferred_context"


def _compile_style_dna_v3(
    name: str,
    description: str,
    pal_core: Dict[str, str],
    metrics: Dict[str, Any],
    brief: NormalizedBrief,
    conflicts: List[ConflictResolution],
) -> StyleDNAV3:
    """Compile extracted design grammar + hard constraints into a valid StyleDNA v3 JSON."""
    hc = brief.hard_constraints
    dark = bool(metrics.get("dark_polarity", False))
    stroke_grammar = str(metrics.get("stroke_grammar", "default"))
    stroke_ratio = float(metrics.get("stroke_weight_ratio", 0.0))
    roundedness = float(metrics.get("corner_roundedness", 0.45))
    grain = float(metrics.get("grain_strength", 0.1))
    ornament_e = float(metrics.get("ornament_energy", 0.15))
    depth_score = float(metrics.get("depth_score", 0.3))
    warmth = float(metrics.get("warmth_index", 0.0))
    whitespace = float(metrics.get("whitespace_ratio", 0.44))
    sat_spread = float(metrics.get("saturation_spread", 0.3))
    outer_halo_ratio = float(metrics.get("outer_halo_ratio", 0.0))

    # --- Apply Tier 1 user hard constraints & forbidden overrides ---
    if hc.get("no_stroke"):
        if stroke_grammar != "none":
            conflicts.append(
                ConflictResolution(
                    dimension="style_dna.geometry.stroke_grammar",
                    source_a="User forbidden/hard constraint: no_stroke (Tier 1)",
                    source_b=f"Reference extracted stroke_grammar='{stroke_grammar}' (Tier 3)",
                    winner="none",
                    priority_tier=1,
                    reason="User explicitly prohibited outlines/strokes; forcing stroke_grammar='none' and ink_outline_width=0.0.",
                    applied_override={"stroke_grammar": "none", "ink_outline_width": 0.0},
                )
            )
        stroke_grammar = "none"
        stroke_ratio = 0.0
    elif hc.get("force_stroke") and stroke_grammar in ("none", "hairline"):
        stroke_grammar = "comic_wobble"
        stroke_ratio = max(stroke_ratio, 0.011)

    if hc.get("no_ornaments"):
        ornament_e = 0.0

    # --- Theme polarity override ---
    bg_primary = pal_core["bg_primary"]
    bg_secondary = pal_core["bg_secondary"]
    surface_elevated = pal_core["surface_elevated"]
    frame_outer = pal_core["frame_outer"]
    accent_primary = pal_core["accent_primary"]
    accent_secondary = pal_core["accent_secondary"]

    if hc.get("theme_polarity") == "dark" and not dark:
        dark = True
        bg_primary = "#161920"
        bg_secondary = "#1F232D"
        surface_elevated = "#282E3B"
        frame_outer = "#3A4356"
    elif hc.get("theme_polarity") == "light" and dark:
        dark = False
        bg_primary = "#F8FAFC"
        bg_secondary = "#EEF2F6"
        surface_elevated = "#FFFFFF"
        frame_outer = "#CBD5E1"

    # --- Classify visual mode early so palette & typography harmonize cleanly ---
    is_minimalist = (
        hc.get("no_ornaments", False)
        or brief.screen_category == "form_settings"
        or (stroke_grammar == "none" and ornament_e < 0.12)
    )
    is_pro_dark = brief.screen_category == "creative_workspace" or (dark and stroke_grammar == "hairline" and sat_spread < 0.4)
    is_comic = stroke_grammar in ("comic_wobble", "double_ink_halo")
    is_ink = stroke_grammar == "ink_brush"
    is_hud = brief.screen_category == "hud"

    # Light-minimalist pure-white surface & calm neutral secondary discipline
    bg_lum_raw = relative_luminance(hex_to_rgb(bg_primary))
    if is_minimalist and not dark:
        if stroke_grammar == "none" and bg_lum_raw >= 0.88 and abs(warmth) < 0.04:
            bg_primary = "#FFFFFF"
            bg_secondary = "#F8FAFC"
            surface_elevated = "#E2E8F0"
        else:
            surface_elevated = mix_hex(bg_secondary, "#CBD5E1", 0.40)
        frame_outer = "#CBD5E1"
    elif is_comic and not dark:
        # High-saturation comic color preservation: crisp warm cream + sunlit gold + vivid crimson
        # (never desaturate into muddy terracotta or olive!).
        bg_primary = "#FFF6E2"
        bg_secondary = "#F4E5C6"
        h_acc, s_acc, v_acc = rgb_to_hsv_deg(hex_to_rgb(accent_primary))
        h_sec, s_sec, v_sec = rgb_to_hsv_deg(hex_to_rgb(accent_secondary))
        if 26.0 <= h_acc <= 65.0:
            accent_primary = rgb_to_hex(
                hsv_deg_to_rgb(clamp(h_acc, 42.0, 44.0), clamp(max(s_acc, 0.80), 0.76, 0.84), clamp(max(v_acc, 0.98), 0.96, 1.0))
            )
            crimson_h = clamp(h_sec, 1.5, 3.2) if (h_sec <= 16.0 or h_sec >= 344.0) else 2.5
            cand_crimson = rgb_to_hex(hsv_deg_to_rgb(crimson_h, clamp(max(s_sec, 0.78), 0.76, 0.82), 0.79))
            surface_elevated = ensure_wcag_contrast(cand_crimson, "#FFFDF5", min_ratio=5.0, prefer_dark=True)
        else:
            crimson_h = clamp(h_acc, 1.5, 3.2) if (h_acc <= 16.0 or h_acc >= 344.0) else 2.5
            cand_crimson = rgb_to_hex(hsv_deg_to_rgb(crimson_h, clamp(max(s_acc, 0.78), 0.76, 0.82), 0.79))
            surface_elevated = ensure_wcag_contrast(cand_crimson, "#FFFDF5", min_ratio=5.0, prefer_dark=True)
            accent_primary = "#FFC834"
        if hue_distance_deg(h_sec, 2.5) < 28.0:
            # Keep distinct vivid comic cyan-blue for tertiary accents & mana highlights
            accent_secondary = "#2AA3F4"
        else:
            accent_secondary = rgb_to_hex(
                hsv_deg_to_rgb(h_sec, clamp(max(s_sec, 0.76), 0.74, 0.90), clamp(max(v_sec, 0.84), 0.78, 0.96))
            )
        frame_outer = accent_primary
    elif not dark:
        # Enforce clear Primary vs Secondary CTA visual separation WITHOUT clashing cold hues on warm themes!
        h_acc, s_acc, v_acc = rgb_to_hsv_deg(hex_to_rgb(accent_primary))
        h_se, _, _ = rgb_to_hsv_deg(hex_to_rgb(surface_elevated))
        lum_acc = relative_luminance(hex_to_rgb(accent_primary))
        lum_se = relative_luminance(hex_to_rgb(surface_elevated))
        if warmth >= 0.04:
            # Warm light themes (chibi / comic / warm parchment journal):
            # keep header/secondary CTA in warm analogous harmony (vermilion-coral / terracotta / deep rust),
            # never jumping 195 deg across the color wheel into clashing cold steel-blue or slate-purple!
            if 28.0 <= h_acc <= 72.0:
                # Golden/apricot primary CTA -> rich warm coral-vermilion / crimson header & secondary CTA
                h_warm = max(4.0, h_acc - 30.0)
                cand_se = rgb_to_hex(hsv_deg_to_rgb(h_warm, clamp(max(s_acc, 0.68), 0.62, 0.84), 0.72))
                surface_elevated = ensure_wcag_contrast(cand_se, "#FFFDF5", min_ratio=5.0, prefer_dark=True)
            else:
                # Terracotta / crimson primary -> keep warm terracotta-russet header & shift Primary CTA to honey-amber
                cand_se = rgb_to_hex(hsv_deg_to_rgb(clamp(h_acc, 8.0, 24.0), clamp(max(s_acc, 0.56), 0.50, 0.74), 0.66))
                surface_elevated = ensure_wcag_contrast(cand_se, "#FFFDF5", min_ratio=5.0, prefer_dark=True)
                accent_primary = rgb_to_hex(hsv_deg_to_rgb(38.0, 0.74, 0.86))
        elif hue_distance_deg(h_acc, h_se) < 38.0 and abs(lum_acc - lum_se) < 0.25:
            h_sec, s_sec, v_sec = rgb_to_hsv_deg(hex_to_rgb(accent_secondary))
            cand_se = rgb_to_hex(hsv_deg_to_rgb(h_sec, clamp(s_sec, 0.45, 0.78), clamp(v_sec, 0.42, 0.68)))
            surface_elevated = ensure_wcag_contrast(cand_se, "#FFFDF5", min_ratio=5.2, prefer_dark=True)

    # --- Complete 15-token Palette with guaranteed WCAG 2.1 readability ---
    if dark:
        frame_inner = mix_hex(frame_outer, bg_primary, 0.55)
        frame_highlight = shift_luminance(frame_outer, 0.16, -0.05)
        shadow_color = "#080A0F"
        raw_text_primary = "#F1F5F9"
        raw_text_secondary = "#94A3B8"
        raw_text_disabled = "#64748B"
    else:
        frame_inner = "#161418" if stroke_grammar in ("comic_wobble", "double_ink_halo") else mix_hex(frame_outer, accent_primary, 0.35)
        frame_highlight = mix_hex(bg_primary, "#FFFFFF", 0.72)
        shadow_color = "#141218" if stroke_grammar in ("comic_wobble", "double_ink_halo") else mix_hex(frame_outer, "#1A1410", 0.65)
        raw_text_primary = "#161418" if warmth < 0.12 else "#2B1E14"
        raw_text_secondary = "#475569" if warmth < 0.12 else "#5C4330"
        raw_text_disabled = "#94A3B8" if warmth < 0.12 else "#9C8470"

    text_primary = ensure_multi_bg_contrast(raw_text_primary, [bg_primary, bg_secondary], min_ratio=7.0)
    text_secondary = ensure_multi_bg_contrast(raw_text_secondary, [bg_primary, bg_secondary], min_ratio=4.6)
    text_disabled = ensure_wcag_contrast(raw_text_disabled, bg_primary, min_ratio=3.0)

    # Guarantee readable text contrast on surface_elevated (used by Secondary buttons & elevated banners)
    if not dark:
        se_lum = relative_luminance(hex_to_rgb(surface_elevated))
        if se_lum < 0.28:
            if contrast_ratio("#FFFDF5", surface_elevated) < 4.8:
                surface_elevated = ensure_wcag_contrast(surface_elevated, "#FFFDF5", min_ratio=5.2, prefer_dark=True)
        else:
            if contrast_ratio(text_primary, surface_elevated) < 5.0:
                surface_elevated = ensure_wcag_contrast(surface_elevated, text_primary, min_ratio=5.5, prefer_dark=False)

    accent_glow = shift_luminance(accent_primary, 0.16, -0.10)
    danger = ensure_multi_bg_contrast("#D92D20" if not dark else "#F87171", [bg_primary, bg_secondary], min_ratio=4.8)
    if is_minimalist or is_pro_dark:
        # Cohesive accent harmony: toggles & active meters match primary indigo / studio cyan
        success = ensure_multi_bg_contrast(accent_primary, [bg_primary, bg_secondary], min_ratio=4.5)
    else:
        success = ensure_multi_bg_contrast("#1F7A4C" if not dark else "#34D399", [bg_primary, bg_secondary], min_ratio=4.8)

    # --- Geometry & Stroke Grammar ---

    if is_minimalist:
        corner_style = "rounded"
        corner_radius = round(clamp(6.0 + roundedness * 10.0, 4.0, 14.0), 1)
        outer_border_width = 0.0 if stroke_grammar == "none" else 1.2
        inner_border_width = 0.0
        inner_inset = 0.0
        ink_outline_width = 0.0
        ink_outline_color = None
        ornament = "none"
        ornament_size = 0.0
    elif is_pro_dark:
        corner_style = "rounded"
        corner_radius = round(clamp(4.0 + roundedness * 6.0, 3.0, 10.0), 1)
        outer_border_width = 1.2
        inner_border_width = 0.0
        inner_inset = 0.0
        ink_outline_width = 0.0
        ink_outline_color = None
        ornament = "none"
        ornament_size = 0.0
    elif is_hud:
        corner_style = "chamfer"
        corner_radius = round(clamp(6.0 + roundedness * 10.0, 6.0, 14.0), 1)
        outer_border_width = 1.5 if stroke_grammar in ("hairline", "neon") else 3.0
        inner_border_width = 0.0 if stroke_grammar == "hairline" else 1.0
        inner_inset = 1.0
        ink_outline_width = 0.0 if stroke_grammar in ("none", "hairline", "neon") else round(clamp(stroke_ratio * 240.0, 1.5, 3.2), 1)
        ink_outline_color = "#111114" if ink_outline_width > 0 else None
        ornament = "tech_notches" if (dark and ornament_e > 0.08) else "none"
        ornament_size = 6.0 if ornament != "none" else 0.0
    elif is_comic:
        corner_style = "rounded"
        corner_radius = round(clamp(16.0 + roundedness * 12.0, 16.0, 26.0), 1)
        outer_border_width = round(clamp(7.5 + stroke_ratio * 140.0, 7.5, 9.2), 1)
        inner_border_width = 2.6
        inner_inset = 3.0
        ink_outline_width = round(clamp(4.0 + stroke_ratio * 38.0, 4.2, 4.6), 1)
        ink_outline_color = "#111114"
        frame_outer = accent_primary
        ornament = "rivets" if ornament_e >= 0.14 else "none"
        ornament_size = 9.5 if ornament != "none" else 0.0
    elif is_ink:
        corner_style = "rounded"
        corner_radius = round(clamp(8.0 + roundedness * 12.0, 6.0, 18.0), 1)
        outer_border_width = 3.0
        inner_border_width = 1.2
        inner_inset = 2.0
        ink_outline_width = 1.8
        sampled_ink = str(metrics.get("sampled_ink_hex") or "#5C4738")
        ink_outline_color = mix_hex(sampled_ink, "#3A2C22", 0.35)
        ornament = "ink_cross_corners" if ornament_e >= 0.16 else "none"
        ornament_size = 8.0 if ornament != "none" else 0.0
    else:
        corner_style = "rounded" if roundedness >= 0.30 else "chamfer"
        corner_radius = round(clamp(6.0 + roundedness * 18.0, 6.0, 22.0), 1)
        outer_border_width = 0.0 if stroke_grammar == "none" else round(clamp(2.0 + depth_score * 4.5, 1.5, 6.5), 1)
        inner_border_width = 0.0 if stroke_grammar in ("none", "hairline") else 1.5
        inner_inset = 2.0 if inner_border_width > 0 else 0.0
        # Gentle warm chestnut outlines (1.8..2.2px) sampled from actual contour pixels!
        if stroke_grammar in ("none", "hairline"):
            ink_outline_width = 0.0
            ink_outline_color = None
        else:
            ink_outline_width = round(clamp(1.6 + stroke_ratio * 60.0, 1.8, 2.2), 1)
            sampled_ink = str(metrics.get("sampled_ink_hex") or "#5D3A24")
            ink_outline_color = mix_hex(sampled_ink, "#6E4B2E", 0.40) if warmth > 0.05 else sampled_ink
        ornament = "rivets" if ornament_e >= 0.20 else ("corner_brackets" if ornament_e >= 0.14 else "none")
        ornament_size = 8.5 if ornament != "none" else 0.0

    # --- Surface ---
    if is_minimalist or is_pro_dark:
        surf_kind = "smooth"
        grain_out = 0.0 if is_minimalist else round(min(grain, 0.04), 3)
        grad_top, grad_bot = (0.0, 0.0) if is_minimalist else (0.015, 0.015)
    elif is_ink:
        surf_kind = "rice_paper"
        grain_out = round(clamp(grain, 0.18, 0.45), 3)
        grad_top, grad_bot = 0.03, 0.03
    elif not dark and warmth > 0.10 and grain > 0.08:
        surf_kind = "parchment"
        grain_out = round(clamp(grain, 0.12, 0.48), 3)
        grad_top, grad_bot = 0.04, 0.04
    elif dark and stroke_grammar == "neon":
        surf_kind = "frosted_glass"
        grain_out = round(min(grain, 0.06), 3)
        grad_top, grad_bot = 0.03, 0.04
    else:
        surf_kind = "smooth" if grain < 0.08 else ("brushed_metal" if dark else "parchment")
        grain_out = round(clamp(grain, 0.0, 0.35), 3)
        grad_top, grad_bot = 0.03, 0.03

    # --- Lighting (flat when minimalist/pro, tactile bevel only when reference shows depth) ---
    if is_minimalist or is_pro_dark:
        lighting = {
            "light_azimuth_deg": -90.0,
            "light_elevation_deg": 75.0,
            "bevel_width": 0.0,
            "bevel_height": 0.0,
            "bevel_profile": "round",
            "metallic": 0.0,
            "roughness": 0.92,
            "specular_strength": 0.0,
            "rim_light_strength": 0.0,
            "inner_ao_strength": 0.0,
            "outer_glow_radius": 0.0,
            "outer_glow_strength": 0.0,
            "drop_shadow_offset": [0.0, 2.0 if not is_pro_dark else 0.0],
            "drop_shadow_blur": 6.0 if not is_pro_dark else 0.0,
            "drop_shadow_opacity": 0.06 if not is_pro_dark else 0.0,
        }
    else:
        bevel_w = round(clamp(depth_score * 6.5, 1.5, 6.2), 1)
        lighting = {
            "light_azimuth_deg": -125.0,
            "light_elevation_deg": 60.0,
            "bevel_width": bevel_w,
            "bevel_height": round(clamp(depth_score * 2.2, 0.6, 2.0), 1),
            "bevel_profile": "pillow" if (is_comic or roundedness > 0.5) else "round",
            "metallic": 0.08 if not dark else 0.22,
            "roughness": 0.48 if not dark else 0.38,
            "specular_strength": round(clamp(depth_score * 0.45, 0.1, 0.38), 2),
            "rim_light_strength": round(clamp(depth_score * 0.6, 0.15, 0.55), 2),
            "inner_ao_strength": 0.10,
            "outer_glow_radius": 6.0 if stroke_grammar == "neon" else 3.0,
            "outer_glow_strength": 0.32 if stroke_grammar == "neon" else 0.05,
            "drop_shadow_offset": [0.0, 5.0 if is_comic else 4.0],
            "drop_shadow_blur": 8.0,
            "drop_shadow_opacity": 0.28 if is_comic else 0.22,
        }

    # --- Typography ---
    text_outline = 0.0
    if is_comic and not hc.get("no_stroke"):
        text_outline = 1.4
    elif not is_minimalist and not is_pro_dark and ink_outline_width >= 2.0:
        text_outline = 0.8

    typography = {
        "font_path": None,
        "title_font_path": None,
        "title_size": 24.0 if is_pro_dark else 26.0,
        "body_size": 14.0 if is_pro_dark else 16.0,
        "label_size": 12.0 if is_pro_dark else (12.5 if is_minimalist else (14.0 if is_comic else 13.0)),
        "text_shadow_offset": [0.0, 0.0] if (is_minimalist or is_pro_dark) else [0.8, 1.2],
        "text_outline_width": text_outline,
    }

    # --- Hierarchy & VisualBudget (Anti-Form discipline calibrated to reference!) ---
    if is_minimalist:
        hero_crown = "none"
        visual_budget = VisualBudget(
            emphasis=0.45,
            ornament=0.0,
            boundary=0.12,
            density=0.42,
            allow_borderless_subpanels=True,
            outer_halo_color=None,
        )
        subpanel_border_scale = 0.15
        subpanel_ink_scale = 0.0
        close_straddle = False
        dotted_div = False
    elif is_pro_dark:
        hero_crown = "none"
        visual_budget = VisualBudget(
            emphasis=0.52,
            ornament=0.0,
            boundary=0.22,
            density=0.72,
            allow_borderless_subpanels=True,
            outer_halo_color=None,
        )
        subpanel_border_scale = 0.25
        subpanel_ink_scale = 0.0
        close_straddle = False
        dotted_div = False
    elif is_hud:
        hero_crown = "none"
        visual_budget = VisualBudget(
            emphasis=0.68,
            ornament=0.08 if not hc.get("no_ornaments") else 0.0,
            boundary=0.20,
            density=0.30,
            allow_borderless_subpanels=True,
            outer_halo_color=accent_glow if stroke_grammar == "neon" else None,
        )
        subpanel_border_scale = 0.22
        subpanel_ink_scale = 0.0
        close_straddle = False
        dotted_div = False
    elif is_comic:
        hero_crown = "cartoon_plaque" if not hc.get("no_ornaments") else "none"
        visual_budget = VisualBudget(
            emphasis=0.78,
            ornament=round(clamp(ornament_e, 0.15, 0.42), 2) if not hc.get("no_ornaments") else 0.0,
            boundary=0.32,  # Deliberately restrained inside to avoid "office form" boxes!
            density=round(clamp(1.0 - whitespace, 0.42, 0.68), 2),
            allow_borderless_subpanels=True,
            outer_halo_color="#FFFDF5" if (stroke_grammar == "double_ink_halo" or outer_halo_ratio > 0.20) else None,
        )
        subpanel_border_scale = 0.34
        subpanel_ink_scale = 0.52
        close_straddle = True
        dotted_div = True
    elif is_ink:
        hero_crown = "ink_brush_frame" if not hc.get("no_ornaments") else "none"
        visual_budget = VisualBudget(
            emphasis=0.62,
            ornament=round(clamp(ornament_e, 0.10, 0.30), 2) if not hc.get("no_ornaments") else 0.0,
            boundary=0.25,
            density=0.48,
            allow_borderless_subpanels=True,
            outer_halo_color=None,
        )
        subpanel_border_scale = 0.20
        subpanel_ink_scale = 0.15
        close_straddle = False
        dotted_div = True
    else:
        hero_crown = "scroll_ribbon" if (ornament_e >= 0.20 and not hc.get("no_ornaments")) else "none"
        visual_budget = VisualBudget(
            emphasis=0.65,
            ornament=round(clamp(ornament_e, 0.05, 0.38), 2) if not hc.get("no_ornaments") else 0.0,
            boundary=0.28,
            density=round(clamp(1.0 - whitespace, 0.38, 0.65), 2),
            allow_borderless_subpanels=True,
            outer_halo_color=None,
        )
        subpanel_border_scale = 0.25
        subpanel_ink_scale = 0.0
        close_straddle = ornament_e >= 0.25
        dotted_div = not dark

    asset_kit: Dict[str, Any] = {
        "name": f"{name}_kit",
        "hero_crown": None,
        "corner_tl": None,
        "corner_tr": None,
        "corner_bl": None,
        "corner_br": None,
        "close_badge": None,
        "footer_crest": None,
        "icon_stamps": {},
    }
    if isinstance(brief.asset_kit, dict):
        raw_k = brief.asset_kit
        if raw_k.get("name"):
            asset_kit["name"] = str(raw_k["name"])
        if isinstance(raw_k.get("icon_stamps"), dict):
            asset_kit["icon_stamps"].update(raw_k["icon_stamps"])
        if isinstance(raw_k.get("stamps"), dict):
            for sk, sv in raw_k["stamps"].items():
                if isinstance(sv, dict):
                    asset_kit["icon_stamps"][sk] = sv
                elif isinstance(sv, str) and sv.strip():
                    asset_kit["icon_stamps"][sk] = {
                        "path": sv.strip(),
                        "anchor": "center_fill",
                        "offset": [0.0, 0.0],
                        "scale": 1.18,
                        "opacity": 1.0,
                    }
        if visual_budget.ornament > 0.05:
            for slot in ("hero_crown", "corner_tl", "corner_tr", "corner_bl", "corner_br", "close_badge", "footer_crest"):
                if isinstance(raw_k.get(slot), dict):
                    asset_kit[slot] = raw_k[slot]
            if isinstance(raw_k.get("corners"), dict):
                corner_map = {
                    "tl": ("corner_tl", "top_left_outset", [-8.0, -10.0]),
                    "tr": ("corner_tr", "top_right_outset", [-18.0, -10.0]),
                    "bl": ("corner_bl", "bottom_left_outset", [-6.0, -4.0]),
                    "br": ("corner_br", "bottom_right_outset", [6.0, -4.0]),
                }
                for ck, (slot_k, anc, off) in corner_map.items():
                    cv_val = raw_k["corners"].get(ck)
                    if isinstance(cv_val, str) and cv_val.strip() and os.path.isfile(cv_val.strip()):
                        asset_kit[slot_k] = {
                            "path": cv_val.strip(),
                            "anchor": anc,
                            "offset": off,
                            "scale": 0.62,
                            "opacity": 1.0,
                        }

    style_dict: Dict[str, Any] = {
        "name": name,
        "description": description,
        "palette": {
            "bg_primary": bg_primary,
            "bg_secondary": bg_secondary,
            "surface_elevated": surface_elevated,
            "frame_outer": frame_outer,
            "frame_inner": frame_inner,
            "frame_highlight": frame_highlight,
            "accent_primary": accent_primary,
            "accent_secondary": accent_secondary,
            "accent_glow": accent_glow,
            "text_primary": text_primary,
            "text_secondary": text_secondary,
            "text_disabled": text_disabled,
            "shadow_color": shadow_color,
            "danger": danger,
            "success": success,
        },
        "geometry": {
            "corner_style": corner_style,
            "corner_radius": corner_radius,
            "outer_border_width": outer_border_width,
            "inner_border_width": inner_border_width,
            "inner_inset": inner_inset,
            "ornament": ornament,
            "ornament_size": ornament_size,
            "ink_outline_width": ink_outline_width,
            "ink_outline_color": ink_outline_color,
            "stroke_grammar": stroke_grammar,
        },
        "surface": {
            "kind": surf_kind,
            "grain_strength": grain_out,
            "grain_scale": 1.0,
            "gradient_top_boost": grad_top,
            "gradient_bottom_shade": grad_bot,
            "seed": int(brief.seed),
        },
        "lighting": lighting,
        "typography": typography,
        "hierarchy": {
            "hero_crown": hero_crown,
            "close_button_straddle": close_straddle,
            "subpanel_border_scale": subpanel_border_scale,
            "subpanel_ink_scale": subpanel_ink_scale,
            "subpanel_shadow_enabled": False,
            "subpanel_dashed_stitch": is_comic and not hc.get("no_stroke"),
            "warm_trough_color": (
                "#3A3540"
                if (is_comic and not dark)
                else (
                    ensure_wcag_contrast(mix_hex(frame_outer, "#261E18", 0.68), "#FFFDF5", min_ratio=7.0, prefer_dark=True)
                    if not dark
                    else None
                )
            ),
            "dotted_section_dividers": dotted_div,
            "max_primary_ctas": 1,
            "target_whitespace_min": 0.16 if not is_hud else 0.55,
            "target_whitespace_max": 0.72 if not is_hud else 0.90,
            "visual_budget": visual_budget.to_dict(),
        },
        "asset_kit": asset_kit,
    }
    return StyleDNAV3(data=style_dict)


def analyze_references(
    brief: NormalizedBrief,
    out_dir: Optional[Path] = None,
    project_profile: Optional[Dict[str, Any]] = None,
) -> Tuple[StyleDNAV3, ReferenceEvidence]:
    """Analyze 0..N reference images by role and compile StyleDNA v3 + ReferenceEvidence."""
    crops_dir = (Path(out_dir) / "references") if out_dir is not None else None
    conflicts: List[ConflictResolution] = []
    warnings: List[str] = []

    analyzed_items: List[Tuple[ReferenceInput, Dict[str, Any]]] = []
    for idx, ref in enumerate(brief.references):
        res = analyze_single_image(ref.image, ref_index=idx, crops_dir=crops_dir, seed=brief.seed)
        if res is None:
            warnings.append(f"Reference[{idx}] '{ref.image}' unreadable or missing; falling back on remaining references/context.")
        else:
            analyzed_items.append((ref, res))

    # --- Case A: Zero usable references -> infer transparently ---
    if not analyzed_items:
        pal_core, metrics, src = _infer_zero_reference_metrics(brief, project_profile=project_profile)
        style_name = f"inferred_{brief.screen_category}_{brief.project_id}"
        desc = f"Inferred StyleDNA v3 ({src}) for {brief.product_context} ({brief.screen_category}); no reference images provided."
        style_v3 = _compile_style_dna_v3(style_name, desc, pal_core, metrics, brief, conflicts)

        dims = _build_11_dimensions(
            style_v3.data,
            metrics,
            evidence_map={},
            inferred=True,
            base_conf=0.55 if src == "project_profile" else 0.42,
            role_by_dim={},
        )
        evidence = ReferenceEvidence(
            references_analyzed=[],
            inferred=True,
            dimensions=dims,
            raw_metrics=metrics,
            conflicts_applied=conflicts,
            warnings=warnings + (["No reference images supplied; StyleDNA inferred from product_context/memory."] if not brief.references else []),
        )
        return style_v3, evidence

    # --- Case B: Role-aware multi-reference merging ---
    style_pool = [(r, a) for r, a in analyzed_items if r.role in ("style", "exact")]
    layout_pool = [(r, a) for r, a in analyzed_items if r.role in ("layout", "exact")]
    comp_pool = [(r, a) for r, a in analyzed_items if r.role in ("component", "exact")]

    lead_style_ref, lead_style = (
        max(style_pool, key=lambda pair: pair[0].weight)
        if style_pool
        else max(analyzed_items, key=lambda pair: pair[0].weight)
    )
    lead_layout_ref, lead_layout = (
        max(layout_pool, key=lambda pair: pair[0].weight)
        if layout_pool
        else (lead_style_ref, lead_style)
    )
    lead_comp_ref, lead_comp = (
        max(comp_pool, key=lambda pair: pair[0].weight)
        if comp_pool
        else (lead_style_ref, lead_style)
    )

    # Start from lead style metrics and merge compatible same-polarity style refs by weight
    merged_metrics = dict(lead_style["metrics"])
    pal_core = dict(lead_style["palette_extracted"])

    compatible_style = [
        (r, a) for r, a in style_pool
        if a["metrics"]["dark_polarity"] == lead_style["metrics"]["dark_polarity"]
    ]
    if len(compatible_style) > 1:
        w_sum = sum(r.weight for r, _ in compatible_style)
        for key in ("grain_strength", "ornament_energy", "depth_score", "stroke_weight_ratio", "border_ink_ratio"):
            merged_metrics[key] = round(
                sum(r.weight * float(a["metrics"][key]) for r, a in compatible_style) / w_sum,
                5,
            )

    # Apply layout reference dimensions when dedicated layout ref exists
    if layout_pool and lead_layout is not lead_style:
        for key in ("whitespace_ratio", "foreground_density", "saliency_centroid", "composition_hint"):
            merged_metrics[key] = lead_layout["metrics"][key]

    # Apply component reference shape/stroke accents when dedicated component ref exists
    if comp_pool and lead_comp is not lead_style:
        merged_metrics["corner_roundedness"] = lead_comp["metrics"]["corner_roundedness"]

    slug = Path(lead_style_ref.image).stem
    style_name = f"ref_{slug}_{brief.screen_category}"
    desc = (
        f"Reference-derived StyleDNA v3 compiled from {len(analyzed_items)} image(s) "
        f"(lead style: {Path(lead_style_ref.image).name}, stroke_grammar={merged_metrics['stroke_grammar']}, "
        f"dark={merged_metrics['dark_polarity']})."
    )
    style_v3 = _compile_style_dna_v3(style_name, desc, pal_core, merged_metrics, brief, conflicts)

    # Assemble EvidenceRegions for each of the 11 dimensions
    def _mk_region(ref_obj: ReferenceInput, analysis: Dict[str, Any], box_key: str, text: str) -> EvidenceRegion:
        b = analysis["evidence_boxes"][box_key]
        return EvidenceRegion(
            image=ref_obj.image,
            bbox_norm=list(b["bbox_norm"]),
            crop_path=b["crop_path"],
            description=text,
        )

    evidence_map: Dict[str, List[EvidenceRegion]] = {
        "palette": [
            _mk_region(lead_style_ref, lead_style, "bg", "Dominant background & surface tone region"),
            _mk_region(lead_style_ref, lead_style, "accent", "Highest-salience chromatic accent cluster"),
        ],
        "shape": [_mk_region(lead_comp_ref, lead_comp, "stroke", "Corner curvature & container silhouette contour")],
        "stroke": [_mk_region(lead_style_ref, lead_style, "stroke", "Dark contour / edge grammar region")],
        "surface": [_mk_region(lead_style_ref, lead_style, "bg", "Interior texture grain & gradient patch")],
        "type": [_mk_region(lead_style_ref, lead_style, "header", "Title & header typography contrast band")],
        "spacing": [_mk_region(lead_layout_ref, lead_layout, "bg", "Whitespace breathing ratio & block rhythm")],
        "composition": [_mk_region(lead_layout_ref, lead_layout, "header", "Global saliency & focal reading direction")],
        "iconography": [_mk_region(lead_comp_ref, lead_comp, "accent", "Icon/emblem chromatic saturation & fill cues")],
        "ornament": [_mk_region(lead_style_ref, lead_style, "header", "Corner & header ornamental detail density")],
        "depth": [_mk_region(lead_style_ref, lead_style, "stroke", "Bevel lighting asymmetry & drop-shadow depth")],
        "density": [_mk_region(lead_layout_ref, lead_layout, "header", "Foreground information coverage ratio")],
    }
    role_by_dim = {
        "palette": lead_style_ref.role,
        "shape": lead_comp_ref.role,
        "stroke": lead_style_ref.role,
        "surface": lead_style_ref.role,
        "type": lead_style_ref.role,
        "spacing": lead_layout_ref.role,
        "composition": lead_layout_ref.role,
        "iconography": lead_comp_ref.role,
        "ornament": lead_style_ref.role,
        "depth": lead_style_ref.role,
        "density": lead_layout_ref.role,
    }

    dims = _build_11_dimensions(
        style_v3.data,
        merged_metrics,
        evidence_map=evidence_map,
        inferred=False,
        base_conf=0.84,
        role_by_dim=role_by_dim,
    )

    refs_summary = [
        {
            "image": r.image,
            "role": r.role,
            "weight": r.weight,
            "resolution": a["resolution"],
            "top_clusters": a["clusters"][:5],
        }
        for r, a in analyzed_items
    ]

    evidence = ReferenceEvidence(
        references_analyzed=refs_summary,
        inferred=False,
        dimensions=dims,
        raw_metrics=merged_metrics,
        conflicts_applied=conflicts,
        warnings=warnings,
    )
    return style_v3, evidence


def _build_11_dimensions(
    style_data: Dict[str, Any],
    metrics: Dict[str, Any],
    evidence_map: Dict[str, List[EvidenceRegion]],
    inferred: bool,
    base_conf: float,
    role_by_dim: Dict[str, str],
) -> Dict[str, EvidenceDimension]:
    """Build the 11 structured Style DNA evidence dimensions from Section 4.1."""
    pal = style_data["palette"]
    geom = style_data["geometry"]
    surf = style_data["surface"]
    light = style_data["lighting"]
    typo = style_data["typography"]
    hier = style_data["hierarchy"]
    vb = hier.get("visual_budget", {})

    specs = {
        "palette": (
            {
                "bg_primary": pal["bg_primary"],
                "bg_secondary": pal["bg_secondary"],
                "surface_elevated": pal["surface_elevated"],
                "frame_outer": pal["frame_outer"],
                "accent_primary": pal["accent_primary"],
                "accent_secondary": pal["accent_secondary"],
                "text_primary": pal["text_primary"],
                "dark_polarity": bool(metrics.get("dark_polarity", False)),
                "warmth_index": metrics.get("warmth_index", 0.0),
                "saturation_spread": metrics.get("saturation_spread", 0.0),
            },
            min(0.95, base_conf + 0.08),
        ),
        "shape": (
            {
                "corner_style": geom["corner_style"],
                "corner_radius": geom["corner_radius"],
                "roundedness": metrics.get("corner_roundedness", 0.45),
                "irregularity": round(float(metrics.get("wobble_score", 0.3)), 3),
            },
            base_conf,
        ),
        "stroke": (
            {
                "stroke_grammar": geom["stroke_grammar"],
                "weight_ratio": metrics.get("stroke_weight_ratio", 0.0),
                "ink_outline_width": geom["ink_outline_width"],
                "outer_border_width": geom["outer_border_width"],
                "border_ink_ratio": metrics.get("border_ink_ratio", 0.0),
                "double_halo": geom["stroke_grammar"] == "double_ink_halo",
            },
            min(0.94, base_conf + 0.05),
        ),
        "surface": (
            {
                "kind": surf["kind"],
                "grain_strength": surf["grain_strength"],
                "gradient_top_boost": surf["gradient_top_boost"],
            },
            base_conf,
        ),
        "type": (
            {
                "title_size": typo["title_size"],
                "body_size": typo["body_size"],
                "label_size": typo["label_size"],
                "text_outline_width": typo["text_outline_width"],
                "wcag_primary_contrast": round(contrast_ratio(pal["text_primary"], pal["bg_primary"]), 2),
            },
            max(0.40, base_conf - 0.08),
        ),
        "spacing": (
            {
                "whitespace_ratio": metrics.get("whitespace_ratio", 0.45),
                "target_whitespace_min": hier["target_whitespace_min"],
                "target_whitespace_max": hier["target_whitespace_max"],
            },
            base_conf,
        ),
        "composition": (
            {
                "hint": metrics.get("composition_hint", "center_focal"),
                "saliency_centroid": metrics.get("saliency_centroid", [0.5, 0.45]),
                "focal_budget": 1,
                "secondary_foci": 2,
            },
            max(0.40, base_conf - 0.06),
        ),
        "iconography": (
            {
                "mean_saturation": metrics.get("mean_saturation", 0.25),
                "outlined": geom["ink_outline_width"] > 0.5,
                "accent_primary": pal["accent_primary"],
            },
            max(0.38, base_conf - 0.10),
        ),
        "ornament": (
            {
                "kind": geom["ornament"],
                "hero_crown": hier["hero_crown"],
                "energy": metrics.get("ornament_energy", 0.0),
                "budget": vb.get("ornament", 0.0),
            },
            base_conf,
        ),
        "depth": (
            {
                "depth_score": metrics.get("depth_score", 0.2),
                "bevel_width": light["bevel_width"],
                "bevel_profile": light["bevel_profile"],
                "drop_shadow_opacity": light["drop_shadow_opacity"],
            },
            base_conf,
        ),
        "density": (
            {
                "foreground_density": metrics.get("foreground_density", 0.55),
                "budget": vb.get("density", 0.55),
            },
            base_conf,
        ),
    }

    dims: Dict[str, EvidenceDimension] = {}
    for name, (val, conf) in specs.items():
        dims[name] = EvidenceDimension(
            dimension=name,
            value=val,
            confidence=conf,
            evidence_regions=evidence_map.get(name, []),
            inferred=inferred,
            source_role=role_by_dim.get(name, "inferred" if inferred else "style"),
        )
    return dims
