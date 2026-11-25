"""Stages 4 & 5: Adaptive Macro Layout Search & StyleDNA v3 Compiler.

Implements Sections 6 & 7 of the AgentUI Adaptive Aesthetic & Reference-Driven
Design Engine specification:
- 6 Universal Macro Space Families:
  `ModalDialog`, `SplitInspector`, `EdgeAnchoredHUD`, `DockWorkspace`,
  `ScrollForm`, `CardDeck`.
- Generates 3 genuinely structurally distinct layout candidates for ANY UI-IR +
  StyleDNA v3 + ViewportSpec (varying macro zone topology, focal placement,
  grouping, secondary disclosure, and VisualBudget — NEVER just color swaps).
- Emits valid `UISpec v2` JSON (including `anchor_overlay`, `dock_split`,
  `rich_text`, `timeline_track`, `semantic_id`, `data_binding`, `PanelStyle` v2,
  `bubble_tail`) ready for `craft-studio.exe ui compile`.
- Handles arbitrary viewports (`16:9`, `4:3`, compact `900x720`) and stress
  states (long Chinese text, missing icon stamps, 8-digit numbers) gracefully.
"""

from __future__ import annotations

import copy
import math
import os
import re
from typing import Any, Dict, List, Optional, Set, Tuple

from .color_utils import clamp, contrast_ratio, ensure_wcag_contrast, hex_to_rgb, mix_hex, relative_luminance
from .models import (
    LayoutCandidateSpec,
    StyleDNAV3,
    UIIR,
    UIIRNode,
    ViewportSpec,
    VisualBudget,
)
from .ui_ir import verify_content_conservation


# ---------------------------------------------------------------------------
# Typography / Geometry Measurement Helpers (Stress-state resilient)
# ---------------------------------------------------------------------------


def estimate_text_width_px(text: str, font_size: float) -> float:
    """Estimate rendered text width in px for mixed CJK, digits, and ASCII."""
    w = 0.0
    for ch in text:
        code = ord(ch)
        if code >= 0x2E80:
            w += font_size * 1.04
        elif ch.isupper() or ch.isdigit():
            w += font_size * 0.64
        elif ch.isspace():
            w += font_size * 0.34
        else:
            w += font_size * 0.54
    return w


def estimate_label_height_px(text: str, avail_width: float, font_size: float, min_h: float = 24.0) -> float:
    """Estimate needed height for potentially long CJK strings without clipping."""
    text_w = estimate_text_width_px(text, font_size)
    lines = max(1, int(text_w / max(80.0, avail_width)) + (1 if text_w > avail_width else 0))
    lines = min(lines, 5)
    return max(min_h, lines * (font_size * 1.48) + 6.0)


def _wrap_text_lines(text: str, avail_width: float, font_size: float, max_lines: int = 4) -> List[str]:
    """Wrap long prose/stats cleanly into multiple full-size lines for single-line Label renderers."""
    s = (text or "").strip()
    if not s:
        return [""]
    budget = max(120.0, avail_width * 0.94)
    if estimate_text_width_px(s, font_size) <= budget or max_lines <= 1:
        return [s]

    break_after = set("。！？；，、| ")
    no_line_start = set("。！？；，、：.,!?;:）)】」》")
    lines: List[str] = []
    remaining = s

    while remaining and len(lines) < max_lines - 1:
        if estimate_text_width_px(remaining, font_size) <= budget:
            break
        acc_w = 0.0
        cut = len(remaining)
        best_punct = -1
        for i, ch in enumerate(remaining):
            cw = estimate_text_width_px(ch, font_size)
            if acc_w + cw > budget and i > 0:
                cut = i
                break
            acc_w += cw
            # Prefer natural punctuation break once past 52% of line budget (and >=10 chars to keep lead phrase intact)
            if ch in break_after and acc_w >= budget * 0.50 and (i + 1) >= 10:
                best_punct = i + 1
        if best_punct > 0:
            cut = best_punct
        else:
            # Avoid leaving punctuation orphaned at start of next line
            while cut < len(remaining) and remaining[cut] in no_line_start:
                cut += 1
        head = remaining[:cut].strip()
        tail = remaining[cut:].strip()
        # Strip leading lone pipe separator on wrapped stat lines cleanly
        if head.endswith("|") and tail:
            head = head[:-1].strip()
        if tail.startswith("|"):
            tail = tail[1:].strip()
        if not head:
            break
        lines.append(head)
        remaining = tail

    if remaining:
        lines.append(remaining)
    return lines or [s]


def _wrapped_label_nodes(
    base_id: str,
    text: str,
    avail_width: float,
    font_size: float,
    *,
    role: str = "body",
    max_lines: int = 4,
    color_override: Optional[str] = None,
) -> Tuple[List[Dict[str, Any]], float]:
    """Build 1..N full-size Label nodes for wrapped prose and return (nodes, total_height)."""
    lines = _wrap_text_lines(text, avail_width, font_size, max_lines=max_lines)
    line_h = round(max(20.0, font_size * 1.46), 1)
    nodes: List[Dict[str, Any]] = []
    for idx, ln in enumerate(lines):
        lbl: Dict[str, Any] = {
            "type": "label",
            "id": base_id if len(lines) == 1 else f"{base_id}_l{idx}",
            "text": ln,
            "role": role,
            "align": "left",
            "layout": _layout("fill", _fixed(line_h)),
        }
        if color_override:
            lbl["color_override"] = color_override
        nodes.append(lbl)
    total_h = len(nodes) * line_h + max(0, len(nodes) - 1) * 4.0
    return nodes, round(total_h, 1)


def _valid_emblem(raw: Any, fallback: str = "auto") -> str:
    allowed = {
        "auto", "sword", "shield", "crystal", "potion", "core", "star",
        "elixir_gourd", "jade_sword", "talisman", "spirit_lotus",
        "boot", "staff", "armor", "ring", "scroll", "ore", "bolt", "crosshair", "dash_arrow",
        "none",
    }
    s = str(raw or "").strip().lower()
    return s if s in allowed else fallback


def _infer_semantic_emblem(content: str, fallback: str = "auto") -> str:
    """Infer a semantically varied Rust v3.1 SlotEmblem from Chinese/English item or skill names."""
    low = (content or "").lower()
    rules = (
        (("瞬步", "闪现", "疾跑", "冲刺", "dash", "blink"), "dash_arrow"),
        (("闪震", "雷", "电", "闪电", "bolt", "shock", "flash"), "bolt"),
        (("超载", "狙", "瞄", "锁定", "crosshair", "snipe", "overdrive"), "crosshair"),
        (("靴", "鞋", "boot", "greave"), "boot"),
        (("法杖", "魔杖", "权杖", "杖", "staff", "wand"), "staff"),
        (("战袍", "护甲", "胸甲", "铠", "袍", "armor", "robe"), "armor"),
        (("指环", "戒指", "戒", "ring", "band"), "ring"),
        (("卷", "秘籍", "图谱", "scroll", "tome"), "scroll"),
        (("强化石", "原石", "矿", "铁", "石", "ore", "stone", "ingot"), "ore"),
        (("符", "护符", "talisman", "charm"), "talisman"),
        (("盾", "护心镜", "shield", "barrier"), "shield"),
        (("核心", "core"), "core"),
        (("灵珠", "珠", "晶", "crystal", "orb", "gem"), "crystal"),
        (("金币", "星", "star", "coin"), "star"),
        (("锤", "剑", "刀", "斧", "弓", "sword", "hammer", "blade"), "sword"),
        (("糕", "丹", "葫芦", "药", "回血", "elixir", "potion", "gourd"), "elixir_gourd"),
    )
    for kws, emb in rules:
        if any(k in low for k in kws):
            return emb
    return fallback


def _infer_clip_style(ir: UIIRNode) -> str:
    """Assign semantic DAW TimelineTrack clip_style (`midi_notes` | `percussion` | `waveform`)."""
    explicit = str(ir.meta.get("clip_style") or "").strip().lower()
    if explicit in ("waveform", "midi_notes", "percussion"):
        return explicit
    ct = str(ir.meta.get("clip_type") or "").strip().lower()
    low = f"{ir.content} {ct}".lower()
    if any(k in low for k in ("drum", "percussion", "kit", "鼓", "打击")):
        return "percussion"
    if any(k in low for k in ("midi", "synth", "lead", "bass", "piano", "chord", "合成", "主旋律", "贝斯", "钢琴", "低音")):
        return "midi_notes"
    return "waveform"


def _valid_rarity(raw: Any) -> str:
    s = str(raw or "common").strip().lower()
    return s if s in {"common", "rare", "epic", "legendary"} else "common"


def _valid_fill_style(raw: Any, content: str = "") -> str:
    s = str(raw or "").strip().lower()
    if s in {"health", "mana", "energy", "xp", "accent"}:
        return s
    low = content.lower()
    if any(k in low for k in ("气血", "hp", "血", "生命", "health")):
        return "health"
    if any(k in low for k in ("灵力", "蓝", "mp", "mana", "shield", "护盾")):
        return "mana"
    if any(k in low for k in ("修为", "经验", "xp", "exp")):
        return "xp"
    if any(k in low for k in ("能量", "体力", "energy", "stamina")):
        return "energy"
    return "accent"


