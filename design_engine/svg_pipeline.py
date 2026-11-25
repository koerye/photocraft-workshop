"""Modular SVG authoring, Safe Subset validation, composition, SSIM self-check,
Mode 1 -> Mode 2 StyleDNA v4 harvesting, and `craft-studio svg` CLI wrappers.
"""

from __future__ import annotations

import copy
import json
import math
import re
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional, Set, Tuple

import cv2
import numpy as np
from PIL import Image

from .quality_gate import resolve_craft_studio_bin


SVG_NS = "http://www.w3.org/2000/svg"
XLINK_NS = "http://www.w3.org/1999/xlink"
XML_NS = "http://www.w3.org/XML/1998/namespace"

ET.register_namespace("", SVG_NS)
ET.register_namespace("xlink", XLINK_NS)

DEFAULT_MAX_SVG_BYTES = 16384  # 16 KB Safe Subset cap for skins, ornaments, icons

FORBIDDEN_TAGS: Set[str] = {
    "foreignobject",
    "script",
    "iframe",
    "object",
    "embed",
    "audio",
    "video",
    "animate",
    "animatetransform",
    "animatemotion",
    "set",
}

ALLOWED_STATIC_PLACEHOLDERS: Set[str] = {
    "w",
    "h",
    "w/2",
    "h/2",
    "r",
    "bg",
    "bg2",
    "ink",
    "accent",
    "accent2",
    "bevel",
    "shadow",
}

_OFFSET_PLACEHOLDER_RE = re.compile(r"^(w|h)-(\d+(?:\.\d+)?)$")
_PLACEHOLDER_TOKEN_RE = re.compile(r"\{\{([^{}]+)\}\}")
_URL_FUNC_RE = re.compile(r"url\(\s*['\"]?([^)'\"]+)['\"]?\s*\)", re.IGNORECASE)
_EXTERNAL_SCHEME_RE = re.compile(
    r"^\s*(?:https?:|file:|ftp:|javascript:|data:|//)", re.IGNORECASE
)
_CALC_RE = re.compile(r"\bcalc\s*\(", re.IGNORECASE)
_IMPORT_RE = re.compile(r"@import\b", re.IGNORECASE)


def _local_tag(tag: str) -> str:
    if "}" in tag:
        return tag.split("}", 1)[1]
    return tag


def _norm_path(p: str | Path) -> str:
    return str(Path(p).resolve()).replace("\\", "/")


def _format_num(val: float) -> str:
    if abs(val - round(val)) < 1e-6:
        return str(int(round(val)))
    return f"{val:.3f}".rstrip("0").rstrip(".")


# ---------------------------------------------------------------------------
# 1. Parametric Template Substitution & Safe Subset Static Validator
# ---------------------------------------------------------------------------


def substitute_svg_template(
    svg_text: str,
    params: Optional[Dict[str, Any]] = None,
) -> str:
    """Substitute locked Rust v4 parametric skin placeholders into an SVG string.

    Supported placeholders:
      {{w}}, {{h}}, {{w-N}}, {{h-N}}, {{w/2}}, {{h/2}}, {{r}},
      {{bg}}, {{bg2}}, {{ink}}, {{accent}}, {{accent2}}, {{bevel}}, {{shadow}}
    """
    defaults: Dict[str, Any] = {
        "w": 320.0,
        "h": 64.0,
        "r": 24.0,
        "bg": "#FFF8EA",
        "bg2": "#F6E5C6",
        "ink": "#5C3820",
        "accent": "#FFC838",
        "accent2": "#1487A8",
        "bevel": "#FFFDF6",
        "shadow": "#5C3820",
    }
    if params:
        defaults.update(params)

    w_val = float(defaults["w"])
    h_val = float(defaults["h"])
    r_val = float(defaults["r"])

    def _replace(match: re.Match[str]) -> str:
        token = match.group(1).strip()
        if token == "w":
            return _format_num(w_val)
        if token == "h":
            return _format_num(h_val)
        if token == "w/2":
            return _format_num(w_val * 0.5)
        if token == "h/2":
            return _format_num(h_val * 0.5)
        if token == "r":
            return _format_num(r_val)
        if token in ("bg", "bg2", "ink", "accent", "accent2", "bevel", "shadow"):
            return str(defaults[token])
        m_off = _OFFSET_PLACEHOLDER_RE.match(token)
        if m_off:
            axis = m_off.group(1)
            delta = float(m_off.group(2))
            base = w_val if axis == "w" else h_val
            return _format_num(max(0.0, base - delta))
        return match.group(0)

    return _PLACEHOLDER_TOKEN_RE.sub(_replace, svg_text)


