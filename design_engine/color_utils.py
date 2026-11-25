"""Color science & WCAG 2.1 contrast utilities for AgentUI Design Engine.

Zero hardcoded style assumptions: all helpers operate mathematically on sRGB/LAB
luminance, chroma, hue, and WCAG contrast ratios.
"""

from __future__ import annotations

import colorsys
import math
from typing import Iterable, Tuple

RGB = Tuple[int, int, int]


def clamp(val: float, lo: float, hi: float) -> float:
    return max(lo, min(hi, val))


def hex_to_rgb(hex_color: str) -> RGB:
    s = hex_color.strip().lstrip("#")
    if len(s) == 3:
        s = "".join(c * 2 for c in s)
    if len(s) >= 6:
        return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16))
    return (128, 128, 128)


def rgb_to_hex(rgb: Iterable[float]) -> str:
    r, g, b = [int(round(clamp(float(c), 0.0, 255.0))) for c in list(rgb)[:3]]
    return f"#{r:02X}{g:02X}{b:02X}"


def relative_luminance(rgb: RGB) -> float:
    """WCAG 2.1 relative luminance in [0.0, 1.0]."""
    def _lin(c: int) -> float:
        s = c / 255.0
        return s / 12.92 if s <= 0.03928 else ((s + 0.055) / 1.055) ** 2.4

    r, g, b = rgb
    return 0.2126 * _lin(r) + 0.7152 * _lin(g) + 0.0722 * _lin(b)


def contrast_ratio(hex_a: str, hex_b: str) -> float:
    """WCAG 2.1 contrast ratio in [1.0, 21.0]."""
    la = relative_luminance(hex_to_rgb(hex_a))
    lb = relative_luminance(hex_to_rgb(hex_b))
    hi, lo = (la, lb) if la >= lb else (lb, la)
    return (hi + 0.05) / (lo + 0.05)


def rgb_to_hsv_deg(rgb: RGB) -> Tuple[float, float, float]:
    """Return (hue_deg [0..360), sat [0..1], val [0..1])."""
    h, s, v = colorsys.rgb_to_hsv(rgb[0] / 255.0, rgb[1] / 255.0, rgb[2] / 255.0)
    return (h * 360.0, s, v)


def hsv_deg_to_rgb(h_deg: float, s: float, v: float) -> RGB:
    r, g, b = colorsys.hsv_to_rgb((h_deg % 360.0) / 360.0, clamp(s, 0.0, 1.0), clamp(v, 0.0, 1.0))
    return (int(round(r * 255)), int(round(g * 255)), int(round(b * 255)))


def mix_hex(hex_a: str, hex_b: str, t: float) -> str:
    """Linear RGB blend of hex_a -> hex_b by factor t in [0, 1]."""
    t = clamp(t, 0.0, 1.0)
    ra, ga, ba = hex_to_rgb(hex_a)
    rb, gb, bb = hex_to_rgb(hex_b)
    return rgb_to_hex((
        ra * (1.0 - t) + rb * t,
        ga * (1.0 - t) + gb * t,
        ba * (1.0 - t) + bb * t,
    ))


def shift_luminance(hex_color: str, delta_v: float, delta_s: float = 0.0) -> str:
    h, s, v = rgb_to_hsv_deg(hex_to_rgb(hex_color))
    return rgb_to_hex(hsv_deg_to_rgb(h, clamp(s + delta_s, 0.0, 1.0), clamp(v + delta_v, 0.0, 1.0)))


def hue_distance_deg(h1: float, h2: float) -> float:
    d = abs((h1 - h2) % 360.0)
    return min(d, 360.0 - d)


