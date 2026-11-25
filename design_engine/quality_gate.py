"""Stage 6: Deterministic Quality Gate, CV Anti-Form Audit, Blind A/B Boards & Single-Shot Repair.

Implements Section 8 of the AgentUI Adaptive Aesthetic & Reference-Driven Design
Engine specification:
- `render_preview`: invokes `craft-studio.exe ui compile` + `ui lint`.
- Layer-1 Deterministic + OpenCV/NumPy Anti-Form Audit:
  - `content_conservation_pct` (must be 100.0%)
  - `hard_geometry_errors` (overlaps, out-of-bounds, clipped text, undersized hit targets)
  - `visual_weight_variance` (flags uniform "office form" flatness)
  - `border_ink_ratio` vs reference `border_ink_ratio` (relative delta, NEVER hardcoded)
  - `color_emd_to_reference` (CIE LAB Earth Mover's / Wasserstein-1 distance)
  - `open_viewport_ratio` (critical for T4 HUD low-occlusion check)
  - `structural_distinctness_score` across candidates (pure topology, zero color)
- Anonymized Blind A/B & B/A Comparison Boards (`blind_compare_AB.png` &
  `blind_compare_BA.png`) with order-swap debiasing (`merge_blind_critic_votes`).
- Budget-capped `repair_once` (`max_repairs = 1`) for localized severe defects.
"""

from __future__ import annotations

import copy
import json
import math
import os
import subprocess
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

from .color_utils import (
    clamp,
    contrast_ratio,
    ensure_multi_bg_contrast,
    hex_to_rgb,
)
from .layout_search import estimate_text_width_px
from .models import (
    CandidateAudit,
    LayoutCandidateSpec,
    NormalizedBrief,
    QAReport,
    ReferenceEvidence,
    UIIR,
    ViewportSpec,
)
from .reference_interpreter import _load_image_rgb, compute_lab_hist_1d
from .ui_ir import verify_content_conservation


DEFAULT_CRAFT_STUDIO_BIN = Path(
    r"e:\YYeGame\Github\PhotoCraft\craft-studio\target\release\craft-studio.exe"
)


# ---------------------------------------------------------------------------
# Rust Renderer Bridge (`craft-studio.exe ui compile` + `ui lint`)
# ---------------------------------------------------------------------------


def resolve_craft_studio_bin(override: Optional[str | Path] = None) -> Path:
    if override:
        return Path(override)
    env = os.environ.get("CRAFT_STUDIO_BIN")
    if env:
        return Path(env)
    return DEFAULT_CRAFT_STUDIO_BIN


def render_preview(
    ui_spec: Dict[str, Any],
    style_dna: Dict[str, Any],
    out_dir: Path,
    stem: str = "ui_screen",
    craft_studio_bin: Optional[str | Path] = None,
    timeout_s: int = 90,
) -> Dict[str, Any]:
    """Invoke `craft-studio.exe ui compile` & `ui lint` and return paths + parsed reports."""
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    spec_path = out_dir / f"{stem}_spec.json"
    style_path = out_dir / f"{stem}_style.json"
    spec_path.write_text(json.dumps(ui_spec, ensure_ascii=False, indent=2), encoding="utf-8")
    style_path.write_text(json.dumps(style_dna, ensure_ascii=False, indent=2), encoding="utf-8")

    exe = resolve_craft_studio_bin(craft_studio_bin)
    if not exe.is_file():
        return {
            "ok": False,
            "error": f"craft-studio binary not found at {exe}",
            "spec_path": str(spec_path),
            "style_path": str(style_path),
            "preview_png": None,
            "bounds_json": None,
            "lint_report": None,
            "manifest": None,
        }

    # 1) Compile UI -> composite PNG + 7 layers + ui_bounds.json + 9-slice + recipe
    compile_cmd = [
        str(exe),
        "ui",
        "compile",
        "--style",
        str(style_path),
        "--spec",
        str(spec_path),
        "--out-dir",
        str(out_dir),
        "--stem",
        stem,
    ]
    try:
        proc = subprocess.run(
            compile_cmd,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout_s,
        )
    except Exception as exc:
        return {
            "ok": False,
            "error": f"craft-studio compile invocation failed: {exc}",
            "spec_path": str(spec_path),
            "style_path": str(style_path),
            "preview_png": None,
            "bounds_json": None,
            "lint_report": None,
            "manifest": None,
        }

    if proc.returncode != 0:
        return {
            "ok": False,
            "error": f"craft-studio compile exited {proc.returncode}: {proc.stderr.strip() or proc.stdout.strip()}",
            "spec_path": str(spec_path),
            "style_path": str(style_path),
            "preview_png": None,
            "bounds_json": None,
            "lint_report": None,
            "manifest": None,
        }

    manifest = None
    try:
        manifest = json.loads(proc.stdout)
    except Exception:
        manifest = None

    preview_png = out_dir / f"{stem}_composite.png"
    bounds_json = out_dir / f"{stem}_ui_bounds.json"
    if isinstance(manifest, dict):
        if manifest.get("composite_png"):
            preview_png = Path(manifest["composite_png"])
        if manifest.get("ui_bounds_json"):
            bounds_json = Path(manifest["ui_bounds_json"])

    # 2) Deterministic Rust Aesthetic Linter
    lint_report = None
    lint_cmd = [
        str(exe),
        "ui",
        "lint",
        "--style",
        str(style_path),
        "--spec",
        str(spec_path),
    ]
    try:
        lproc = subprocess.run(
            lint_cmd,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout_s,
        )
        if lproc.returncode == 0 and lproc.stdout.strip():
            lint_report = json.loads(lproc.stdout)
    except Exception:
        lint_report = None

    return {
        "ok": preview_png.is_file(),
        "error": None if preview_png.is_file() else f"composite PNG not produced at {preview_png}",
        "spec_path": str(spec_path),
        "style_path": str(style_path),
        "preview_png": str(preview_png) if preview_png.is_file() else None,
        "bounds_json": str(bounds_json) if bounds_json.is_file() else None,
        "lint_report": lint_report,
        "manifest": manifest,
    }


# ---------------------------------------------------------------------------
# Mathematical & OpenCV Metrics (Zero Hardcoded Style Bias!)
# ---------------------------------------------------------------------------


def wasserstein_1d_hist(h1: List[float], h2: List[float]) -> float:
    """Exact normalized 1D Earth Mover's Distance in [0.0, 1.0] between two histograms."""
    a = np.asarray(h1, dtype=np.float64)
    b = np.asarray(h2, dtype=np.float64)
    if a.size == 0 or b.size == 0 or a.size != b.size:
        return 0.5
    sa, sb = a.sum(), b.sum()
    if sa > 0:
        a = a / sa
    if sb > 0:
        b = b / sb
    cdf_a = np.cumsum(a)
    cdf_b = np.cumsum(b)
    return float(np.abs(cdf_a - cdf_b).sum() / max(1, a.size - 1))