def _is_valid_placeholder(token: str) -> bool:
    t = token.strip()
    return t in ALLOWED_STATIC_PLACEHOLDERS or bool(_OFFSET_PLACEHOLDER_RE.match(t))


def validate_svg_safe_subset(
    svg_text: str,
    *,
    max_bytes: int = DEFAULT_MAX_SVG_BYTES,
    allow_placeholders: bool = False,
) -> Dict[str, Any]:
    """Fast static SVG Safe Subset validator matching the Rust `craft-studio svg` rules.

    Checks:
    - UTF-8 byte size <= `max_bytes`
    - Valid XML with root `<svg>` and valid numeric `viewBox`
    - No `<foreignObject>`, `<script>`, or other forbidden elements
    - No `calc()` expressions, `@import`, or `on*` event handlers
    - No external URLs (`http://`, `https://`, `file://`, `data:`, etc.)
    - Parametric placeholders strictly within the locked v4 grammar (when enabled)
    - All internal `url(#id)` references resolve to defined `id` attributes
    """
    errors: List[str] = []
    warnings: List[str] = []

    raw_bytes = svg_text.encode("utf-8")
    byte_size = len(raw_bytes)
    if byte_size == 0:
        errors.append("SVG input is empty")
    if byte_size > max_bytes:
        errors.append(f"SVG byte size {byte_size} exceeds safe-subset limit {max_bytes}")

    # Check placeholders before XML parse
    found_placeholders = [m.group(1).strip() for m in _PLACEHOLDER_TOKEN_RE.finditer(svg_text)]
    if found_placeholders:
        if not allow_placeholders:
            errors.append(
                f"Unexpected template placeholders in static SVG: {sorted(set(found_placeholders))}"
            )
        else:
            invalid_ph = sorted({p for p in found_placeholders if not _is_valid_placeholder(p)})
            if invalid_ph:
                errors.append(f"Unsupported parametric placeholders: {invalid_ph}")

    # Raw text checks for calc() and @import
    if _CALC_RE.search(svg_text):
        errors.append("Forbidden CSS calc() expression found in SVG")
    if _IMPORT_RE.search(svg_text):
        errors.append("Forbidden @import directive found in SVG")

    parse_source = (
        substitute_svg_template(svg_text) if (allow_placeholders and found_placeholders) else svg_text
    )

    view_box: Optional[List[float]] = None
    defined_ids: Set[str] = set()
    referenced_ids: Set[str] = set()

    try:
        root = ET.fromstring(parse_source)
    except ET.ParseError as exc:
        errors.append(f"XML parse error: {exc}")
        return {
            "valid": False,
            "byte_size": byte_size,
            "max_bytes": max_bytes,
            "view_box": None,
            "placeholders": sorted(set(found_placeholders)),
            "defined_ids": [],
            "referenced_ids": [],
            "errors": errors,
            "warnings": warnings,
        }

    if _local_tag(root.tag).lower() != "svg":
        errors.append(f"Root element must be <svg>, got <{_local_tag(root.tag)}>")

    # Validate viewBox
    vb_raw = root.attrib.get("viewBox") or root.attrib.get("viewbox")
    if not vb_raw:
        errors.append("Missing required viewBox attribute on <svg>")
    else:
        parts = [p for p in re.split(r"[\s,]+", vb_raw.strip()) if p]
        if len(parts) != 4:
            errors.append(f"Invalid viewBox `{vb_raw}` (expected 4 numbers)")
        else:
            try:
                nums = [float(x) for x in parts]
                if not all(math.isfinite(n) for n in nums) or nums[2] <= 0.0 or nums[3] <= 0.0:
                    errors.append(f"viewBox width/height must be positive finite numbers: `{vb_raw}`")
                else:
                    view_box = nums
            except ValueError:
                errors.append(f"Non-numeric viewBox `{vb_raw}`")

    # Traverse tree for forbidden tags, attributes, external URLs, and ID integrity
    for elem in root.iter():
        tag_l = _local_tag(elem.tag).lower()
        if tag_l in FORBIDDEN_TAGS:
            errors.append(f"Forbidden SVG element <{_local_tag(elem.tag)}>")

        elem_id = elem.attrib.get("id")
        if elem_id:
            if elem_id in defined_ids:
                warnings.append(f"Duplicate id `{elem_id}` in SVG")
            defined_ids.add(elem_id)

        if tag_l == "style" and elem.text:
            if _CALC_RE.search(elem.text):
                errors.append("Forbidden calc() inside <style>")
            if _IMPORT_RE.search(elem.text):
                errors.append("Forbidden @import inside <style>")
            for u in _URL_FUNC_RE.findall(elem.text):
                if _EXTERNAL_SCHEME_RE.match(u):
                    errors.append(f"Forbidden external URL in <style>: `{u}`")
                elif u.startswith("#"):
                    referenced_ids.add(u[1:])

        for attr_key, attr_val in elem.attrib.items():
            attr_local = _local_tag(attr_key).lower()
            if attr_local.startswith("on"):
                errors.append(f"Forbidden event handler attribute `{attr_local}` on <{tag_l}>")
            if _CALC_RE.search(attr_val):
                errors.append(f"Forbidden calc() in attribute `{attr_local}` on <{tag_l}>")

            # Check href / xlink:href / src
            if attr_local in ("href", "src"):
                v_strip = attr_val.strip()
                if _EXTERNAL_SCHEME_RE.match(v_strip):
                    errors.append(f"Forbidden external URL in `{attr_local}`: `{v_strip}`")
                elif v_strip.startswith("#"):
                    referenced_ids.add(v_strip[1:])
                elif v_strip and not v_strip.startswith("#"):
                    errors.append(f"Disallowed non-fragment `{attr_local}` reference: `{v_strip}`")

            # Check url(...) inside presentation / style attributes
            for u in _URL_FUNC_RE.findall(attr_val):
                u_strip = u.strip()
                if _EXTERNAL_SCHEME_RE.match(u_strip):
                    errors.append(f"Forbidden external URL in `{attr_local}`: `{u_strip}`")
                elif u_strip.startswith("#"):
                    referenced_ids.add(u_strip[1:])
                elif u_strip:
                    errors.append(f"Disallowed external/relative url() in `{attr_local}`: `{u_strip}`")

    missing_ids = sorted(referenced_ids - defined_ids)
    if missing_ids:
        errors.append(f"Unresolved internal url(#id) / href references: {missing_ids}")

    return {
        "valid": len(errors) == 0,
        "byte_size": byte_size,
        "max_bytes": max_bytes,
        "view_box": view_box,
        "placeholders": sorted(set(found_placeholders)),
        "defined_ids": sorted(defined_ids),
        "referenced_ids": sorted(referenced_ids),
        "errors": errors,
        "warnings": warnings,
    }


