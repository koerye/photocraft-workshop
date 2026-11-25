"""Stage 1: Input Normalizer, 3-Signal Reference Role Classifier & Constraint Resolver.

Implements Section 3 of the AgentUI Adaptive Aesthetic & Reference-Driven Design
Engine specification:
- Normalizes heterogeneous raw task dicts / JSON files into `NormalizedBrief`.
- Classifies every reference image's role (`style | layout | component | exact`)
  via 3 signals:
    1) Explicit role field & prompt keywords
    2) Presence of `source_ui` / structured `content_items` (when both old UI /
       content and an art reference exist, old UI is content source and new ref
       defaults to `style`, NEVER `exact`)
    3) OpenCV structural confidence on the image itself (grid regularity, aspect
       alignment, component isolation, texture energy)
- Resolves constraint priorities (Tier 1 user hard rules & forbidden > Tier 2
  required functionality/readability > Tier 3 reference features > Tier 4
  project profile > Tier 5 engine defaults) and logs every conflict explicitly.
"""

from __future__ import annotations

import json
import os
import re
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple, Union

import cv2
import numpy as np

from .models import (
    ConflictResolution,
    NormalizedBrief,
    ReferenceInput,
    VALID_REFERENCE_ROLES,
    VALID_SCREEN_CATEGORIES,
    VALID_TASKS,
    ViewportSpec,
)


def _read_image_bgr_unicode(path: str) -> Optional[np.ndarray]:
    """Read image safely on Windows even when path contains non-ASCII/CJK characters."""
    if not path or not os.path.isfile(path):
        return None
    try:
        raw = np.fromfile(path, dtype=np.uint8)
        if raw.size == 0:
            return None
        return cv2.imdecode(raw, cv2.IMREAD_COLOR)
    except Exception:
        return None


def _normalize_task(raw_task: Optional[str], has_source_ui: bool, has_refs: bool) -> Tuple[str, bool]:
    if not raw_task:
        if has_source_ui and has_refs:
            return "redesign_ui", True
        if has_refs:
            return "reference_transfer", True
        return "create_ui", True

    t = raw_task.strip().lower()
    if t in VALID_TASKS:
        return t, False

    mapping = [
        (("重设计", "重做", "改版", "优化界面", "redesign", "revamp"), "redesign_ui"),
        (("参考图转换", "风格迁移", "转风格", "transfer", "restyle"), "reference_transfer"),
        (("提取", "extract"), "extract_elements"),
        (("局部", "微调", "修改", "edit", "patch"), "partial_edit"),
        (("新建", "新做", "生成", "create", "new"), "create_ui"),
    ]
    for keywords, target in mapping:
        if any(k in t for k in keywords):
            return target, False
    return ("redesign_ui" if has_source_ui else "create_ui"), True