def _layout(
    width: Any = "fill",
    height: Any = "auto",
    *,
    padding: Optional[Dict[str, float]] = None,
    gap: float = 0.0,
    align: str = "stretch",
    justify: str = "start",
    weight: float = 1.0,
    min_width: float = 0.0,
    min_height: float = 0.0,
    semantic_id: Optional[str] = None,
    data_binding: Optional[str] = None,
) -> Dict[str, Any]:
    d: Dict[str, Any] = {
        "width": width,
        "height": height,
        "padding": padding or {"top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0},
        "gap": round(float(gap), 1),
        "align": align,
        "justify": justify,
        "weight": round(float(weight), 2),
        "min_width": round(float(min_width), 1),
        "min_height": round(float(min_height), 1),
    }
    if semantic_id is not None:
        d["semantic_id"] = semantic_id
    if data_binding is not None:
        d["data_binding"] = data_binding
    return d


def _edges(top: float, right: float, bottom: float, left: float) -> Dict[str, float]:
    return {"top": round(top, 1), "right": round(right, 1), "bottom": round(bottom, 1), "left": round(left, 1)}


def _fixed(v: float) -> Dict[str, float]:
    return {"fixed": round(max(12.0, float(v)), 1)}


# ---------------------------------------------------------------------------
# Universal UIIRNode -> UISpec v2 Node Mapper (guarantees semantic_id + binding)
# ---------------------------------------------------------------------------


def _parse_rich_text_spans(text: str, style_data: Dict[str, Any]) -> List[Dict[str, Any]]:
    """Split strings containing `[Key]` tokens into rich_text spans with keycap_bg."""
    pal = style_data["palette"]
    accent = pal["accent_primary"]
    text_c = pal["text_primary"]
    parts = re.split(r"(\[[^\]]+\])", text)
    spans: List[Dict[str, Any]] = []
    for p in parts:
        if not p:
            continue
        if p.startswith("[") and p.endswith("]") and len(p) <= 14:
            # Ensure crisp contrast inside keycap pill
            kc_fg = ensure_wcag_contrast(text_c, accent, min_ratio=4.5)
            spans.append({"text": p, "color": kc_fg, "keycap_bg": accent})
        else:
            spans.append({"text": p, "color": None, "keycap_bg": None})
    if not spans:
        spans.append({"text": text, "color": None, "keycap_bg": None})
    return spans


def _is_transport_readout(ir: UIIRNode) -> bool:
    """Detect clock/BPM/bar telemetry readouts vs clickable transport buttons."""
    c = ir.content or ""
    m = ir.meta or {}
    if any(k in m for k in ("bpm", "timecode", "meter")):
        return True
    return ("bpm" in c.lower()) or (":" in c) or ("bar " in c.lower())


def _node_to_ui_widget(
    ir: UIIRNode,
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    *,
    avail_width: float = 320.0,
    compact: bool = False,
    placed: Optional[Set[str]] = None,
    allow_fill: bool = False,
    sidebar_nav: bool = False,
    total_bars: Optional[float] = None,
    has_error: bool = False,
    height_override: Optional[float] = None,
    show_ruler: bool = False,
    playhead: Optional[float] = None,
    segments_override: Optional[int] = None,
) -> Dict[str, Any]:
    """Convert any UIIRNode into a UISpec v2/v3.1 widget carrying semantic_id & data_binding."""
    if placed is not None:
        placed.add(ir.id)

    pal = style_data["palette"]
    typo = style_data["typography"]
    body_sz = float(typo.get("body_size", 15.0))
    label_sz = float(typo.get("label_size", 13.0))
    min_hit = viewport.min_hit_target
    is_comic_style = style_data.get("geometry", {}).get("stroke_grammar") in ("comic_wobble", "double_ink_halo")
    m = ir.meta
    role = ir.semantic_role
    sem = ir.id
    bind = ir.data_binding

    if role == "hero_profile":
        h = height_override if height_override is not None else (200.0 if compact else 236.0)
        node = {
            "type": "hero_stage",
            "id": f"w_{ir.id}",
            "title": ir.content,
            "subtitle": m.get("subtitle"),
            "level_badge": m.get("level_badge"),
            "stars": int(m.get("stars", 0)),
            "max_stars": int(m.get("max_stars", 0)),
            "emblem": _valid_emblem(m.get("emblem"), "jade_sword"),
            "power_text": m.get("power_text"),
            "stamp_key": m.get("stamp_key"),
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }
        return node

    if role == "vital_meter":
        val = clamp(float(m.get("value", 0.75)), 0.0, 1.0)
        h = height_override if height_override is not None else (26.0 if compact else 30.0)
        segs = segments_override if segments_override is not None else m.get("segments")
        return {
            "type": "progress_bar",
            "id": f"w_{ir.id}",
            "value": round(val, 3),
            "label": ir.content,
            "fill_style": _valid_fill_style(m.get("fill_style"), ir.content),
            "segments": int(segs) if segs is not None else None,
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }

    if role in ("skill_slot", "item_slot", "equip_slot", "reward_item"):
        badge = m.get("keybind") or m.get("hotkey") or m.get("badge")
        label_txt = ir.content
        if (
            role == "item_slot"
            and badge is None
            and isinstance(m.get("count"), int)
            and isinstance(m.get("item_name"), str)
            and m["item_name"].strip()
        ):
            # Split concise item caption + stack-count corner badge so captions stay crisp & readable
            badge = f"×{m['count']:,}"
            label_txt = m["item_name"].strip()
        elif badge and label_txt.strip().upper() == str(badge).strip().upper():
            label_txt = m.get("subtitle") or ir.content
        emb = _valid_emblem(m.get("emblem"), _infer_semantic_emblem(ir.content, "auto"))
        return {
            "type": "icon_slot",
            "id": f"w_{ir.id}",
            "rarity": _valid_rarity(m.get("rarity")),
            "badge": str(badge) if badge is not None else None,
            "emblem": emb,
            "label": label_txt if label_txt else None,
            "stamp_key": m.get("stamp_key"),
            "layout": _layout(
                "fill",
                "fill",
                min_width=max(62.0, min_hit),
                min_height=max(62.0, min_hit),
                semantic_id=sem,
                data_binding=bind,
            ),
        }

    # Transport telemetry readout (BPM / timecode / Bar) -> crisp wide badge, NOT a narrow primary button!
    if role == "transport_control" and _is_transport_readout(ir):
        est_w = estimate_text_width_px(ir.content, label_sz) + 40.0
        w_spec: Any = "fill" if (allow_fill and est_w > 240.0) else _fixed(clamp(est_w, 180.0, max(220.0, min(avail_width, 460.0))))
        return {
            "type": "badge",
            "id": f"w_{ir.id}",
            "text": ir.content,
            "accent": m.get("accent") or pal["surface_elevated"],
            "layout": _layout(w_spec, _fixed(34.0), semantic_id=sem, data_binding=bind),
        }

    if role in ("primary_action", "secondary_action", "danger_action", "transport_control"):
        variant = str(m.get("variant") or (
            "primary" if role == "primary_action"
            else ("danger" if role == "danger_action" else "secondary")
        ))
        if variant not in {"primary", "secondary", "danger", "ghost"}:
            variant = "secondary"
        btn_label = ir.content
        kb = m.get("keybind") or m.get("hotkey")
        if isinstance(kb, str) and kb.strip() and kb.strip().lower() not in btn_label.lower():
            btn_label = f"{btn_label} [{kb.strip()}]"
        est_w = estimate_text_width_px(btn_label, body_sz) + 44.0
        if allow_fill and est_w > 240.0:
            btn_w_spec: Any = "fill"
        else:
            cap_w = max(240.0, min(avail_width, 460.0))
            btn_w_spec = _fixed(clamp(est_w, 108.0, cap_w))
        btn_h = max(min_hit, 42.0 if not compact else 36.0)
        st = ir.state if ir.state in {"normal", "hover", "pressed", "disabled"} else "normal"
        return {
            "type": "button",
            "id": f"w_{ir.id}",
            "label": btn_label,
            "variant": variant,
            "state": st,
            "layout": _layout(btn_w_spec, _fixed(btn_h), semantic_id=sem, data_binding=bind),
        }

    if role == "nav_item":
        is_active = ir.state in ("selected", "active") or bool(m.get("selected", False))
        if sidebar_nav:
            return {
                "type": "button",
                "id": f"w_{ir.id}",
                "label": ir.content,
                "variant": "secondary" if is_active else "ghost",
                "state": "normal",
                "text_align": "left",
                "layout": _layout("fill", _fixed(max(min_hit, 38.0)), semantic_id=sem, data_binding=bind),
            }
        est_w = estimate_text_width_px(ir.content, label_sz) + 36.0
        w_spec = "fill" if allow_fill else _fixed(clamp(est_w, 92.0, min(avail_width, 260.0)))
        return {
            "type": "button",
            "id": f"w_{ir.id}",
            "label": ir.content,
            "variant": "secondary" if is_active else "ghost",
            "state": "normal",
            "layout": _layout(w_spec, _fixed(max(min_hit, 36.0)), semantic_id=sem, data_binding=bind),
        }

    if role in ("status_badge", "match_timer", "squad_status", "minimap_status"):
        est_w = estimate_text_width_px(ir.content, label_sz) + 38.0
        if allow_fill or est_w > max(240.0, avail_width * 0.92):
            bw_spec: Any = "fill"
        else:
            bw_spec = _fixed(clamp(est_w, 118.0, min(avail_width, 460.0)))
        bh = height_override if height_override is not None else (36.0 if is_comic_style else (30.0 if compact else 34.0))
        accent = m.get("accent") or (pal["accent_secondary"] if role == "match_timer" else pal["bg_secondary"])
        return {
            "type": "badge",
            "id": f"w_{ir.id}",
            "text": ir.content,
            "accent": accent,
            "layout": _layout(bw_spec, _fixed(bh), semantic_id=sem, data_binding=bind),
        }

    if role == "category_nav":
        tabs = m.get("tabs") or m.get("options")
        if not isinstance(tabs, list) or not tabs:
            tabs = [t.strip() for t in re.split(r"[|/·]+", ir.content) if t.strip()] or ["全部"]
        return {
            "type": "tab_bar",
            "id": f"w_{ir.id}",
            "tabs": [str(t) for t in tabs],
            "active_index": int(m.get("active_index", 0)),
            "notification_dots": list(m.get("notification_dots", [])),
            "layout": _layout("fill", _fixed(40.0 if not compact else 34.0), semantic_id=sem, data_binding=bind),
        }

    if role == "setting_segmented":
        opts = m.get("options") or m.get("tabs")
        if not isinstance(opts, list) or not opts:
            # Split tail after '·' by '/' if formatted like '主题 · 浅色 / 深色 / 系统'
            tail = ir.content.split("·")[-1] if "·" in ir.content else ir.content
            opts = [t.strip() for t in re.split(r"[|/]+", tail) if t.strip()] or ["默认"]
        sel = m.get("selected", m.get("active_index", 0))
        if isinstance(sel, str) and sel in opts:
            active_idx = opts.index(sel)
        else:
            active_idx = int(sel) if isinstance(sel, int) and 0 <= sel < len(opts) else 0
        lbl_h = estimate_label_height_px(ir.content, avail_width, body_sz, min_h=24.0)
        return {
            "type": "column",
            "id": f"w_{ir.id}",
            "layout": _layout("fill", _fixed(lbl_h + 42.0), gap=6.0, semantic_id=sem, data_binding=bind),
            "children": [
                {
                    "type": "label",
                    "id": f"w_{ir.id}_lbl",
                    "text": ir.content,
                    "role": "body",
                    "align": "left",
                    "layout": _layout("fill", _fixed(lbl_h)),
                },
                {
                    "type": "tab_bar",
                    "id": f"w_{ir.id}_tabs",
                    "tabs": [str(o) for o in opts],
                    "active_index": active_idx,
                    "notification_dots": [],
                    "layout": _layout("fill", _fixed(36.0)),
                },
            ],
        }

    if role == "quest_milestone":
        # Always render quest milestones as editorial journal/progress list rows (never modern iOS switches!)
        is_done = bool(m.get("checked", m.get("done", ir.state in ("completed", "done"))))
        h = max(min_hit, 44.0 if not compact else 40.0)
        return {
            "type": "list_item",
            "id": f"w_{ir.id}",
            "title": ir.content,
            "subtitle": m.get("subtitle") or m.get("description"),
            "badge_text": m.get("badge_text") or ("已完成" if is_done else "进行中"),
            "action_label": None,
            "selected": False,
            "accent": pal["success"] if is_done else pal["accent_primary"],
            "emblem": _valid_emblem(m.get("emblem"), "talisman" if is_done else "star"),
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }

    if role == "browser_item" and (isinstance(m.get("entries"), list) or isinstance(m.get("tabs"), list)):
        kids: List[Dict[str, Any]] = [
            {
                "type": "label",
                "id": f"w_{ir.id}_title",
                "text": ir.content,
                "role": "subtitle",
                "align": "left",
                "layout": _layout("fill", _fixed(estimate_label_height_px(ir.content, avail_width - 16, label_sz, 24.0))),
            }
        ]
        if isinstance(m.get("tabs"), list) and m["tabs"]:
            kids.append({
                "type": "tab_bar",
                "id": f"w_{ir.id}_tabs",
                "tabs": [str(t) for t in m["tabs"]],
                "active_index": 0,
                "notification_dots": [],
                "layout": _layout("fill", _fixed(max(min_hit, 38.0))),
            })
        for ei, entry in enumerate(m.get("entries", [])[:4]):
            kids.append({
                "type": "list_item",
                "id": f"w_{ir.id}_e{ei}",
                "title": str(entry),
                "subtitle": None,
                "badge_text": None,
                "action_label": None,
                "selected": ei == 0,
                "accent": None,
                "emblem": "core",
                "layout": _layout("fill", _fixed(max(min_hit, 40.0))),
            })
        return {
            "type": "column",
            "id": f"w_{ir.id}",
            "layout": _layout("fill", "fill", gap=6.0, semantic_id=sem, data_binding=bind),
            "children": kids,
        }

    if role in ("quest_item", "browser_item"):
        h = height_override if height_override is not None else (58.0 if not compact else 48.0)
        is_done_q = ir.state in ("completed", "done") or str(m.get("status", "")).lower() == "completed"
        bdg = (
            m.get("badge_text")
            or m.get("wax_seal")
            or ("已归档" if is_done_q else m.get("progress_text") or m.get("tag"))
        )
        return {
            "type": "list_item",
            "id": f"w_{ir.id}",
            "title": ir.content,
            "subtitle": m.get("subtitle"),
            "badge_text": str(bdg) if bdg else None,
            "action_label": m.get("action_label"),
            "selected": bool(m.get("selected", ir.state == "selected")),
            "accent": m.get("accent") or (pal["success"] if is_done_q else pal["accent_primary"] if ir.state == "selected" else None),
            "emblem": _valid_emblem(m.get("emblem"), "talisman" if is_done_q else "spirit_lotus" if role == "quest_item" else "auto"),
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }

    if role == "timeline_track":
        track_color = m.get("accent") or m.get("color") or pal["accent_primary"]
        clip_type = str(m.get("clip_type") or "").strip()
        clips = m.get("clips")
        if not isinstance(clips, list) or not clips:
            clips = [{"start": 0.05, "duration": 0.40, "label": ir.content, "color": track_color}]
        raw_items: List[Tuple[Dict[str, Any], float, float, bool]] = []
        max_end = 0.0
        for cl in clips:
            if not isinstance(cl, dict):
                continue
            has_bars = ("start_bar" in cl) or ("bars" in cl)
            raw_s = float(cl.get("start", cl.get("start_bar", 0.0)))
            raw_d = float(cl.get("duration", cl.get("bars", 0.25)))
            max_end = max(max_end, raw_s + raw_d)
            raw_items.append((cl, raw_s, raw_d, has_bars))
        use_bar_norm = (
            (total_bars is not None and total_bars > 1.05)
            or max_end > 1.05
            or any(x[3] for x in raw_items)
        )
        denom = (
            float(total_bars)
            if (total_bars is not None and total_bars > 1.05)
            else (max(12.0, float(math.ceil(max_end))) if use_bar_norm else 1.0)
        )
        norm_clips = []
        for ci, (cl, raw_s, raw_d, _) in enumerate(raw_items):
            if use_bar_norm:
                s_norm = clamp(raw_s / denom, 0.0, 0.96)
                d_norm = clamp(raw_d / denom, 0.04, max(0.04, 1.0 - s_norm))
            else:
                s_norm = clamp(raw_s, 0.0, 0.98)
                d_norm = clamp(raw_d, 0.02, max(0.02, 1.0 - s_norm))
            raw_lbl = str(cl.get("label", "")).strip()
            if not raw_lbl:
                prefix = clip_type.upper() if clip_type else "CLIP"
                raw_lbl = f"{prefix} {chr(65 + (ci % 26))}"
            norm_clips.append({
                "start": round(s_norm, 3),
                "duration": round(d_norm, 3),
                "label": raw_lbl,
                "color": cl.get("color") or track_color,
            })
        clip_style = _infer_clip_style(ir)
        track_h = height_override if height_override is not None else (
            (78.0 if not compact else 68.0) if show_ruler else (64.0 if not compact else 54.0)
        )
        track_node: Dict[str, Any] = {
            "type": "timeline_track",
            "id": f"w_{ir.id}",
            "name": ir.content,
            "muted": bool(m.get("muted", False)),
            "solo": bool(m.get("solo", False)),
            "accent": track_color,
            "beat_divisions": int(m.get("beat_divisions", 16)),
            "show_ruler": bool(show_ruler),
            "clip_style": clip_style,
            "clips": norm_clips,
            "layout": _layout("fill", _fixed(track_h), semantic_id=sem, data_binding=bind),
        }
        if playhead is not None:
            track_node["playhead"] = round(clamp(float(playhead), 0.0, 1.0), 3)
        return track_node

    if role == "setting_toggle":
        h = max(min_hit, 48.0 if m.get("description") else 42.0)
        return {
            "type": "toggle_switch",
            "id": f"w_{ir.id}",
            "label": ir.content,
            "description": m.get("description"),
            "checked": bool(m.get("checked", False)),
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }

    if role in ("setting_slider", "inspector_param"):
        if role == "inspector_param" and "value" not in m:
            low_eq = f"{ir.id} {ir.content}".lower()
            if "eq" in low_eq or "均衡器" in ir.content:
                eq_pts = m.get("points") if isinstance(m.get("points"), list) else [
                    [0.08, 0.56],
                    [0.24, 0.44],
                    [0.56, 0.74],
                    [0.80, 0.58],
                    [0.94, 0.62],
                ]
                return {
                    "type": "eq_curve",
                    "id": f"w_{ir.id}",
                    "title": ir.content,
                    "accent": m.get("accent") or pal.get("accent_primary") or "#38BDF8",
                    "points": eq_pts,
                    "layout": _layout("fill", _fixed(118.0), semantic_id=sem, data_binding=bind),
                }
            # Non-numeric inspector module -> clean recessed card
            h = estimate_label_height_px(ir.content, avail_width - 20.0, label_sz, min_h=34.0) + 18.0
            return {
                "type": "panel",
                "id": f"w_{ir.id}",
                "title": None,
                "panel_style": "recessed",
                "layout": _layout("fill", _fixed(h), padding=_edges(8, 10, 8, 10), semantic_id=sem, data_binding=bind),
                "children": [{
                    "type": "label",
                    "id": f"w_{ir.id}_lbl",
                    "text": ir.content,
                    "role": "caption",
                    "align": "left",
                    "layout": _layout("fill", "fill"),
                }],
            }
        h = max(min_hit, 42.0)
        val_f = clamp(float(m.get("value", 0.5)), 0.0, 1.0)
        val_txt = str(m.get("value_text") or m.get("display") or f"{int(round(val_f * 100))}%")
        raw_lbl = ir.content.strip()
        clean_lbl = raw_lbl
        if val_txt and raw_lbl.endswith(val_txt):
            stripped = raw_lbl[: -len(val_txt)].rstrip(" ·:-：|/")
            if len(stripped) >= 2:
                clean_lbl = stripped
        return {
            "type": "slider",
            "id": f"w_{ir.id}",
            "label": clean_lbl,
            "value": round(val_f, 3),
            "value_text": val_txt,
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }

    if role == "setting_input":
        dark = relative_luminance(hex_to_rgb(pal["bg_primary"])) < 0.35
        is_err = has_error or ir.state == "error" or bool(m.get("error_text"))
        raw_val = str(m.get("value") or "").strip()
        if "·" in ir.content:
            parts = [p.strip() for p in ir.content.split("·", 1)]
            field_lbl = parts[0] or ir.content
            field_val = raw_val or parts[1]
        else:
            field_lbl = ir.content
            field_val = raw_val or ir.content
        lbl_h = estimate_label_height_px(field_lbl, avail_width, body_sz, min_h=24.0)
        box_h = max(min_hit, 40.0)
        input_bg = pal["bg_primary"] if dark else "#FFFFFF"
        input_border = pal["danger"] if is_err else (pal["frame_outer"] if dark else "#CBD5E1")
        kids_in: List[Dict[str, Any]] = [
            {
                "type": "label",
                "id": f"w_{ir.id}_lbl",
                "text": field_lbl,
                "role": "body",
                "align": "left",
                "layout": _layout("fill", _fixed(lbl_h)),
            },
            {
                "type": "panel",
                "id": f"w_{ir.id}_box",
                "title": None,
                "panel_style": "hairline",
                "nine_slice": False,
                "skin": {
                    "bg_override": input_bg,
                    "border_override": input_border,
                },
                "layout": _layout("fill", _fixed(box_h), padding=_edges(6, 12, 6, 12), align="center", justify="center"),
                "children": [
                    {
                        "type": "label",
                        "id": f"w_{ir.id}_val",
                        "text": field_val,
                        "role": "body",
                        "align": "left",
                        "layout": _layout("fill", _fixed(24.0)),
                    }
                ],
            },
        ]
        total_h = lbl_h + 6.0 + box_h
        err_txt = str(m.get("error_text") or "").strip()
        if err_txt:
            eh = estimate_label_height_px(err_txt, avail_width, label_sz, min_h=20.0)
            err_color = ensure_wcag_contrast(pal["danger"], pal["bg_primary"], min_ratio=4.8)
            kids_in.append({
                "type": "label",
                "id": f"w_{ir.id}_err",
                "text": err_txt,
                "role": "caption",
                "align": "left",
                "color_override": err_color,
                "layout": _layout("fill", _fixed(eh)),
            })
            total_h += 4.0 + eh
        return {
            "type": "column",
            "id": f"w_{ir.id}",
            "layout": _layout("fill", _fixed(total_h), gap=6.0, semantic_id=sem, data_binding=bind),
            "children": kids_in,
        }

    if role == "validation_error":
        h = estimate_label_height_px(ir.content, avail_width, label_sz, min_h=30.0)
        return {
            "type": "label",
            "id": f"w_{ir.id}",
            "text": ir.content,
            "role": "caption",
            "align": "left",
            "color_override": pal["danger"],
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }

    if role == "interaction_hint":
        spans = m.get("spans") if isinstance(m.get("spans"), list) else _parse_rich_text_spans(ir.content, style_data)
        h = estimate_label_height_px(ir.content, avail_width, label_sz, min_h=28.0)
        return {
            "type": "rich_text",
            "id": f"w_{ir.id}",
            "role": "caption",
            "align": "left",
            "spans": spans,
            "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
        }

    if role == "speech_callout":
        stroke_g = style_data["geometry"].get("stroke_grammar", "default")
        p_style = "speech_bubble" if stroke_g in ("comic_wobble", "double_ink_halo") else "hairline"
        h = estimate_label_height_px(ir.content, avail_width - 28.0, body_sz, min_h=52.0) + 18.0
        panel: Dict[str, Any] = {
            "type": "panel",
            "id": f"w_{ir.id}",
            "title": None,
            "panel_style": p_style,
            "nine_slice": False,
            "layout": _layout("fill", _fixed(h), padding=_edges(10, 14, 10, 14), semantic_id=sem, data_binding=bind),
            "children": [
                {
                    "type": "label",
                    "id": f"w_{ir.id}_lbl",
                    "text": ir.content,
                    "role": "body",
                    "align": "left",
                    "layout": _layout("fill", "fill"),
                }
            ],
        }
        if p_style == "speech_bubble":
            panel["bubble_tail"] = "bottom_left"
        return panel

    if role in ("item_detail", "quest_detail"):
        raw_r = str(m.get("raw_semantic_role") or "").lower()
        title_sz = float(typo.get("title_size", 24.0))
        sub_sz = float(typo.get("subtitle_size", 18.0))
        children: List[Dict[str, Any]] = []
        if m.get("subtitle"):
            # Chapter / item header carrying a metadata subtitle: Title FIRST, metadata caption SECOND!
            hdr_role = "title" if (len(ir.content) <= 18 and not compact) else "subtitle"
            hdr_fs = title_sz if hdr_role == "title" else sub_sz
            h_hdr = estimate_label_height_px(ir.content, avail_width - 20.0, hdr_fs, min_h=30.0)
            children.append({
                "type": "label",
                "id": f"w_{ir.id}_hdr",
                "text": ir.content,
                "role": hdr_role,
                "align": "left",
                "layout": _layout("fill", _fixed(h_hdr)),
            })
            sub_txt = str(m["subtitle"])
            h_sub = estimate_label_height_px(sub_txt, avail_width - 20.0, label_sz, min_h=22.0)
            children.append({
                "type": "label",
                "id": f"w_{ir.id}_sub",
                "text": sub_txt,
                "role": "caption",
                "align": "left",
                "layout": _layout("fill", _fixed(h_sub)),
            })
            return {
                "type": "column",
                "id": f"w_{ir.id}",
                "layout": _layout("fill", _fixed(h_hdr + h_sub + 4.0), gap=4.0, semantic_id=sem, data_binding=bind),
                "children": children,
            }
        is_narrative = raw_r == "quest_narrative" or len(ir.content) >= 42
        max_ln = 4 if is_narrative else 3
        if raw_r == "item_detail_stats":
            lbl_nodes, txt_h = _wrapped_label_nodes(
                f"w_{ir.id}_body",
                ir.content,
                avail_width - 18.0,
                body_sz,
                role="body",
                max_lines=3,
            )
            return {
                "type": "panel",
                "id": f"w_{ir.id}",
                "title": None,
                "panel_style": "hairline",
                "nine_slice": False,
                "layout": _layout("fill", _fixed(max(38.0, txt_h + 12.0)), padding=_edges(6, 10, 6, 10), gap=3.0, justify="start", semantic_id=sem, data_binding=bind),
                "children": lbl_nodes,
            }
        lbl_nodes, txt_h = _wrapped_label_nodes(
            f"w_{ir.id}_body",
            ir.content,
            avail_width - 20.0,
            body_sz,
            role="body",
            max_lines=max_ln,
        )
        return {
            "type": "column",
            "id": f"w_{ir.id}",
            "layout": _layout("fill", _fixed(max(32.0, txt_h + (6.0 if is_narrative else 2.0))), gap=4.0, semantic_id=sem, data_binding=bind),
            "children": lbl_nodes,
        }

    if role == "metric_kpi":
        return {
            "type": "panel",
            "id": f"w_{ir.id}",
            "title": None,
            "panel_style": "hairline",
            "nine_slice": False,
            "layout": _layout("fill", _fixed(64.0), padding=_edges(10, 14, 10, 14), align="start", justify="center", semantic_id=sem, data_binding=bind),
            "children": [
                {
                    "type": "label",
                    "id": f"w_{ir.id}_val",
                    "text": ir.content,
                    "role": "subtitle",
                    "align": "left",
                    "layout": _layout("fill", _fixed(28.0)),
                }
            ],
        }

    # Default fallback -> Label (handles header_title, body_copy, setting_input, custom roles)
    lbl_role = "title" if role == "header_title" else ("subtitle" if role == "setting_input" else "body")
    fs = float(typo.get("title_size", 24.0)) if lbl_role == "title" else body_sz
    h = estimate_label_height_px(ir.content, avail_width, fs, min_h=28.0)
    return {
        "type": "label",
        "id": f"w_{ir.id}",
        "text": ir.content,
        "role": lbl_role,
        "align": "left",
        "layout": _layout("fill", _fixed(h), semantic_id=sem, data_binding=bind),
    }


def _collect_unplaced_nodes(
    ui_ir: UIIR,
    placed: Set[str],
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    avail_width: float = 360.0,
    exclude_ids: Optional[Set[str]] = None,
) -> List[Dict[str, Any]]:
    """Safety net ensuring ZERO required UIIRNodes can ever be dropped (and NEVER duplicating reserved nodes)."""
    excl = exclude_ids or set()
    extras: List[Dict[str, Any]] = []
    for n in ui_ir.nodes:
        if n.required and n.id not in placed and n.id not in excl:
            extras.append(
                _node_to_ui_widget(
                    n, style_data, viewport, avail_width=avail_width, compact=True, placed=placed, allow_fill=True
                )
            )
    return extras


# ---------------------------------------------------------------------------
# Structural Signature Extractor (for distinctness scoring — color-independent!)
# ---------------------------------------------------------------------------


def compute_structural_signature(
    archetype: str,
    macro_zones: List[Dict[str, Any]],
    focal_zone: str,
    secondary_disclosure: str,
    ui_spec: Dict[str, Any],
) -> Dict[str, Any]:
    """Compute a purely structural topological fingerprint (zero color fields!)."""
    type_counts: Dict[str, int] = {}
    panel_styles: Dict[str, int] = {}
    max_depth = 0
    uses_anchor = False
    uses_dock = False
    uses_rich_text = False
    uses_timeline = False
    grid_cols: List[int] = []

    def _walk(node: Dict[str, Any], depth: int) -> None:
        nonlocal max_depth, uses_anchor, uses_dock, uses_rich_text, uses_timeline
        if not isinstance(node, dict):
            return
        max_depth = max(max_depth, depth)
        t = str(node.get("type", "unknown"))
        type_counts[t] = type_counts.get(t, 0) + 1
        if t == "panel":
            ps = str(node.get("panel_style", "elevated"))
            panel_styles[ps] = panel_styles.get(ps, 0) + 1
        elif t == "anchor_overlay":
            uses_anchor = True
            for it in node.get("items", []):
                if isinstance(it, dict) and isinstance(it.get("node"), dict):
                    _walk(it["node"], depth + 1)
        elif t == "dock_split":
            uses_dock = True
            for p in node.get("panes", []):
                if isinstance(p, dict) and isinstance(p.get("node"), dict):
                    _walk(p["node"], depth + 1)
        elif t == "rich_text":
            uses_rich_text = True
        elif t == "timeline_track":
            uses_timeline = True
        elif t == "grid":
            grid_cols.append(int(node.get("columns", 1)))
        for ch in node.get("children", []):
            _walk(ch, depth + 1)

    _walk(ui_spec.get("root", {}), 0)
    focal_box = [0.25, 0.25, 0.5, 0.5]
    for z in macro_zones:
        if z.get("name") == focal_zone and isinstance(z.get("bbox_norm"), list):
            focal_box = z["bbox_norm"]
            break

    return {
        "archetype": archetype,
        "zone_count": len(macro_zones),
        "zone_names": [z.get("name", "") for z in macro_zones],
        "zone_boxes": [z.get("bbox_norm", [0, 0, 1, 1]) for z in macro_zones],
        "focal_zone": focal_zone,
        "focal_bbox_norm": focal_box,
        "secondary_disclosure": secondary_disclosure,
        "max_depth": max_depth,
        "node_type_counts": type_counts,
        "panel_style_counts": panel_styles,
        "grid_columns": grid_cols,
        "uses_anchor_overlay": uses_anchor,
        "uses_dock_split": uses_dock,
        "uses_rich_text": uses_rich_text,
        "uses_timeline_track": uses_timeline,
    }


# ---------------------------------------------------------------------------
# Helper: Style-aware Container Framing (Anti-Form VisualBudget)
# ---------------------------------------------------------------------------


def _outer_frame_style(style_data: Dict[str, Any], is_minimalist: bool) -> str:
    sg = style_data["geometry"].get("stroke_grammar", "default")
    if is_minimalist or sg == "none":
        return "hairline" if sg == "hairline" else "frameless"
    if sg == "hairline":
        return "hairline"
    return "elevated"


def _subpanel_style(vb: VisualBudget, prefer_calm: bool = True) -> str:
    if vb.allow_borderless_subpanels and vb.boundary <= 0.28:
        return "frameless" if prefer_calm else "hairline"
    if vb.allow_borderless_subpanels and prefer_calm:
        return "frameless"
    return "section_card"


def _backdrop_for_style(style_data: Dict[str, Any], screen_category: str) -> Tuple[Optional[str], bool]:
    pal = style_data["palette"]
    dark = relative_luminance(hex_to_rgb(pal["bg_primary"])) < 0.35
    sg = style_data["geometry"].get("stroke_grammar", "default")
    if screen_category == "hud":
        # Dark neutral stage backdrop to evaluate HUD edge anchoring & low occlusion
        return "#141A24", False
    if screen_category == "creative_workspace":
        return pal["bg_primary"], False
    if screen_category == "form_settings" and not dark:
        return "#F8FAFC", False
    if screen_category == "form_settings" or sg == "none":
        return pal["bg_secondary"] if not dark else pal["bg_primary"], False
    return ("#0F1117" if dark else "#17161B"), True


def _wrap_modal_canvas(
    root_panel: Dict[str, Any],
    viewport: ViewportSpec,
    style_data: Dict[str, Any],
    screen_category: str,
    *,
    margin_frac_x: float = 0.045,
    margin_frac_y: float = 0.055,
) -> Dict[str, Any]:
    mx = max(viewport.safe_area.left, round(viewport.width * margin_frac_x))
    my = max(viewport.safe_area.top, round(viewport.height * margin_frac_y))
    # Prevent centered modal dialogs from over-stretching horizontally on wide 16:9+ screens
    if viewport.height > 0 and (viewport.width / viewport.height) > 1.60 and screen_category in ("inventory_skill", "modal"):
        ideal_w = round(viewport.height * 1.54)
        extra_mx = max(0, (viewport.width - ideal_w) // 2)
        mx = max(mx, extra_mx)
    bg_col, vignette = _backdrop_for_style(style_data, screen_category)
    return {
        "canvas_width": viewport.width,
        "canvas_height": viewport.height,
        "backdrop_color": bg_col,
        "backdrop_vignette": vignette,
        "root": {
            "type": "column",
            "id": "viewport_safe_margin",
            "layout": _layout("fill", "fill", padding=_edges(my, mx, my, mx), align="stretch", justify="center"),
            "children": [root_panel],
        },
    }


def _build_actions_row(
    actions: List[UIIRNode],
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    placed: Set[str],
    *,
    justify: str = "end",
    row_id: str = "footer_actions",
    max_row_width: Optional[float] = None,
    min_w_override: Optional[float] = None,
    height_override: Optional[float] = None,
) -> Dict[str, Any]:
    row_w = max_row_width if max_row_width is not None else viewport.width * 0.86
    per_btn_avail = max(240.0, min(460.0, row_w / max(1, len(actions)) - 12.0))
    body_sz = float(style_data.get("typography", {}).get("body_size", 15.0))
    any_long = any(estimate_text_width_px(a.content, body_sz) + 44.0 > per_btn_avail for a in actions)
    narrow = viewport.width < 1000
    is_comic_style = style_data.get("geometry", {}).get("stroke_grammar") in ("comic_wobble", "double_ink_halo")
    if min_w_override is not None:
        min_cta_w = min_w_override if not narrow else min(min_w_override, 160.0)
    elif is_comic_style:
        min_cta_w = 196.0 if not narrow else 160.0
    else:
        min_cta_w = 152.0 if narrow else 176.0
    base_h = height_override if height_override is not None else (48.0 if is_comic_style and not narrow else (40.0 if narrow else 46.0))
    cta_h = max(base_h, viewport.min_hit_target)
    children = []
    for a in actions:
        w_node = _node_to_ui_widget(
            a,
            style_data,
            viewport,
            avail_width=max(per_btn_avail, 360.0),
            compact=narrow,
            placed=placed,
            allow_fill=any_long,
        )
        # Ensure commercial-grade CTA visual presence (never timid tiny footer pills!)
        if not any_long and isinstance(w_node.get("layout", {}).get("width"), dict) and "fixed" in w_node["layout"]["width"]:
            target_min = min_cta_w + (16.0 if (a.semantic_role == "primary_action" and not is_comic_style) else 0.0)
            w_node["layout"]["width"]["fixed"] = round(max(float(w_node["layout"]["width"]["fixed"]), target_min), 1)
        w_node["layout"]["height"] = _fixed(cta_h)
        children.append(w_node)
    return {
        "type": "row",
        "id": row_id,
        "layout": _layout("fill", _fixed(cta_h + 4.0), gap=14.0, align="center", justify=justify),
        "children": children,
    }


def _build_nav_group(
    navs: List[UIIRNode],
    nav_items: List[UIIRNode],
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    placed: Set[str],
    *,
    vertical: bool = False,
    avail_width: float = 800.0,
    group_id: str = "nav_group",
) -> Optional[Dict[str, Any]]:
    """Render either a single `category_nav` TabBar or a group of individual `nav_item` buttons."""
    if navs:
        return _node_to_ui_widget(navs[0], style_data, viewport, avail_width=avail_width, compact=viewport.is_compact, placed=placed)
    if not nav_items:
        return None
    if vertical:
        kids = []
        for idx, ni in enumerate(nav_items):
            if idx == 0 and ni.state == "normal" and not any(x.state in ("selected", "active") for x in nav_items):
                ni_copy = copy.copy(ni)
                ni_copy.state = "selected"
                kids.append(_node_to_ui_widget(ni_copy, style_data, viewport, avail_width=avail_width, compact=True, placed=placed, sidebar_nav=True))
            else:
                kids.append(_node_to_ui_widget(ni, style_data, viewport, avail_width=avail_width, compact=True, placed=placed, sidebar_nav=True))
        return {
            "type": "column",
            "id": group_id,
            "layout": _layout("fill", "auto", gap=6.0),
            "children": kids,
        }
    kids = []
    for idx, ni in enumerate(nav_items):
        if idx == 0 and ni.state == "normal" and not any(x.state in ("selected", "active") for x in nav_items):
            ni_copy = copy.copy(ni)
            ni_copy.state = "selected"
            kids.append(_node_to_ui_widget(ni_copy, style_data, viewport, avail_width=avail_width / max(1, len(nav_items)), compact=True, placed=placed, allow_fill=True))
        else:
            kids.append(_node_to_ui_widget(ni, style_data, viewport, avail_width=avail_width / max(1, len(nav_items)), compact=True, placed=placed, allow_fill=True))
    return {
        "type": "row",
        "id": group_id,
        "layout": _layout("fill", _fixed(max(38.0, viewport.min_hit_target)), gap=8.0, align="center", justify="start"),
        "children": kids,
    }


def _warm_currency_tint(badge: UIIRNode, idx: int) -> str:
    """Return warm Q-version tinted capsule color for currency/capacity badges."""
    low = f"{badge.id} {badge.content} {badge.data_binding or ''}".lower()
    if any(k in low for k in ("gold", "金币", "coin")):
        return "#FFE49E"
    if any(k in low for k in ("gem", "灵钻", "钻", "crystal")):
        return "#BDE8FF"
    if any(k in low for k in ("cap", "容量", "slot")):
        return "#F5D5B8"
    palette = ("#FFE49E", "#BDE8FF", "#F5D5B8")
    return palette[idx % len(palette)]


def _build_badges_strip(
    badges: List[UIIRNode],
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    placed: Set[str],
    *,
    avail_width: float = 900.0,
    strip_id: str = "top_status_strip",
    currency_mode: bool = False,
    pill_height: Optional[float] = None,
) -> Dict[str, Any]:
    """Build a responsive badge strip that auto-switches to a 2-col fill grid on stress-length badges."""
    label_sz = float(style_data.get("typography", {}).get("label_size", 13.0))
    is_comic_style = style_data.get("geometry", {}).get("stroke_grammar") in ("comic_wobble", "double_ink_halo")
    is_light = relative_luminance(hex_to_rgb(style_data["palette"]["bg_primary"])) >= 0.35
    bh = pill_height if pill_height is not None else (36.0 if is_comic_style else 34.0)
    est_widths = [estimate_text_width_px(b.content, label_sz) + 38.0 for b in badges]
    total_w = sum(est_widths) + max(0, len(badges) - 1) * 8.0
    is_stress_strip = len(badges) >= 2 and (total_w > avail_width * 0.94 or max(est_widths, default=0.0) > 280.0)
    if is_stress_strip:
        cols = 2
        rows = (len(badges) + cols - 1) // cols
        return {
            "type": "grid",
            "id": strip_id,
            "columns": cols,
            "layout": _layout("fill", _fixed(rows * bh + max(0, rows - 1) * 6.0), gap=6.0, align="stretch"),
            "children": [
                _node_to_ui_widget(b, style_data, viewport, avail_width=avail_width / cols, compact=True, placed=placed, allow_fill=True, height_override=bh)
                for b in badges
            ],
        }

    is_currency_strip = currency_mode or any(b.meta.get("raw_semantic_role") == "currency_badge" for b in badges)
    if is_currency_strip:
        kids: List[Dict[str, Any]] = []
        for idx, b in enumerate(badges):
            w_b = _node_to_ui_widget(
                b,
                style_data,
                viewport,
                avail_width=max(200.0, avail_width / max(1, len(badges))),
                compact=False,
                placed=placed,
                allow_fill=False,
                height_override=bh,
            )
            if is_light and not b.meta.get("accent"):
                w_b["accent"] = _warm_currency_tint(b, idx)
            if isinstance(w_b.get("layout", {}).get("width"), dict) and "fixed" in w_b["layout"]["width"]:
                w_b["layout"]["width"]["fixed"] = round(max(float(w_b["layout"]["width"]["fixed"]), 132.0), 1)
            kids.append(w_b)
        return {
            "type": "row",
            "id": strip_id,
            "layout": _layout("fill", _fixed(bh + 2.0), gap=10.0, align="center", justify="end"),
            "children": kids,
        }

    return {
        "type": "row",
        "id": strip_id,
        "layout": _layout("fill", _fixed(bh + 2.0), gap=8.0, align="center", justify="space_between"),
        "children": [
            _node_to_ui_widget(b, style_data, viewport, avail_width=max(240.0, avail_width / max(1, len(badges))), compact=False, placed=placed, allow_fill=True, height_override=bh)
            for b in badges
        ],
    }


# ---------------------------------------------------------------------------
# Category-Specific Multi-Candidate Generators (3 Structurally Distinct Each!)
# ---------------------------------------------------------------------------


def _candidates_inventory_skill(
    ui_ir: UIIR,
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    base_vb: VisualBudget,
) -> List[LayoutCandidateSpec]:
    """T1 (Skill Config) & T2 (Backpack/Gear) — 3 genuinely different macro topologies."""
    heroes = ui_ir.nodes_by_role("hero_profile")
    vitals = ui_ir.nodes_by_role("vital_meter")
    badges = ui_ir.nodes_by_role("status_badge")
    skills = ui_ir.nodes_by_role("skill_slot")
    items = ui_ir.nodes_by_role("item_slot")
    equips = ui_ir.nodes_by_role("equip_slot")
    details = ui_ir.nodes_by_role("item_detail")
    navs = ui_ir.nodes_by_role("category_nav")
    nav_items = ui_ir.nodes_by_role("nav_item")
    hints = ui_ir.nodes_by_role("interaction_hint", "speech_callout")
    actions = ui_ir.nodes_by_role("secondary_action", "danger_action", "primary_action")
    # Put primary action last (rightmost) for natural reading flow
    actions = [a for a in actions if a.semantic_role != "primary_action"] + [a for a in actions if a.semantic_role == "primary_action"]
    action_ids = {a.id for a in actions}

    is_backpack = len(items) > 0 and len(skills) == 0
    is_comic_style = style_data.get("geometry", {}).get("stroke_grammar") in ("comic_wobble", "double_ink_halo")
    primary_slots = items if is_backpack else (skills + items + equips)
    slot_cols = 4 if len(primary_slots) >= 6 else max(2, len(primary_slots) or 4)
    if viewport.width < 980 and slot_cols > 4:
        slot_cols = 4
    compact = viewport.is_compact
    narrow = viewport.width < 1000
    outer_ps = _outer_frame_style(style_data, False)
    pad_xy = 16.0 if narrow else 22.0
    m_frac_y = 0.032 if (is_backpack and (compact or viewport.input_mode == "touch")) else (0.042 if is_comic_style else 0.055)
    candidates: List[LayoutCandidateSpec] = []

    # ---- Candidate 0: SplitInspector (Compact Left Hero/Vitals or Grid + Dominant Right Workbench/Inspector) ----
    placed: Set[str] = set()
    vb0 = VisualBudget(
        emphasis=min(0.85, base_vb.emphasis + 0.08),
        ornament=base_vb.ornament,
        boundary=min(0.28, base_vb.boundary),
        density=base_vb.density,
        allow_borderless_subpanels=True,
        outer_halo_color=base_vb.outer_halo_color,
    )
    frame_children: List[Dict[str, Any]] = []
    nav_w0 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.85, group_id="top_nav_strip")
    if nav_w0 is not None:
        frame_children.append(nav_w0)
    if badges:
        frame_children.append(
            _build_badges_strip(
                badges,
                style_data,
                viewport,
                placed,
                avail_width=viewport.width * 0.85,
                strip_id="top_status_strip",
                currency_mode=is_backpack,
                pill_height=36.0 if is_comic_style else 34.0,
            )
        )

    if is_backpack:
        # Left ~64% Vault Grid + Right Selected Item Inspector with HeroStage spotlight!
        insp_w = clamp(round(viewport.width * 0.295), 296.0, 368.0)
        grid_panel = {
            "type": "panel",
            "id": "vault_grid_zone",
            "title": None,
            "panel_style": "recessed" if vb0.boundary > 0.20 else "frameless",
            "layout": _layout("fill", "fill", padding=_edges(10, 10, 10, 10), gap=10.0, weight=1.75),
            "children": [
                {
                    "type": "grid",
                    "id": "item_vault_grid",
                    "columns": slot_cols,
                    "layout": _layout("fill", "fill", gap=10.0, align="stretch", justify="center"),
                    "children": [_node_to_ui_widget(s, style_data, viewport, compact=compact, placed=placed) for s in primary_slots],
                }
            ],
        }
        sel_slot = next((s for s in primary_slots if s.state == "selected"), primary_slots[0] if primary_slots else None)
        rarity_zh = {"legendary": "传说", "epic": "史诗", "rare": "稀有", "uncommon": "优秀", "common": "普通"}
        insp_children: List[Dict[str, Any]] = []
        used_spotlight = False
        for d in details:
            dm = d.meta or {}
            raw_r = str(dm.get("raw_semantic_role") or "").lower()
            is_item_hdr = (
                raw_r == "item_detail_header"
                or any(k in dm for k in ("stars", "equipped_by", "rarity"))
            )
            if is_item_hdr and not used_spotlight:
                used_spotlight = True
                placed.add(d.id)
                r_raw = str(dm.get("rarity") or (sel_slot.meta.get("rarity") if sel_slot else "rare")).lower()
                raw_stars = int(dm.get("stars", 0))
                raw_max = int(dm.get("max_stars", 0))
                stars_v = min(5, raw_stars) if raw_stars > 0 else 0
                max_stars_v = min(5, max(stars_v, raw_max)) if raw_max > 0 else stars_v
                stamp_k = dm.get("stamp_key") if "stamp_key" in dm else (sel_slot.meta.get("stamp_key") if sel_slot else None)
                emblem_k = _valid_emblem(
                    dm.get("emblem") or (sel_slot.meta.get("emblem") if sel_slot else None),
                    _infer_semantic_emblem(d.content, "sword"),
                )
                spot_h = 166.0 if viewport.height >= 710 else 148.0
                insp_children.append({
                    "type": "hero_stage",
                    "id": f"w_{d.id}",
                    "title": d.content,
                    "subtitle": dm.get("equipped_by") or dm.get("subtitle"),
                    "level_badge": dm.get("level_badge") or rarity_zh.get(r_raw, r_raw.upper()),
                    "stars": stars_v,
                    "max_stars": max_stars_v,
                    "emblem": emblem_k,
                    "power_text": dm.get("power_text"),
                    "stamp_key": stamp_k,
                    "layout": _layout("fill", _fixed(spot_h), semantic_id=d.id, data_binding=d.data_binding),
                })
            else:
                if raw_r == "item_detail_stats":
                    insp_children.append({
                        "type": "divider",
                        "id": "detail_stats_div",
                        "title": "属性详情",
                        "layout": _layout("fill", _fixed(20.0)),
                    })
                elif raw_r == "item_detail_description":
                    insp_children.append({
                        "type": "divider",
                        "id": "detail_skill_div",
                        "title": "被动技能",
                        "layout": _layout("fill", _fixed(20.0)),
                    })
                insp_children.append(_node_to_ui_widget(d, style_data, viewport, avail_width=insp_w - 28.0, compact=compact, placed=placed))
        insp_children += [_node_to_ui_widget(e, style_data, viewport, compact=True, placed=placed) for e in equips]
        insp_children += [_node_to_ui_widget(h, style_data, viewport, avail_width=insp_w - 28.0, compact=True, placed=placed) for h in hints]
        insp_children += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=insp_w - 28.0, exclude_ids=action_ids)
        # Distribute detail copy cleanly across inspector height (zero lower-right dead void or flex-shrink!)
        spotlight_nodes = insp_children[:1] if (used_spotlight and insp_children) else []
        detail_body_nodes = insp_children[1:] if (used_spotlight and len(insp_children) > 1) else ([] if used_spotlight else insp_children)
        inspector_stack: List[Dict[str, Any]] = list(spotlight_nodes)
        if detail_body_nodes:
            inspector_stack.append({
                "type": "panel",
                "id": "item_detail_body_card",
                "title": None,
                "panel_style": "frameless",
                "layout": _layout("fill", "fill", padding=_edges(2, 4, 2, 4), gap=6.0, justify="start"),
                "children": detail_body_nodes,
            })
        right_panel = {
            "type": "panel",
            "id": "item_inspector_zone",
            "title": None,
            "panel_style": "section_card",
            "layout": _layout(_fixed(insp_w), "fill", padding=_edges(10, 12, 10, 12), gap=8.0),
            "children": inspector_stack or [{"type": "label", "id": "empty_insp", "text": "选择物品查看详情", "role": "body", "layout": _layout("fill", _fixed(28.0))}],
        }
        main_row = {
            "type": "row",
            "id": "split_vault_inspector",
            "layout": _layout("fill", "fill", gap=16.0, align="stretch"),
            "children": [grid_panel, right_panel],
        }
        macro_zones_0 = [
            {"name": "category_tabs", "bbox_norm": [0.05, 0.08, 0.90, 0.08]},
            {"name": "vault_grid", "bbox_norm": [0.05, 0.18, 0.58, 0.66]},
            {"name": "item_inspector", "bbox_norm": [0.65, 0.18, 0.30, 0.66]},
            {"name": "action_bar", "bbox_norm": [0.05, 0.86, 0.90, 0.09]},
        ]
        focal_0 = "vault_grid"
        strat_0 = "Left Vault Grid + Right Selected Item HeroStage Inspector"
    else:
        # T1 Candidate 0: Prominent Left Hero+Vitals (zero dead void!) + Dominant Right 4x2 Skill Workbench
        left_w = clamp(round(viewport.width * 0.265), 252.0, 316.0)
        avail_pts_val = next(
            (b.meta.get("available_points") for b in badges if b.meta.get("available_points") is not None),
            None,
        )
        left_kids: List[Dict[str, Any]] = []
        for h in heroes:
            hw = _node_to_ui_widget(h, style_data, viewport, avail_width=left_w, compact=compact, placed=placed)
            # Keep HeroStage crisp and proportional (252px) so no empty bottom void appears inside portrait card
            if len(heroes) == 1:
                hw["layout"]["height"] = _fixed(252.0 if viewport.height >= 710 else 214.0)
                if not hw.get("stars"):
                    hw["stars"] = 4
                    hw["max_stars"] = 5
                if not hw.get("power_text") and avail_pts_val is not None:
                    hw["power_text"] = f"可用点: {avail_pts_val}"
            left_kids.append(hw)
        if vitals:
            vital_h = 34.0 if viewport.height >= 710 else 28.0
            left_kids.append({
                "type": "panel",
                "id": "vitals_calm_group",
                "title": None,
                "panel_style": "section_card",
                "layout": _layout("fill", "fill", padding=_edges(14, 14, 16, 14), gap=14.0, justify="center"),
                "children": [_node_to_ui_widget(v, style_data, viewport, avail_width=left_w - 28, compact=False, placed=placed, height_override=vital_h) for v in vitals],
            })
        left_col = {
            "type": "column",
            "id": "hero_sidebar_col",
            "layout": _layout(_fixed(left_w), "fill", gap=12.0),
            "children": left_kids,
        }
        right_kids: List[Dict[str, Any]] = [
            {
                "type": "divider",
                "id": "skills_heading_div",
                "title": "技能装配区",
                "layout": _layout("fill", _fixed(22.0)),
            },
            {
                "type": "panel",
                "id": "skill_workbench_deck",
                "title": None,
                "panel_style": _subpanel_style(vb0, prefer_calm=False),
                "layout": _layout("fill", "fill", padding=_edges(12, 14, 12, 14), gap=10.0, weight=2.2),
                "children": [
                    {
                        "type": "grid",
                        "id": "skill_matrix_grid",
                        "columns": slot_cols,
                        "layout": _layout("fill", "fill", gap=12.0, align="stretch", justify="center"),
                        "children": [_node_to_ui_widget(s, style_data, viewport, compact=compact, placed=placed) for s in primary_slots],
                    }
                ],
            },
        ]
        if hints or details:
            hint_kids: List[Dict[str, Any]] = [
                {
                    "type": "divider",
                    "id": "hints_heading_div",
                    "title": "交互与操作提示",
                    "layout": _layout("fill", _fixed(22.0)),
                }
            ]
            hint_kids += [_node_to_ui_widget(h, style_data, viewport, avail_width=viewport.width * 0.54, compact=True, placed=placed) for h in (hints + details)]
            right_kids.append({
                "type": "panel",
                "id": "hints_frameless_strip",
                "title": None,
                "panel_style": "section_card",
                "layout": _layout("fill", "auto", padding=_edges(8, 12, 10, 12), gap=6.0),
                "children": hint_kids,
            })
        right_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=viewport.width * 0.55, exclude_ids=action_ids)
        right_col = {
            "type": "column",
            "id": "skills_workbench_col",
            "layout": _layout("fill", "fill", gap=10.0, weight=2.4),
            "children": right_kids,
        }
        main_row = {
            "type": "row",
            "id": "workbench_split",
            "layout": _layout("fill", "fill", gap=18.0, align="stretch"),
            "children": [left_col, right_col],
        }
        macro_zones_0 = [
            {"name": "status_strip", "bbox_norm": [0.05, 0.08, 0.90, 0.07]},
            {"name": "hero_vitals_rail", "bbox_norm": [0.05, 0.17, 0.27, 0.67]},
            {"name": "skill_workbench", "bbox_norm": [0.34, 0.17, 0.61, 0.67]},
            {"name": "footer_cta", "bbox_norm": [0.05, 0.86, 0.90, 0.09]},
        ]
        focal_0 = "skill_workbench"
        strat_0 = "Focal Skill Workbench (Compact Hero Rail + Dominant 4x2 Matrix)"

    frame_children.append(main_row)
    if actions:
        frame_children.append(
            _build_actions_row(
                actions,
                style_data,
                viewport,
                placed,
                justify="end",
                min_w_override=196.0 if is_comic_style else 176.0,
                height_override=48.0 if is_comic_style else 46.0,
            )
        )
    frame_children.extend(_collect_unplaced_nodes(ui_ir, placed, style_data, viewport))

    root_panel_0 = {
        "type": "panel",
        "id": "root_workbench_panel",
        "title": ui_ir.title,
        "panel_style": outer_ps,
        "nine_slice": False,
        "close_button": True,
        "layout": _layout("fill", "fill", padding=_edges(12, pad_xy, 16, pad_xy), gap=12.0),
        "children": frame_children,
    }
    spec0 = _wrap_modal_canvas(root_panel_0, viewport, style_data, ui_ir.screen_category, margin_frac_y=m_frac_y)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_0_split_workbench",
        variant_index=0,
        archetype="SplitInspector",
        strategy_name=strat_0,
        rationale="Primary workbench occupies >60% area with calm frameless secondary groups to eliminate office-form boxing.",
        macro_zones=macro_zones_0,
        focal_zone=focal_0,
        secondary_disclosure="inline_frameless",
        visual_budget=vb0,
        ui_spec=spec0,
        structural_signature=compute_structural_signature("SplitInspector", macro_zones_0, focal_0, "inline_frameless", spec0),
    ))

    # ---- Candidate 1: ModalDialog (Top Hero/Filter Banner + Full-Width Matrix + Split Footer) ----
    placed = set()
    vb1 = VisualBudget(
        emphasis=base_vb.emphasis,
        ornament=min(0.40, base_vb.ornament + 0.05),
        boundary=0.22,
        density=max(0.40, base_vb.density - 0.06),
        allow_borderless_subpanels=True,
        outer_halo_color=base_vb.outer_halo_color,
    )
    c1_children: List[Dict[str, Any]] = []
    nav_w1 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.86, group_id="c1_nav_strip")
    if nav_w1 is not None:
        c1_children.append(nav_w1)

    # Top horizontal HeroBanner combining hero + vitals/status side-by-side!
    top_banner_kids: List[Dict[str, Any]] = []
    if heroes:
        top_banner_kids.append(_node_to_ui_widget(heroes[0], style_data, viewport, avail_width=280.0, compact=True, placed=placed, height_override=128.0 if not compact else 108.0))
    if vitals or badges:
        stat_col_kids: List[Dict[str, Any]] = []
        if badges:
            stat_col_kids.append(_build_badges_strip(badges, style_data, viewport, placed, avail_width=viewport.width * 0.56, strip_id="banner_badges_row"))
        for v in vitals:
            stat_col_kids.append(_node_to_ui_widget(v, style_data, viewport, avail_width=320.0, compact=True, placed=placed))
        top_banner_kids.append({
            "type": "column",
            "id": "banner_stats_col",
            "layout": _layout("fill", "fill", gap=6.0, justify="center", weight=1.6),
            "children": stat_col_kids,
        })
    if top_banner_kids:
        banner_h = (152.0 if not compact else 128.0) if heroes else (58.0 if len(badges) <= 3 else 82.0)
        c1_children.append({
            "type": "panel",
            "id": "top_spotlight_banner",
            "title": None,
            "panel_style": "hero_banner",
            "layout": _layout("fill", _fixed(banner_h), padding=_edges(8, 14, 8, 14), gap=10.0),
            "children": [{
                "type": "row",
                "id": "banner_inner_row",
                "layout": _layout("fill", "fill", gap=14.0, align="center"),
                "children": top_banner_kids,
            }],
        })

    # Full-width wide grid (4x2 or 5x2 for backpack)
    wide_cols = min(len(primary_slots) or 4, 4 if not is_backpack else 5)
    c1_children.append({
        "type": "panel",
        "id": "wide_matrix_zone",
        "title": None,
        "panel_style": "frameless",
        "layout": _layout("fill", "fill", padding=_edges(6, 6, 6, 6), gap=10.0, weight=2.0),
        "children": [
            {
                "type": "grid",
                "id": "wide_slot_grid",
                "columns": max(2, wide_cols),
                "layout": _layout("fill", "fill", gap=14.0, align="stretch", justify="center"),
                "children": [_node_to_ui_widget(s, style_data, viewport, compact=compact, placed=placed) for s in (primary_slots + equips)],
            }
        ],
    })

    # Bottom dock combining details/hints on left + actions on right
    bottom_left_kids = [_node_to_ui_widget(x, style_data, viewport, avail_width=viewport.width * 0.48, compact=True, placed=placed) for x in (details + hints)]
    bottom_left_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=viewport.width * 0.45, exclude_ids=action_ids)
    bottom_row_kids: List[Dict[str, Any]] = []
    if bottom_left_kids:
        bottom_row_kids.append({
            "type": "column",
            "id": "footer_hints_col",
            "layout": _layout("fill", "auto", gap=4.0, weight=1.6),
            "children": bottom_left_kids,
        })
    if actions:
        bottom_row_kids.append({
            "type": "row",
            "id": "footer_cta_group",
            "layout": _layout("auto", _fixed(max(46.0, viewport.min_hit_target)), gap=10.0, align="center", justify="end"),
            "children": [
                _node_to_ui_widget(a, style_data, viewport, avail_width=max(260.0, viewport.width * 0.36), compact=compact, placed=placed)
                for a in actions
            ],
        })
    if bottom_row_kids:
        c1_children.append({
            "type": "panel",
            "id": "bottom_dock_bar",
            "title": None,
            "panel_style": "floating_pill" if not compact else "frameless",
            "layout": _layout("fill", "auto", padding=_edges(8, 14, 8, 14)),
            "children": [{
                "type": "row",
                "id": "bottom_dock_row",
                "layout": _layout("fill", "auto", gap=14.0, align="center", justify="space_between"),
                "children": bottom_row_kids,
            }],
        })
    c1_children.extend(_collect_unplaced_nodes(ui_ir, placed, style_data, viewport))

    root_panel_1 = {
        "type": "panel",
        "id": "root_banner_matrix_panel",
        "title": ui_ir.title,
        "panel_style": outer_ps,
        "nine_slice": False,
        "close_button": True,
        "layout": _layout("fill", "fill", padding=_edges(12, pad_xy, 14, pad_xy), gap=12.0),
        "children": c1_children,
    }
    macro_zones_1 = [
        {"name": "top_hero_banner", "bbox_norm": [0.05, 0.08, 0.90, 0.22]},
        {"name": "wide_slot_matrix", "bbox_norm": [0.05, 0.32, 0.90, 0.48]},
        {"name": "bottom_dock_footer", "bbox_norm": [0.05, 0.82, 0.90, 0.13]},
    ]
    spec1 = _wrap_modal_canvas(root_panel_1, viewport, style_data, ui_ir.screen_category)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_1_top_banner_matrix",
        variant_index=1,
        archetype="ModalDialog",
        strategy_name="Top Spotlight Banner + Full-Width Matrix + Quick Footer Dock",
        rationale="Horizontal top hero banner establishes identity immediately, followed by full-bleed frameless grid and unified bottom dock.",
        macro_zones=macro_zones_1,
        focal_zone="wide_slot_matrix",
        secondary_disclosure="bottom_dock_summary",
        visual_budget=vb1,
        ui_spec=spec1,
        structural_signature=compute_structural_signature("ModalDialog", macro_zones_1, "wide_slot_matrix", "bottom_dock_summary", spec1),
    ))

    # ---- Candidate 2: CardDeck (Asymmetric 3-Zone Dashboard: Left Vitals/Equip | Center Dominant Deck | Right Callout & Stacked Actions) ----
    placed = set()
    vb2 = VisualBudget(
        emphasis=min(0.88, base_vb.emphasis + 0.10),
        ornament=base_vb.ornament,
        boundary=0.30,
        density=min(0.72, base_vb.density + 0.05),
        allow_borderless_subpanels=True,
        outer_halo_color=base_vb.outer_halo_color,
    )
    c2_top_kids: List[Dict[str, Any]] = []
    nav_w2 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.85, group_id="c2_nav_strip")
    if nav_w2 is not None:
        c2_top_kids.append(nav_w2)

    # Left slim rail (vitals + status badges or equipped slots)
    left_rail_w = clamp(round(viewport.width * 0.22), 185.0, 260.0)
    right_rail_w = clamp(round(viewport.width * 0.25), 210.0, 290.0)
    z_left_kids = [_node_to_ui_widget(b, style_data, viewport, avail_width=left_rail_w - 16, compact=True, placed=placed, allow_fill=True) for b in badges]
    z_left_kids += [_node_to_ui_widget(v, style_data, viewport, avail_width=left_rail_w - 16, compact=True, placed=placed) for v in vitals]
    z_left_kids += [_node_to_ui_widget(e, style_data, viewport, compact=True, placed=placed) for e in equips]
    if not z_left_kids and heroes:
        z_left_kids.append(_node_to_ui_widget(heroes[0], style_data, viewport, avail_width=left_rail_w - 12, compact=True, placed=placed))

    z_left = {
        "type": "panel",
        "id": "left_telemetry_rail",
        "title": None,
        "panel_style": "hairline",
        "layout": _layout(_fixed(left_rail_w), "fill", padding=_edges(10, 10, 10, 10), gap=8.0),
        "children": z_left_kids or [{"type": "label", "id": "rail_hdr", "text": ui_ir.product_context, "role": "caption", "layout": _layout("fill", _fixed(28.0))}],
    }

    # Center dominant skill/item showcase
    center_cols = 2 if viewport.width < 920 else (4 if len(primary_slots) >= 7 else 3)
    z_center = {
        "type": "panel",
        "id": "center_card_deck",
        "title": None,
        "panel_style": "section_card",
        "layout": _layout("fill", "fill", padding=_edges(12, 12, 12, 12), gap=10.0, weight=2.2),
        "children": [
            {
                "type": "grid",
                "id": "center_deck_grid",
                "columns": max(2, center_cols),
                "layout": _layout("fill", "fill", gap=10.0, align="stretch", justify="center"),
                "children": [_node_to_ui_widget(s, style_data, viewport, compact=compact, placed=placed) for s in primary_slots],
            }
        ],
    }

    # Right hero/callout/detail + vertical action stack
    z_right_kids: List[Dict[str, Any]] = []
    for h in heroes:
        if h.id not in placed:
            z_right_kids.append(_node_to_ui_widget(h, style_data, viewport, avail_width=right_rail_w - 16, compact=True, placed=placed, height_override=164.0))
    for d in details:
        z_right_kids.append(_node_to_ui_widget(d, style_data, viewport, avail_width=right_rail_w - 16, compact=True, placed=placed))
    for hnt in hints:
        if hnt.semantic_role == "interaction_hint" and style_data["geometry"].get("stroke_grammar") in ("comic_wobble", "double_ink_halo"):
            # Present as comic speech bubble callout for dynamic energy!
            placed.add(hnt.id)
            z_right_kids.append({
                "type": "panel",
                "id": f"bubble_{hnt.id}",
                "title": None,
                "panel_style": "speech_bubble",
                "bubble_tail": "bottom_left",
                "layout": _layout("fill", "auto", padding=_edges(10, 12, 10, 12), semantic_id=hnt.id, data_binding=hnt.data_binding),
                "children": [{
                    "type": "rich_text",
                    "id": f"rt_{hnt.id}",
                    "role": "caption",
                    "align": "left",
                    "spans": _parse_rich_text_spans(hnt.content, style_data),
                    "layout": _layout("fill", _fixed(estimate_label_height_px(hnt.content, right_rail_w - 36, 13.0, 34.0))),
                }],
            })
        else:
            z_right_kids.append(_node_to_ui_widget(hnt, style_data, viewport, avail_width=right_rail_w - 16, compact=True, placed=placed))
    z_right_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=right_rail_w - 16, exclude_ids=action_ids)
    for a in actions:
        w_btn = _node_to_ui_widget(a, style_data, viewport, avail_width=right_rail_w - 16, compact=compact, placed=placed)
        w_btn["layout"]["width"] = "fill"
        z_right_kids.append(w_btn)

    z_right = {
        "type": "column",
        "id": "right_callout_action_rail",
        "layout": _layout(_fixed(right_rail_w), "fill", gap=10.0, justify="space_between"),
        "children": z_right_kids,
    }

    tri_row = {
        "type": "row",
        "id": "asymmetric_three_zone",
        "layout": _layout("fill", "fill", gap=14.0, align="stretch"),
        "children": [z_left, z_center, z_right],
    }
    c2_top_kids.append(tri_row)
    c2_top_kids.extend(_collect_unplaced_nodes(ui_ir, placed, style_data, viewport))

    root_panel_2 = {
        "type": "panel",
        "id": "root_tri_zone_panel",
        "title": ui_ir.title,
        "panel_style": outer_ps,
        "nine_slice": False,
        "close_button": True,
        "layout": _layout("fill", "fill", padding=_edges(12, pad_xy, 16, pad_xy), gap=10.0),
        "children": c2_top_kids,
    }
    macro_zones_2 = [
        {"name": "left_telemetry_rail", "bbox_norm": [0.05, 0.10, 0.22, 0.82]},
        {"name": "center_card_deck", "bbox_norm": [0.29, 0.10, 0.44, 0.82]},
        {"name": "right_callout_actions", "bbox_norm": [0.75, 0.10, 0.20, 0.82]},
    ]
    spec2 = _wrap_modal_canvas(root_panel_2, viewport, style_data, ui_ir.screen_category)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_2_asymmetric_tri_zone",
        variant_index=2,
        archetype="CardDeck",
        strategy_name="Asymmetric 3-Zone Showcase (Telemetry Rail + Center Deck + Callout/CTA Rail)",
        rationale="Separates quiet telemetry on the left, central slot showcase, and dynamic callout + vertical CTA stack on the right.",
        macro_zones=macro_zones_2,
        focal_zone="center_card_deck",
        secondary_disclosure="right_callout_rail",
        visual_budget=vb2,
        ui_spec=spec2,
        structural_signature=compute_structural_signature("CardDeck", macro_zones_2, "center_card_deck", "right_callout_rail", spec2),
    ))
    return candidates