def validate_svg_file(
    svg_path: str | Path,
    *,
    max_bytes: int = DEFAULT_MAX_SVG_BYTES,
    allow_placeholders: bool = False,
) -> Dict[str, Any]:
    """Load an SVG file from disk and validate it with `validate_svg_safe_subset`."""
    p = Path(svg_path)
    text = p.read_text(encoding="utf-8")
    res = validate_svg_safe_subset(text, max_bytes=max_bytes, allow_placeholders=allow_placeholders)
    res["path"] = _norm_path(p)
    return res


# ---------------------------------------------------------------------------
# 2. Modular SVG Composition (Mode 1 Multi-Part HUD Assembly)
# ---------------------------------------------------------------------------


def _canonical_xml(elem: ET.Element) -> str:
    raw = ET.tostring(elem, encoding="unicode")
    return re.sub(r"\s+", " ", raw).strip()


def _remap_ids_in_subtree(elem: ET.Element, id_map: Dict[str, str]) -> None:
    if not id_map:
        return
    for node in elem.iter():
        cur_id = node.attrib.get("id")
        if cur_id and cur_id in id_map:
            node.attrib["id"] = id_map[cur_id]
        for k, v in list(node.attrib.items()):
            new_v = v
            for old_id, new_id in id_map.items():
                if f"url(#{old_id})" in new_v:
                    new_v = new_v.replace(f"url(#{old_id})", f"url(#{new_id})")
                if _local_tag(k).lower() == "href" and new_v.strip() == f"#{old_id}":
                    new_v = f"#{new_id}"
            if new_v != v:
                node.attrib[k] = new_v