def compute_color_emd_lab(
    preview_rgb: np.ndarray,
    ref_lab_hist_1d: Dict[str, List[float]],
) -> float:
    """Compute perceptual CIE LAB Earth Mover's Distance in [0.0, 1.0] vs reference."""
    scale = min(1.0, 320.0 / max(1, max(preview_rgb.shape[:2])))
    small = cv2.resize(
        preview_rgb,
        (max(32, int(preview_rgb.shape[1] * scale)), max(32, int(preview_rgb.shape[0] * scale))),
        interpolation=cv2.INTER_AREA,
    )
    prev_hist = compute_lab_hist_1d(small, bins=len(ref_lab_hist_1d.get("L", [])) or 16)
    emd_l = wasserstein_1d_hist(prev_hist["L"], ref_lab_hist_1d["L"])
    emd_a = wasserstein_1d_hist(prev_hist["a"], ref_lab_hist_1d["a"])
    emd_b = wasserstein_1d_hist(prev_hist["b"], ref_lab_hist_1d["b"])
    return round(0.45 * emd_l + 0.275 * emd_a + 0.275 * emd_b, 4)


def compute_cv_preview_metrics(
    preview_png: str,
    bounds_data: Optional[Dict[str, Any]] = None,
    backdrop_hex: Optional[str] = None,
    ref_metrics: Optional[Dict[str, Any]] = None,
) -> Dict[str, Any]:
    """Run real OpenCV/NumPy anti-form, border-ink, color-EMD, and open-viewport metrics."""
    rgb = _load_image_rgb(preview_png)
    if rgb is None:
        return {"available": False}

    h, w = rgb.shape[:2]
    scale = min(1.0, 360.0 / max(1, max(h, w)))
    sw = max(32, int(round(w * scale)))
    sh = max(32, int(round(h * scale)))
    small = cv2.resize(rgb, (sw, sh), interpolation=cv2.INTER_AREA)
    gray = cv2.cvtColor(small, cv2.COLOR_RGB2GRAY)
    hsv = cv2.cvtColor(small, cv2.COLOR_RGB2HSV)

    # 1) Border ink ratio (identical local-valley definition to reference_interpreter!)
    gx = cv2.Sobel(gray, cv2.CV_32F, 1, 0, ksize=3)
    gy = cv2.Sobel(gray, cv2.CV_32F, 0, 1, ksize=3)
    grad_mag = np.sqrt(gx * gx + gy * gy)
    strong_edge = (grad_mag > max(38.0, float(np.percentile(grad_mag, 78)))).astype(np.uint8)
    edge_band = cv2.dilate(strong_edge, np.ones((3, 3), np.uint8), iterations=1)
    val_ch = hsv[:, :, 2]
    local_bg_v = cv2.GaussianBlur(val_ch.astype(np.float32), (15, 15), 0)
    is_dark_canvas = float(gray.mean()) < 90.0
    if is_dark_canvas:
        dark_ink_mask = ((val_ch < 58) & (edge_band > 0) & ((local_bg_v - val_ch.astype(np.float32)) > 26.0)).astype(np.uint8)
    else:
        dark_ink_mask = ((val_ch < 72) & (edge_band > 0) & ((local_bg_v - val_ch.astype(np.float32)) > 18.0)).astype(np.uint8)
    border_ink_ratio = float(dark_ink_mask.mean())

    # 2) Visual weight variance (detects uniform "office form" flatness!)
    # Compute energy map = edge strength + local saturation + local luminance contrast
    energy_map = (
        (grad_mag / max(1.0, float(np.percentile(grad_mag, 98)))) * 0.50
        + (hsv[:, :, 1].astype(np.float32) / 255.0) * 0.30
        + (np.abs(gray.astype(np.float32) - float(gray.mean())) / 128.0) * 0.20
    )
    region_energies: List[float] = []
    if bounds_data and isinstance(bounds_data.get("components"), list):
        cw = float(bounds_data.get("canvas_width", w)) or float(w)
        ch = float(bounds_data.get("canvas_height", h)) or float(h)
        for comp in bounds_data["components"]:
            kind = str(comp.get("kind", ""))
            if kind in ("column", "row", "stack", "anchor_overlay", "dock_split"):
                continue
            x0 = int(clamp(round(float(comp.get("x", 0)) / cw * sw), 0, sw - 1))
            y0 = int(clamp(round(float(comp.get("y", 0)) / ch * sh), 0, sh - 1))
            x1 = int(clamp(round((float(comp.get("x", 0)) + float(comp.get("width", 0))) / cw * sw), x0 + 2, sw))
            y1 = int(clamp(round((float(comp.get("y", 0)) + float(comp.get("height", 0))) / ch * sh), y0 + 2, sh))
            patch = energy_map[y0:y1, x0:x1]
            if patch.size >= 16:
                region_energies.append(float(patch.mean()))

    if len(region_energies) < 4:
        # Fallback: 4x3 grid over UI area
        region_energies = []
        for gy_i in range(3):
            for gx_i in range(4):
                y0, y1 = int(gy_i * sh / 3), int((gy_i + 1) * sh / 3)
                x0, x1 = int(gx_i * sw / 4), int((gx_i + 1) * sw / 4)
                region_energies.append(float(energy_map[y0:y1, x0:x1].mean()))

    e_arr = np.asarray(region_energies, dtype=np.float64)
    visual_weight_variance = float(e_arr.std() / max(1e-4, e_arr.mean()))

    # 3) Open central viewport ratio (critical for T4 HUD low-occlusion!)
    cy0, cy1 = int(sh * 0.18), int(sh * 0.82)
    cx0, cx1 = int(sw * 0.18), int(sw * 0.82)
    center_rgb = small[cy0:cy1, cx0:cx1].astype(np.float32)
    if backdrop_hex:
        bg_target = np.asarray(hex_to_rgb(backdrop_hex), dtype=np.float32)
    else:
        # Estimate backdrop from center-most pixel median
        bg_target = np.median(small[int(sh * 0.45):int(sh * 0.55), int(sw * 0.45):int(sw * 0.55)].reshape(-1, 3), axis=0)
    dist_to_bg = np.linalg.norm(center_rgb - bg_target, axis=2)
    open_viewport_ratio = float((dist_to_bg < 16.0).mean())

    # 4) Relative deltas vs reference (NEVER hardcoded absolute thresholds!)
    ref_border_ink = None
    border_ink_delta = None
    color_emd = None
    if ref_metrics:
        if "border_ink_ratio" in ref_metrics:
            ref_border_ink = float(ref_metrics["border_ink_ratio"])
            border_ink_delta = round(abs(border_ink_ratio - ref_border_ink), 5)
        if isinstance(ref_metrics.get("lab_hist_1d"), dict):
            color_emd = compute_color_emd_lab(rgb, ref_metrics["lab_hist_1d"])

    return {
        "available": True,
        "border_ink_ratio": round(border_ink_ratio, 5),
        "reference_border_ink_ratio": ref_border_ink,
        "border_ink_delta": border_ink_delta,
        "visual_weight_variance": round(visual_weight_variance, 4),
        "color_emd_to_reference": color_emd,
        "open_viewport_ratio": round(open_viewport_ratio, 4),
    }


# ---------------------------------------------------------------------------
# Geometry & Static Layout Verification
# ---------------------------------------------------------------------------