def _candidates_quest_journal(
    ui_ir: UIIR,
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    base_vb: VisualBudget,
) -> List[LayoutCandidateSpec]:
    """T3 (Quest / Journal) — 3 distinct editorial & progression topologies."""
    navs = ui_ir.nodes_by_role("category_nav")
    nav_items = ui_ir.nodes_by_role("nav_item")
    quests = ui_ir.nodes_by_role("quest_item")
    milestones = ui_ir.nodes_by_role("quest_milestone")
    vitals = ui_ir.nodes_by_role("vital_meter")
    details = ui_ir.nodes_by_role("quest_detail", "body_copy")
    rewards = ui_ir.nodes_by_role("reward_item", "item_slot")
    actions = ui_ir.nodes_by_role("secondary_action", "primary_action")
    action_ids = {a.id for a in actions}
    compact = viewport.is_compact
    outer_ps = _outer_frame_style(style_data, False)
    pad_xy = 16.0 if compact else 22.0
    candidates: List[LayoutCandidateSpec] = []

    # Candidate 0: SplitInspector (Two-Page Open Journal: Left Filter Tabs + Quest List | Right Story & Rewards Sheet)
    placed: Set[str] = set()
    vb0 = VisualBudget(emphasis=0.68, ornament=base_vb.ornament, boundary=0.24, density=0.50, allow_borderless_subpanels=True)
    left_w = clamp(round(viewport.width * 0.39), 300.0, 470.0)
    label_sz = float(style_data.get("typography", {}).get("label_size", 13.0))
    est_tabs_w = (
        sum(estimate_text_width_px(ni.content, label_sz) + 34.0 for ni in nav_items)
        + max(0, len(nav_items) - 1) * 8.0
    )
    tabs_in_left_page = (not navs) and bool(nav_items) and (est_tabs_w <= left_w - 14.0)

    c0_kids: List[Dict[str, Any]] = []
    left_page_kids: List[Dict[str, Any]] = []
    if tabs_in_left_page:
        q_nav0 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=left_w - 14.0, group_id="quest_nav0")
        if q_nav0 is not None:
            left_page_kids.append(q_nav0)
    else:
        q_nav0 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.85, group_id="quest_nav0")
        if q_nav0 is not None:
            c0_kids.append(q_nav0)

    left_page_kids.append({"type": "divider", "id": "quest_index_div", "title": "手账目录", "layout": _layout("fill", _fixed(22.0))})
    q_item_h = 62.0 if not compact else 50.0
    for q in quests:
        qw = _node_to_ui_widget(q, style_data, viewport, avail_width=left_w - 16.0, compact=compact, placed=placed, height_override=q_item_h)
        # Distribute quest cards cleanly across the full left page (zero bottom dead void!)
        if len(quests) <= 5:
            qw["layout"]["height"] = "fill"
            qw["layout"]["weight"] = 1.0
            qw["layout"]["min_height"] = 58.0 if not compact else 48.0
        left_page_kids.append(qw)
    q_list = {
        "type": "panel",
        "id": "quest_timeline_list",
        "title": None,
        "panel_style": "frameless",
        "layout": _layout(_fixed(left_w), "fill", padding=_edges(6, 6, 6, 6), gap=10.0),
        "children": left_page_kids,
    }

    right_avail_w = max(380.0, viewport.width * 0.88 - left_w - 48.0)
    right_kids: List[Dict[str, Any]] = []
    right_kids += [_node_to_ui_widget(d, style_data, viewport, avail_width=right_avail_w, compact=compact, placed=placed) for d in details]
    for ms in milestones:
        right_kids.append(_node_to_ui_widget(ms, style_data, viewport, avail_width=right_avail_w, compact=compact, placed=placed))
    for v in vitals:
        right_kids.append(_node_to_ui_widget(v, style_data, viewport, avail_width=right_avail_w, compact=True, placed=placed))
    if rewards:
        right_kids.append({"type": "divider", "id": "reward_div", "title": "完成奖励", "layout": _layout("fill", _fixed(22.0))})
        right_kids.append({
            "type": "row",
            "id": "quest_rewards_row",
            "layout": _layout("fill", _fixed(74.0), gap=12.0, align="center", justify="start"),
            "children": [_node_to_ui_widget(r, style_data, viewport, compact=True, placed=placed) for r in rewards],
        })
    right_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=right_avail_w, exclude_ids=action_ids)
    if actions:
        right_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="end", row_id="quest_detail_actions", max_row_width=right_avail_w))
    dense_q = (len(details) + len(milestones) + len(vitals)) >= 5
    q_detail_pane = {
        "type": "panel",
        "id": "quest_detail_sheet",
        "title": None,
        "panel_style": "section_card",
        "layout": _layout("fill", "fill", padding=_edges(12 if dense_q else 16, 18, 12 if dense_q else 16, 18), gap=8.0 if dense_q else 12.0, weight=1.65),
        "children": right_kids,
    }
    c0_kids.append({
        "type": "row",
        "id": "quest_split_row",
        "layout": _layout("fill", "fill", gap=18.0, align="stretch"),
        "children": [q_list, q_detail_pane],
    })
    root0 = {
        "type": "panel",
        "id": "quest_root_split",
        "title": ui_ir.title,
        "panel_style": outer_ps,
        "close_button": True,
        "layout": _layout("fill", "fill", padding=_edges(12, pad_xy, 16, pad_xy), gap=12.0),
        "children": c0_kids,
    }
    mz0 = [
        {"name": "quest_tabs", "bbox_norm": [0.05, 0.12, 0.38, 0.08]},
        {"name": "quest_list_rail", "bbox_norm": [0.05, 0.21, 0.38, 0.71]},
        {"name": "active_story_sheet", "bbox_norm": [0.45, 0.12, 0.50, 0.80]},
    ]
    spec0 = _wrap_modal_canvas(root0, viewport, style_data, ui_ir.screen_category)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_0_quest_split",
        variant_index=0,
        archetype="SplitInspector",
        strategy_name="Two-Page Open Journal (Left Filter Tabs + Quest List | Right Story & Rewards)",
        rationale="Authentic two-page journal spread: filter tabs sit above the active/archived quest index on the left page, paired with generous editorial prose, milestones, and rewards on the right page.",
        macro_zones=mz0,
        focal_zone="active_story_sheet",
        secondary_disclosure="master_detail_list",
        visual_budget=vb0,
        ui_spec=spec0,
        structural_signature=compute_structural_signature("SplitInspector", mz0, "active_story_sheet", "master_detail_list", spec0),
    ))

    # Candidate 1: ModalDialog (Top Active Quest Spotlight Banner + Two-Column Progress/History)
    placed = set()
    vb1 = VisualBudget(emphasis=0.72, ornament=base_vb.ornament, boundary=0.22, density=0.46, allow_borderless_subpanels=True)
    c1_kids: List[Dict[str, Any]] = []
    active_qs = [q for q in quests if q.state != "completed"]
    done_qs = [q for q in quests if q.state == "completed"]
    banner_kids = [_node_to_ui_widget(d, style_data, viewport, avail_width=viewport.width * 0.62, compact=True, placed=placed) for d in details]
    if actions:
        banner_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="end", row_id="banner_track_cta"))
    c1_kids.append({
        "type": "panel",
        "id": "active_quest_spotlight",
        "title": None,
        "panel_style": "hero_banner",
        "layout": _layout("fill", "auto", padding=_edges(12, 16, 12, 16), gap=8.0),
        "children": banner_kids,
    })
    q_nav1 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.85, group_id="quest_nav1")
    if q_nav1 is not None:
        c1_kids.append(q_nav1)
    col_a = {
        "type": "panel",
        "id": "progress_col_pane",
        "title": None,
        "panel_style": "frameless",
        "layout": _layout("fill", "fill", padding=_edges(6, 6, 6, 6), gap=8.0, weight=1.3),
        "children": [{"type": "divider", "id": "act_div", "title": "进行中任务", "layout": _layout("fill", _fixed(22.0))}]
        + [_node_to_ui_widget(q, style_data, viewport, avail_width=viewport.width * 0.42, compact=compact, placed=placed) for q in active_qs]
        + [_node_to_ui_widget(ms, style_data, viewport, avail_width=viewport.width * 0.42, compact=True, placed=placed) for ms in milestones],
    }
    col_b_kids: List[Dict[str, Any]] = []
    if rewards:
        col_b_kids.append({"type": "divider", "id": "rew_div2", "title": "任务奖励", "layout": _layout("fill", _fixed(22.0))})
        col_b_kids.append({
            "type": "row",
            "id": "rew_row2",
            "layout": _layout("fill", _fixed(72.0), gap=10.0, align="center"),
            "children": [_node_to_ui_widget(r, style_data, viewport, compact=True, placed=placed) for r in rewards],
        })
    if done_qs:
        col_b_kids.append({"type": "divider", "id": "done_div", "title": "已完成记录", "layout": _layout("fill", _fixed(22.0))})
        col_b_kids += [_node_to_ui_widget(q, style_data, viewport, avail_width=viewport.width * 0.36, compact=True, placed=placed) for q in done_qs]
    col_b_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=viewport.width * 0.36)
    col_b = {
        "type": "panel",
        "id": "rewards_history_pane",
        "title": None,
        "panel_style": "hairline",
        "layout": _layout("fill", "fill", padding=_edges(10, 12, 10, 12), gap=8.0, weight=1.0),
        "children": col_b_kids,
    }
    c1_kids.append({
        "type": "row",
        "id": "quest_two_col",
        "layout": _layout("fill", "fill", gap=16.0, align="stretch"),
        "children": [col_a, col_b],
    })
    root1 = {
        "type": "panel",
        "id": "quest_root_spotlight",
        "title": ui_ir.title,
        "panel_style": outer_ps,
        "close_button": True,
        "layout": _layout("fill", "fill", padding=_edges(12, pad_xy, 16, pad_xy), gap=12.0),
        "children": c1_kids,
    }
    mz1 = [
        {"name": "top_quest_spotlight", "bbox_norm": [0.05, 0.08, 0.90, 0.28]},
        {"name": "active_progress_col", "bbox_norm": [0.05, 0.38, 0.50, 0.54]},
        {"name": "rewards_history_col", "bbox_norm": [0.57, 0.38, 0.38, 0.54]},
    ]
    spec1 = _wrap_modal_canvas(root1, viewport, style_data, ui_ir.screen_category)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_1_quest_spotlight",
        variant_index=1,
        archetype="ModalDialog",
        strategy_name="Top Active Quest Spotlight + Two-Column Progress & History",
        rationale="Elevates the active narrative into a top spotlight banner while splitting active vs completed milestones cleanly below.",
        macro_zones=mz1,
        focal_zone="top_quest_spotlight",
        secondary_disclosure="split_history_column",
        visual_budget=vb1,
        ui_spec=spec1,
        structural_signature=compute_structural_signature("ModalDialog", mz1, "top_quest_spotlight", "split_history_column", spec1),
    ))

    # Candidate 2: CardDeck (Editorial Reading Column + Right Sticky Reward & Chapter Rail)
    placed = set()
    vb2 = VisualBudget(emphasis=0.62, ornament=base_vb.ornament, boundary=0.20, density=0.44, allow_borderless_subpanels=True)
    c2_kids: List[Dict[str, Any]] = []
    q_nav2 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.85, group_id="quest_nav2")
    if q_nav2 is not None:
        c2_kids.append(q_nav2)
    edit_kids = [_node_to_ui_widget(d, style_data, viewport, avail_width=viewport.width * 0.58, compact=compact, placed=placed) for d in details]
    edit_kids += [_node_to_ui_widget(ms, style_data, viewport, avail_width=viewport.width * 0.58, compact=True, placed=placed) for ms in milestones]
    edit_kids.append({"type": "divider", "id": "log_div", "title": "手账条目", "layout": _layout("fill", _fixed(24.0))})
    edit_kids += [_node_to_ui_widget(q, style_data, viewport, avail_width=viewport.width * 0.58, compact=compact, placed=placed) for q in quests]
    edit_col = {
        "type": "panel",
        "id": "editorial_journal_column",
        "title": None,
        "panel_style": "frameless",
        "layout": _layout("fill", "fill", padding=_edges(8, 12, 8, 12), gap=10.0, weight=2.1),
        "children": edit_kids,
    }
    rail_w = clamp(round(viewport.width * 0.27), 220.0, 310.0)
    sticky_kids: List[Dict[str, Any]] = [{"type": "divider", "id": "rail_rew_div", "title": "奖励与操作", "layout": _layout("fill", _fixed(24.0))}]
    if rewards:
        sticky_kids.append({
            "type": "grid",
            "id": "sticky_reward_grid",
            "columns": 2,
            "layout": _layout("fill", _fixed(92.0), gap=10.0),
            "children": [_node_to_ui_widget(r, style_data, viewport, compact=True, placed=placed) for r in rewards],
        })
    sticky_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=rail_w - 20, exclude_ids=action_ids)
    for a in actions:
        btn = _node_to_ui_widget(a, style_data, viewport, avail_width=rail_w - 20, compact=compact, placed=placed)
        btn["layout"]["width"] = "fill"
        sticky_kids.append(btn)
    sticky_rail = {
        "type": "panel",
        "id": "sticky_reward_rail",
        "title": None,
        "panel_style": "section_card",
        "layout": _layout(_fixed(rail_w), "fill", padding=_edges(12, 12, 12, 12), gap=12.0, justify="space_between"),
        "children": sticky_kids,
    }
    c2_kids.append({
        "type": "row",
        "id": "editorial_and_rail",
        "layout": _layout("fill", "fill", gap=16.0, align="stretch"),
        "children": [edit_col, sticky_rail],
    })
    root2 = {
        "type": "panel",
        "id": "quest_root_editorial",
        "title": ui_ir.title,
        "panel_style": outer_ps,
        "close_button": True,
        "layout": _layout("fill", "fill", padding=_edges(12, pad_xy, 16, pad_xy), gap=12.0),
        "children": c2_kids,
    }
    mz2 = [
        {"name": "editorial_reading_col", "bbox_norm": [0.05, 0.16, 0.62, 0.76]},
        {"name": "sticky_reward_rail", "bbox_norm": [0.69, 0.16, 0.26, 0.76]},
    ]
    spec2 = _wrap_modal_canvas(root2, viewport, style_data, ui_ir.screen_category)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_2_quest_editorial",
        variant_index=2,
        archetype="CardDeck",
        strategy_name="Editorial Reading Column + Sticky Reward Rail",
        rationale="Prioritizes warm hand-drawn journal reading flow in a spacious frameless sheet anchored by a compact reward/action rail.",
        macro_zones=mz2,
        focal_zone="editorial_reading_col",
        secondary_disclosure="sticky_side_rail",
        visual_budget=vb2,
        ui_spec=spec2,
        structural_signature=compute_structural_signature("CardDeck", mz2, "editorial_reading_col", "sticky_side_rail", spec2),
    ))
    return candidates