def compose_modular_svg(
    parts_manifest_path: str | Path,
    out_svg_path: str | Path,
) -> Path:
    """Compose Mode-1 modular partial SVGs with deduplicated `<defs>` into one master SVG.

    Manifest schema (`mode1_manifest.json`):
    ```json
    {
      "name": "cozy_island_hud_mode1",
      "width": 1024,
      "height": 409,
      "viewBox": "0 0 1024 409",
      "parts": [
        {"id": "01_top_left_status", "path": "01_top_left_status.svg", "x": 0, "y": 0, "scale": 1.0, "opacity": 1.0}
      ]
    }
    ```
    """
    manifest_p = Path(parts_manifest_path)
    manifest = json.loads(manifest_p.read_text(encoding="utf-8"))
    base_dir = manifest_p.parent

    width = manifest.get("width", 1024)
    height = manifest.get("height", 409)
    view_box = manifest.get("viewBox") or f"0 0 {width} {height}"

    master = ET.Element(
        f"{{{SVG_NS}}}svg",
        {
            "viewBox": str(view_box),
            "width": str(width),
            "height": str(height),
        },
    )
    master_defs = ET.SubElement(master, f"{{{SVG_NS}}}defs")

    seen_def_xml: Dict[str, str] = {}
    seen_styles: List[str] = []
    seen_style_set: Set[str] = set()

    for idx, part in enumerate(manifest.get("parts", [])):
        if part.get("visible", True) is False:
            continue
        raw_part_path = Path(part["path"])
        part_path = raw_part_path if raw_part_path.is_absolute() else (base_dir / raw_part_path)
        part_root = ET.fromstring(part_path.read_text(encoding="utf-8"))

        # Deduplicate <defs>; remap conflicting same-id defs with distinct content
        id_remap: Dict[str, str] = {}
        part_defs_to_add: List[ET.Element] = []

        for child in list(part_root):
            if _local_tag(child.tag).lower() != "defs":
                continue
            for def_elem in list(child):
                d_tag = _local_tag(def_elem.tag).lower()
                if d_tag == "style":
                    css_text = (def_elem.text or "").strip()
                    if css_text:
                        # Deduplicate individual CSS rule blocks
                        for block in re.findall(r"[^{}]+\{[^{}]*\}", css_text):
                            norm_b = re.sub(r"\s+", " ", block).strip()
                            if norm_b and norm_b not in seen_style_set:
                                seen_style_set.add(norm_b)
                                seen_styles.append(block.strip())
                    continue

                def_copy = copy.deepcopy(def_elem)
                def_id = def_copy.attrib.get("id")
                canon = _canonical_xml(def_copy)
                if def_id:
                    if def_id in seen_def_xml:
                        if seen_def_xml[def_id] == canon:
                            continue  # Exact duplicate -> deduplicated!
                        new_id = f"{def_id}_p{idx}"
                        id_remap[def_id] = new_id
                        def_copy.attrib["id"] = new_id
                        seen_def_xml[new_id] = _canonical_xml(def_copy)
                        part_defs_to_add.append(def_copy)
                    else:
                        seen_def_xml[def_id] = canon
                        part_defs_to_add.append(def_copy)
                else:
                    part_defs_to_add.append(def_copy)

        for d in part_defs_to_add:
            _remap_ids_in_subtree(d, id_remap)
            master_defs.append(d)

        # Append body elements
        tx = float(part.get("x", 0.0))
        ty = float(part.get("y", 0.0))
        sc = float(part.get("scale", 1.0))
        op = float(part.get("opacity", 1.0))
        needs_wrapper = (
            abs(tx) > 1e-6 or abs(ty) > 1e-6 or abs(sc - 1.0) > 1e-6 or abs(op - 1.0) > 1e-6
        )

        body_nodes = [
            copy.deepcopy(ch)
            for ch in list(part_root)
            if _local_tag(ch.tag).lower() != "defs"
        ]
        for bn in body_nodes:
            _remap_ids_in_subtree(bn, id_remap)

        if needs_wrapper:
            wrapper_attrib: Dict[str, str] = {}
            if part.get("id"):
                wrapper_attrib["id"] = f"part-{part['id']}"
            transforms: List[str] = []
            if abs(tx) > 1e-6 or abs(ty) > 1e-6:
                transforms.append(f"translate({_format_num(tx)}, {_format_num(ty)})")
            if abs(sc - 1.0) > 1e-6:
                transforms.append(f"scale({_format_num(sc)})")
            if transforms:
                wrapper_attrib["transform"] = " ".join(transforms)
            if abs(op - 1.0) > 1e-6:
                wrapper_attrib["opacity"] = _format_num(op)
            wrapper = ET.SubElement(master, f"{{{SVG_NS}}}g", wrapper_attrib)
            for bn in body_nodes:
                wrapper.append(bn)
        else:
            for bn in body_nodes:
                master.append(bn)

    if seen_styles:
        style_el = ET.SubElement(master_defs, f"{{{SVG_NS}}}style")
        style_el.text = "\n" + "\n".join(seen_styles) + "\n"

    ET.indent(master, space="  ")
    out_p = Path(out_svg_path)
    out_p.parent.mkdir(parents=True, exist_ok=True)
    xml_str = ET.tostring(master, encoding="unicode")
    out_p.write_text(xml_str + "\n", encoding="utf-8")
    return out_p