def _detect_screen_category(
    explicit_cat: Optional[str],
    product_context: str,
    requirements: List[str],
    content_items: List[Dict[str, Any]],
) -> Tuple[str, bool]:
    if explicit_cat and explicit_cat.strip().lower() in VALID_SCREEN_CATEGORIES:
        return explicit_cat.strip().lower(), False

    # Inspect structured content item roles first (high-signal!)
    roles = {str(item.get("semantic_role", "")).lower() for item in content_items if isinstance(item, dict)}
    if "timeline_track" in roles or "transport_control" in roles:
        return "creative_workspace", True
    if "setting_toggle" in roles or "setting_slider" in roles or "validation_error" in roles:
        return "form_settings", True
    if "quest_item" in roles or "quest_detail" in roles:
        return "quest_journal", True
    if "minimap_status" in roles or "match_timer" in roles:
        return "hud", True
    if "skill_slot" in roles or "item_slot" in roles or "equip_slot" in roles:
        # Check whether it's explicitly a HUD rather than a modal/config screen
        ctx_low = f"{product_context} {' '.join(requirements)}".lower()
        if ("hud" in ctx_low or "战斗hud" in ctx_low or "低遮挡" in ctx_low) and not any(
            k in ctx_low for k in ("弹窗", "配置", "modal", "loadout", "背包", "装备")
        ):
            return "hud", True
        return "inventory_skill", True

    blob = f"{product_context} {' '.join(requirements)}".lower()
    scores: Dict[str, int] = {cat: 0 for cat in VALID_SCREEN_CATEGORIES}

    keyword_table = {
        "creative_workspace": [
            "daw", "编曲", "音乐编辑器", "轨道", "timeline", "workspace", "工作区",
            "剪辑", "音频", "混音", "mixer", "studio", "ide", "编辑器",
        ],
        "form_settings": [
            "设置", "表单", "偏好", "settings", "preferences", "form", "config form",
            "开关", "滑块", "输入框", "错误态", "选项",
        ],
        "hud": [
            "战斗hud", "战斗 hud", "竞技hud", "hud", "低遮挡", "边缘锚定",
            "小地图", "minimap", "战局", "overlay", "血条hud",
        ],
        "quest_journal": [
            "任务", "手账", "日志", "剧情", "quest", "journal", "diary", "委托",
            "章节", "目标追踪",
        ],
        "inventory_skill": [
            "技能配置", "技能", "背包", "装备", "仓库", "物品", "inventory",
            "skill", "loadout", "equip", "道具", "八式",
        ],
        "dashboard": [
            "仪表盘", "数据看板", "dashboard", "监控", "统计", "kpi", "analytics",
        ],
        "modal": [
            "弹窗", "确认框", "对话框", "提示框", "modal", "dialog", "popup", "通知",
        ],
    }

    for cat, kws in keyword_table.items():
        for kw in kws:
            if kw in blob:
                scores[cat] += 3 if len(kw) >= 4 else 2

    # Disambiguate "技能配置弹窗" -> inventory_skill wins over generic modal
    if scores["inventory_skill"] > 0 and scores["modal"] > 0:
        scores["inventory_skill"] += 2
    if scores["quest_journal"] > 0 and scores["modal"] > 0:
        scores["quest_journal"] += 2
    if scores["form_settings"] > 0 and scores["modal"] > 0:
        scores["form_settings"] += 2

    best_cat = max(scores.items(), key=lambda kv: kv[1])
    if best_cat[1] > 0:
        return best_cat[0], True
    return "modal", True