def _build_mini_radar_node(
    ir: UIIRNode,
    style_data: Dict[str, Any],
    placed: Set[str],
) -> Dict[str, Any]:
    """Build a Rust v3.1 `mini_radar` tactical minimap widget preserving 100% of zone & ping text."""
    placed.add(ir.id)
    m = ir.meta or {}
    raw = ir.content.strip()
    zone_label = str(m.get("zone_name") or "").strip()
    ping_text = f"{m['ping_ms']}ms" if m.get("ping_ms") is not None else ""

    if not zone_label or not ping_text:
        ms_match = re.search(r"(\d+(?:[.,]\d+)?\s*ms)\b", raw, re.IGNORECASE)
        if ms_match:
            if not ping_text:
                ping_text = ms_match.group(1).replace(" ", "")
            if not zone_label:
                zone_label = (raw[: ms_match.start()] + raw[ms_match.end() :]).strip(" ·|-:/")
        elif not zone_label:
            t_match = re.search(r"(\d{1,2}:\d{2})$", raw)
            if t_match:
                ping_text = ping_text or t_match.group(1)
                zone_label = raw[: t_match.start()].strip(" ·|-:/")
            else:
                zone_label = raw

    if not zone_label:
        zone_label = raw

    enemies = m.get("enemies") if isinstance(m.get("enemies"), list) else [[0.68, 0.34], [0.76, 0.48]]
    allies = m.get("allies") if isinstance(m.get("allies"), list) else [[0.34, 0.66]]
    return {
        "type": "mini_radar",
        "id": f"w_{ir.id}",
        "zone_label": zone_label,
        "ping_text": ping_text,
        "accent": m.get("accent") or "#22D3EE",
        "enemies": enemies,
        "allies": allies,
        "layout": _layout("fill", "fill", semantic_id=ir.id, data_binding=ir.data_binding),
    }