# ---------------------------------------------------------------------------
# 3. Visual Self-Check Metric: Windowed SSIM + MAE + RMSE + PSNR
# ---------------------------------------------------------------------------


def compute_image_ssim(
    img_a_path: str | Path,
    img_b_path: str | Path,
) -> Dict[str, Any]:
    """Compute Wang et al. (2004) windowed SSIM, MAE, RMSE, and PSNR between two images."""
    im_a = Image.open(img_a_path).convert("RGB")
    im_b = Image.open(img_b_path).convert("RGB")
    size_a = [im_a.width, im_a.height]
    size_b = [im_b.width, im_b.height]
    resized = False

    if im_b.size != im_a.size:
        im_b = im_b.resize(im_a.size, Image.Resampling.LANCZOS)
        resized = True

    arr_a = np.asarray(im_a, dtype=np.float64)
    arr_b = np.asarray(im_b, dtype=np.float64)

    diff = arr_a - arr_b
    mae = float(np.mean(np.abs(diff)))
    mse = float(np.mean(diff * diff))
    rmse = float(math.sqrt(mse))
    psnr = 100.0 if mse <= 1e-12 else float(20.0 * math.log10(255.0 / rmse))

    # Windowed SSIM per RGB channel (11x11 Gaussian, sigma=1.5; clamped for tiny images)
    h, w = arr_a.shape[:2]
    ksize = min(11, h if h % 2 == 1 else max(1, h - 1), w if w % 2 == 1 else max(1, w - 1))
    c1 = (0.01 * 255.0) ** 2
    c2 = (0.03 * 255.0) ** 2

    channel_ssims: List[float] = []
    for ch in range(3):
        a = arr_a[:, :, ch]
        b = arr_b[:, :, ch]
        if ksize >= 3:
            mu_a = cv2.GaussianBlur(a, (ksize, ksize), 1.5)
            mu_b = cv2.GaussianBlur(b, (ksize, ksize), 1.5)
            mu_a2 = mu_a * mu_a
            mu_b2 = mu_b * mu_b
            mu_ab = mu_a * mu_b
            sigma_a2 = np.maximum(0.0, cv2.GaussianBlur(a * a, (ksize, ksize), 1.5) - mu_a2)
            sigma_b2 = np.maximum(0.0, cv2.GaussianBlur(b * b, (ksize, ksize), 1.5) - mu_b2)
            sigma_ab = cv2.GaussianBlur(a * b, (ksize, ksize), 1.5) - mu_ab
            num = (2.0 * mu_ab + c1) * (2.0 * sigma_ab + c2)
            den = (mu_a2 + mu_b2 + c1) * (sigma_a2 + sigma_b2 + c2)
            ssim_map = num / np.maximum(den, 1e-12)
            channel_ssims.append(float(np.mean(ssim_map)))
        else:
            mu_a = float(np.mean(a))
            mu_b = float(np.mean(b))
            va = float(np.var(a))
            vb = float(np.var(b))
            cov = float(np.mean((a - mu_a) * (b - mu_b)))
            num = (2.0 * mu_a * mu_b + c1) * (2.0 * cov + c2)
            den = (mu_a * mu_a + mu_b * mu_b + c1) * (va + vb + c2)
            channel_ssims.append(float(num / max(den, 1e-12)))

    ssim_val = float(np.clip(np.mean(channel_ssims), -1.0, 1.0))
    return {
        "ssim": round(ssim_val, 6),
        "mae": round(mae, 4),
        "mae_norm": round(mae / 255.0, 6),
        "rmse": round(rmse, 4),
        "psnr": round(psnr, 4),
        "size_a": size_a,
        "size_b": size_b,
        "resized": resized,
    }


# ---------------------------------------------------------------------------
# 4. Mode 1 -> Mode 2 Automatic SVG Asset Kit Harvesting into StyleDNA v4
# ---------------------------------------------------------------------------