def _cv_structural_role_signal(
    image_path: str,
    viewport: ViewportSpec,
) -> Dict[str, Any]:
    """Signal 3: Inspect reference image with OpenCV for structural UI layout vs pure style art."""
    img = _read_image_bgr_unicode(image_path)
    if img is None:
        return {"available": False, "suggested_role": "style", "confidence": 0.0, "reason": "image_unreadable_or_missing"}

    h, w = img.shape[:2]
    scale = min(1.0, 360.0 / max(1, max(h, w)))
    small = cv2.resize(img, (max(16, int(w * scale)), max(16, int(h * scale))), interpolation=cv2.INTER_AREA)
    gray = cv2.cvtColor(small, cv2.COLOR_BGR2GRAY)
    sh, sw = gray.shape

    # Measure axis-aligned line regularity (layout grids have crisp H/V lines)
    edges = cv2.Canny(gray, 60, 150)
    lines = cv2.HoughLinesP(edges, 1, np.pi / 180.0, threshold=35, minLineLength=max(16, min(sh, sw) // 6), maxLineGap=6)
    hv_lines = 0
    total_lines = 0 if lines is None else len(lines)
    if lines is not None:
        for ln in lines[:, 0]:
            dx = abs(int(ln[2]) - int(ln[0]))
            dy = abs(int(ln[3]) - int(ln[1]))
            if dx <= 2 or dy <= 2:
                hv_lines += 1
    hv_ratio = hv_lines / max(1, total_lines)

    # Aspect alignment with target viewport
    img_aspect = w / max(1, h)
    vp_aspect = viewport.aspect_ratio
    aspect_diff = abs(img_aspect - vp_aspect) / max(img_aspect, vp_aspect)

    # Check if image looks like an isolated small component crop
    is_small_crop = (w < 420 and h < 220) or (img_aspect > 3.2 and h < 180)

    # Texture variance (illustrations/hand-painted refs have richer non-grid texture)
    lap_var = float(cv2.Laplacian(gray, cv2.CV_64F).var())

    if is_small_crop:
        return {
            "available": True,
            "suggested_role": "component",
            "confidence": 0.72,
            "hv_ratio": round(hv_ratio, 3),
            "aspect_diff": round(aspect_diff, 3),
            "lap_var": round(lap_var, 1),
            "reason": f"compact aspect ({w}x{h}) matches isolated component specimen",
        }

    if hv_ratio >= 0.65 and aspect_diff <= 0.25 and total_lines >= 12:
        return {
            "available": True,
            "suggested_role": "layout",
            "confidence": 0.66,
            "hv_ratio": round(hv_ratio, 3),
            "aspect_diff": round(aspect_diff, 3),
            "lap_var": round(lap_var, 1),
            "reason": f"strong rectilinear UI grid (hv_ratio={hv_ratio:.2f}) aligned with viewport aspect",
        }

    return {
        "available": True,
        "suggested_role": "style",
        "confidence": 0.62,
        "hv_ratio": round(hv_ratio, 3),
        "aspect_diff": round(aspect_diff, 3),
        "lap_var": round(lap_var, 1),
        "reason": f"visual richness / non-identical layout geometry favors style extraction (hv_ratio={hv_ratio:.2f})",
    }


def _classify_reference_role(
    ref_raw: Dict[str, Any],
    ref_index: int,
    prompt_blob: str,
    has_source_content: bool,
    viewport: ViewportSpec,
    conflicts: List[ConflictResolution],
) -> ReferenceInput:
    """3-signal Reference Role Classifier (Section 3.2)."""
    image = str(ref_raw.get("image", ""))
    explicit_role = str(ref_raw.get("role", "auto")).strip().lower()
    weight = float(ref_raw.get("weight", 1.0))
    note = str(ref_raw.get("note", ""))
    component_targets = list(ref_raw.get("component_targets", []))
    combined_text = f"{prompt_blob} {note}".lower()

    reasons: List[str] = []

    # --- Signal 1: Explicit role field & prompt keywords ---
    signal1_role: Optional[str] = None
    signal1_conf = 0.0
    explicit_flag = False

    if explicit_role in ("style", "layout", "component", "exact"):
        signal1_role = explicit_role
        signal1_conf = 0.96
        explicit_flag = True
        reasons.append(f"Signal 1 (explicit): role='{explicit_role}' specified directly")
    else:
        # Keyword detection for automatic classification
        exact_kws = ("照着原样做", "精确复现", "原样复刻", "一比一复刻", "exact replica", "exact match")
        layout_kws = ("按图布局", "布局参考", "构图参考", "排版参考", "按参考布局", "layout reference", "use layout")
        comp_kws = ("组件参考", "按钮参考", "进度条参考", "技能槽参考", "component reference")
        style_kws = ("风格", "画风", "美术参考", "气质", "配色", "质感", "style reference", "art style")

        if any(k in combined_text for k in exact_kws):
            signal1_role, signal1_conf = "exact", 0.85
            reasons.append("Signal 1 (prompt keywords): exact reproduction phrasing detected")
        elif any(k in combined_text for k in layout_kws) and not any(k in combined_text for k in style_kws):
            signal1_role, signal1_conf = "layout", 0.82
            reasons.append("Signal 1 (prompt keywords): layout reference phrasing detected")
        elif any(k in combined_text for k in comp_kws) or component_targets:
            signal1_role, signal1_conf = "component", 0.80
            reasons.append("Signal 1 (prompt keywords): component reference phrasing/targets detected")
        elif any(k in combined_text for k in style_kws):
            signal1_role, signal1_conf = "style", 0.86
            reasons.append("Signal 1 (prompt keywords): style/visual language phrasing detected")

    # --- Signal 2: Presence of source_ui or structured content_items ---
    # Per Section 3.2: When both old UI / content source AND an art reference are
    # supplied, old UI = content/function source and new ref defaults to `style`,
    # NEVER `exact` unless forced (and conflicts are logged!).
    signal2_role: Optional[str] = None
    if has_source_content:
        signal2_role = "style"
        reasons.append(
            "Signal 2 (content source present): source_ui/content_items owns functionality -> biases reference to 'style', blocks auto 'exact'"
        )

    # --- Signal 3: CV structural confidence ---
    cv_sig = _cv_structural_role_signal(image, viewport)
    if cv_sig.get("available"):
        reasons.append(
            f"Signal 3 (CV structural): suggested='{cv_sig['suggested_role']}' "
            f"(conf={cv_sig['confidence']:.2f}, {cv_sig['reason']})"
        )
    else:
        reasons.append(f"Signal 3 (CV structural): skipped ({cv_sig['reason']})")

    # --- Combine 3 signals cleanly ---
    role_inferred = not explicit_flag

    if explicit_flag and signal1_role is not None:
        final_role = signal1_role
        final_conf = signal1_conf
        if final_role == "exact" and has_source_content:
            # Explicit exact requested alongside source content -> log Tier 2 protection!
            conflicts.append(
                ConflictResolution(
                    dimension=f"reference[{ref_index}].role",
                    source_a="source_ui / required content_items (Tier 2 functionality)",
                    source_b=f"reference[{ref_index}] role='exact' (Tier 3)",
                    winner="Tier 2 required content preserved; exact applies to visual geometry only where compatible",
                    priority_tier=2,
                    reason=(
                        "Section 3.2: exact reproduction cannot delete required content or break interactivity "
                        "from source_ui/content_items."
                    ),
                    applied_override={"preserve_source_content": True, "exact_geometry_softened": True},
                )
            )
    else:
        # Inferred role arbitration
        if has_source_content:
            # Strict rule: never infer `exact` when source_ui / content_items exists
            if signal1_role == "exact":
                conflicts.append(
                    ConflictResolution(
                        dimension=f"reference[{ref_index}].role",
                        source_a="source_ui / content_items present (Tier 2)",
                        source_b="prompt 'exact' phrasing (inferred)",
                        winner="style",
                        priority_tier=2,
                        reason=(
                            "When both existing UI/content and a visual reference are given, existing UI is the "
                            "content source and the reference is classified as 'style' rather than 'exact'."
                        ),
                        applied_override={"role": "style"},
                    )
                )
                final_role = "style"
                final_conf = 0.88
            elif signal1_role in ("style", "layout", "component"):
                final_role = signal1_role
                final_conf = signal1_conf
            elif cv_sig.get("available") and cv_sig["suggested_role"] == "component" and cv_sig["confidence"] >= 0.7:
                final_role = "component"
                final_conf = float(cv_sig["confidence"])
            else:
                final_role = "style"
                final_conf = 0.85 if signal2_role == "style" else 0.70
        else:
            # No separate source_ui/content list
            if signal1_role is not None:
                final_role = signal1_role
                final_conf = signal1_conf
            elif cv_sig.get("available"):
                final_role = str(cv_sig["suggested_role"])
                final_conf = float(cv_sig["confidence"])
            else:
                final_role = "style"
                final_conf = 0.60

    if final_role not in VALID_REFERENCE_ROLES or final_role == "auto":
        final_role = "style"

    return ReferenceInput(
        image=image,
        role=final_role,
        weight=max(0.05, min(2.0, weight)),
        role_inferred=role_inferred,
        role_confidence=round(final_conf, 3),
        role_reasons=reasons,
        component_targets=component_targets,
        note=note,
    )


def _extract_constraints_and_conflicts(
    requirements: List[str],
    forbidden: List[str],
    screen_category: str,
    references: List[ReferenceInput],
    product_context: str,
) -> Tuple[Dict[str, Any], List[str], List[ConflictResolution]]:
    """Resolve Tier 1-5 constraint priorities and log conflicts (Section 3.3)."""
    req_blob = " ".join(requirements).lower()
    forb_blob = " ".join(forbidden).lower()
    ctx_blob = f"{product_context} {req_blob}".lower()

    hard: Dict[str, Any] = {
        "no_stroke": False,
        "force_stroke": False,
        "no_ornaments": False,
        "preserve_keybinds": False,
        "no_fabricated_numbers": False,
        "no_baked_text": False,
        "low_occlusion": screen_category == "hud",
        "theme_polarity": None,  # "dark" | "light" | None
        "forbidden_terms": list(forbidden),
        "required_text_tokens": [],
    }
    soft_goals: List[str] = []
    conflicts: List[ConflictResolution] = []

    # 1) Stroke constraints
    no_stroke_kws = ("无描边", "不要描边", "去描边", "禁止描边", "取消黑边", "no stroke", "no outline", "borderless")
    want_stroke_kws = ("粗描边", "黑描边", "漫画描边", "粗黑线", "bold outline", "comic outline")

    user_forbids_stroke = any(k in forb_blob for k in no_stroke_kws) or any(
        k in req_blob for k in ("无描边", "不要描边", "no stroke", "no outline")
    )
    user_wants_stroke = any(k in ctx_blob for k in want_stroke_kws)

    if user_forbids_stroke:
        hard["no_stroke"] = True
        if user_wants_stroke or any(r.role in ("style", "exact") for r in references):
            conflicts.append(
                ConflictResolution(
                    dimension="geometry.stroke_grammar",
                    source_a="User hard constraint / forbidden: no_stroke (Tier 1)",
                    source_b="Reference or descriptive style cues mentioning outlines (Tier 3)",
                    winner="no_stroke (stroke_grammar='none', ink_outline_width=0.0)",
                    priority_tier=1,
                    reason=(
                        "Section 3.3: Explicit user hard requirement / forbidden rule overrides reference "
                        "stroke characteristics."
                    ),
                    applied_override={"stroke_grammar": "none", "ink_outline_width": 0.0, "text_outline_width": 0.0},
                )
            )
    elif user_wants_stroke:
        hard["force_stroke"] = True

    # 2) Anti-ornament / minimalist constraints
    no_orn_kws = ("无装饰", "反装饰", "不要装饰", "不要花纹", "禁止装饰", "no ornament", "极简扁平", "极简", "minimalist flat")
    if any(k in forb_blob for k in no_orn_kws) or any(k in ctx_blob for k in ("无装饰", "反装饰", "极简扁平", "minimalist flat")):
        hard["no_ornaments"] = True

    # 3) Keybind & data integrity constraints
    if any(k in forb_blob for k in ("更换技能键位", "改变键位", "改键", "修改快捷键", "change keybind")) or any(
        k in req_blob for k in ("键位", "qwer", "asdf", "快捷键")
    ):
        hard["preserve_keybinds"] = True

    if any(k in forb_blob for k in ("编造", "虚构数值", "捏造", "fabricate", "fake number")):
        hard["no_fabricated_numbers"] = True

    if any(k in forb_blob for k in ("烘焙", "bake", "栅格化文字")):
        hard["no_baked_text"] = True

    # 4) Low occlusion HUD constraint
    if any(k in ctx_blob for k in ("低遮挡", "不遮挡中央", "low occlusion", "边缘锚定")):
        hard["low_occlusion"] = True

    # 5) Explicit theme polarity constraints
    want_dark = any(k in ctx_blob for k in ("深色", "暗色", "暗黑", "dark mode", "dark theme", "深色专业"))
    want_light = any(k in ctx_blob for k in ("浅色", "亮色", "明亮", "light mode", "light theme"))
    forbid_dark = any(k in forb_blob for k in ("深色", "暗黑", "dark"))
    forbid_light = any(k in forb_blob for k in ("浅色", "刺眼白", "light"))

    if forbid_dark and want_dark:
        hard["theme_polarity"] = "light"
        conflicts.append(
            ConflictResolution(
                dimension="palette.polarity",
                source_a="forbidden dark theme (Tier 1)",
                source_b="context/requirement dark cue",
                winner="light",
                priority_tier=1,
                reason="Explicit forbidden constraint overrides soft context cues.",
                applied_override={"dark_polarity": False},
            )
        )
    elif forbid_light and want_light:
        hard["theme_polarity"] = "dark"
        conflicts.append(
            ConflictResolution(
                dimension="palette.polarity",
                source_a="forbidden light theme (Tier 1)",
                source_b="context/requirement light cue",
                winner="dark",
                priority_tier=1,
                reason="Explicit forbidden constraint overrides soft context cues.",
                applied_override={"dark_polarity": True},
            )
        )
    elif want_dark and not want_light:
        hard["theme_polarity"] = "dark"
    elif want_light and not want_dark:
        hard["theme_polarity"] = "light"

    # Extract explicit bracketed tokens / keycaps mentioned in requirements (e.g., [Enter], QWER/ASDF)
    tokens: List[str] = []
    for req in requirements:
        for m in re.findall(r"\[[^\]]+\]", req):
            if m not in tokens:
                tokens.append(m)
        if re.search(r"qwer", req, re.IGNORECASE):
            for k in ("Q", "W", "E", "R"):
                if k not in tokens:
                    tokens.append(k)
        if re.search(r"asdf", req, re.IGNORECASE):
            for k in ("A", "S", "D", "F"):
                if k not in tokens:
                    tokens.append(k)
    hard["required_text_tokens"] = tokens

    # Separate aesthetic/hierarchy soft goals from requirements
    soft_markers = ("气质", "层次", "美感", "节奏", "第一眼", "简洁", "温暖", "清爽", "专业", "focus", "hierarchy", "aesthetic")
    for req in requirements:
        if any(m in req.lower() for m in soft_markers):
            soft_goals.append(req)

    # Check multi-reference role conflicts
    style_refs = [r for r in references if r.role == "style"]
    if len(style_refs) > 1:
        top_ref = max(style_refs, key=lambda r: r.weight)
        conflicts.append(
            ConflictResolution(
                dimension="references.style_merge",
                source_a=f"{len(style_refs)} style references supplied",
                source_b="categorical visual grammar cannot be naively averaged",
                winner=f"lead style reference '{Path(top_ref.image).name}' (weight={top_ref.weight})",
                priority_tier=3,
                reason="Section 4.3: Highest-weight style reference governs categorical grammar; compatible continuous metrics blend by weight.",
                applied_override={"lead_style_ref": top_ref.image},
            )
        )

    return hard, soft_goals, conflicts


def analyze_request(raw_input: Union[Dict[str, Any], str, Path]) -> NormalizedBrief:
    """Normalize a raw user request JSON/dict into a validated `NormalizedBrief`."""
    if isinstance(raw_input, (str, Path)):
        with open(raw_input, "r", encoding="utf-8") as f:
            data = json.load(f)
    elif isinstance(raw_input, dict):
        data = dict(raw_input)
    else:
        raise TypeError(f"Unsupported request input type: {type(raw_input)}")

    inferred_fields: List[str] = []

    product_context = str(data.get("product_context", "")).strip()
    if not product_context:
        product_context = "通用交互界面"
        inferred_fields.append("product_context")

    requirements = [str(r).strip() for r in data.get("requirements", []) if str(r).strip()]
    forbidden = [str(f).strip() for f in data.get("forbidden", []) if str(f).strip()]

    # Support either `content_items` or `content` (list or dict)
    raw_content = data.get("content_items", data.get("content", []))
    if isinstance(raw_content, dict):
        content_items = [raw_content]
    elif isinstance(raw_content, list):
        content_items = list(raw_content)
    else:
        content_items = []

    source_ui = data.get("source_ui")
    if isinstance(source_ui, str) and not source_ui.strip():
        source_ui = None

    viewport = ViewportSpec.from_dict(data.get("viewport"))
    if "viewport" not in data:
        inferred_fields.append("viewport")

    raw_refs = list(data.get("references", []))
    task, task_inferred = _normalize_task(data.get("task"), bool(source_ui), bool(raw_refs))
    if task_inferred:
        inferred_fields.append("task")

    screen_category, cat_inferred = _detect_screen_category(
        data.get("screen_category"),
        product_context,
        requirements,
        content_items,
    )
    if cat_inferred:
        inferred_fields.append("screen_category")

    conflicts: List[ConflictResolution] = []
    has_source_content = bool(source_ui) or len(content_items) > 0
    prompt_blob = f"{task} {product_context} {' '.join(requirements)}"

    references: List[ReferenceInput] = []
    for idx, r in enumerate(raw_refs):
        if isinstance(r, str):
            r = {"image": r, "role": "auto", "weight": 1.0}
        ref_obj = _classify_reference_role(
            ref_raw=r,
            ref_index=idx,
            prompt_blob=prompt_blob,
            has_source_content=has_source_content,
            viewport=viewport,
            conflicts=conflicts,
        )
        if ref_obj.role_inferred:
            inferred_fields.append(f"references[{idx}].role")
        references.append(ref_obj)

    hard_constraints, soft_goals, constraint_conflicts = _extract_constraints_and_conflicts(
        requirements=requirements,
        forbidden=forbidden,
        screen_category=screen_category,
        references=references,
        product_context=product_context,
    )
    conflicts.extend(constraint_conflicts)

    output = list(
        data.get("output", ["preview_png", "ui_tree_json", "layered_assets", "qa_report"])
    )
    project_id = str(data.get("project_id", "default_project")).strip() or "default_project"
    seed = int(data.get("seed", 2026))
    asset_kit = data.get("asset_kit")

    return NormalizedBrief(
        task=task,
        product_context=product_context,
        screen_category=screen_category,
        viewport=viewport,
        source_ui=source_ui,
        references=references,
        requirements=requirements,
        forbidden=forbidden,
        content_items=content_items,
        output=output,
        project_id=project_id,
        seed=seed,
        hard_constraints=hard_constraints,
        soft_goals=soft_goals,
        conflicts=conflicts,
        inferred_fields=inferred_fields,
        asset_kit=asset_kit,
        title=data.get("title"),
        subtitle=data.get("subtitle"),
    )