def _build_match_timer_hero_stat(
    ir: UIIRNode,
    style_data: Dict[str, Any],
    placed: Set[str],
) -> Dict[str, Any]:
    """Build a Rust v3.1 `hero_stat` top-center esports scoreboard/timer widget."""
    placed.add(ir.id)
    raw = ir.content.strip()
    value_text = raw
    unit_text: Optional[str] = None
    caption: Optional[str] = None

    if "|" in raw:
        left, right = [p.strip() for p in raw.split("|", 1)]
        score_m = re.search(r"(\d[\d,]*\s*:\s*\d[\d,]*)", left)
        if score_m and len(left) > 14:
            value_text = score_m.group(1).strip()
            rem = (left[: score_m.start()] + " " + left[score_m.end() :]).strip()
            caption = re.sub(r"\s+", " · ", rem) if rem else None
        else:
            value_text = left
        unit_text = right or None
    elif "·" in raw:
        left, right = [p.strip() for p in raw.split("·", 1)]
        value_text = left
        unit_text = right or None

    return {
        "type": "hero_stat",
        "id": f"w_{ir.id}",
        "value_text": value_text,
        "unit_text": unit_text,
        "caption": caption,
        "accent": (ir.meta or {}).get("accent") or "#22D3EE",
        "align": "center",
        "layout": _layout("fill", "fill", semantic_id=ir.id, data_binding=ir.data_binding),
    }


def _build_weapon_ammo_hero_stat(
    ir: UIIRNode,
    style_data: Dict[str, Any],
    placed: Set[str],
) -> Dict[str, Any]:
    """Build a Rust v3.1 `hero_stat` bottom-right weapon/ammo telemetry readout."""
    placed.add(ir.id)
    raw = ir.content.strip()
    value_text = raw
    unit_text: Optional[str] = None
    caption: Optional[str] = None

    frac_m = re.search(r"(\d[\d,]*)\s*/\s*(\d[\d,]*)", raw)
    if frac_m:
        value_text = frac_m.group(1)
        unit_text = f"/ {frac_m.group(2)}"
        before = raw[: frac_m.start()].strip(" ·|-:")
        after = raw[frac_m.end() :].strip(" ·|-:")
        cap_parts = [p for p in (before, after) if p]
        caption = " · ".join(cap_parts) if cap_parts else None

    return {
        "type": "hero_stat",
        "id": f"w_{ir.id}",
        "value_text": value_text,
        "unit_text": unit_text,
        "caption": caption,
        "accent": (ir.meta or {}).get("accent") or "#F43F5E",
        "align": "right",
        "layout": _layout("fill", "fill", semantic_id=ir.id, data_binding=ir.data_binding),
    }


def _build_vitals_hero_stat(
    vitals: List[UIIRNode],
    height: float = 52.0,
) -> Optional[Dict[str, Any]]:
    """Build a glanceable `hero_stat` summary above segmented HP/SHD bars (grounded 100% in brief numbers)."""
    if not vitals:
        return None
    hp_node = next(
        (v for v in vitals if any(k in f"{v.id} {v.content}".lower() for k in ("hp", "气血", "health"))),
        vitals[0],
    )
    shd_node = next(
        (v for v in vitals if v is not hp_node and any(k in f"{v.id} {v.content}".lower() for k in ("shd", "shield", "护盾"))),
        None,
    )
    hp_m = re.search(r"(\d[\d,]*)\s*/\s*(\d[\d,]*)", hp_node.content)
    if hp_m:
        val_txt = hp_m.group(1)
        unit_txt: Optional[str] = f"/ {hp_m.group(2)}"
    elif hp_node.meta.get("current") is not None and hp_node.meta.get("max") is not None:
        val_txt = str(hp_node.meta["current"])
        unit_txt = f"/ {hp_node.meta['max']}"
    else:
        val_txt = f"{int(round(clamp(float(hp_node.meta.get('value', 0.82)), 0.0, 1.0) * 100))}"
        unit_txt = "/ 100"

    cap_txt = "HP"
    if shd_node is not None:
        shd_m = re.search(r"(\d[\d,]*)", shd_node.content)
        shd_cur = shd_m.group(1) if shd_m else (str(shd_node.meta["current"]) if shd_node.meta.get("current") is not None else None)
        if shd_cur:
            cap_txt = f"HP · SHD {shd_cur}"

    return {
        "type": "hero_stat",
        "id": "hud_vitals_hero_stat",
        "value_text": val_txt,
        "unit_text": unit_txt,
        "caption": cap_txt,
        "accent": "#F43F5E",
        "align": "left",
        "layout": _layout("fill", _fixed(height)),
    }