def harvest_svg_kit_to_styledna(
    svg_kit_dir: str | Path,
    base_style_dict: Dict[str, Any],
    hybrid_portrait_png: Optional[str | Path] = None,
) -> Dict[str, Any]:
    """Harvest validated modular SVG icons/skins/ornaments into a StyleDNA v4 dict.

    - Validates all `icons/*.svg`, `ornaments/*.svg`, and parametric `skins/*.svg`.
    - Binds every `icons/*.svg` into `asset_kit.icon_stamps[stem]`.
    - Preserves existing modal corner ornaments (`corner_tl..br`) from `base_style_dict`.
    - Keeps painterly `hybrid_portrait_png` as default `"avatar_island_girl"` while also
      exposing `"avatar_island_girl_vector"` as a pure-vector SVG toggle.
    """
    kit_dir = Path(svg_kit_dir)
    if not kit_dir.is_dir():
        raise FileNotFoundError(f"svg_kit_dir does not exist: {kit_dir}")

    style = copy.deepcopy(base_style_dict)

    # Ensure visual_budget lives cleanly under hierarchy (Rust StyleDNA schema)
    hierarchy = style.setdefault("hierarchy", {})
    if "visual_budget" in style and isinstance(style["visual_budget"], dict):
        hierarchy.setdefault("visual_budget", copy.deepcopy(style.pop("visual_budget")))

    asset_kit = style.setdefault("asset_kit", {})
    icon_stamps = asset_kit.setdefault("icon_stamps", {})

    # 1) Validate parametric skins
    skins_dir = kit_dir / "skins"
    if skins_dir.is_dir():
        for skin_svg in sorted(skins_dir.glob("*.svg")):
            rep = validate_svg_file(skin_svg, allow_placeholders=True)
            if not rep["valid"]:
                raise ValueError(f"Invalid skin SVG {skin_svg.name}: {rep['errors']}")

    # 2) Validate ornaments (and expose quest_collapse_chevron if present)
    ornaments_dir = kit_dir / "ornaments"
    if ornaments_dir.is_dir():
        for orn_svg in sorted(ornaments_dir.glob("*.svg")):
            rep = validate_svg_file(orn_svg, allow_placeholders=False)
            if not rep["valid"]:
                raise ValueError(f"Invalid ornament SVG {orn_svg.name}: {rep['errors']}")
            if orn_svg.stem == "quest_collapse_chevron":
                icon_stamps["quest_collapse_chevron"] = {
                    "path": _norm_path(orn_svg),
                    "anchor": "center_fill",
                    "offset": [0.0, 0.0],
                    "scale": 1.12,
                    "opacity": 1.0,
                }

    # 3) Validate & bind every modular vector icon SVG
    icons_dir = kit_dir / "icons"
    if icons_dir.is_dir():
        for icon_svg in sorted(icons_dir.glob("*.svg")):
            rep = validate_svg_file(icon_svg, allow_placeholders=False)
            if not rep["valid"]:
                raise ValueError(f"Invalid icon SVG {icon_svg.name}: {rep['errors']}")
            stem = icon_svg.stem
            scale = 1.16 if stem == "avatar_island_girl_vector" else 1.06
            icon_stamps[stem] = {
                "path": _norm_path(icon_svg),
                "anchor": "center_fill",
                "offset": [0.0, 0.0],
                "scale": scale,
                "opacity": 1.0,
            }

    # 4) Hybrid portrait binding: keep painterly PNG as default when supplied
    if hybrid_portrait_png is not None:
        hp = Path(hybrid_portrait_png)
        if not hp.is_file():
            raise FileNotFoundError(f"hybrid_portrait_png not found: {hp}")
        icon_stamps["avatar_island_girl"] = {
            "path": _norm_path(hp),
            "anchor": "center_fill",
            "offset": [0.0, 0.0],
            "scale": 1.16,
            "opacity": 1.0,
        }
    elif "avatar_island_girl" not in icon_stamps and "avatar_island_girl_vector" in icon_stamps:
        icon_stamps["avatar_island_girl"] = copy.deepcopy(icon_stamps["avatar_island_girl_vector"])

    return style


# ---------------------------------------------------------------------------
# 5. Modular SVG Fragment Extraction Helpers (Master SVG -> Self-Contained SVGs)
# ---------------------------------------------------------------------------


def extract_svg_from_html(html_path: str | Path, out_svg_path: str | Path) -> Path:
    """Extract the clean `<svg ...>...</svg>` block from an HTML preview file."""
    html_text = Path(html_path).read_text(encoding="utf-8")
    m = re.search(r"<svg\b[\s\S]*?</svg>", html_text, re.IGNORECASE)
    if not m:
        raise ValueError(f"No <svg>...</svg> element found in {html_path}")
    svg_text = m.group(0).strip() + "\n"
    # Verify XML parses cleanly
    ET.fromstring(svg_text)
    out_p = Path(out_svg_path)
    out_p.parent.mkdir(parents=True, exist_ok=True)
    out_p.write_text(svg_text, encoding="utf-8")
    return out_p