def _rects_overlap_area(a: Dict[str, Any], b: Dict[str, Any]) -> float:
    ax0, ay0 = float(a["x"]), float(a["y"])
    ax1, ay1 = ax0 + float(a["width"]), ay0 + float(a["height"])
    bx0, by0 = float(b["x"]), float(b["y"])
    bx1, by1 = bx0 + float(b["width"]), by0 + float(b["height"])
    ix = max(0.0, min(ax1, bx1) - max(ax0, bx0))
    iy = max(0.0, min(ay1, by1) - max(ay0, by0))
    return ix * iy


def _estimate_open_viewport_from_spec(ui_spec: Dict[str, Any]) -> float:
    """Analytical open center playfield ratio estimate for HUD specs (before or without PNG)."""
    cw = float(ui_spec.get("canvas_width", 1600))
    ch = float(ui_spec.get("canvas_height", 900))
    root = ui_spec.get("root", {})
    if root.get("type") != "anchor_overlay":
        return 0.0

    # Central playfield box [0.18..0.82] x [0.18..0.82]
    cx0, cy0, cx1, cy1 = cw * 0.18, ch * 0.18, cw * 0.82, ch * 0.82
    center_area = max(1.0, (cx1 - cx0) * (cy1 - cy0))
    occluded = 0.0
    for it in root.get("items", []):
        anchor = str(it.get("anchor", "top_left"))
        ox = float(it.get("offset_x", 0.0))
        oy = float(it.get("offset_y", 0.0))
        w_spec = it.get("width", {})
        h_spec = it.get("height", {})
        iw = float(w_spec.get("fixed", 220.0)) if isinstance(w_spec, dict) else 220.0
        ih = float(h_spec.get("fixed", 70.0)) if isinstance(h_spec, dict) else 70.0

        if "left" in anchor:
            x = ox
        elif "right" in anchor:
            x = cw - iw + ox
        else:
            x = (cw - iw) * 0.5 + ox

        if "top" in anchor:
            y = oy
        elif "bottom" in anchor:
            y = ch - ih + oy
        else:
            y = (ch - ih) * 0.5 + oy

        ix = max(0.0, min(cx1, x + iw) - max(cx0, x))
        iy = max(0.0, min(cy1, y + ih) - max(cy0, y))
        occluded += ix * iy

    return round(clamp(1.0 - occluded / center_area, 0.0, 1.0), 4)


def audit_geometry(
    ui_spec: Dict[str, Any],
    style_dna: Dict[str, Any],
    viewport: ViewportSpec,
    bounds_data: Optional[Dict[str, Any]] = None,
    rust_lint: Optional[Dict[str, Any]] = None,
) -> Tuple[int, List[str], List[Dict[str, Any]]]:
    """Check out-of-bounds, sibling overlaps, hit targets, and text overflow."""
    issues: List[str] = []
    localized: List[Dict[str, Any]] = []
    hard_errors = 0

    cw = float(ui_spec.get("canvas_width", viewport.width))
    ch = float(ui_spec.get("canvas_height", viewport.height))
    min_hit = viewport.min_hit_target

    if rust_lint and int(rust_lint.get("sibling_overlaps", 0)) > 0:
        ov = int(rust_lint["sibling_overlaps"])
        hard_errors += ov
        issues.append(f"Rust layout linter reported {ov} sibling overlap(s).")
        localized.append({"code": "SIBLING_OVERLAP", "severity": "hard", "count": ov})

    if bounds_data and isinstance(bounds_data.get("components"), list):
        comps = bounds_data["components"]
        interactive_leaves: List[Dict[str, Any]] = []
        for c in comps:
            cid = str(c.get("id", ""))
            kind = str(c.get("kind", ""))
            x, y = float(c.get("x", 0.0)), float(c.get("y", 0.0))
            bw, bh = float(c.get("width", 0.0)), float(c.get("height", 0.0))
            if bw <= 0.5 or bh <= 0.5:
                hard_errors += 1
                issues.append(f"Component '{cid}' ({kind}) collapsed to {bw:.1f}x{bh:.1f}px.")
                localized.append({"code": "COLLAPSED_NODE", "node_id": cid, "severity": "hard"})
            # Allow tiny anti-alias margin of 2px
            if x < -2.0 or y < -2.0 or (x + bw) > cw + 2.0 or (y + bh) > ch + 2.0:
                hard_errors += 1
                issues.append(f"Component '{cid}' ({kind}) out of canvas bounds ({x:.1f},{y:.1f},{bw:.1f}x{bh:.1f} vs {cw:.0f}x{ch:.0f}).")
                localized.append({"code": "OUT_OF_BOUNDS", "node_id": cid, "severity": "hard"})
            if c.get("interactive") or kind in ("button", "icon_slot", "toggle_switch", "slider", "tab_bar"):
                interactive_leaves.append(c)
                if bh < min_hit - 4.0 or bw < min_hit - 4.0:
                    issues.append(f"Interactive widget '{cid}' ({bw:.0f}x{bh:.0f}) below recommended hit target ({min_hit:.0f}px).")
                    localized.append({"code": "SMALL_HIT_TARGET", "node_id": cid, "severity": "warn"})

        # Pairwise interactive leaf overlap check
        for i in range(len(interactive_leaves)):
            for j in range(i + 1, len(interactive_leaves)):
                a, b = interactive_leaves[i], interactive_leaves[j]
                ov_area = _rects_overlap_area(a, b)
                min_area = max(1.0, min(float(a["width"]) * float(a["height"]), float(b["width"]) * float(b["height"])))
                if ov_area / min_area > 0.08:
                    hard_errors += 1
                    issues.append(f"Interactive overlap between '{a.get('id')}' and '{b.get('id')}' ({ov_area:.0f}px^2).")
                    localized.append({"code": "INTERACTIVE_OVERLAP", "nodes": [a.get("id"), b.get("id")], "severity": "hard"})
    else:
        # Static spec geometry verification (used when running without craft-studio.exe)
        typo = style_dna.get("typography", {})
        body_sz = float(typo.get("body_size", 15.0))
        label_sz = float(typo.get("label_size", 13.0))

        def _check_static(node: Dict[str, Any]) -> None:
            nonlocal hard_errors
            if not isinstance(node, dict):
                return
            ntype = str(node.get("type", ""))
            nid = str(node.get("id", ""))
            ly = node.get("layout", {}) if isinstance(node.get("layout"), dict) else {}
            w_s, h_s = ly.get("width"), ly.get("height")
            fw = float(w_s["fixed"]) if isinstance(w_s, dict) and "fixed" in w_s else None
            fh = float(h_s["fixed"]) if isinstance(h_s, dict) and "fixed" in h_s else None

            if fw is not None and fw > cw:
                hard_errors += 1
                issues.append(f"Node '{nid}' fixed width {fw:.0f} exceeds canvas width {cw:.0f}.")
                localized.append({"code": "OUT_OF_BOUNDS", "node_id": nid, "severity": "hard"})
            if fh is not None and fh > ch:
                hard_errors += 1
                issues.append(f"Node '{nid}' fixed height {fh:.0f} exceeds canvas height {ch:.0f}.")
                localized.append({"code": "OUT_OF_BOUNDS", "node_id": nid, "severity": "hard"})

            if ntype == "button" and fh is not None and fh < min_hit - 2.0:
                hard_errors += 1
                issues.append(f"Button '{nid}' height {fh:.0f}px below minimum hit target {min_hit:.0f}px.")
                localized.append({"code": "SMALL_HIT_TARGET", "node_id": nid, "severity": "hard"})

            if ntype == "badge" and fw is not None:
                tw = estimate_text_width_px(str(node.get("text", "")), label_sz)
                if tw > fw + 14.0:
                    issues.append(f"Badge '{nid}' text width ~{tw:.0f}px may clip inside {fw:.0f}px box.")
                    localized.append({"code": "TEXT_OVERFLOW", "node_id": nid, "severity": "warn", "needed_width": round(tw + 28.0, 1)})

            if ntype == "button" and fw is not None:
                tw = estimate_text_width_px(str(node.get("label", "")), body_sz)
                if tw > fw + 8.0:
                    issues.append(f"Button '{nid}' label width ~{tw:.0f}px exceeds {fw:.0f}px width.")
                    localized.append({"code": "TEXT_OVERFLOW", "node_id": nid, "severity": "warn", "needed_width": round(tw + 36.0, 1)})

            for ch_node in node.get("children", []):
                _check_static(ch_node)
            for it in node.get("items", []):
                if isinstance(it, dict) and isinstance(it.get("node"), dict):
                    _check_static(it["node"])
            for pn in node.get("panes", []):
                if isinstance(pn, dict) and isinstance(pn.get("node"), dict):
                    _check_static(pn["node"])

        _check_static(ui_spec.get("root", {}))

    return hard_errors, issues, localized