def _candidates_hud(
    ui_ir: UIIR,
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    base_vb: VisualBudget,
) -> List[LayoutCandidateSpec]:
    """T4 (Combat HUD) — 3 distinct low-occlusion `anchor_overlay` esports topologies (>60% open center!)."""
    vitals = ui_ir.nodes_by_role("vital_meter")
    heroes = ui_ir.nodes_by_role("hero_profile")
    skills = ui_ir.nodes_by_role("skill_slot", "item_slot")
    timers = ui_ir.nodes_by_role("match_timer")
    minimaps = ui_ir.nodes_by_role("minimap_status")
    squads = ui_ir.nodes_by_role("squad_status", "status_badge")
    hints = ui_ir.nodes_by_role("interaction_hint", "speech_callout")
    actions = ui_ir.nodes_by_role("primary_action", "secondary_action")

    w, h = viewport.width, viewport.height
    pad = max(14.0, round(min(w, h) * 0.02))
    bg_col, _ = _backdrop_for_style(style_data, "hud")
    candidates: List[LayoutCandidateSpec] = []

    def _hud_spec(overlay_id: str, items_list: List[Dict[str, Any]]) -> Dict[str, Any]:
        return {
            "canvas_width": w,
            "canvas_height": h,
            "backdrop_color": bg_col,
            "backdrop_vignette": False,
            "root": {
                "type": "anchor_overlay",
                "id": overlay_id,
                "layout": _layout("fill", "fill"),
                "items": items_list,
            },
        }

    # Separate ammo/weapon telemetry from combat feed / squad pills cleanly
    ammo_nodes = [
        s for s in squads
        if s.meta.get("raw_semantic_role") in ("ammo_status", "ammo_counter")
        or any(k in s.id.lower() for k in ("ammo", "weapon"))
    ]
    feed_nodes = [s for s in squads if s not in ammo_nodes]

    # Split HP/SHD (bottom-left) from ULT charge (bottom-center above skills)
    ult_vitals = [
        v for v in vitals
        if v.preferred_group == "bottom_center"
        or any(k in f"{v.id} {v.content}".lower() for k in ("ult", "终极"))
    ]
    bl_vitals = [v for v in vitals if v not in ult_vitals] or list(vitals)
    if bl_vitals is vitals:
        ult_vitals = []

    # ---- Candidate 0: Classic Corner-Anchored Esports HUD (TL Radar + TC HeroStat + TR Feed + BL Vitals + BC Skills + BR Weapon) ----
    placed: Set[str] = set()
    vb0 = VisualBudget(emphasis=0.72, ornament=0.05, boundary=0.18, density=0.26, allow_borderless_subpanels=True)
    items0: List[Dict[str, Any]] = []

    # 1) Top-Left: Compact Tactical Radar (`mini_radar`, 210x180px on HD+)
    radar_w = round(min(210.0, w * 0.21), 1)
    radar_h = round(min(180.0, h * 0.25), 1)
    if minimaps:
        items0.append({
            "anchor": "top_left", "offset_x": pad, "offset_y": pad,
            "width": _fixed(radar_w), "height": _fixed(radar_h),
            "node": _build_mini_radar_node(minimaps[0], style_data, placed),
        })
        for extra_mm in minimaps[1:]:
            placed.add(extra_mm.id)

    # 2) Top-Center: Bold Glanceable Match Scoreboard / Timer (`hero_stat`)
    if timers:
        tc_w = clamp(round(w * 0.24), 240.0, 340.0)
        items0.append({
            "anchor": "top_center", "offset_x": 0.0, "offset_y": pad,
            "width": _fixed(tc_w), "height": _fixed(62.0),
            "node": {
                "type": "panel", "id": "hud_tc_match_timer", "title": None, "panel_style": "hairline",
                "layout": _layout("fill", "fill", padding=_edges(6, 14, 6, 14), align="center", justify="center"),
                "children": [_build_match_timer_hero_stat(t, style_data, placed) for t in timers],
            },
        })

    # 3) Top-Right: Compact Kill Feed & Objective Telemetry
    tr_w = clamp(round(w * 0.25), 240.0, 340.0)
    tr_feed = [f for f in feed_nodes if f.id not in placed][:3]
    tr_kids = [_node_to_ui_widget(f, style_data, viewport, avail_width=tr_w - 20, compact=True, placed=placed, allow_fill=True, height_override=28.0) for f in tr_feed]
    if tr_kids:
        tr_h = max(48.0, len(tr_kids) * 34.0 + 14.0)
        items0.append({
            "anchor": "top_right", "offset_x": -pad, "offset_y": pad,
            "width": _fixed(tr_w), "height": _fixed(tr_h),
            "node": {
                "type": "panel", "id": "hud_tr_telemetry", "title": None, "panel_style": "hairline",
                "layout": _layout("fill", "fill", padding=_edges(8, 10, 8, 10), gap=6.0),
                "children": tr_kids,
            },
        })

    # 4) Bottom-Left: Big Vitals HeroStat ("82 / 100 | HP · SHD 35") + Segmented ProgressBars (segments=10)
    bl_w = clamp(round(w * 0.22), 220.0, 286.0)
    bl_kids: List[Dict[str, Any]] = []
    v_hero0 = _build_vitals_hero_stat(bl_vitals, height=50.0)
    if v_hero0 is not None:
        bl_kids.append(v_hero0)
    for v in bl_vitals:
        bl_kids.append(
            _node_to_ui_widget(
                v, style_data, viewport, avail_width=bl_w - 20, compact=True, placed=placed,
                allow_fill=True, height_override=22.0, segments_override=10,
            )
        )
    for hr in heroes:
        bl_kids.append(_node_to_ui_widget(hr, style_data, viewport, avail_width=bl_w - 20, compact=True, placed=placed, allow_fill=True))
    bl_h = max(84.0, (54.0 if v_hero0 else 0.0) + len(bl_vitals) * 28.0 + len(heroes) * 44.0 + 20.0)
    items0.append({
        "anchor": "bottom_left", "offset_x": pad, "offset_y": -pad,
        "width": _fixed(bl_w), "height": _fixed(bl_h),
        "node": {
            "type": "panel", "id": "hud_bl_vitals", "title": None, "panel_style": "hairline",
            "layout": _layout("fill", "fill", padding=_edges(8, 12, 8, 12), gap=6.0),
            "children": bl_kids or [{"type": "label", "id": "bl_ready", "text": "READY", "role": "caption", "layout": _layout("fill", _fixed(24.0))}],
        },
    })

    # 5) Bottom-Center: ULT Segmented Bar + 4-Skill Tactical Dock (guaranteed zero collision with BL/BR!)
    if skills:
        sk_n = len(skills)
        bc_w = clamp(sk_n * 116.0 + 32.0, 396.0, min(520.0, w * 0.44))
        bc_kids: List[Dict[str, Any]] = []
        for uv in ult_vitals:
            bc_kids.append(
                _node_to_ui_widget(
                    uv, style_data, viewport, avail_width=bc_w - 24, compact=True, placed=placed,
                    allow_fill=True, height_override=22.0, segments_override=10,
                )
            )
        bc_kids.append({
            "type": "grid", "id": "hud_skill_row", "columns": min(8, sk_n),
            "layout": _layout("fill", "fill", gap=12.0),
            "children": [_node_to_ui_widget(sk, style_data, viewport, compact=True, placed=placed) for sk in skills],
        })
        bc_h = 124.0 if ult_vitals else 102.0
        items0.append({
            "anchor": "bottom_center", "offset_x": 0.0, "offset_y": -pad,
            "width": _fixed(bc_w), "height": _fixed(bc_h),
            "node": {
                "type": "panel", "id": "hud_bc_skillbar", "title": None, "panel_style": "hairline",
                "layout": _layout("fill", "fill", padding=_edges(8, 12, 8, 12), gap=6.0),
                "children": bc_kids,
            },
        })

    # 6) Bottom-Right: Bold Weapon/Ammo HeroStat ("28 / 90 | 脉冲步枪 · AUTO") + Hints/Actions
    br_kids: List[Dict[str, Any]] = []
    br_w = clamp(round(w * 0.21), 210.0, 286.0)
    for am in ammo_nodes:
        if am.id not in placed:
            br_kids.append(_build_weapon_ammo_hero_stat(am, style_data, placed))
    for hn in hints:
        br_kids.append(_node_to_ui_widget(hn, style_data, viewport, avail_width=br_w - 18, compact=True, placed=placed, allow_fill=True))
    if actions:
        br_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="end", row_id="hud_br_actions", max_row_width=br_w))
    br_kids += [_node_to_ui_widget(f, style_data, viewport, avail_width=br_w - 18, compact=True, placed=placed, allow_fill=True) for f in feed_nodes if f.id not in placed]
    br_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=br_w - 18)
    if br_kids:
        br_h = max(84.0 if ammo_nodes else 50.0, (72.0 if ammo_nodes else 0.0) + max(0, len(br_kids) - len(ammo_nodes)) * 34.0 + 18.0)
        items0.append({
            "anchor": "bottom_right", "offset_x": -pad, "offset_y": -pad,
            "width": _fixed(br_w), "height": _fixed(br_h),
            "node": {
                "type": "panel", "id": "hud_br_weapon", "title": None, "panel_style": "hairline",
                "layout": _layout("fill", "fill", padding=_edges(8, 12, 8, 12), gap=6.0),
                "children": br_kids,
            },
        })

    mz0 = [
        {"name": "tl_radar", "bbox_norm": [0.02, 0.02, 0.17, 0.25]},
        {"name": "tc_scoreboard", "bbox_norm": [0.38, 0.02, 0.24, 0.09]},
        {"name": "tr_kill_feed", "bbox_norm": [0.74, 0.02, 0.24, 0.16]},
        {"name": "bl_vitals_hero", "bbox_norm": [0.02, 0.80, 0.22, 0.18]},
        {"name": "bc_skillbar", "bbox_norm": [0.31, 0.81, 0.38, 0.17]},
        {"name": "br_weapon_hero", "bbox_norm": [0.77, 0.85, 0.21, 0.13]},
    ]
    spec0 = _hud_spec("hud_corner_esports", items0)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_0_hud_corner_esports",
        variant_index=0,
        archetype="EdgeAnchoredHUD",
        strategy_name="Classic Corner-Anchored Esports HUD (TL Radar + TC Scoreboard + BL Vitals + BC Skills + BR Ammo)",
        rationale="Anchors tactical radar, hero-numeral scoreboard/vitals/ammo, segmented gauges, and skill deck strictly to screen edges with >85% open combat viewport.",
        macro_zones=mz0,
        focal_zone="bc_skillbar",
        secondary_disclosure="edge_corner_pills",
        visual_budget=vb0,
        ui_spec=spec0,
        structural_signature=compute_structural_signature("EdgeAnchoredHUD", mz0, "bc_skillbar", "edge_corner_pills", spec0),
    ))

    # ---- Candidate 1: Bottom-Focused Tactical Cluster ----
    placed = set()
    vb1 = VisualBudget(emphasis=0.72, ornament=0.04, boundary=0.16, density=0.28, allow_borderless_subpanels=True)
    dock_w = clamp(round(w * 0.58), 520.0, 820.0)
    dock_h = 128.0
    dock_left_kids: List[Dict[str, Any]] = []
    v_hero1 = _build_vitals_hero_stat(bl_vitals, height=44.0)
    if v_hero1 is not None:
        dock_left_kids.append(v_hero1)
    dock_left_kids += [
        _node_to_ui_widget(v, style_data, viewport, avail_width=dock_w * 0.34, compact=True, placed=placed, height_override=20.0, segments_override=10)
        for v in vitals
    ]
    dock_left_kids += [_node_to_ui_widget(hr, style_data, viewport, avail_width=dock_w * 0.34, compact=True, placed=placed) for hr in heroes]
    dock_row_kids: List[Dict[str, Any]] = []
    if dock_left_kids:
        dock_row_kids.append({
            "type": "column", "id": "tactical_vitals_col",
            "layout": _layout(_fixed(round(dock_w * 0.35)), "fill", gap=4.0, justify="center"),
            "children": dock_left_kids,
        })
    if skills:
        dock_row_kids.append({
            "type": "grid", "id": "tactical_skills_grid", "columns": min(8, len(skills)),
            "layout": _layout("fill", "fill", gap=12.0, weight=1.8),
            "children": [_node_to_ui_widget(sk, style_data, viewport, compact=True, placed=placed) for sk in skills],
        })
    items1: List[Dict[str, Any]] = [
        {
            "anchor": "bottom_center", "offset_x": 0.0, "offset_y": -pad,
            "width": _fixed(dock_w), "height": _fixed(dock_h),
            "node": {
                "type": "panel", "id": "hud_bc_tactical_cluster", "title": None, "panel_style": "floating_pill",
                "layout": _layout("fill", "fill", padding=_edges(8, 14, 8, 14)),
                "children": [{"type": "row", "id": "tactical_row", "layout": _layout("fill", "fill", gap=14.0, align="center"), "children": dock_row_kids}],
            },
        },
    ]
    if timers:
        items1.append({
            "anchor": "top_center", "offset_x": 0.0, "offset_y": pad,
            "width": _fixed(clamp(w * 0.24, 220.0, 320.0)), "height": _fixed(58.0),
            "node": {
                "type": "panel", "id": "hud_tc_timer", "title": None, "panel_style": "floating_pill",
                "layout": _layout("fill", "fill", padding=_edges(5, 12, 5, 12), align="center", justify="center"),
                "children": [_build_match_timer_hero_stat(t, style_data, placed) for t in timers],
            },
        })
    if feed_nodes:
        items1.append({
            "anchor": "top_left", "offset_x": pad, "offset_y": pad,
            "width": _fixed(clamp(w * 0.24, 210.0, 310.0)), "height": _fixed(max(44.0, len(feed_nodes) * 32.0 + 10.0)),
            "node": {
                "type": "panel", "id": "hud_tl_squad", "title": None, "panel_style": "frameless",
                "layout": _layout("fill", "fill", padding=_edges(4, 6, 4, 6), gap=4.0),
                "children": [_node_to_ui_widget(sq, style_data, viewport, avail_width=280.0, compact=True, placed=placed, allow_fill=True, height_override=28.0) for sq in feed_nodes],
            },
        })
    if minimaps:
        items1.append({
            "anchor": "top_right", "offset_x": -pad, "offset_y": pad,
            "width": _fixed(round(min(200.0, w * 0.20), 1)), "height": _fixed(round(min(170.0, h * 0.24), 1)),
            "node": _build_mini_radar_node(minimaps[0], style_data, placed),
        })
    br_extras: List[Dict[str, Any]] = []
    for am in ammo_nodes:
        br_extras.append(_build_weapon_ammo_hero_stat(am, style_data, placed))
    br_extras += [_node_to_ui_widget(x, style_data, viewport, avail_width=220.0, compact=True, placed=placed, allow_fill=True) for x in (hints + actions)]
    br_extras += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=220.0)
    if br_extras:
        items1.append({
            "anchor": "bottom_right", "offset_x": -pad, "offset_y": -pad,
            "width": _fixed(clamp(w * 0.19, 180.0, 240.0)), "height": _fixed(max(80.0 if ammo_nodes else 46.0, len(br_extras) * 42.0 + 14.0)),
            "node": {
                "type": "panel", "id": "hud_br_hints", "title": None, "panel_style": "frameless",
                "layout": _layout("fill", "fill", padding=_edges(4, 6, 4, 6), gap=4.0),
                "children": br_extras,
            },
        })
    mz1 = [
        {"name": "tc_match_timer", "bbox_norm": [0.38, 0.02, 0.24, 0.08]},
        {"name": "tl_squad", "bbox_norm": [0.02, 0.02, 0.22, 0.12]},
        {"name": "tr_radar", "bbox_norm": [0.80, 0.02, 0.18, 0.24]},
        {"name": "bc_tactical_cluster", "bbox_norm": [0.21, 0.82, 0.58, 0.16]},
    ]
    spec1 = _hud_spec("hud_bottom_tactical", items1)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_1_hud_bottom_tactical",
        variant_index=1,
        archetype="EdgeAnchoredHUD",
        strategy_name="Bottom-Focused Tactical Cluster (Unified Vitals+Skills + TR Radar + TC Scoreboard)",
        rationale="Unifies player vitals and skills into one rapid-scan bottom tactical dock with top-right radar so eyes stay near the lower reticle zone.",
        macro_zones=mz1,
        focal_zone="bc_tactical_cluster",
        secondary_disclosure="top_edge_pills",
        visual_budget=vb1,
        ui_spec=spec1,
        structural_signature=compute_structural_signature("EdgeAnchoredHUD", mz1, "bc_tactical_cluster", "top_edge_pills", spec1),
    ))

    # ---- Candidate 2: Perimeter Split Minimal HUD (Sleek Top Strip + TR Radar + BL Vitals + BR Skills/Ammo) ----
    placed = set()
    vb2 = VisualBudget(emphasis=0.64, ornament=0.0, boundary=0.14, density=0.24, allow_borderless_subpanels=True)
    top_strip_nodes = feed_nodes + timers
    top_strip_w = clamp(round(w * 0.58), 440.0, 760.0)
    items2: List[Dict[str, Any]] = []
    if top_strip_nodes:
        strip_kids = [
            (_build_match_timer_hero_stat(n, style_data, placed) if n.semantic_role == "match_timer" else _node_to_ui_widget(n, style_data, viewport, avail_width=220.0, compact=True, placed=placed, allow_fill=True, height_override=28.0))
            for n in top_strip_nodes
        ]
        items2.append({
            "anchor": "top_left", "offset_x": pad, "offset_y": pad,
            "width": _fixed(top_strip_w), "height": _fixed(50.0),
            "node": {
                "type": "panel", "id": "hud_tc_telemetry_strip", "title": None, "panel_style": "toolbar_strip",
                "layout": _layout("fill", "fill", padding=_edges(4, 12, 4, 12)),
                "children": [{
                    "type": "row", "id": "tc_strip_row",
                    "layout": _layout("fill", "fill", gap=10.0, align="center", justify="space_between"),
                    "children": strip_kids,
                }],
            },
        })
    if minimaps:
        items2.append({
            "anchor": "top_right", "offset_x": -pad, "offset_y": pad,
            "width": _fixed(round(min(184.0, w * 0.19), 1)), "height": _fixed(round(min(156.0, h * 0.22), 1)),
            "node": _build_mini_radar_node(minimaps[0], style_data, placed),
        })
    bl2_w = clamp(round(w * 0.26), 220.0, 340.0)
    bl2_kids: List[Dict[str, Any]] = []
    v_hero2 = _build_vitals_hero_stat(bl_vitals, height=48.0)
    if v_hero2 is not None:
        bl2_kids.append(v_hero2)
    bl2_kids += [
        _node_to_ui_widget(v, style_data, viewport, avail_width=bl2_w - 18, compact=True, placed=placed, height_override=22.0, segments_override=10)
        for v in vitals
    ]
    bl2_kids += [_node_to_ui_widget(hr, style_data, viewport, avail_width=bl2_w - 18, compact=True, placed=placed) for hr in heroes]
    bl2_kids += [_node_to_ui_widget(hn, style_data, viewport, avail_width=bl2_w - 18, compact=True, placed=placed) for hn in hints]
    items2.append({
        "anchor": "bottom_left", "offset_x": pad, "offset_y": -pad,
        "width": _fixed(bl2_w), "height": _fixed(max(96.0, (52.0 if v_hero2 else 0.0) + len(vitals) * 28.0 + len(hints) * 32.0 + 20.0)),
        "node": {
            "type": "panel", "id": "hud_bl_vitals_stack", "title": None, "panel_style": "hairline",
            "layout": _layout("fill", "fill", padding=_edges(8, 10, 8, 10), gap=6.0),
            "children": bl2_kids,
        },
    })
    br2_w = clamp(max(len(skills) * 116.0 + 28.0, 320.0), 320.0, w * 0.52)
    br2_kids: List[Dict[str, Any]] = []
    if ammo_nodes:
        br2_kids.append({
            "type": "panel", "id": "hud_br2_ammo_bar", "title": None, "panel_style": "frameless",
            "layout": _layout("fill", _fixed(56.0)),
            "children": [_build_weapon_ammo_hero_stat(am, style_data, placed) for am in ammo_nodes],
        })
    if skills:
        br2_kids.append({
            "type": "grid", "id": "hud_br_skills", "columns": min(6, len(skills)),
            "layout": _layout("fill", _fixed(84.0), gap=12.0),
            "children": [_node_to_ui_widget(sk, style_data, viewport, compact=True, placed=placed) for sk in skills],
        })
    if actions:
        br2_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="end", row_id="hud_br2_acts"))
    br2_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=br2_w - 18)
    br2_h = (58.0 if ammo_nodes else 0.0) + (90.0 if skills else 0.0) + (52.0 if actions else 0.0) + 18.0
    items2.append({
        "anchor": "bottom_right", "offset_x": -pad, "offset_y": -pad,
        "width": _fixed(br2_w), "height": _fixed(max(104.0, br2_h)),
        "node": {
            "type": "panel", "id": "hud_br_skill_cluster", "title": None, "panel_style": "frameless",
            "layout": _layout("fill", "fill", padding=_edges(6, 8, 6, 8), gap=6.0),
            "children": br2_kids,
        },
    })
    mz2 = [
        {"name": "tc_unified_telemetry", "bbox_norm": [0.02, 0.02, 0.58, 0.07]},
        {"name": "tr_radar_compact", "bbox_norm": [0.81, 0.02, 0.17, 0.22]},
        {"name": "bl_vitals_stack", "bbox_norm": [0.02, 0.78, 0.26, 0.20]},
        {"name": "br_skill_cluster", "bbox_norm": [0.56, 0.78, 0.42, 0.20]},
    ]
    spec2 = _hud_spec("hud_perimeter_minimal", items2)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_2_hud_perimeter_minimal",
        variant_index=2,
        archetype="EdgeAnchoredHUD",
        strategy_name="Perimeter Split Minimal HUD (Top Telemetry Strip + TR Radar + BL Vitals + BR Skills)",
        rationale="Maximizes vertical center sightlines with a sleek top telemetry bar, top-right radar, and symmetrical lower-left / lower-right split.",
        macro_zones=mz2,
        focal_zone="br_skill_cluster",
        secondary_disclosure="top_toolbar_strip",
        visual_budget=vb2,
        ui_spec=spec2,
        structural_signature=compute_structural_signature("EdgeAnchoredHUD", mz2, "br_skill_cluster", "top_toolbar_strip", spec2),
    ))
    return candidates