def _collect_referenced_ids(elements: Iterable[ET.Element]) -> Set[str]:
    refs: Set[str] = set()
    for root in elements:
        for node in root.iter():
            for k, v in node.attrib.items():
                for u in _URL_FUNC_RE.findall(v):
                    if u.startswith("#"):
                        refs.add(u[1:])
                if _local_tag(k).lower() == "href" and v.strip().startswith("#"):
                    refs.add(v.strip()[1:])
    return refs


def _collect_used_classes(elements: Iterable[ET.Element]) -> Set[str]:
    classes: Set[str] = set()
    for root in elements:
        for node in root.iter():
            cls = node.attrib.get("class")
            if cls:
                for token in cls.split():
                    classes.add(token.strip())
    return classes


def build_standalone_svg(
    master_root: ET.Element,
    body_elements: List[ET.Element],
    *,
    view_box: Tuple[float, float, float, float],
    width: Optional[float] = None,
    height: Optional[float] = None,
    wrap_transform: Optional[str] = None,
    extra_defs: Optional[List[ET.Element]] = None,
) -> str:
    """Package extracted element(s) with ONLY their transitively referenced `<defs>` into a standalone SVG."""
    vx, vy, vw, vh = view_box
    w_out = width if width is not None else vw
    h_out = height if height is not None else vh

    svg = ET.Element(
        f"{{{SVG_NS}}}svg",
        {
            "viewBox": f"{_format_num(vx)} {_format_num(vy)} {_format_num(vw)} {_format_num(vh)}",
            "width": _format_num(w_out),
            "height": _format_num(h_out),
        },
    )

    # Index master <defs> by id & preserve original order
    master_def_list: List[ET.Element] = []
    master_def_by_id: Dict[str, ET.Element] = {}
    master_style_blocks: List[str] = []
    for ch in list(master_root):
        if _local_tag(ch.tag).lower() == "defs":
            for d in list(ch):
                if _local_tag(d.tag).lower() == "style":
                    if d.text:
                        master_style_blocks.extend(re.findall(r"[^{}]+\{[^{}]*\}", d.text))
                else:
                    master_def_list.append(d)
                    did = d.attrib.get("id")
                    if did:
                        master_def_by_id[did] = d

    cloned_body = [copy.deepcopy(el) for el in body_elements]
    extra_defs_cloned = [copy.deepcopy(el) for el in (extra_defs or [])]
    extra_def_ids = {el.attrib.get("id") for el in extra_defs_cloned if el.attrib.get("id")}

    # Transitive closure of referenced IDs
    needed_ids: Set[str] = _collect_referenced_ids(cloned_body)
    queue = list(needed_ids)
    while queue:
        cid = queue.pop()
        if cid in extra_def_ids:
            continue
        def_el = master_def_by_id.get(cid)
        if def_el is not None:
            for sub_id in _collect_referenced_ids([def_el]):
                if sub_id not in needed_ids:
                    needed_ids.add(sub_id)
                    queue.append(sub_id)

    used_classes = _collect_used_classes(cloned_body)
    needed_css: List[str] = []
    if used_classes:
        for block in master_style_blocks:
            selector = block.split("{", 1)[0]
            if any(f".{c}" in selector for c in used_classes):
                needed_css.append(block.strip())

    selected_defs: List[ET.Element] = []
    for d in master_def_list:
        did = d.attrib.get("id")
        if did and did in needed_ids and did not in extra_def_ids:
            selected_defs.append(copy.deepcopy(d))
    selected_defs.extend(extra_defs_cloned)

    if selected_defs or needed_css:
        defs_el = ET.SubElement(svg, f"{{{SVG_NS}}}defs")
        for d in selected_defs:
            defs_el.append(d)
        if needed_css:
            st_el = ET.SubElement(defs_el, f"{{{SVG_NS}}}style")
            st_el.text = "\n" + "\n".join(needed_css) + "\n"

    if wrap_transform:
        g_wrap = ET.SubElement(svg, f"{{{SVG_NS}}}g", {"transform": wrap_transform})
        for bn in cloned_body:
            g_wrap.append(bn)
    else:
        for bn in cloned_body:
            svg.append(bn)

    # Normalize multi-line path `d` attributes to single-space compact form
    for node in svg.iter():
        if "d" in node.attrib:
            node.attrib["d"] = re.sub(r"\s+", " ", node.attrib["d"]).strip()

    ET.indent(svg, space="  ")
    pretty = ET.tostring(svg, encoding="unicode") + "\n"
    if len(pretty.encode("utf-8")) > DEFAULT_MAX_SVG_BYTES:
        # Losslessly compact whitespace (indentation, ` />`, redundant path command spaces)
        for node in svg.iter():
            if node.text and not node.text.strip():
                node.text = None
            if node.tail and not node.tail.strip():
                node.tail = None
            if "d" in node.attrib:
                d_val = re.sub(r"([MLHVCSQTAZmlhvcsqtaz])\s+", r"\1", node.attrib["d"])
                d_val = re.sub(r"\s+([MLHVCSQTAZmlhvcsqtaz])", r"\1", d_val)
                node.attrib["d"] = d_val
        compact = ET.tostring(svg, encoding="unicode").replace(" />", "/>") + "\n"
        if len(compact.encode("utf-8")) < len(pretty.encode("utf-8")):
            return compact
    return pretty