# ---------------------------------------------------------------------------
# Structural Distinctness Scoring (Pure Topology — Zero Color!)
# ---------------------------------------------------------------------------


def _bbox_iou(a: List[float], b: List[float]) -> float:
    ax0, ay0, aw, ah = a[0], a[1], a[2], a[3]
    bx0, by0, bw, bh = b[0], b[1], b[2], b[3]
    ix0, iy0 = max(ax0, bx0), max(ay0, by0)
    ix1, iy1 = min(ax0 + aw, bx0 + bw), min(ay0 + ah, by0 + bh)
    inter = max(0.0, ix1 - ix0) * max(0.0, iy1 - iy0)
    union = max(1e-6, aw * ah + bw * bh - inter)
    return inter / union


def _dict_l1_dist(d1: Dict[str, int], d2: Dict[str, int]) -> float:
    keys = set(d1.keys()) | set(d2.keys())
    if not keys:
        return 0.0
    s1 = float(sum(d1.values())) or 1.0
    s2 = float(sum(d2.values())) or 1.0
    return 0.5 * sum(abs(d1.get(k, 0) / s1 - d2.get(k, 0) / s2) for k in keys)


def compute_structural_distinctness(
    candidates: List[LayoutCandidateSpec],
) -> Dict[str, Any]:
    """Prove candidates differ structurally in macro topology, NOT colors (Section 6.2 & 12.2)."""
    if len(candidates) < 2:
        return {"overall_score": 0.0, "structurally_distinct": False, "pairwise": []}

    pairwise: List[Dict[str, Any]] = []
    dists: List[float] = []

    for i in range(len(candidates)):
        for j in range(i + 1, len(candidates)):
            si = candidates[i].structural_signature
            sj = candidates[j].structural_signature

            arch_diff = 1.0 if si.get("archetype") != sj.get("archetype") else 0.0
            focal_iou = _bbox_iou(si.get("focal_bbox_norm", [0, 0, 1, 1]), sj.get("focal_bbox_norm", [0, 0, 1, 1]))
            focal_shift = 1.0 - focal_iou

            # Compare macro zone sets (names + boxes)
            zi = set(si.get("zone_names", []))
            zj = set(sj.get("zone_names", []))
            zone_jacc = 1.0 - (len(zi & zj) / max(1, len(zi | zj)))

            # Compare panel_style & node_type distributions
            type_div = _dict_l1_dist(si.get("node_type_counts", {}), sj.get("node_type_counts", {}))
            ps_div = _dict_l1_dist(si.get("panel_style_counts", {}), sj.get("panel_style_counts", {}))
            struct_div = min(1.0, (type_div + ps_div) * 0.85)

            disc_diff = 1.0 if si.get("secondary_disclosure") != sj.get("secondary_disclosure") else 0.0

            # Weighted structural distance (NOTE: ZERO color fields anywhere!)
            score = round(
                0.22 * arch_diff
                + 0.28 * focal_shift
                + 0.22 * zone_jacc
                + 0.18 * struct_div
                + 0.10 * disc_diff,
                4,
            )
            dists.append(score)
            pairwise.append({
                "pair": [candidates[i].candidate_id, candidates[j].candidate_id],
                "distance": score,
                "archetype_diff": arch_diff > 0,
                "focal_shift": round(focal_shift, 3),
                "zone_topology_diff": round(zone_jacc, 3),
                "node_structure_diff": round(struct_div, 3),
            })

    overall = round(float(min(dists)), 4) if dists else 0.0
    mean_d = round(float(sum(dists) / len(dists)), 4) if dists else 0.0
    return {
        "overall_score": mean_d,
        "min_pairwise_score": overall,
        "structurally_distinct": overall >= 0.30 and mean_d >= 0.38,
        "pairwise": pairwise,
    }


# ---------------------------------------------------------------------------
# General IA / Column Dead-Void & Hierarchy Scorer (Zero Hardcoding!)
# ---------------------------------------------------------------------------