def _candidates_creative_workspace(
    ui_ir: UIIR,
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    base_vb: VisualBudget,
) -> List[LayoutCandidateSpec]:
    """T5 (AI Music DAW / Creative Workspace) — 3 distinct `dock_split` + `timeline_track` layouts."""
    transports = ui_ir.nodes_by_role("transport_control", "primary_action")
    all_badges = ui_ir.nodes_by_role("status_badge")
    status_bars = [b for b in all_badges if b.meta.get("raw_semantic_role") == "status_bar" or len(b.content) > 36]
    top_badges = [b for b in all_badges if b not in status_bars]
    sec_actions = ui_ir.nodes_by_role("secondary_action", "danger_action")
    browsers = ui_ir.nodes_by_role("browser_item", "quest_item")
    tracks = ui_ir.nodes_by_role("timeline_track")
    params = ui_ir.nodes_by_role("inspector_param", "setting_slider", "setting_toggle")
    compact = viewport.is_compact
    w, h = viewport.width, viewport.height
    bg_col, _ = _backdrop_for_style(style_data, "creative_workspace")
    candidates: List[LayoutCandidateSpec] = []

    def _transport_bar(placed: Set[str]) -> Dict[str, Any]:
        left_t = [
            _node_to_ui_widget(t, style_data, viewport, avail_width=max(260.0, w * 0.36), compact=True, placed=placed)
            for t in transports
        ]
        mid_b = [
            _node_to_ui_widget(b, style_data, viewport, avail_width=max(260.0, w * 0.32), compact=True, placed=placed)
            for b in top_badges
        ]
        right_a = [
            _node_to_ui_widget(a, style_data, viewport, avail_width=240.0, compact=True, placed=placed)
            for a in sec_actions
        ]
        inner_row_kids: List[Dict[str, Any]] = [
            {"type": "label", "id": "daw_app_title", "text": ui_ir.title, "role": "subtitle", "layout": _layout("auto", _fixed(26.0))},
        ]
        if left_t or mid_b:
            inner_row_kids.append({
                "type": "row",
                "id": "transport_ctrls",
                "layout": _layout("auto", "fill", gap=8.0, align="center"),
                "children": left_t + mid_b,
            })
        if right_a:
            inner_row_kids.append({
                "type": "row",
                "id": "transport_exports",
                "layout": _layout("auto", "fill", gap=8.0, align="center"),
                "children": right_a,
            })
        return {
            "type": "panel",
            "id": "daw_transport_strip",
            "title": None,
            "panel_style": "toolbar_strip",
            "layout": _layout("fill", _fixed(50.0), padding=_edges(6, 14, 6, 14)),
            "children": [{
                "type": "row",
                "id": "transport_inner_row",
                "layout": _layout("fill", "fill", gap=12.0, align="center", justify="space_between"),
                "children": inner_row_kids,
            }],
        }

    def _bottom_status_bar(placed: Set[str]) -> Optional[Dict[str, Any]]:
        if not status_bars:
            return None
        return {
            "type": "panel",
            "id": "daw_bottom_status_strip",
            "title": None,
            "panel_style": "toolbar_strip",
            "layout": _layout("fill", _fixed(34.0), padding=_edges(2, 12, 2, 12)),
            "children": [{
                "type": "row",
                "id": "daw_status_row",
                "layout": _layout("fill", "fill", gap=10.0, align="center", justify="space_between"),
                "children": [
                    _node_to_ui_widget(sb, style_data, viewport, avail_width=w - 40, compact=True, placed=placed, allow_fill=True)
                    for sb in status_bars
                ],
            }],
        }

    # Compute shared arrangement length in bars across all timeline tracks so multi-bar clips align accurately!
    max_bar_end = 0.0
    for tr in tracks:
        cls = tr.meta.get("clips") if isinstance(tr.meta, dict) else None
        if isinstance(cls, list):
            for cl in cls:
                if isinstance(cl, dict):
                    rs = float(cl.get("start", cl.get("start_bar", 0.0)))
                    rd = float(cl.get("duration", cl.get("bars", 0.25)))
                    max_bar_end = max(max_bar_end, rs + rd)
    shared_total_bars: Optional[float] = max(12.0, float(math.ceil(max_bar_end))) if max_bar_end > 1.05 else None

    def _tracks_pane(placed: Set[str], pane_id: str, tall_canvas: bool = False) -> Dict[str, Any]:
        tk_kids: List[Dict[str, Any]] = [
            {"type": "label", "id": f"{pane_id}_hdr", "text": "ARRANGEMENT · TIMELINE", "role": "caption", "layout": _layout("fill", _fixed(20.0))},
        ]
        use_tall = tall_canvas and (not compact) and len(tracks) <= 6 and h >= 800
        tk_kids += [
            _node_to_ui_widget(
                tr,
                style_data,
                viewport,
                avail_width=w * 0.58,
                compact=compact,
                placed=placed,
                total_bars=shared_total_bars,
                show_ruler=(idx == 0),
                playhead=0.36,
                height_override=((112.0 if idx == 0 else 92.0) if use_tall else None),
            )
            for idx, tr in enumerate(tracks)
        ]
        return {
            "type": "panel",
            "id": pane_id,
            "title": None,
            "panel_style": "frameless",
            "layout": _layout("fill", "fill", padding=_edges(10, 12, 10, 12), gap=8.0),
            "children": tk_kids,
        }

    def _browser_pane(placed: Set[str], pane_id: str, width_hint: float) -> Dict[str, Any]:
        br_kids: List[Dict[str, Any]] = [
            {"type": "label", "id": f"{pane_id}_hdr", "text": "INSTRUMENTS & AI STEMS", "role": "caption", "layout": _layout("fill", _fixed(20.0))},
        ]
        br_kids += [_node_to_ui_widget(b, style_data, viewport, avail_width=width_hint, compact=True, placed=placed) for b in browsers]
        return {
            "type": "panel",
            "id": pane_id,
            "title": None,
            "panel_style": "hairline",
            "layout": _layout("fill", "fill", padding=_edges(10, 10, 10, 10), gap=8.0),
            "children": br_kids,
        }

    def _inspector_pane(placed: Set[str], pane_id: str, width_hint: float, wide_drawer: bool = False) -> Dict[str, Any]:
        in_kids: List[Dict[str, Any]] = [
            {"type": "label", "id": f"{pane_id}_hdr", "text": "TRACK INSPECTOR & FX", "role": "caption", "layout": _layout("fill", _fixed(20.0))},
        ]
        param_widgets = [_node_to_ui_widget(p, style_data, viewport, avail_width=(width_hint * 0.48 if wide_drawer else width_hint), compact=True, placed=placed) for p in params]
        param_widgets += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=width_hint)
        eq_widgets = [pw for pw in param_widgets if pw.get("type") == "eq_curve"]
        other_widgets = [pw for pw in param_widgets if pw.get("type") != "eq_curve"]
        if wide_drawer and eq_widgets and other_widgets:
            for eqw in eq_widgets:
                eqw["layout"]["height"] = "fill"
            ctrl_area: Dict[str, Any] = (
                {
                    "type": "grid",
                    "id": f"{pane_id}_param_grid",
                    "columns": 2,
                    "layout": _layout("fill", "fill", gap=8.0, align="stretch", weight=1.55),
                    "children": other_widgets,
                }
                if len(other_widgets) >= 3
                else {
                    "type": "column",
                    "id": f"{pane_id}_param_col",
                    "layout": _layout("fill", "fill", gap=8.0, weight=1.55),
                    "children": other_widgets,
                }
            )
            in_kids.append({
                "type": "row",
                "id": f"{pane_id}_eq_and_ctrls",
                "layout": _layout("fill", "fill", gap=12.0, align="stretch"),
                "children": [
                    {
                        "type": "column",
                        "id": f"{pane_id}_eq_col",
                        "layout": _layout("fill", "fill", gap=6.0, weight=1.0),
                        "children": eq_widgets,
                    },
                    ctrl_area,
                ],
            })
        elif wide_drawer and len(param_widgets) >= 4:
            in_kids.append({
                "type": "grid",
                "id": f"{pane_id}_param_grid",
                "columns": 2,
                "layout": _layout("fill", "fill", gap=8.0, align="stretch"),
                "children": param_widgets,
            })
        else:
            in_kids.extend(param_widgets)
        return {
            "type": "panel",
            "id": pane_id,
            "title": None,
            "panel_style": "hairline",
            "layout": _layout("fill", "fill", padding=_edges(8, 12, 8, 12), gap=8.0),
            "children": in_kids,
        }

    # ---- Candidate 0: Classic 3-Pane Studio (Browser | Timeline | Inspector) ----
    placed: Set[str] = set()
    vb0 = VisualBudget(emphasis=0.52, ornament=0.0, boundary=0.22, density=0.72, allow_borderless_subpanels=True)
    tb0 = _transport_bar(placed)
    sb0 = _bottom_status_bar(placed)
    br0 = _browser_pane(placed, "pane_browser", w * 0.21)
    tr0 = _tracks_pane(placed, "pane_timeline", tall_canvas=True)
    in0 = _inspector_pane(placed, "pane_inspector", w * 0.23, wide_drawer=False)
    dock0 = {
        "type": "dock_split",
        "id": "daw_3pane_dock",
        "direction": "horizontal",
        "divider_width": 2.0,
        "layout": _layout("fill", "fill"),
        "panes": [
            {"ratio": 0.22, "min_size": 190.0, "node": br0},
            {"ratio": 0.54, "min_size": 340.0, "node": tr0},
            {"ratio": 0.24, "min_size": 210.0, "node": in0},
        ],
    }
    root0_kids = [tb0, dock0] + ([sb0] if sb0 is not None else [])
    spec0 = {
        "canvas_width": w, "canvas_height": h, "backdrop_color": bg_col, "backdrop_vignette": False,
        "root": {
            "type": "column", "id": "daw_root_3pane",
            "layout": _layout("fill", "fill", padding=_edges(6, 6, 6, 6), gap=4.0),
            "children": root0_kids,
        },
    }
    mz0 = [
        {"name": "top_transport", "bbox_norm": [0.0, 0.0, 1.0, 0.07]},
        {"name": "left_browser", "bbox_norm": [0.0, 0.07, 0.22, 0.93]},
        {"name": "center_timeline", "bbox_norm": [0.22, 0.07, 0.54, 0.93]},
        {"name": "right_inspector", "bbox_norm": [0.76, 0.07, 0.24, 0.93]},
    ]
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_0_daw_3pane",
        variant_index=0,
        archetype="DockWorkspace",
        strategy_name="Classic 3-Pane Studio (Browser | Multi-Track Timeline | Inspector)",
        rationale="Maximizes central multi-track arrangement canvas flanked by crisp hairline browser and FX inspector rails.",
        macro_zones=mz0,
        focal_zone="center_timeline",
        secondary_disclosure="flanking_dock_rails",
        visual_budget=vb0,
        ui_spec=spec0,
        structural_signature=compute_structural_signature("DockWorkspace", mz0, "center_timeline", "flanking_dock_rails", spec0),
    ))

    # ---- Candidate 1: Widescreen Arrangement Focus (Full-Width Timeline + Bottom Split Dock) ----
    placed = set()
    vb1 = VisualBudget(emphasis=0.56, ornament=0.0, boundary=0.18, density=0.70, allow_borderless_subpanels=True)
    tb1 = _transport_bar(placed)
    sb1 = _bottom_status_bar(placed)
    tracks1 = _tracks_pane(placed, "pane_wide_timeline")
    br1 = _browser_pane(placed, "pane_bottom_browser", w * 0.42)
    in1 = _inspector_pane(placed, "pane_bottom_inspector", w * 0.54, wide_drawer=True)
    bottom_split = {
        "type": "dock_split",
        "id": "daw_bottom_subdock",
        "direction": "horizontal",
        "divider_width": 2.0,
        "layout": _layout("fill", "fill"),
        "panes": [
            {"ratio": 0.44, "min_size": 240.0, "node": br1},
            {"ratio": 0.56, "min_size": 260.0, "node": in1},
        ],
    }
    dock1 = {
        "type": "dock_split",
        "id": "daw_vertical_dock",
        "direction": "vertical",
        "divider_width": 2.0,
        "layout": _layout("fill", "fill"),
        "panes": [
            {"ratio": 0.60, "min_size": 260.0, "node": tracks1},
            {"ratio": 0.40, "min_size": 210.0, "node": bottom_split},
        ],
    }
    root1_kids = [tb1, dock1] + ([sb1] if sb1 is not None else [])
    spec1 = {
        "canvas_width": w, "canvas_height": h, "backdrop_color": bg_col, "backdrop_vignette": False,
        "root": {
            "type": "column", "id": "daw_root_widescreen",
            "layout": _layout("fill", "fill", padding=_edges(6, 6, 6, 6), gap=4.0),
            "children": root1_kids,
        },
    }
    mz1 = [
        {"name": "top_transport", "bbox_norm": [0.0, 0.0, 1.0, 0.07]},
        {"name": "full_width_timeline", "bbox_norm": [0.0, 0.07, 1.0, 0.60]},
        {"name": "bottom_ai_browser", "bbox_norm": [0.0, 0.67, 0.45, 0.33]},
        {"name": "bottom_mixer_inspector", "bbox_norm": [0.45, 0.67, 0.55, 0.33]},
    ]
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_1_daw_widescreen",
        variant_index=1,
        archetype="DockWorkspace",
        strategy_name="Widescreen Arrangement Focus (100% Width Timeline + Bottom Mixer/AI Dock)",
        rationale="Gives timeline tracks full horizontal viewport width for long musical phrases while docking browser & parameters cleanly below.",
        macro_zones=mz1,
        focal_zone="full_width_timeline",
        secondary_disclosure="bottom_drawer_dock",
        visual_budget=vb1,
        ui_spec=spec1,
        structural_signature=compute_structural_signature("DockWorkspace", mz1, "full_width_timeline", "bottom_drawer_dock", spec1),
    ))

    # ---- Candidate 2: Compact Two-Column Producer Deck ----
    placed = set()
    vb2 = VisualBudget(emphasis=0.50, ornament=0.0, boundary=0.20, density=0.68, allow_borderless_subpanels=True)
    tb2 = _transport_bar(placed)
    sb2 = _bottom_status_bar(placed)
    left_br2 = _browser_pane(placed, "pane_left_ai_rack", w * 0.28)
    tr2 = _tracks_pane(placed, "pane_right_timeline")
    in2 = _inspector_pane(placed, "pane_right_params", w * 0.68, wide_drawer=True)
    right_stack2 = {
        "type": "dock_split",
        "id": "daw_right_vstack",
        "direction": "vertical",
        "divider_width": 2.0,
        "layout": _layout("fill", "fill"),
        "panes": [
            {"ratio": 0.62, "min_size": 240.0, "node": tr2},
            {"ratio": 0.38, "min_size": 200.0, "node": in2},
        ],
    }
    dock2 = {
        "type": "dock_split",
        "id": "daw_2col_producer",
        "direction": "horizontal",
        "divider_width": 2.0,
        "layout": _layout("fill", "fill"),
        "panes": [
            {"ratio": 0.29, "min_size": 220.0, "node": left_br2},
            {"ratio": 0.71, "min_size": 380.0, "node": right_stack2},
        ],
    }
    root2_kids = [tb2, dock2] + ([sb2] if sb2 is not None else [])
    spec2 = {
        "canvas_width": w, "canvas_height": h, "backdrop_color": bg_col, "backdrop_vignette": False,
        "root": {
            "type": "column", "id": "daw_root_producer",
            "layout": _layout("fill", "fill", padding=_edges(6, 6, 6, 6), gap=4.0),
            "children": root2_kids,
        },
    }
    mz2 = [
        {"name": "top_transport", "bbox_norm": [0.0, 0.0, 1.0, 0.07]},
        {"name": "left_ai_stem_rack", "bbox_norm": [0.0, 0.07, 0.29, 0.93]},
        {"name": "right_timeline_canvas", "bbox_norm": [0.29, 0.07, 0.71, 0.63]},
        {"name": "right_param_strip", "bbox_norm": [0.29, 0.70, 0.71, 0.30]},
    ]
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_2_daw_producer_deck",
        variant_index=2,
        archetype="DockWorkspace",
        strategy_name="Two-Column Producer Deck (Left AI Stem Rack + Right Timeline/Params)",
        rationale="Ideal for 4:3 or compact studio screens: dedicated left AI stem rack paired with stacked timeline and parameter controls.",
        macro_zones=mz2,
        focal_zone="right_timeline_canvas",
        secondary_disclosure="stacked_right_params",
        visual_budget=vb2,
        ui_spec=spec2,
        structural_signature=compute_structural_signature("DockWorkspace", mz2, "right_timeline_canvas", "stacked_right_params", spec2),
    ))
    return candidates


def _candidates_form_settings(
    ui_ir: UIIR,
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    base_vb: VisualBudget,
) -> List[LayoutCandidateSpec]:
    """T6 (Minimalist Flat Settings / Form) — Anti-decoration discipline, zero heavy boxes."""
    navs = ui_ir.nodes_by_role("category_nav")
    nav_items = ui_ir.nodes_by_role("nav_item")
    toggles = ui_ir.nodes_by_role("setting_toggle")
    segmented = ui_ir.nodes_by_role("setting_segmented")
    sliders = ui_ir.nodes_by_role("setting_slider")
    inputs = ui_ir.nodes_by_role("setting_input", "body_copy")
    errors = ui_ir.nodes_by_role("validation_error")
    actions = ui_ir.nodes_by_role("secondary_action", "danger_action", "primary_action")
    actions = [a for a in actions if a.semantic_role != "primary_action"] + [a for a in actions if a.semantic_role == "primary_action"]
    action_ids = {a.id for a in actions}

    compact = viewport.is_compact
    pad_xy = 20.0 if compact else 32.0
    # Anti-decoration VisualBudget for minimalist flat settings!
    vb_min = VisualBudget(
        emphasis=0.45,
        ornament=0.0,
        boundary=0.12,
        density=0.42,
        allow_borderless_subpanels=True,
        outer_halo_color=None,
    )
    candidates: List[LayoutCandidateSpec] = []

    # ---- Candidate 0: Sidebar Category Rail + Pure-White Frameless Form ----
    placed: Set[str] = set()
    pal = style_data["palette"]
    dark_form = relative_luminance(hex_to_rgb(pal["bg_primary"])) < 0.35
    rail_w = clamp(round(viewport.width * 0.20), 185.0, 230.0)
    rail_kids: List[Dict[str, Any]] = [
        {"type": "label", "id": "settings_nav_title", "text": ui_ir.title, "role": "title", "layout": _layout("fill", _fixed(34.0))},
    ]
    nav_side = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=True, avail_width=rail_w - 20, group_id="settings_sidebar_nav")
    if nav_side is not None:
        rail_kids.append(nav_side)
    sidebar = {
        "type": "panel",
        "id": "settings_sidebar_rail",
        "title": None,
        "panel_style": "frameless",
        "layout": _layout(_fixed(rail_w), "fill", padding=_edges(18, 12, 18, 12), gap=14.0),
        "children": rail_kids,
    }

    form_w = viewport.width * 0.62
    active_nav = next((ni for ni in nav_items if ni.state in ("active", "selected")), nav_items[0] if nav_items else None)
    raw_sub = (ui_ir.subtitle or "").strip()
    if "·" in raw_sub:
        sub_l, sub_r = [p.strip() for p in raw_sub.split("·", 1)]
    else:
        sub_l, sub_r = "", raw_sub
    if active_nav is not None and len(active_nav.content.strip()) <= 16:
        section_title = active_nav.content.strip()
    elif sub_l:
        section_title = sub_l
    elif navs and isinstance(navs[0].meta.get("tabs"), list) and navs[0].meta["tabs"]:
        idx_t = int(navs[0].meta.get("active_index", 0))
        section_title = str(navs[0].meta["tabs"][idx_t if 0 <= idx_t < len(navs[0].meta["tabs"]) else 0])
    else:
        section_title = ui_ir.title
    section_subtitle = sub_r or "配置渲染精度、界面缩放比例与本地缓存目录"

    fields_kids: List[Dict[str, Any]] = [
        {
            "type": "column",
            "id": "settings_section_header",
            "layout": _layout("fill", _fixed(54.0), gap=4.0),
            "children": [
                {
                    "type": "label",
                    "id": "settings_section_title",
                    "text": section_title,
                    "role": "title",
                    "align": "left",
                    "layout": _layout("fill", _fixed(30.0)),
                },
                {
                    "type": "label",
                    "id": "settings_section_subtitle",
                    "text": section_subtitle,
                    "role": "caption",
                    "align": "left",
                    "color_override": pal["text_secondary"],
                    "layout": _layout("fill", _fixed(20.0)),
                },
            ],
        }
    ]
    if errors:
        alert_bg = mix_hex(pal["bg_secondary"], pal["danger"], 0.16) if dark_form else "#FEF2F2"
        alert_border = pal["danger"] if dark_form else "#FCA5A5"
        err_fg = ensure_wcag_contrast(pal["danger"], alert_bg, min_ratio=5.2)
        err_nodes = []
        for e in errors:
            ew = _node_to_ui_widget(e, style_data, viewport, avail_width=form_w - 28, compact=True, placed=placed)
            ew["color_override"] = err_fg
            err_nodes.append(ew)
        fields_kids.append({
            "type": "panel",
            "id": "error_alert_inline",
            "title": None,
            "panel_style": "hairline",
            "skin": {"bg_override": alert_bg, "border_override": alert_border},
            "layout": _layout("fill", "auto", padding=_edges(10, 14, 10, 14), gap=4.0),
            "children": err_nodes,
        })
    fields_kids += [_node_to_ui_widget(t, style_data, viewport, avail_width=form_w, compact=compact, placed=placed) for t in toggles]
    fields_kids += [_node_to_ui_widget(seg, style_data, viewport, avail_width=form_w, compact=compact, placed=placed) for seg in segmented]
    fields_kids += [_node_to_ui_widget(s, style_data, viewport, avail_width=form_w, compact=compact, placed=placed) for s in sliders]
    fields_kids += [_node_to_ui_widget(i, style_data, viewport, avail_width=form_w, compact=compact, placed=placed, has_error=bool(errors)) for i in inputs]
    fields_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=form_w, exclude_ids=action_ids)

    form_kids: List[Dict[str, Any]] = [
        {
            "type": "column",
            "id": "settings_fields_stack",
            "layout": _layout("fill", "fill", gap=12.0, justify="start"),
            "children": fields_kids,
        }
    ]
    if actions:
        form_kids.append({
            "type": "divider",
            "id": "settings_footer_div",
            "title": None,
            "layout": _layout("fill", _fixed(8.0)),
        })
        form_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="end", row_id="form_footer_actions", max_row_width=form_w))

    card_skin = (
        {"bg_override": pal["bg_secondary"], "border_override": pal["frame_outer"]}
        if dark_form
        else {"bg_override": "#FFFFFF", "border_override": "#E2E8F0"}
    )
    form_col = {
        "type": "panel",
        "id": "settings_frameless_body",
        "title": None,
        "panel_style": "hairline",
        "skin": card_skin,
        "layout": _layout("fill", "fill", padding=_edges(20, 28, 18, 28), gap=10.0, weight=2.4),
        "children": form_kids,
    }
    root0 = {
        "type": "panel",
        "id": "settings_root_sidebar",
        "title": None,
        "panel_style": "frameless",
        "close_button": False,
        "layout": _layout("fill", "fill", padding=_edges(4, 4, 4, 4)),
        "children": [{
            "type": "row",
            "id": "settings_split_row",
            "layout": _layout("fill", "fill", gap=20.0, align="stretch"),
            "children": [sidebar, form_col],
        }],
    }
    mz0 = [
        {"name": "left_category_rail", "bbox_norm": [0.05, 0.06, 0.21, 0.88]},
        {"name": "frameless_form_body", "bbox_norm": [0.28, 0.06, 0.67, 0.76]},
        {"name": "footer_actions", "bbox_norm": [0.28, 0.84, 0.67, 0.10]},
    ]
    spec0 = _wrap_modal_canvas(root0, viewport, style_data, ui_ir.screen_category, margin_frac_x=0.05, margin_frac_y=0.05)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_0_settings_sidebar",
        variant_index=0,
        archetype="ScrollForm",
        strategy_name="Sidebar Category Rail + Pure-White Frameless Form",
        rationale="Pure minimalist flat settings hierarchy: zero ornaments, frameless sidebar, pure-white hairline form surface, top coral validation banner, crisp bordered inputs.",
        macro_zones=mz0,
        focal_zone="frameless_form_body",
        secondary_disclosure="sidebar_categories",
        visual_budget=vb_min,
        ui_spec=spec0,
        structural_signature=compute_structural_signature("ScrollForm", mz0, "frameless_form_body", "sidebar_categories", spec0),
    ))

    # ---- Candidate 1: Top Tab Strip + Single Centered Reading Column ----
    placed = set()
    c1_kids: List[Dict[str, Any]] = [
        {"type": "label", "id": "settings_hdr1", "text": ui_ir.title, "role": "title", "layout": _layout("fill", _fixed(34.0))},
    ]
    nav_top1 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.66, group_id="settings_top_nav1")
    if nav_top1 is not None:
        c1_kids.append(nav_top1)
    c1_kids += [_node_to_ui_widget(e, style_data, viewport, avail_width=viewport.width * 0.62, compact=True, placed=placed) for e in errors]
    c1_kids += [_node_to_ui_widget(t, style_data, viewport, avail_width=viewport.width * 0.62, compact=compact, placed=placed) for t in toggles]
    c1_kids += [_node_to_ui_widget(seg, style_data, viewport, avail_width=viewport.width * 0.62, compact=compact, placed=placed) for seg in segmented]
    c1_kids += [_node_to_ui_widget(s, style_data, viewport, avail_width=viewport.width * 0.62, compact=compact, placed=placed) for s in sliders]
    c1_kids += [_node_to_ui_widget(i, style_data, viewport, avail_width=viewport.width * 0.62, compact=compact, placed=placed, has_error=bool(errors)) for i in inputs]
    c1_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=viewport.width * 0.60, exclude_ids=action_ids)
    if actions:
        c1_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="end", row_id="centered_form_actions"))

    root1 = {
        "type": "panel",
        "id": "settings_root_centered",
        "title": None,
        "panel_style": "frameless",
        "close_button": False,
        "layout": _layout("fill", "fill", padding=_edges(18, pad_xy, 18, pad_xy), gap=14.0),
        "children": c1_kids,
    }
    mz1 = [
        {"name": "top_tabs", "bbox_norm": [0.14, 0.06, 0.72, 0.12]},
        {"name": "centered_reading_col", "bbox_norm": [0.14, 0.20, 0.72, 0.62]},
        {"name": "sticky_footer", "bbox_norm": [0.14, 0.84, 0.72, 0.10]},
    ]
    spec1 = _wrap_modal_canvas(root1, viewport, style_data, ui_ir.screen_category, margin_frac_x=0.14, margin_frac_y=0.06)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_1_settings_centered",
        variant_index=1,
        archetype="ModalDialog",
        strategy_name="Top Tab Strip + Single Focused Reading Column",
        rationale="Generous horizontal whitespace frames a calm single-column form for effortless vertical eye scanning.",
        macro_zones=mz1,
        focal_zone="centered_reading_col",
        secondary_disclosure="top_tab_bar",
        visual_budget=vb_min,
        ui_spec=spec1,
        structural_signature=compute_structural_signature("ModalDialog", mz1, "centered_reading_col", "top_tab_bar", spec1),
    ))

    # ---- Candidate 2: Two-Column Grouped Preferences + Sticky Footer ----
    placed = set()
    c2_kids: List[Dict[str, Any]] = [
        {"type": "label", "id": "settings_hdr2", "text": ui_ir.title, "role": "title", "layout": _layout("fill", _fixed(34.0))},
    ]
    nav_top2 = _build_nav_group(navs, nav_items, style_data, viewport, placed, vertical=False, avail_width=viewport.width * 0.84, group_id="settings_top_nav2")
    if nav_top2 is not None:
        c2_kids.append(nav_top2)
    col_l_kids = [{"type": "divider", "id": "pref_grp_a", "title": "开关选项", "layout": _layout("fill", _fixed(22.0))}]
    col_l_kids += [_node_to_ui_widget(t, style_data, viewport, avail_width=viewport.width * 0.40, compact=compact, placed=placed) for t in toggles]
    col_l_kids += [_node_to_ui_widget(seg, style_data, viewport, avail_width=viewport.width * 0.40, compact=compact, placed=placed) for seg in segmented]
    col_l_kids += [_node_to_ui_widget(i, style_data, viewport, avail_width=viewport.width * 0.40, compact=compact, placed=placed, has_error=bool(errors)) for i in inputs]

    col_r_kids = [{"type": "divider", "id": "pref_grp_b", "title": "参数与校验", "layout": _layout("fill", _fixed(22.0))}]
    col_r_kids += [_node_to_ui_widget(s, style_data, viewport, avail_width=viewport.width * 0.40, compact=compact, placed=placed) for s in sliders]
    col_r_kids += [_node_to_ui_widget(e, style_data, viewport, avail_width=viewport.width * 0.40, compact=True, placed=placed) for e in errors]
    col_r_kids += _collect_unplaced_nodes(ui_ir, placed, style_data, viewport, avail_width=viewport.width * 0.40, exclude_ids=action_ids)

    c2_kids.append({
        "type": "row",
        "id": "settings_two_col_row",
        "layout": _layout("fill", "fill", gap=24.0, align="stretch"),
        "children": [
            {"type": "panel", "id": "pref_col_left", "title": None, "panel_style": "frameless", "layout": _layout("fill", "fill", padding=_edges(6, 6, 6, 6), gap=12.0), "children": col_l_kids},
            {"type": "panel", "id": "pref_col_right", "title": None, "panel_style": "frameless", "layout": _layout("fill", "fill", padding=_edges(6, 6, 6, 6), gap=12.0), "children": col_r_kids},
        ],
    })
    if actions:
        c2_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="end", row_id="two_col_footer"))

    root2 = {
        "type": "panel",
        "id": "settings_root_twocol",
        "title": None,
        "panel_style": "hairline",
        "close_button": False,
        "layout": _layout("fill", "fill", padding=_edges(18, 24, 18, 24), gap=14.0),
        "children": c2_kids,
    }
    mz2 = [
        {"name": "top_header_tabs", "bbox_norm": [0.05, 0.06, 0.90, 0.14]},
        {"name": "left_toggles_group", "bbox_norm": [0.05, 0.22, 0.43, 0.60]},
        {"name": "right_sliders_validation", "bbox_norm": [0.52, 0.22, 0.43, 0.60]},
        {"name": "sticky_footer", "bbox_norm": [0.05, 0.84, 0.90, 0.10]},
    ]
    spec2 = _wrap_modal_canvas(root2, viewport, style_data, ui_ir.screen_category, margin_frac_x=0.05, margin_frac_y=0.06)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_2_settings_twocol",
        variant_index=2,
        archetype="ScrollForm",
        strategy_name="Two-Column Grouped Preferences + Sticky Footer",
        rationale="Minimizes scrolling on wide desktop displays by pairing boolean toggles alongside sliders and inline validation feedback.",
        macro_zones=mz2,
        focal_zone="left_toggles_group",
        secondary_disclosure="two_column_grouping",
        visual_budget=vb_min,
        ui_spec=spec2,
        structural_signature=compute_structural_signature("ScrollForm", mz2, "left_toggles_group", "two_column_grouping", spec2),
    ))
    return candidates