# ---------------------------------------------------------------------------
# 6. `craft-studio.exe svg` CLI Wrappers
# ---------------------------------------------------------------------------


def _run_craft_svg_cli(
    args: List[str],
    *,
    craft_studio_bin: Optional[str | Path] = None,
    timeout_s: int = 60,
) -> Dict[str, Any]:
    exe = resolve_craft_studio_bin(craft_studio_bin)
    cmd = [str(exe), "svg", *args]
    if not exe.is_file():
        return {
            "ok": False,
            "returncode": -1,
            "cmd": cmd,
            "data": None,
            "stdout": "",
            "stderr": "",
            "error": f"craft-studio binary not found at {exe}",
        }
    try:
        proc = subprocess.run(
            cmd,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=timeout_s,
        )
    except Exception as exc:
        return {
            "ok": False,
            "returncode": -1,
            "cmd": cmd,
            "data": None,
            "stdout": "",
            "stderr": "",
            "error": f"craft-studio svg invocation failed: {exc}",
        }

    parsed = None
    stdout_s = (proc.stdout or "").strip()
    if stdout_s:
        try:
            parsed = json.loads(stdout_s)
        except json.JSONDecodeError:
            parsed = None

    return {
        "ok": proc.returncode == 0,
        "returncode": proc.returncode,
        "cmd": cmd,
        "data": parsed,
        "stdout": stdout_s,
        "stderr": (proc.stderr or "").strip(),
        "error": None if proc.returncode == 0 else ((proc.stderr or stdout_s).strip() or "non-zero exit"),
    }


def run_craft_svg_render(
    svg_path: str | Path,
    out_png_path: str | Path,
    *,
    width: Optional[int] = None,
    height: Optional[int] = None,
    scale: Optional[float] = None,
    craft_studio_bin: Optional[str | Path] = None,
    timeout_s: int = 60,
) -> Dict[str, Any]:
    """Invoke `craft-studio.exe svg render` to rasterize an SVG to PNG via Rust resvg."""
    args = ["render", str(svg_path), "--out", str(out_png_path)]
    if width is not None:
        args.extend(["--width", str(int(width))])
    if height is not None:
        args.extend(["--height", str(int(height))])
    if scale is not None:
        args.extend(["--scale", _format_num(float(scale))])
    res = _run_craft_svg_cli(args, craft_studio_bin=craft_studio_bin, timeout_s=timeout_s)
    res["out_png"] = str(out_png_path)
    return res


def run_craft_svg_validate(
    svg_path: str | Path,
    *,
    max_bytes: Optional[int] = None,
    craft_studio_bin: Optional[str | Path] = None,
    timeout_s: int = 30,
) -> Dict[str, Any]:
    """Invoke `craft-studio.exe svg validate` to run the Rust SVG Safe Subset check."""
    args = ["validate", str(svg_path)]
    if max_bytes is not None:
        args.extend(["--max-bytes", str(int(max_bytes))])
    return _run_craft_svg_cli(args, craft_studio_bin=craft_studio_bin, timeout_s=timeout_s)


def run_craft_svg_split(
    svg_path: str | Path,
    out_dir: str | Path,
    *,
    craft_studio_bin: Optional[str | Path] = None,
    timeout_s: int = 60,
) -> Dict[str, Any]:
    """Invoke `craft-studio.exe svg split` to split top-level `<g id=...>` layers into standalone SVGs."""
    args = ["split", str(svg_path), "--out-dir", str(out_dir)]
    res = _run_craft_svg_cli(args, craft_studio_bin=craft_studio_bin, timeout_s=timeout_s)
    res["out_dir"] = str(out_dir)
    return res