def compute_column_dead_void_ratio(
    ui_spec: Dict[str, Any],
    bounds_data: Optional[Dict[str, Any]] = None,
) -> float:
    """Detect tall sidebar/rail columns leaving >52% dead vertical void below stacked pills."""
    cw = float(ui_spec.get("canvas_width", 1280))
    ch = float(ui_spec.get("canvas_height", 720))
    worst_void = 0.0

    # 1) Exact bounds-based measurement when ui_bounds.json is available
    if bounds_data and isinstance(bounds_data.get("components"), list):
        comps = bounds_data["components"]
        leaf_kinds = {
            "badge", "button", "progress_bar", "icon_slot", "hero_stage",
            "list_item", "toggle_switch", "slider", "label", "rich_text", "tab_bar", "timeline_track",
            "mini_radar", "hero_stat", "eq_curve",
        }
        leaves = [c for c in comps if str(c.get("kind", "")) in leaf_kinds]
        for c in comps:
            kind = str(c.get("kind", ""))
            cid = str(c.get("id", "")).lower()
            if kind not in ("panel", "column"):
                continue
            pw, ph = float(c.get("width", 0.0)), float(c.get("height", 0.0))
            px, py = float(c.get("x", 0.0)), float(c.get("y", 0.0))
            # Tall narrow sidebar rail (exclude clean frameless settings nav rails)
            if pw < cw * 0.34 and ph > ch * 0.45 and "sidebar_rail" not in cid:
                inside = [
                    lf for lf in leaves
                    if float(lf.get("x", 0.0)) >= px - 2.0
                    and (float(lf.get("x", 0.0)) + float(lf.get("width", 0.0))) <= px + pw + 2.0
                    and float(lf.get("y", 0.0)) >= py - 2.0
                    and (float(lf.get("y", 0.0)) + float(lf.get("height", 0.0))) <= py + ph + 2.0
                ]
                if inside:
                    min_y = min(float(lf["y"]) for lf in inside)
                    max_y = max(float(lf["y"]) + float(lf["height"]) for lf in inside)
                    used_h = max(0.0, max_y - min_y)
                    fill_ratio = used_h / max(1.0, ph)
                    if fill_ratio < 0.50:
                        worst_void = max(worst_void, 0.50 - fill_ratio)
        return round(worst_void, 4)

    # 2) Static spec fallback when running without render
    def _walk_static(node: Dict[str, Any]) -> None:
        nonlocal worst_void
        if not isinstance(node, dict):
            return
        nid = str(node.get("id", "")).lower()
        ly = node.get("layout", {}) if isinstance(node.get("layout"), dict) else {}
        ws = ly.get("width")
        hs = ly.get("height")
        if (
            node.get("type") in ("panel", "column")
            and isinstance(ws, dict) and "fixed" in ws and float(ws["fixed"]) < cw * 0.34
            and hs == "fill"
            and "sidebar_rail" not in nid
        ):
            kids = node.get("children", [])
            est_h = 0.0
            has_fill_child = False
            for k in kids:
                if not isinstance(k, dict):
                    continue
                kly = k.get("layout", {}) if isinstance(k.get("layout"), dict) else {}
                khs = kly.get("height")
                if khs == "fill":
                    has_fill_child = True
                elif isinstance(khs, dict) and "fixed" in khs:
                    est_h += float(khs["fixed"]) + float(ly.get("gap", 8.0))
                else:
                    est_h += 38.0
            if not has_fill_child:
                avail_h = ch * 0.72
                fill_ratio = est_h / max(1.0, avail_h)
                if fill_ratio < 0.50:
                    worst_void = max(worst_void, 0.50 - fill_ratio)
        for ch_n in node.get("children", []):
            _walk_static(ch_n)

    _walk_static(ui_spec.get("root", {}))
    return round(worst_void, 4)


def compute_ia_hierarchy_bonus(
    candidate: LayoutCandidateSpec,
    ui_spec: Dict[str, Any],
    brief: NormalizedBrief,
) -> float:
    """Reward sound Information Architecture: tabs-before-content, balanced Master-Detail, focal HeroStage."""
    bonus = 0.0
    cat = brief.screen_category
    sig = candidate.structural_signature
    node_counts = sig.get("node_type_counts", {})

    # 1) Detect inverted navigation (filter tabs appearing BELOW a giant top detail banner)
    root = ui_spec.get("root", {})
    # Unwrap viewport margin column -> root panel
    panel = root
    if panel.get("type") == "column" and len(panel.get("children", [])) == 1:
        panel = panel["children"][0]
    top_kids = panel.get("children", []) if isinstance(panel, dict) else []
    nav_idx = None
    banner_idx = None
    for idx, ch in enumerate(top_kids):
        if not isinstance(ch, dict):
            continue
        cid = str(ch.get("id", "")).lower()
        if ch.get("type") == "tab_bar" or "nav" in cid:
            if nav_idx is None:
                nav_idx = idx
        if ch.get("type") == "panel" and ch.get("panel_style") == "hero_banner":
            if banner_idx is None:
                banner_idx = idx
    if nav_idx is not None and banner_idx is not None:
        if nav_idx > banner_idx:
            bonus -= 9.0  # Penalize inverted detail-above-tabs IA!
        else:
            bonus += 3.5

    # 2) Balanced Master-Detail / Sidebar-Form hierarchy on dense interactive screens
    if cat in ("inventory_skill", "quest_journal") and candidate.archetype == "SplitInspector":
        bonus += 6.5
    if cat == "form_settings" and candidate.archetype == "ScrollForm" and candidate.secondary_disclosure == "sidebar_categories":
        bonus += 6.5
    if cat == "inventory_skill" and int(node_counts.get("hero_stage", 0)) >= 1:
        bonus += 3.0
    if cat == "hud" and candidate.secondary_disclosure == "edge_corner_pills":
        bonus += 3.0
    if cat == "creative_workspace" and candidate.secondary_disclosure == "bottom_drawer_dock":
        bonus += 2.0

    # 3) Penalize cramped 3-column CardDeck on standard desktop widths
    if candidate.archetype == "CardDeck" and brief.viewport.width <= 1400 and sig.get("zone_count", 0) >= 3:
        bonus -= 4.5

    return round(bonus, 2)


# ---------------------------------------------------------------------------
# Full Candidate Audit & Selection
# ---------------------------------------------------------------------------