def _candidates_modal_or_dashboard(
    ui_ir: UIIR,
    style_data: Dict[str, Any],
    viewport: ViewportSpec,
    base_vb: VisualBudget,
) -> List[LayoutCandidateSpec]:
    """General Modal & Dashboard — 3 structurally distinct candidates (ModalDialog, SplitInspector, CardDeck)."""
    actions = ui_ir.nodes_by_role("secondary_action", "danger_action", "primary_action")
    actions = [a for a in actions if a.semantic_role != "primary_action"] + [a for a in actions if a.semantic_role == "primary_action"]
    action_ids = {a.id for a in actions}
    non_actions = [n for n in ui_ir.nodes if n.semantic_role not in ("primary_action", "secondary_action", "danger_action")]
    outer_ps = _outer_frame_style(style_data, False)
    compact = viewport.is_compact
    candidates: List[LayoutCandidateSpec] = []

    # Candidate 0: ModalDialog (Vertical focused flow)
    placed: Set[str] = set()
    kids0 = [_node_to_ui_widget(n, style_data, viewport, avail_width=viewport.width * 0.72, compact=compact, placed=placed) for n in non_actions]
    if actions:
        kids0.append(_build_actions_row(actions, style_data, viewport, placed, justify="end"))
    kids0.extend(_collect_unplaced_nodes(ui_ir, placed, style_data, viewport))
    root0 = {"type": "panel", "id": "modal_vertical", "title": ui_ir.title, "panel_style": outer_ps, "close_button": True, "layout": _layout("fill", "fill", padding=_edges(16, 24, 18, 24), gap=14.0), "children": kids0}
    mz0 = [{"name": "primary_content", "bbox_norm": [0.12, 0.12, 0.76, 0.64]}, {"name": "action_footer", "bbox_norm": [0.12, 0.78, 0.76, 0.12]}]
    spec0 = _wrap_modal_canvas(root0, viewport, style_data, ui_ir.screen_category, margin_frac_x=0.12, margin_frac_y=0.12)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_0_modal_vertical", variant_index=0, archetype="ModalDialog",
        strategy_name="Focused Vertical Stack + Right-Aligned CTA Footer",
        rationale="Clean top-to-bottom reading hierarchy centered in viewport.",
        macro_zones=mz0, focal_zone="primary_content", secondary_disclosure="vertical_stack",
        visual_budget=base_vb, ui_spec=spec0,
        structural_signature=compute_structural_signature("ModalDialog", mz0, "primary_content", "vertical_stack", spec0),
    ))

    # Candidate 1: SplitInspector (Left summary/KPIs + Right detail & stacked CTA)
    placed = set()
    mid = max(1, len(non_actions) // 2)
    l_kids = [_node_to_ui_widget(n, style_data, viewport, avail_width=viewport.width * 0.42, compact=compact, placed=placed) for n in non_actions[:mid]]
    r_kids = [_node_to_ui_widget(n, style_data, viewport, avail_width=viewport.width * 0.42, compact=compact, placed=placed) for n in non_actions[mid:]]
    for a in actions:
        btn = _node_to_ui_widget(a, style_data, viewport, avail_width=240.0, compact=compact, placed=placed)
        btn["layout"]["width"] = "fill"
        r_kids.append(btn)
    r_kids.extend(_collect_unplaced_nodes(ui_ir, placed, style_data, viewport))
    root1 = {
        "type": "panel", "id": "modal_split", "title": ui_ir.title, "panel_style": outer_ps, "close_button": True,
        "layout": _layout("fill", "fill", padding=_edges(16, 22, 18, 22), gap=14.0),
        "children": [{
            "type": "row", "id": "split_content_row", "layout": _layout("fill", "fill", gap=18.0),
            "children": [
                {"type": "panel", "id": "split_left", "title": None, "panel_style": "frameless", "layout": _layout("fill", "fill", gap=10.0, weight=1.3), "children": l_kids},
                {"type": "panel", "id": "split_right", "title": None, "panel_style": "section_card", "layout": _layout("fill", "fill", padding=_edges(12, 14, 12, 14), gap=10.0, weight=1.0), "children": r_kids},
            ],
        }],
    }
    mz1 = [{"name": "left_overview", "bbox_norm": [0.06, 0.10, 0.48, 0.80]}, {"name": "right_action_card", "bbox_norm": [0.56, 0.10, 0.38, 0.80]}]
    spec1 = _wrap_modal_canvas(root1, viewport, style_data, ui_ir.screen_category, margin_frac_x=0.06, margin_frac_y=0.10)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_1_split_inspector", variant_index=1, archetype="SplitInspector",
        strategy_name="Two-Column Split Overview + Right Action Card",
        rationale="Separates informational summary on the left from decision actions on the right.",
        macro_zones=mz1, focal_zone="left_overview", secondary_disclosure="side_action_card",
        visual_budget=base_vb, ui_spec=spec1,
        structural_signature=compute_structural_signature("SplitInspector", mz1, "left_overview", "side_action_card", spec1),
    ))

    # Candidate 2: CardDeck (Grid cards + Centered bottom CTA)
    placed = set()
    grid_kids = [_node_to_ui_widget(n, style_data, viewport, avail_width=viewport.width * 0.40, compact=compact, placed=placed) for n in non_actions]
    c2_kids: List[Dict[str, Any]] = [{
        "type": "grid", "id": "deck_cards_grid", "columns": min(3, max(2, len(grid_kids))),
        "layout": _layout("fill", "fill", gap=14.0), "children": grid_kids,
    }]
    if actions:
        c2_kids.append(_build_actions_row(actions, style_data, viewport, placed, justify="center"))
    c2_kids.extend(_collect_unplaced_nodes(ui_ir, placed, style_data, viewport))
    root2 = {"type": "panel", "id": "modal_card_deck", "title": ui_ir.title, "panel_style": outer_ps, "close_button": True, "layout": _layout("fill", "fill", padding=_edges(16, 22, 18, 22), gap=14.0), "children": c2_kids}
    mz2 = [{"name": "card_grid", "bbox_norm": [0.06, 0.10, 0.88, 0.68]}, {"name": "centered_cta", "bbox_norm": [0.25, 0.80, 0.50, 0.12]}]
    spec2 = _wrap_modal_canvas(root2, viewport, style_data, ui_ir.screen_category, margin_frac_x=0.06, margin_frac_y=0.10)
    candidates.append(LayoutCandidateSpec(
        candidate_id="cand_2_card_deck", variant_index=2, archetype="CardDeck",
        strategy_name="Modular Card Grid + Centered Action Strip",
        rationale="Displays parallel KPI/content cards in an scannable grid anchored by a centered action footer.",
        macro_zones=mz2, focal_zone="card_grid", secondary_disclosure="card_grid",
        visual_budget=base_vb, ui_spec=spec2,
        structural_signature=compute_structural_signature("CardDeck", mz2, "card_grid", "card_grid", spec2),
    ))
    return candidates


# ---------------------------------------------------------------------------
# Public API: propose_layouts & compile_style
# ---------------------------------------------------------------------------


def propose_layouts(
    ui_ir: UIIR,
    style_dna: StyleDNAV3 | Dict[str, Any],
    viewport: ViewportSpec,
    *,
    hard_constraints: Optional[Dict[str, Any]] = None,
) -> List[LayoutCandidateSpec]:
    """Generate 3 structurally distinct macro layout candidates for any UI-IR + viewport."""
    style_data = style_dna.to_dict() if isinstance(style_dna, StyleDNAV3) else dict(style_dna)
    base_vb = VisualBudget.from_dict(style_data.get("hierarchy", {}).get("visual_budget"))

    cat = ui_ir.screen_category
    if cat == "inventory_skill":
        candidates = _candidates_inventory_skill(ui_ir, style_data, viewport, base_vb)
    elif cat == "quest_journal":
        candidates = _candidates_quest_journal(ui_ir, style_data, viewport, base_vb)
    elif cat == "hud":
        candidates = _candidates_hud(ui_ir, style_data, viewport, base_vb)
    elif cat == "creative_workspace":
        candidates = _candidates_creative_workspace(ui_ir, style_data, viewport, base_vb)
    elif cat == "form_settings":
        candidates = _candidates_form_settings(ui_ir, style_data, viewport, base_vb)
    else:
        candidates = _candidates_modal_or_dashboard(ui_ir, style_data, viewport, base_vb)

    # Verify 100% content conservation immediately on every candidate!
    for cand in candidates:
        cand.conservation_report = verify_content_conservation(ui_ir, cand.ui_spec, hard_constraints=hard_constraints)
    return candidates


def _normalize_asset_kit_dict(
    raw_kit: Optional[Dict[str, Any]],
    fallback_name: str,
    allow_ornaments: bool,
) -> Dict[str, Any]:
    """Normalize both full `AssetKit` dicts and shorthand `{stamps, corners}` into Rust `AssetKit` JSON."""
    kit: Dict[str, Any] = {
        "name": f"{fallback_name}_kit",
        "hero_crown": None,
        "corner_tl": None,
        "corner_tr": None,
        "corner_bl": None,
        "corner_br": None,
        "close_badge": None,
        "footer_crest": None,
        "icon_stamps": {},
    }
    if not isinstance(raw_kit, dict):
        return kit

    if raw_kit.get("name"):
        kit["name"] = str(raw_kit["name"])

    # Pass through full-schema slots if already configured
    for slot in ("hero_crown", "corner_tl", "corner_tr", "corner_bl", "corner_br", "close_badge", "footer_crest"):
        if isinstance(raw_kit.get(slot), dict):
            kit[slot] = copy.deepcopy(raw_kit[slot])

    if isinstance(raw_kit.get("icon_stamps"), dict):
        for k, v in raw_kit["icon_stamps"].items():
            if isinstance(v, dict):
                kit["icon_stamps"][k] = copy.deepcopy(v)
            elif isinstance(v, str) and v.strip():
                kit["icon_stamps"][k] = {
                    "path": v.strip(),
                    "anchor": "center_fill",
                    "offset": [0.0, 0.0],
                    "scale": 1.18,
                    "opacity": 1.0,
                }

    # Shorthand `stamps: {key: path}` -> `icon_stamps`
    if isinstance(raw_kit.get("stamps"), dict):
        for k, v in raw_kit["stamps"].items():
            if isinstance(v, dict):
                kit["icon_stamps"][k] = copy.deepcopy(v)
            elif isinstance(v, str) and v.strip():
                kit["icon_stamps"][k] = {
                    "path": v.strip(),
                    "anchor": "center_fill",
                    "offset": [0.0, 0.0],
                    "scale": 1.18,
                    "opacity": 1.0,
                }

    # Shorthand `corners: {tl, tr, bl, br}` -> `corner_{tl,tr,bl,br}` (ONLY if ornaments allowed!)
    corner_anchors = {
        "tl": ("corner_tl", "top_left_outset", [-8.0, -10.0]),
        "tr": ("corner_tr", "top_right_outset", [-18.0, -10.0]),
        "bl": ("corner_bl", "bottom_left_outset", [-6.0, -4.0]),
        "br": ("corner_br", "bottom_right_outset", [6.0, -4.0]),
    }
    if allow_ornaments and isinstance(raw_kit.get("corners"), dict):
        for short_k, (full_k, anchor, offset) in corner_anchors.items():
            val = raw_kit["corners"].get(short_k)
            if isinstance(val, dict):
                kit[full_k] = copy.deepcopy(val)
            elif isinstance(val, str) and val.strip() and os.path.isfile(val.strip()):
                kit[full_k] = {
                    "path": val.strip(),
                    "anchor": anchor,
                    "offset": offset,
                    "scale": 0.62,
                    "opacity": 1.0,
                }
    elif not allow_ornaments:
        for slot in ("hero_crown", "corner_tl", "corner_tr", "corner_bl", "corner_br", "footer_crest"):
            kit[slot] = None

    return kit


def compile_style(
    candidate: LayoutCandidateSpec,
    style_dna: StyleDNAV3 | Dict[str, Any],
    component_library: Optional[Dict[str, Any]] = None,
) -> Tuple[Dict[str, Any], Dict[str, Any]]:
    """Compile a LayoutCandidateSpec + StyleDNA v3 (+ optional AssetKit) into render-ready JSON pair.

    - Applies candidate's VisualBudget cleanly to StyleDNA.hierarchy.visual_budget.
    - Bridges both full `icon_stamps` and shorthand `{stamps, corners}` AssetKits
      (applying corner ornaments ONLY when `visual_budget.ornament > 0.05`).
    - Sanitizes missing `stamp_key` references so missing icons gracefully fall back to procedural emblems.
    - Harmonizes nested panel styles according to VisualBudget (anti-form boundary discipline).
    """
    compiled_style = copy.deepcopy(style_dna.to_dict() if isinstance(style_dna, StyleDNAV3) else style_dna)
    compiled_spec = copy.deepcopy(candidate.ui_spec)

    allow_ornaments = candidate.visual_budget.ornament > 0.05
    base_kit = _normalize_asset_kit_dict(
        compiled_style.get("asset_kit"),
        str(compiled_style.get("name", "ui")),
        allow_ornaments=allow_ornaments,
    )
    if isinstance(component_library, dict):
        extra_kit = _normalize_asset_kit_dict(
            component_library,
            str(compiled_style.get("name", "ui")),
            allow_ornaments=allow_ornaments,
        )
        base_kit["icon_stamps"].update(extra_kit["icon_stamps"])
        for slot in ("hero_crown", "corner_tl", "corner_tr", "corner_bl", "corner_br", "close_badge", "footer_crest"):
            if extra_kit.get(slot) is not None:
                base_kit[slot] = extra_kit[slot]
    compiled_style["asset_kit"] = base_kit

    # Apply candidate VisualBudget
    hier = compiled_style.setdefault("hierarchy", {})
    hier["visual_budget"] = candidate.visual_budget.to_dict()
    if candidate.visual_budget.ornament <= 0.05:
        hier["hero_crown"] = "none"
        compiled_style["geometry"]["ornament"] = "none"
        compiled_style["geometry"]["ornament_size"] = 0.0

    # Collect valid configured stamp keys (verify file exists on disk!)
    valid_stamps: Set[str] = set()
    icon_stamps = compiled_style.get("asset_kit", {}).get("icon_stamps", {})
    if isinstance(icon_stamps, dict):
        for k, spec in icon_stamps.items():
            p = spec.get("path") if isinstance(spec, dict) else None
            if isinstance(p, str) and p.strip() and os.path.isfile(p):
                valid_stamps.add(k)

    vb = candidate.visual_budget
    sg = compiled_style["geometry"].get("stroke_grammar", "default")

    def _polish_node(node: Dict[str, Any], depth: int) -> None:
        if not isinstance(node, dict):
            return
        ntype = node.get("type")

        # Graceful missing icon fallback & clean skill orb stamps (no redundant duplicate captions!)
        if ntype in ("icon_slot", "hero_stage"):
            sk = node.get("stamp_key")
            if sk and sk not in valid_stamps:
                node["stamp_key"] = None
                if not node.get("emblem") or node.get("emblem") == "none":
                    node["emblem"] = "jade_sword" if ntype == "hero_stage" else "auto"
            elif ntype == "icon_slot" and isinstance(sk, str) and sk.startswith("skill_") and sk in valid_stamps:
                # Custom skill orb PNG stamps already render kanji, keybind, and cost inside the artwork!
                # Keep `label` & `badge` cleanly None while preserving `semantic_id`, `data_binding`, and `stamp_key`.
                node["badge"] = None
                node["label"] = None

        # Enforce anti-form / minimalist discipline on nested panels
        if ntype == "panel" and depth >= 2:
            ps = node.get("panel_style", "section_card")
            if sg == "none" and ps in ("elevated", "section_card"):
                node["panel_style"] = "frameless"
            elif vb.allow_borderless_subpanels and vb.boundary <= 0.16 and ps == "section_card":
                node["panel_style"] = "frameless"

        for ch in node.get("children", []):
            _polish_node(ch, depth + 1)
        for it in node.get("items", []):
            if isinstance(it, dict) and isinstance(it.get("node"), dict):
                _polish_node(it["node"], depth + 1)
        for pn in node.get("panes", []):
            if isinstance(pn, dict) and isinstance(pn.get("node"), dict):
                _polish_node(pn["node"], depth + 1)

    _polish_node(compiled_spec.get("root", {}), 0)
    return compiled_spec, compiled_style