def ensure_wcag_contrast(
    fg_hex: str,
    bg_hex: str,
    min_ratio: float = 4.5,
    prefer_dark: bool | None = None,
) -> str:
    """Adjust `fg_hex` lightness along its hue until contrast vs `bg_hex` >= `min_ratio`."""
    if contrast_ratio(fg_hex, bg_hex) >= min_ratio:
        return fg_hex.upper()

    bg_lum = relative_luminance(hex_to_rgb(bg_hex))
    if prefer_dark is None:
        go_dark = bg_lum > 0.35
    else:
        go_dark = prefer_dark

    h, s, v = rgb_to_hsv_deg(hex_to_rgb(fg_hex))
    best_hex = fg_hex.upper()
    best_ratio = contrast_ratio(best_hex, bg_hex)

    # Try stepping toward dark or light while keeping slight chromatic tint
    directions = [go_dark, not go_dark]
    for dark_dir in directions:
        target_v = 0.04 if dark_dir else 0.98
        target_s = min(s, 0.25 if dark_dir else 0.14)
        for step in range(1, 25):
            t = step / 24.0
            cand = rgb_to_hex(hsv_deg_to_rgb(
                h,
                s * (1.0 - t) + target_s * t,
                v * (1.0 - t) + target_v * t,
            ))
            cr = contrast_ratio(cand, bg_hex)
            if cr > best_ratio:
                best_ratio = cr
                best_hex = cand
            if cr >= min_ratio:
                return cand

    # Ultimate deterministic fallback
    cr_black = contrast_ratio("#111318", bg_hex)
    cr_white = contrast_ratio("#F8FAFC", bg_hex)
    return "#111318" if cr_black >= cr_white else "#F8FAFC"


def ensure_multi_bg_contrast(
    fg_hex: str,
    bg_hexes: list[str],
    min_ratio: float = 4.5,
) -> str:
    """Find a readable foreground color meeting contrast against all supplied backgrounds."""
    if all(contrast_ratio(fg_hex, bg) >= min_ratio for bg in bg_hexes):
        return fg_hex.upper()

    avg_lum = sum(relative_luminance(hex_to_rgb(bg)) for bg in bg_hexes) / max(1, len(bg_hexes))
    go_dark = avg_lum > 0.35
    h, s, v = rgb_to_hsv_deg(hex_to_rgb(fg_hex))

    best_hex = fg_hex.upper()
    best_min_cr = min(contrast_ratio(best_hex, bg) for bg in bg_hexes)

    for dark_dir in (go_dark, not go_dark):
        target_v = 0.04 if dark_dir else 0.98
        target_s = min(s, 0.22 if dark_dir else 0.12)
        for step in range(1, 25):
            t = step / 24.0
            cand = rgb_to_hex(hsv_deg_to_rgb(
                h,
                s * (1.0 - t) + target_s * t,
                v * (1.0 - t) + target_v * t,
            ))
            min_cr = min(contrast_ratio(cand, bg) for bg in bg_hexes)
            if min_cr > best_min_cr:
                best_min_cr = min_cr
                best_hex = cand
            if min_cr >= min_ratio:
                return cand

    return best_hex


def rgb_to_lab_approx(rgb: RGB) -> Tuple[float, float, float]:
    """Approximate CIE L*a*b* (L in 0..100, a/b in -128..127) without requiring cv2."""
    def _lin(c: int) -> float:
        s = c / 255.0
        return s / 12.92 if s <= 0.04045 else ((s + 0.055) / 1.055) ** 2.4

    r, g, b = _lin(rgb[0]), _lin(rgb[1]), _lin(rgb[2])
    # D65 XYZ
    x = (r * 0.4124564 + g * 0.3575761 + b * 0.1804375) / 0.95047
    y = (r * 0.2126729 + g * 0.7151522 + b * 0.0721750) / 1.00000
    z = (r * 0.0193339 + g * 0.1191920 + b * 0.9503041) / 1.08883

    def _f(t: float) -> float:
        return t ** (1.0 / 3.0) if t > 0.008856 else (7.787 * t) + (16.0 / 116.0)

    fx, fy, fz = _f(x), _f(y), _f(z)
    L = 116.0 * fy - 16.0
    a = 500.0 * (fx - fy)
    b_val = 200.0 * (fy - fz)
    return (L, a, b_val)


def lab_delta_e(hex_a: str, hex_b: str) -> float:
    la, aa, ba = rgb_to_lab_approx(hex_to_rgb(hex_a))
    lb, ab, bb = rgb_to_lab_approx(hex_to_rgb(hex_b))
    return math.sqrt((la - lb) ** 2 + (aa - ab) ** 2 + (ba - bb) ** 2)