def audit_candidate(
    candidate: LayoutCandidateSpec,
    ui_spec: Dict[str, Any],
    style_dna: Dict[str, Any],
    ui_ir: UIIR,
    brief: NormalizedBrief,
    ref_evidence: Optional[ReferenceEvidence] = None,
    render_result: Optional[Dict[str, Any]] = None,
) -> CandidateAudit:
    """Run complete Layer-1 Deterministic + CV Anti-Form Audit on one candidate."""
    cons = verify_content_conservation(ui_ir, ui_spec, hard_constraints=brief.hard_constraints)
    bounds_data = None
    bounds_path = render_result.get("bounds_json") if render_result else None
    if bounds_path and os.path.isfile(bounds_path):
        try:
            bounds_data = json.loads(Path(bounds_path).read_text(encoding="utf-8"))
        except Exception:
            bounds_data = None

    rust_lint = render_result.get("lint_report") if render_result else None
    preview_png = render_result.get("preview_png") if render_result else None

    hard_geom, geom_issues, localized = audit_geometry(
        ui_spec, style_dna, brief.viewport, bounds_data=bounds_data, rust_lint=rust_lint
    )

    # WCAG check
    pal = style_dna["palette"]
    calc_wcag = min(
        contrast_ratio(pal["text_primary"], pal["bg_primary"]),
        contrast_ratio(pal["text_primary"], pal["bg_secondary"]),
        contrast_ratio(pal["text_secondary"], pal["bg_primary"]),
    )
    if rust_lint and "wcag_min_ratio" in rust_lint:
        wcag_min = float(rust_lint["wcag_min_ratio"])
        wcag_ok = bool(rust_lint.get("wcag_all_passed", wcag_min >= 4.5))
    else:
        wcag_min = round(calc_wcag, 2)
        wcag_ok = wcag_min >= 4.5

    if not wcag_ok:
        localized.append({"code": "LOW_CONTRAST", "severity": "severe", "wcag_min_ratio": wcag_min})

    # CV Metrics on rendered preview (or analytical fallback)
    ref_metrics = ref_evidence.raw_metrics if (ref_evidence and not ref_evidence.inferred) else None
    cv_m: Dict[str, Any] = {}
    if preview_png and os.path.isfile(preview_png):
        cv_m = compute_cv_preview_metrics(
            preview_png,
            bounds_data=bounds_data,
            backdrop_hex=ui_spec.get("backdrop_color"),
            ref_metrics=ref_metrics,
        )

    vis_var = float(cv_m.get("visual_weight_variance", 0.42))
    border_ink = float(cv_m.get("border_ink_ratio", 0.02))
    ref_border_ink = cv_m.get("reference_border_ink_ratio")
    border_ink_delta = cv_m.get("border_ink_delta")
    color_emd = cv_m.get("color_emd_to_reference")
    open_vp = float(cv_m.get("open_viewport_ratio", _estimate_open_viewport_from_spec(ui_spec)))

    # Office-form flatness check (only warn on rendered multi-zone UI screens lacking clear structural focal hierarchy)
    has_verified_focal_hierarchy = bool(
        rust_lint
        and rust_lint.get("has_focal_point")
        and rust_lint.get("subpanel_weight_attenuated")
        and float(rust_lint.get("visual_weight_spread", 0.0)) >= 12.0
    )
    office_warn = (
        cv_m.get("available", False)
        and brief.screen_category not in ("hud", "form_settings")
        and vis_var < 0.22
        and not has_verified_focal_hierarchy
    )
    if office_warn:
        localized.append({"code": "OFFICE_FORM_FLATNESS", "severity": "severe", "visual_weight_variance": vis_var})

    # Relative border-ink fidelity check (only if not overridden by user no_stroke!)
    if (
        border_ink_delta is not None
        and not brief.hard_constraints.get("no_stroke")
        and border_ink_delta > 0.075
    ):
        localized.append({
            "code": "BORDER_INK_MISMATCH",
            "severity": "warn",
            "rendered": border_ink,
            "reference": ref_border_ink,
            "delta": border_ink_delta,
        })

    # Low-occlusion HUD check
    if brief.hard_constraints.get("low_occlusion") and open_vp < 0.60:
        hard_geom += 1
        geom_issues.append(f"HUD open_viewport_ratio={open_vp:.2f} below 0.60 low-occlusion requirement.")
        localized.append({"code": "HUD_HIGH_OCCLUSION", "severity": "hard", "open_viewport_ratio": open_vp})

    passed_hard = cons.passed and (hard_geom == 0)

    # Dead-void sidebar penalty & IA hierarchy bonus (general geometric/IA signals!)
    dead_void = compute_column_dead_void_ratio(ui_spec, bounds_data=bounds_data)
    ia_bonus = compute_ia_hierarchy_bonus(candidate, ui_spec, brief)
    if dead_void > 0.08:
        localized.append({"code": "COLUMN_DEAD_VOID", "severity": "warn", "dead_void_ratio": dead_void})

    # Objective prefilter ranking score (explicitly NOT a substitute for Visual Critic!)
    score = 100.0 if passed_hard else 35.0
    score -= hard_geom * 25.0
    score -= (100.0 - cons.conservation_pct) * 1.5
    if not wcag_ok:
        score -= 12.0
    if office_warn:
        score -= 10.0
    score -= dead_void * 38.0
    score += ia_bonus
    if color_emd is not None:
        score -= color_emd * 14.0
    if border_ink_delta is not None:
        score -= min(10.0, border_ink_delta * 60.0)
    if rust_lint and "overall_score" in rust_lint:
        score = 0.65 * score + 0.35 * float(rust_lint["overall_score"])
    if brief.hard_constraints.get("low_occlusion"):
        score += min(10.0, open_vp * 10.0)

    return CandidateAudit(
        candidate_id=candidate.candidate_id,
        variant_index=candidate.variant_index,
        archetype=candidate.archetype,
        passed_hard_gates=passed_hard,
        content_conservation_pct=cons.conservation_pct,
        hard_geometry_errors=hard_geom,
        geometry_issues=geom_issues,
        wcag_min_ratio=round(wcag_min, 2),
        wcag_all_passed=wcag_ok,
        visual_weight_variance=round(vis_var, 4),
        office_form_warning=office_warn,
        border_ink_ratio=round(border_ink, 5),
        reference_border_ink_ratio=ref_border_ink,
        border_ink_delta=border_ink_delta,
        color_emd_to_reference=color_emd,
        open_viewport_ratio=round(open_vp, 4),
        rust_lint_score=int(rust_lint["overall_score"]) if (rust_lint and "overall_score" in rust_lint) else None,
        rust_lint_report=rust_lint,
        preview_png=preview_png,
        bounds_json=bounds_path if (bounds_path and os.path.isfile(bounds_path)) else None,
        objective_rank_score=round(clamp(score, 0.0, 100.0), 2),
        severe_localized_issues=localized,
        conservation_report=cons.to_dict(),
    )


# ---------------------------------------------------------------------------
# Anonymized Blind A/B & B/A Comparison Boards (Section 8.2)
# ---------------------------------------------------------------------------


def _fit_tile(img: Image.Image, target_h: int, max_w: int) -> Image.Image:
    w, h = img.size
    if h <= 0 or w <= 0:
        return Image.new("RGB", (max_w, target_h), (24, 26, 32))
    scale = min(target_h / float(h), max_w / float(w))
    nw = max(16, int(round(w * scale)))
    nh = max(16, int(round(h * scale)))
    resized = img.resize((nw, nh), Image.Resampling.LANCZOS)
    canvas = Image.new("RGB", (nw, target_h), (22, 24, 30))
    canvas.paste(resized, (0, (target_h - nh) // 2))
    return canvas


def _draw_blind_board(
    left_img: Image.Image,
    right_img: Image.Image,
    ref_img: Optional[Image.Image],
    out_path: Path,
) -> str:
    """Render an anonymized comparison sheet with ZERO strategy names, scores, or hints."""
    tile_h = 540
    max_tile_w = 760
    pad = 28
    hdr_h = 44

    panels: List[Tuple[str, Image.Image]] = []
    if ref_img is not None:
        panels.append(("REFERENCE", _fit_tile(ref_img.convert("RGB"), tile_h, 520)))
    panels.append(("OPTION A", _fit_tile(left_img.convert("RGB"), tile_h, max_tile_w)))
    panels.append(("OPTION B", _fit_tile(right_img.convert("RGB"), tile_h, max_tile_w)))

    total_w = pad + sum(im.size[0] + pad for _, im in panels)
    total_h = pad + hdr_h + tile_h + pad
    board = Image.new("RGB", (total_w, total_h), (18, 20, 26))
    draw = ImageDraw.Draw(board)
    font = ImageFont.load_default()

    cx = pad
    for tag, tile in panels:
        tw, th = tile.size
        # Neutral header pill (no strategy names, no scores!)
        draw.rectangle([cx, pad, cx + tw, pad + hdr_h - 6], fill=(34, 38, 48))
        draw.text((cx + 14, pad + 12), tag, fill=(235, 240, 248), font=font)
        board.paste(tile, (cx, pad + hdr_h))
        draw.rectangle([cx - 1, pad + hdr_h - 1, cx + tw, pad + hdr_h + th], outline=(68, 74, 90), width=1)
        cx += tw + pad

    out_path.parent.mkdir(parents=True, exist_ok=True)
    board.save(str(out_path))
    return str(out_path)


def build_blind_compare_boards(
    cand_a_id: str,
    cand_a_png: str,
    cand_b_id: str,
    cand_b_png: str,
    qa_dir: Path,
    reference_png: Optional[str] = None,
) -> Dict[str, Any]:
    """Generate both `blind_compare_AB.png` and `blind_compare_BA.png` for order-swap debiasing."""
    qa_dir = Path(qa_dir)
    qa_dir.mkdir(parents=True, exist_ok=True)

    if not (os.path.isfile(cand_a_png) and os.path.isfile(cand_b_png)):
        return {"generated": False, "reason": "candidate preview PNG(s) unavailable"}

    img_a = Image.open(cand_a_png)
    img_b = Image.open(cand_b_png)
    img_ref = Image.open(reference_png) if (reference_png and os.path.isfile(reference_png)) else None

    ab_path = _draw_blind_board(img_a, img_b, img_ref, qa_dir / "blind_compare_AB.png")
    ba_path = _draw_blind_board(img_b, img_a, img_ref, qa_dir / "blind_compare_BA.png")

    mapping = {
        "generated": True,
        "blind_compare_AB": ab_path,
        "blind_compare_BA": ba_path,
        "reference_image": reference_png,
        "ab_mapping": {"OPTION A": cand_a_id, "OPTION B": cand_b_id},
        "ba_mapping": {"OPTION A": cand_b_id, "OPTION B": cand_a_id},
        "rubric_dimensions": [
            "reference_fidelity",
            "hierarchy",
            "composition",
            "coherence",
            "context_fit",
        ],
    }
    (qa_dir / "blind_mapping.json").write_text(
        json.dumps(mapping, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    return mapping


def merge_blind_critic_votes(
    vote_ab: Dict[str, Any],
    vote_ba: Dict[str, Any],
    mapping: Dict[str, Any],
) -> Dict[str, Any]:
    """Order-swap debiasing for independent Visual Critic scores across AB and BA boards.

    Each vote dict has:
      `winner`: "A" | "B" | "tie"
      `scores_a`: {reference_fidelity, hierarchy, composition, coherence, context_fit}
      `scores_b`: {reference_fidelity, hierarchy, composition, coherence, context_fit}
      `defects`: list[str]
    """
    ab_map = mapping["ab_mapping"]
    ba_map = mapping["ba_mapping"]

    def _resolve(vote: Dict[str, Any], m: Dict[str, str]) -> str:
        w = str(vote.get("winner", "tie")).strip().upper()
        if w in ("A", "OPTION A"):
            return m["OPTION A"]
        if w in ("B", "OPTION B"):
            return m["OPTION B"]
        return "tie"

    win_ab = _resolve(vote_ab, ab_map)
    win_ba = _resolve(vote_ba, ba_map)

    dims = ["reference_fidelity", "hierarchy", "composition", "coherence", "context_fit"]
    cand_a = ab_map["OPTION A"]
    cand_b = ab_map["OPTION B"]

    def _avg_dims(cand_id: str) -> Dict[str, float]:
        s_ab = vote_ab.get("scores_a" if cand_id == cand_a else "scores_b", {})
        s_ba = vote_ba.get("scores_b" if cand_id == cand_a else "scores_a", {})
        return {
            d: round(0.5 * (float(s_ab.get(d, 0.0)) + float(s_ba.get(d, 0.0))), 2)
            for d in dims
        }

    avg_a = _avg_dims(cand_a)
    avg_b = _avg_dims(cand_b)

    position_bias = (win_ab != win_ba) and (win_ab != "tie") and (win_ba != "tie")
    if win_ab == win_ba and win_ab != "tie":
        consensus = win_ab
    elif win_ab == "tie" and win_ba != "tie":
        consensus = win_ba
    elif win_ba == "tie" and win_ab != "tie":
        consensus = win_ab
    else:
        consensus = "tie"

    return {
        "consensus_winner": consensus,
        "position_bias_detected": position_bias,
        "vote_ab_resolved": win_ab,
        "vote_ba_resolved": win_ba,
        "debiased_scores": {cand_a: avg_a, cand_b: avg_b},
        "defects": list(vote_ab.get("defects", [])) + list(vote_ba.get("defects", [])),
    }


# ---------------------------------------------------------------------------
# Budget-Capped Single-Shot Targeted Repair (`max_repairs = 1`)
# ---------------------------------------------------------------------------


def repair_once(
    ui_spec: Dict[str, Any],
    style_dna: Dict[str, Any],
    audit: CandidateAudit,
    brief: NormalizedBrief,
    *,
    repair_count: int = 0,
    max_repairs: int = 1,
) -> Tuple[Dict[str, Any], Dict[str, Any], List[str]]:
    """Apply at most ONE targeted local repair pass for severe localized issues (Section 8.3)."""
    if repair_count >= max_repairs:
        return ui_spec, style_dna, ["Repair budget exhausted (max_repairs reached); no further edits applied."]

    new_spec = copy.deepcopy(ui_spec)
    new_style = copy.deepcopy(style_dna)
    notes: List[str] = []

    codes = {iss.get("code"): iss for iss in audit.severe_localized_issues if isinstance(iss, dict)}

    # 1) Contrast repair
    if "LOW_CONTRAST" in codes or not audit.wcag_all_passed:
        pal = new_style["palette"]
        pal["text_primary"] = ensure_multi_bg_contrast(pal["text_primary"], [pal["bg_primary"], pal["bg_secondary"]], min_ratio=7.0)
        pal["text_secondary"] = ensure_multi_bg_contrast(pal["text_secondary"], [pal["bg_primary"], pal["bg_secondary"]], min_ratio=4.8)
        notes.append("Contrast repair: lifted text_primary/text_secondary luminance to satisfy WCAG >= 4.8:1.")

    # 2) Office-form flatness repair
    if "OFFICE_FORM_FLATNESS" in codes or audit.office_form_warning:
        hier = new_style.setdefault("hierarchy", {})
        vb = hier.setdefault("visual_budget", {})
        vb["boundary"] = min(float(vb.get("boundary", 0.3)), 0.16)
        vb["allow_borderless_subpanels"] = True
        hier["subpanel_border_scale"] = 0.18
        hier["subpanel_ink_scale"] = 0.0

        def _demote(node: Dict[str, Any], depth: int) -> None:
            if node.get("type") == "panel" and depth >= 2 and node.get("panel_style") == "section_card":
                node["panel_style"] = "frameless"
            for ch in node.get("children", []):
                if isinstance(ch, dict):
                    _demote(ch, depth + 1)

        _demote(new_spec.get("root", {}), 0)
        notes.append("Anti-form repair: reduced nested boundary budget and converted inner section_cards to frameless.")

    # 3) HUD occlusion repair
    if "HUD_HIGH_OCCLUSION" in codes:
        root = new_spec.get("root", {})
        if root.get("type") == "anchor_overlay":
            for it in root.get("items", []):
                for dim in ("width", "height"):
                    if isinstance(it.get(dim), dict) and "fixed" in it[dim]:
                        it[dim]["fixed"] = round(max(44.0, float(it[dim]["fixed"]) * 0.86), 1)
            notes.append("HUD low-occlusion repair: tightened anchor_overlay item sizes by 14% to widen open center playfield.")

    # 4) Relative border ink alignment (only when not prohibited by Tier 1 no_stroke!)
    if "BORDER_INK_MISMATCH" in codes and not brief.hard_constraints.get("no_stroke"):
        info = codes["BORDER_INK_MISMATCH"]
        rendered_ink = float(info.get("rendered", 0.0))
        ref_ink = float(info.get("reference", 0.0))
        geom = new_style["geometry"]
        if rendered_ink > ref_ink:
            geom["outer_border_width"] = round(max(1.0, float(geom.get("outer_border_width", 4.0)) * 0.72), 1)
            geom["ink_outline_width"] = round(max(0.0, float(geom.get("ink_outline_width", 2.0)) * 0.70), 1)
            notes.append("Border ink repair: thinned frame/ink stroke widths to align closer to reference border_ink_ratio.")
        else:
            geom["outer_border_width"] = round(min(9.0, float(geom.get("outer_border_width", 2.0)) * 1.35 + 1.0), 1)
            geom["ink_outline_width"] = round(min(4.8, float(geom.get("ink_outline_width", 1.0)) * 1.4 + 0.8), 1)
            notes.append("Border ink repair: strengthened outer frame/ink strokes to match reference stroke weight.")

    # 5) Localized text overflow width widening
    overflow_map = {
        iss["node_id"]: float(iss["needed_width"])
        for iss in audit.severe_localized_issues
        if isinstance(iss, dict) and iss.get("code") == "TEXT_OVERFLOW" and "node_id" in iss and "needed_width" in iss
    }
    if overflow_map:
        max_w = float(brief.viewport.width) * 0.45

        def _widen(node: Dict[str, Any]) -> None:
            nid = node.get("id")
            if nid in overflow_map and isinstance(node.get("layout"), dict):
                node["layout"]["width"] = {"fixed": round(min(max_w, overflow_map[nid]), 1)}
            for ch in node.get("children", []):
                if isinstance(ch, dict):
                    _widen(ch)
            for it in node.get("items", []):
                if isinstance(it, dict) and isinstance(it.get("node"), dict):
                    _widen(it["node"])
            for pn in node.get("panes", []):
                if isinstance(pn, dict) and isinstance(pn.get("node"), dict):
                    _widen(pn["node"])

        _widen(new_spec.get("root", {}))
        notes.append(f"Text overflow repair: widened {len(overflow_map)} fixed-width label/button/badge container(s).")

    return new_spec, new_style, notes


def lint_and_compare(
    candidates: List[LayoutCandidateSpec],
    compiled_pairs: List[Tuple[Dict[str, Any], Dict[str, Any]]],
    render_results: List[Optional[Dict[str, Any]]],
    ui_ir: UIIR,
    brief: NormalizedBrief,
    ref_evidence: Optional[ReferenceEvidence] = None,
    qa_dir: Optional[Path] = None,
    archetype_bias: Optional[Dict[str, float]] = None,
) -> QAReport:
    """Evaluate all candidates, verify structural distinctness, rank & generate Blind A/B boards."""
    distinct = compute_structural_distinctness(candidates)
    audits: List[CandidateAudit] = []

    for idx, cand in enumerate(candidates):
        spec_d, style_d = compiled_pairs[idx]
        rres = render_results[idx] if idx < len(render_results) else None
        aud = audit_candidate(cand, spec_d, style_d, ui_ir, brief, ref_evidence=ref_evidence, render_result=rres)
        if archetype_bias and cand.archetype in archetype_bias:
            # Gentle preference tie-breaker from Design Memory (never overrides hard gates!)
            aud.objective_rank_score = round(clamp(aud.objective_rank_score + archetype_bias[cand.archetype] * 4.0, 0.0, 100.0), 2)
        audits.append(aud)

    valid = [a for a in audits if a.passed_hard_gates]
    degraded = False
    if valid:
        ranked = sorted(valid, key=lambda a: a.objective_rank_score, reverse=True)
    else:
        degraded = True
        ranked = sorted(audits, key=lambda a: (a.content_conservation_pct, -a.hard_geometry_errors, a.objective_rank_score), reverse=True)

    winner = ranked[0]

    # Build Anonymized Blind A/B Comparison Boards for top 2 candidates (if rendered PNGs exist)
    blind_artifacts: Dict[str, Any] = {"generated": False, "reason": "fewer than 2 rendered PNG candidates"}
    if qa_dir is not None and len(ranked) >= 2:
        a0, a1 = ranked[0], ranked[1]
        if a0.preview_png and a1.preview_png:
            ref_img = brief.references[0].image if brief.references else None
            blind_artifacts = build_blind_compare_boards(
                a0.candidate_id, a0.preview_png, a1.candidate_id, a1.preview_png, qa_dir, reference_png=ref_img
            )

    remaining_risks: List[str] = []
    if degraded:
        remaining_risks.append("No candidate passed all hard gates cleanly; degraded to highest-conservation layout.")
    if not distinct["structurally_distinct"]:
        remaining_risks.append(f"Structural distinctness score ({distinct['overall_score']}) below target threshold.")
    if not blind_artifacts.get("generated"):
        remaining_risks.append("Blind A/B visual critic boards were not generated (render skipped or failed); visual aesthetics unverified.")
    if ref_evidence and ref_evidence.inferred:
        remaining_risks.append("StyleDNA was inferred without reference images; confirm visual direction with designer.")
    for iss in winner.geometry_issues:
        remaining_risks.append(f"Selected candidate warning: {iss}")

    critic_placeholder = {
        "status": "awaiting_independent_visual_critic" if blind_artifacts.get("generated") else "layer1_objective_only",
        "note": (
            "Objective Layer-1 prefilter selected top candidate; run an independent Visual Critic on "
            "blind_compare_AB.png and blind_compare_BA.png to record 5-dimension subjective scores."
        ),
        "dimensions": {
            "reference_fidelity": None,
            "hierarchy": None,
            "composition": None,
            "coherence": None,
            "context_fit": None,
        },
        "objective_signals": {
            "color_emd_to_reference": winner.color_emd_to_reference,
            "border_ink_delta": winner.border_ink_delta,
            "visual_weight_variance": winner.visual_weight_variance,
            "open_viewport_ratio": winner.open_viewport_ratio,
            "wcag_min_ratio": winner.wcag_min_ratio,
            "rust_lint_score": winner.rust_lint_score,
        },
    }

    return QAReport(
        selected_candidate_id=winner.candidate_id,
        selected_variant_index=winner.variant_index,
        degraded=degraded,
        repair_performed=False,
        repair_notes=[],
        structural_distinctness_score=distinct["overall_score"],
        structurally_distinct=distinct["structurally_distinct"],
        pairwise_distinctness=distinct["pairwise"],
        candidate_audits=audits,
        blind_compare_artifacts=blind_artifacts,
        critic_evaluation=critic_placeholder,
        remaining_risks=remaining_risks,
    )
