"""Stage 3: Semantic UI-IR Builder & Content Conservation Verifier.

Implements Section 5 of the AgentUI Adaptive Aesthetic & Reference-Driven Design
Engine specification:
- Converts `NormalizedBrief` into visual-independent `UIIR` with typed `UIIRNode`s.
- Generates an explicit `conservation_checklist` mapping every required item.
- `verify_content_conservation(ui_ir, ui_spec)` traverses the entire `UISpec v2`
  tree (including `anchor_overlay`, `dock_split`, `rich_text`, `timeline_track`)
  and verifies 100% presence of required `semantic_id`s, `data_binding`s,
  keybindings, exact content tokens, and absence of forbidden mutations.
"""

from __future__ import annotations

import re
from typing import Any, Dict, List, Optional, Set, Tuple

from .models import ConservationReport, NormalizedBrief, UIIR, UIIRNode


_ROLE_ALIASES: Dict[str, str] = {
    # Hero / portrait identity synonyms
    "hero_identity": "hero_profile",
    "hero_portrait": "hero_profile",
    "character_card": "hero_profile",
    "avatar": "hero_profile",
    # Badge / telemetry / feed synonyms
    "currency_badge": "status_badge",
    "ammo_counter": "status_badge",
    "ammo_status": "status_badge",
    "status_bar": "status_badge",
    "combat_feed": "status_badge",
    # Navigation / tab / browser / inspector synonyms
    "category_tab": "nav_item",
    "browser_panel": "browser_item",
    "inspector_control": "inspector_param",
    # Detail & narrative synonyms
    "item_detail_header": "item_detail",
    "item_detail_stats": "item_detail",
    "item_detail_description": "item_detail",
    "quest_narrative": "quest_detail",
    "reward_badge": "reward_item",
    # Hints & controls
    "controls_legend": "interaction_hint",
}


def normalize_semantic_role(raw_role: str) -> str:
    r = str(raw_role or "body_copy").strip().lower()
    return _ROLE_ALIASES.get(r, r)


_ROLE_DEFAULTS: Dict[str, Dict[str, Any]] = {
    "header_title": {"importance": 0.90, "frequency": "passive", "group": "header", "min_size": [180.0, 36.0], "interactions": []},
    "status_badge": {"importance": 0.52, "frequency": "passive", "group": "status", "min_size": [110.0, 30.0], "interactions": []},
    "hero_profile": {"importance": 0.88, "frequency": "passive", "group": "hero", "min_size": [220.0, 140.0], "interactions": ["inspect"]},
    "vital_meter": {"importance": 0.72, "frequency": "passive", "group": "vitals", "min_size": [160.0, 26.0], "interactions": []},
    "skill_slot": {"importance": 0.95, "frequency": "high", "group": "skills", "min_size": [74.0, 74.0], "interactions": ["click", "hover", "keybind", "drag"]},
    "item_slot": {"importance": 0.85, "frequency": "high", "group": "inventory", "min_size": [68.0, 68.0], "interactions": ["click", "hover", "select"]},
    "equip_slot": {"importance": 0.82, "frequency": "medium", "group": "equipment", "min_size": [68.0, 68.0], "interactions": ["click", "hover", "equip"]},
    "item_detail": {"importance": 0.80, "frequency": "medium", "group": "inspector", "min_size": [220.0, 120.0], "interactions": ["scroll"]},
    "interaction_hint": {"importance": 0.58, "frequency": "medium", "group": "hints", "min_size": [180.0, 28.0], "interactions": ["keybind"]},
    "speech_callout": {"importance": 0.60, "frequency": "low", "group": "hints", "min_size": [200.0, 56.0], "interactions": ["click"]},
    "primary_action": {"importance": 0.96, "frequency": "high", "group": "actions", "min_size": [140.0, 42.0], "interactions": ["click", "hover", "press"]},
    "secondary_action": {"importance": 0.65, "frequency": "medium", "group": "actions", "min_size": [110.0, 40.0], "interactions": ["click", "hover", "press"]},
    "danger_action": {"importance": 0.70, "frequency": "low", "group": "actions", "min_size": [110.0, 40.0], "interactions": ["click", "hover", "confirm"]},
    "quest_item": {"importance": 0.84, "frequency": "high", "group": "quest_list", "min_size": [220.0, 54.0], "interactions": ["click", "select"]},
    "quest_milestone": {"importance": 0.76, "frequency": "medium", "group": "quest_detail", "min_size": [220.0, 40.0], "interactions": ["toggle"]},
    "quest_detail": {"importance": 0.92, "frequency": "medium", "group": "quest_detail", "min_size": [280.0, 96.0], "interactions": ["scroll"]},
    "reward_item": {"importance": 0.74, "frequency": "medium", "group": "rewards", "min_size": [64.0, 64.0], "interactions": ["hover"]},
    "minimap_status": {"importance": 0.80, "frequency": "high", "group": "top_right", "min_size": [160.0, 90.0], "interactions": []},
    "match_timer": {"importance": 0.78, "frequency": "passive", "group": "top_center", "min_size": [140.0, 34.0], "interactions": []},
    "squad_status": {"importance": 0.68, "frequency": "passive", "group": "top_left", "min_size": [160.0, 34.0], "interactions": []},
    "transport_control": {"importance": 0.92, "frequency": "high", "group": "toolbar", "min_size": [84.0, 34.0], "interactions": ["click", "keybind"]},
    "browser_item": {"importance": 0.66, "frequency": "medium", "group": "browser", "min_size": [160.0, 42.0], "interactions": ["click", "drag"]},
    "timeline_track": {"importance": 0.96, "frequency": "high", "group": "timeline", "min_size": [360.0, 64.0], "interactions": ["click", "drag", "mute", "solo"]},
    "inspector_param": {"importance": 0.74, "frequency": "medium", "group": "inspector", "min_size": [180.0, 38.0], "interactions": ["slide", "toggle"]},
    "setting_toggle": {"importance": 0.80, "frequency": "medium", "group": "settings", "min_size": [240.0, 44.0], "interactions": ["toggle"]},
    "setting_slider": {"importance": 0.80, "frequency": "medium", "group": "settings", "min_size": [240.0, 44.0], "interactions": ["slide"]},
    "setting_segmented": {"importance": 0.80, "frequency": "medium", "group": "settings", "min_size": [240.0, 56.0], "interactions": ["select"]},
    "setting_input": {"importance": 0.82, "frequency": "medium", "group": "settings", "min_size": [240.0, 44.0], "interactions": ["input", "validate"]},
    "validation_error": {"importance": 0.88, "frequency": "passive", "group": "settings", "min_size": [220.0, 32.0], "interactions": []},
    "category_nav": {"importance": 0.76, "frequency": "high", "group": "navigation", "min_size": [160.0, 40.0], "interactions": ["click", "select"]},
    "nav_item": {"importance": 0.74, "frequency": "high", "group": "navigation", "min_size": [96.0, 36.0], "interactions": ["click", "select"]},
    "metric_kpi": {"importance": 0.85, "frequency": "passive", "group": "metrics", "min_size": [160.0, 64.0], "interactions": ["hover"]},
    "body_copy": {"importance": 0.55, "frequency": "passive", "group": "main", "min_size": [180.0, 28.0], "interactions": []},
}


def _make_node(
    node_id: str,
    role: str,
    content: str,
    *,
    data_binding: Optional[str] = None,
    required: bool = True,
    importance: Optional[float] = None,
    frequency: Optional[str] = None,
    state: str = "normal",
    interactions: Optional[List[str]] = None,
    preferred_group: Optional[str] = None,
    dependencies: Optional[List[str]] = None,
    minimum_size: Optional[List[float]] = None,
    flexibility: str = "flexible",
    source_provenance: str = "brief",
    style_overrides: Optional[Dict[str, Any]] = None,
    meta: Optional[Dict[str, Any]] = None,
) -> UIIRNode:
    d = _ROLE_DEFAULTS.get(role, _ROLE_DEFAULTS["body_copy"])
    return UIIRNode(
        id=node_id,
        semantic_role=role,
        content=content,
        data_binding=data_binding,
        required=required,
        importance=float(d["importance"] if importance is None else importance),
        frequency=str(d["frequency"] if frequency is None else frequency),
        state=state,
        interactions=list(d["interactions"] if interactions is None else interactions),
        preferred_group=str(d["group"] if preferred_group is None else preferred_group),
        dependencies=list(dependencies or []),
        minimum_size=[float(x) for x in (d["min_size"] if minimum_size is None else minimum_size)],
        flexibility=flexibility,
        source_provenance=source_provenance,
        style_overrides=dict(style_overrides or {}),
        meta=dict(meta or {}),
    )


def _node_from_content_item(item: Dict[str, Any], idx: int, default_prov: str) -> UIIRNode:
    raw_role = str(item.get("semantic_role", item.get("role", "body_copy")))
    role = normalize_semantic_role(raw_role)
    node_id = str(item.get("id", f"ir_{role}_{idx}"))
    content = str(item.get("content", item.get("label", item.get("text", item.get("title", "")))))
    meta = dict(item.get("meta", {}))
    if raw_role.strip().lower() != role:
        meta.setdefault("raw_semantic_role", raw_role)
    # Lift common convenience keys into meta cleanly
    for k in (
        "keybind", "hotkey", "value", "max_value", "fill_style", "rarity", "stamp_key", "stamp_path",
        "emblem", "subtitle", "level_badge", "stars", "max_stars", "power_text", "checked", "done",
        "value_text", "display", "tabs", "options", "entries", "active_index", "badge_text",
        "action_label", "selected", "clips", "muted", "solo", "accent", "color", "beat_divisions",
        "error_message", "error_text", "description", "variant", "spans", "status", "category",
    ):
        if k in item and k not in meta:
            meta[k] = item[k]

    # Normalize common meta synonyms cleanly without losing original keys
    if "keybind" not in meta and isinstance(meta.get("hotkey"), str) and meta["hotkey"].strip():
        meta["keybind"] = meta["hotkey"].strip()
    if "value_text" not in meta and isinstance(meta.get("display"), str) and meta["display"].strip():
        meta["value_text"] = meta["display"].strip()
    if "accent" not in meta and isinstance(meta.get("color"), str) and meta["color"].strip():
        meta["accent"] = meta["color"].strip()
    if "checked" not in meta and isinstance(meta.get("done"), bool):
        meta["checked"] = meta["done"]

    return _make_node(
        node_id=node_id,
        role=role,
        content=content,
        data_binding=item.get("data_binding"),
        required=bool(item.get("required", True)),
        importance=item.get("importance"),
        frequency=item.get("frequency"),
        state=str(item.get("state", "normal")),
        interactions=item.get("interactions"),
        preferred_group=item.get("preferred_group", item.get("group")),
        dependencies=item.get("dependencies"),
        minimum_size=item.get("minimum_size"),
        flexibility=str(item.get("flexibility", "flexible")),
        source_provenance=str(item.get("source_provenance", default_prov)),
        style_overrides=item.get("style_overrides"),
        meta=meta,
    )


def _synthesize_nodes_from_brief_text(brief: NormalizedBrief) -> List[UIIRNode]:
    """Derive structured UIIRNodes when raw request uses prose requirements instead of content_items."""
    cat = brief.screen_category
    req_blob = " ".join(brief.requirements)
    prov = "source_ui_inferred" if brief.source_ui else "brief_requirement"
    nodes: List[UIIRNode] = []

    if cat == "inventory_skill":
        if any(k in f"{brief.product_context} {req_blob}".lower() for k in ("背包", "装备", "inventory", "equip")):
            nodes.append(_make_node("nav_bag_tabs", "category_nav", "全部 | 武器 | 防具 | 丹药", data_binding="bag.active_tab", source_provenance=prov, meta={"tabs": ["全部", "武器", "防具", "丹药"], "active_index": 0}))
            sample_items = [
                ("item_1", "青莲灵剑", "legendary", "jade_sword", "+1"),
                ("item_2", "玄铁护心镜", "epic", "shield", "已装"),
                ("item_3", "九转回春丹", "rare", "elixir_gourd", "x12"),
                ("item_4", "御风神行符", "rare", "talisman", "x8"),
                ("item_5", "灵晶原石", "common", "crystal", "x24"),
                ("item_6", "金莲聚气丹", "epic", "spirit_lotus", "x3"),
                ("item_7", "星辉秘匣", "rare", "star", "x2"),
                ("item_8", "凝露回蓝瓶", "common", "potion", "x15"),
            ]
            for iid, label, rar, emb, bdg in sample_items:
                nodes.append(_make_node(iid, "item_slot", label, data_binding=f"bag.slots.{iid}", source_provenance=prov, meta={"rarity": rar, "emblem": emb, "badge": bdg}))
            nodes.append(_make_node("selected_item_detail", "item_detail", "青莲灵剑 · 灵器", data_binding="bag.selected_item", source_provenance=prov, meta={"subtitle": "攻击力提升，附带剑气穿透效果", "level_badge": "传说", "emblem": "jade_sword"}))
            nodes.append(_make_node("btn_equip_item", "primary_action", "装备物品", data_binding="action.equip_selected", source_provenance=prov))
            nodes.append(_make_node("btn_sort_bag", "secondary_action", "整理背包", data_binding="action.sort_bag", source_provenance=prov))
        else:
            # Skill loadout (e.g. Section 3.4 / Section 11)
            nodes.append(_make_node("hero_card", "hero_profile", "当前角色", data_binding="player.profile", source_provenance=prov, meta={"subtitle": brief.product_context, "level_badge": "Lv.1", "stars": 4, "max_stars": 5, "emblem": "jade_sword"}))
            nodes.append(_make_node("status_location", "status_badge", "当前地点 · 安全区", data_binding="player.location", source_provenance=prov))
            nodes.append(_make_node("vital_hp", "vital_meter", "气血", data_binding="player.vitals.hp", source_provenance=prov, meta={"value": 1.0, "fill_style": "health"}))
            nodes.append(_make_node("vital_mp", "vital_meter", "灵力", data_binding="player.vitals.mp", source_provenance=prov, meta={"value": 0.85, "fill_style": "mana"}))
            nodes.append(_make_node("vital_xp", "vital_meter", "修为", data_binding="player.vitals.xp", source_provenance=prov, meta={"value": 0.35, "fill_style": "xp"}))
            keys = ["Q", "W", "E", "R", "A", "S", "D", "F"]
            emblems = ["jade_sword", "sword", "talisman", "star", "crystal", "elixir_gourd", "shield", "spirit_lotus"]
            rarities = ["rare", "rare", "epic", "epic", "rare", "rare", "epic", "legendary"]
            for i, k in enumerate(keys):
                nodes.append(_make_node(
                    f"skill_{k.lower()}",
                    "skill_slot",
                    f"技能 {k}",
                    data_binding=f"player.skills.{k.lower()}",
                    source_provenance=prov,
                    meta={"keybind": k, "badge": k, "rarity": rarities[i], "emblem": emblems[i]},
                ))
            nodes.append(_make_node("interact_hint", "interaction_hint", "按 [Enter] 交互 · [Q/W/E/R/A/S/D/F] 释放技能", data_binding="ui.interaction_hint", source_provenance=prov))
            nodes.append(_make_node("btn_apply_skills", "primary_action", "应用技能配置", data_binding="action.apply_skill_loadout", source_provenance=prov))
            nodes.append(_make_node("btn_reset_skills", "secondary_action", "重置默认", data_binding="action.reset_skills", source_provenance=prov))
    elif cat == "quest_journal":
        nodes.append(_make_node("quest_tabs", "category_nav", "进行中 | 支线 | 已完成", data_binding="quest.filter", source_provenance=prov, meta={"tabs": ["进行中", "支线", "已完成"], "active_index": 0}))
        nodes.append(_make_node("quest_active_1", "quest_item", "青云镇的神秘舞仙", data_binding="quest.list.q1", state="selected", source_provenance=prov, meta={"subtitle": "前往集市向虾仁打听剑宗旧事", "badge_text": "主线 · 进行中", "selected": True, "emblem": "talisman"}))
        nodes.append(_make_node("quest_active_2", "quest_item", "收集十株晨露草", data_binding="quest.list.q2", state="normal", source_provenance=prov, meta={"subtitle": "青云山麓采药 · 进度 6/10", "badge_text": "支线", "selected": False, "emblem": "elixir_gourd"}))
        nodes.append(_make_node("quest_done_1", "quest_item", "初入仙门拜师礼", data_binding="quest.list.q0", state="completed", source_provenance=prov, meta={"subtitle": "已领悟基础御剑心法", "badge_text": "已完成", "selected": False, "emblem": "star"}))
        nodes.append(_make_node("quest_detail_main", "quest_detail", "青云镇近日流传着神秘舞仙的传说。道友需前往集市东侧茶摊，与「虾仁」交谈并查明古剑共鸣的真相。", data_binding="quest.selected.body", source_provenance=prov, meta={"subtitle": "当前目标：与虾仁交谈 (0/1)"}))
        nodes.append(_make_node("reward_1", "reward_item", "灵石", data_binding="quest.selected.rewards.0", source_provenance=prov, meta={"badge": "x200", "rarity": "rare", "emblem": "crystal"}))
        nodes.append(_make_node("reward_2", "reward_item", "剑意残卷", data_binding="quest.selected.rewards.1", source_provenance=prov, meta={"badge": "x1", "rarity": "epic", "emblem": "talisman"}))
        nodes.append(_make_node("btn_track_quest", "primary_action", "追踪当前任务", data_binding="action.track_quest", source_provenance=prov))
    elif cat == "hud":
        nodes.append(_make_node("hud_squad", "squad_status", "突击小队 · A区据点", data_binding="match.location", source_provenance=prov))
        nodes.append(_make_node("hud_hp", "vital_meter", "HP 100/100", data_binding="player.hp", source_provenance=prov, meta={"value": 0.88, "fill_style": "health"}))
        nodes.append(_make_node("hud_shield", "vital_meter", "SHIELD 75/100", data_binding="player.shield", source_provenance=prov, meta={"value": 0.75, "fill_style": "mana"}))
        nodes.append(_make_node("hud_timer", "match_timer", "02:45 · 12 vs 11", data_binding="match.timer", source_provenance=prov))
        nodes.append(_make_node("hud_minimap", "minimap_status", "雷达 · 安全区收缩 00:32", data_binding="match.minimap", source_provenance=prov))
        for k, nm in [("Q", "闪现"), ("E", "护盾"), ("R", "终极技"), ("F", "战术扫瞄")]:
            nodes.append(_make_node(f"hud_skill_{k.lower()}", "skill_slot", nm, data_binding=f"player.abilities.{k.lower()}", source_provenance=prov, meta={"keybind": k, "badge": k, "rarity": "epic" if k == "R" else "rare", "emblem": "core"}))
        nodes.append(_make_node("hud_hint", "interaction_hint", "[Tab] 战绩  [M] 地图  [G] 标记", data_binding="hud.hints", source_provenance=prov))
    elif cat == "creative_workspace":
        nodes.append(_make_node("transport_play", "transport_control", "播放 / 暂停", data_binding="daw.transport.play", source_provenance=prov, meta={"variant": "primary"}))
        nodes.append(_make_node("transport_bpm", "status_badge", "124 BPM · 4/4 · C Minor", data_binding="daw.transport.tempo", source_provenance=prov))
        nodes.append(_make_node("transport_export", "secondary_action", "导出分轨", data_binding="daw.action.export", source_provenance=prov))
        nodes.append(_make_node("browser_ai_chord", "browser_item", "AI 和弦生成 · Synthwave", data_binding="daw.browser.ai_chords", source_provenance=prov, meta={"subtitle": "8小节渐进和声预设", "badge_text": "AI"}))
        nodes.append(_make_node("browser_drums", "browser_item", "模拟鼓机 · 808 Punch", data_binding="daw.browser.drums", source_provenance=prov, meta={"subtitle": "干脆底鼓 + 军鼓套组", "badge_text": "Kit"}))
        nodes.append(_make_node("track_drums", "timeline_track", "01 Drums · 808", data_binding="daw.tracks.0", source_provenance=prov, meta={"accent": "#F59E0B", "muted": False, "solo": False, "beat_divisions": 16, "clips": [{"start": 0.0, "duration": 0.45, "label": "Intro Beat"}, {"start": 0.5, "duration": 0.45, "label": "Drop Groove"}]}))
        nodes.append(_make_node("track_bass", "timeline_track", "02 Sub Bass", data_binding="daw.tracks.1", source_provenance=prov, meta={"accent": "#38BDF8", "muted": False, "solo": False, "beat_divisions": 16, "clips": [{"start": 0.12, "duration": 0.35, "label": "Bassline A"}, {"start": 0.5, "duration": 0.42, "label": "Bassline B"}]}))
        nodes.append(_make_node("track_lead", "timeline_track", "03 AI Synth Lead", data_binding="daw.tracks.2", source_provenance=prov, meta={"accent": "#A78BFA", "muted": False, "solo": True, "beat_divisions": 16, "clips": [{"start": 0.25, "duration": 0.60, "label": "AI Melody Take 2"}]}))
        nodes.append(_make_node("param_reverb", "inspector_param", "空间混响 Reverb", data_binding="daw.inspector.reverb", source_provenance=prov, meta={"value": 0.38, "value_text": "38%"}))
        nodes.append(_make_node("param_ai_creativity", "inspector_param", "AI 变奏自由度", data_binding="daw.inspector.ai_temp", source_provenance=prov, meta={"value": 0.65, "value_text": "0.65"}))
    elif cat == "form_settings":
        nodes.append(_make_node("nav_settings", "category_nav", "通用 | 画面 | 音频 | 账号安全", data_binding="settings.section", source_provenance=prov, meta={"tabs": ["通用", "画面", "音频", "账号安全"], "active_index": 0}))
        nodes.append(_make_node("set_autosave", "setting_toggle", "自动云端同步", data_binding="settings.cloud_sync", source_provenance=prov, meta={"checked": True, "description": "每 5 分钟保存当前工作进度"}))
        nodes.append(_make_node("set_vsync", "setting_toggle", "垂直同步 V-Sync", data_binding="settings.vsync", source_provenance=prov, meta={"checked": False, "description": "降低画面撕裂，可能略微增加延迟"}))
        nodes.append(_make_node("set_master_vol", "setting_slider", "主音量", data_binding="settings.audio.master", source_provenance=prov, meta={"value": 0.80, "value_text": "80%"}))
        nodes.append(_make_node("set_ui_scale", "setting_slider", "界面缩放比例", data_binding="settings.ui_scale", source_provenance=prov, meta={"value": 0.50, "value_text": "100%"}))
        nodes.append(_make_node("set_error_path", "validation_error", "错误：导出目录不存在，请重新选择有效路径", data_binding="settings.export_dir.error", state="error", source_provenance=prov))
        nodes.append(_make_node("btn_save_settings", "primary_action", "保存设置", data_binding="action.save_settings", source_provenance=prov))
        nodes.append(_make_node("btn_reset_settings", "secondary_action", "恢复默认", data_binding="action.reset_settings", source_provenance=prov))
    elif cat == "dashboard":
        nodes.append(_make_node("kpi_dau", "metric_kpi", "日活跃用户 128,450", data_binding="metrics.dau", source_provenance=prov))
        nodes.append(_make_node("kpi_conv", "metric_kpi", "转化率 14.8%", data_binding="metrics.conversion", source_provenance=prov))
        nodes.append(_make_node("kpi_latency", "vital_meter", "P99 延迟 42ms", data_binding="metrics.p99", source_provenance=prov, meta={"value": 0.28, "fill_style": "accent"}))
        nodes.append(_make_node("btn_export_csv", "primary_action", "导出报表", data_binding="action.export_report", source_provenance=prov))
    else:  # modal
        nodes.append(_make_node("modal_body", "body_copy", brief.requirements[0] if brief.requirements else "请确认当前操作，更改将立即生效。", data_binding="modal.body", source_provenance=prov))
        nodes.append(_make_node("btn_confirm", "primary_action", "确认", data_binding="action.confirm", source_provenance=prov))
        nodes.append(_make_node("btn_cancel", "secondary_action", "取消", data_binding="action.cancel", source_provenance=prov))

    return nodes


def build_ui_ir(brief: NormalizedBrief) -> UIIR:
    """Convert `NormalizedBrief` into visual-independent `UIIR` (Section 5)."""
    default_prov = "source_ui" if brief.source_ui else "brief_content_item"
    nodes: List[UIIRNode] = []

    if brief.content_items:
        seen_ids: Set[str] = set()
        for idx, item in enumerate(brief.content_items):
            if isinstance(item, dict):
                node = _node_from_content_item(item, idx, default_prov)
            else:
                node = _make_node(f"ir_item_{idx}", "body_copy", str(item), source_provenance=default_prov)
            # Ensure unique IDs
            base_id = node.id
            suffix = 1
            while node.id in seen_ids:
                node.id = f"{base_id}_{suffix}"
                suffix += 1
            seen_ids.add(node.id)
            # Enforce touch minimum hit target if interactive
            if node.interactions and brief.viewport.input_mode == "touch":
                node.minimum_size[0] = max(node.minimum_size[0], 48.0)
                node.minimum_size[1] = max(node.minimum_size[1], 48.0)
            nodes.append(node)
    else:
        nodes = _synthesize_nodes_from_brief_text(brief)

    # Determine screen title & subtitle
    header_nodes = [n for n in nodes if n.semantic_role == "header_title"]
    if brief.title:
        title = brief.title
    elif header_nodes:
        title = header_nodes[0].content
    else:
        title = brief.product_context.split("-")[-1].strip() or brief.product_context

    subtitle = brief.subtitle

    # Build semantic groups
    groups: Dict[str, List[str]] = {}
    for n in nodes:
        groups.setdefault(n.preferred_group, []).append(n.id)

    # Focal & Primary Action identification (priority is NOT inferred by text size!)
    sorted_by_imp = sorted(nodes, key=lambda n: n.importance, reverse=True)
    focal_roles = {"skill_slot", "timeline_track", "hero_profile", "item_slot", "quest_detail", "setting_toggle", "metric_kpi"}
    focal_ids = [n.id for n in sorted_by_imp if n.semantic_role in focal_roles][:3]
    if not focal_ids and sorted_by_imp:
        focal_ids = [sorted_by_imp[0].id]

    primary_action_ids = [n.id for n in nodes if n.semantic_role in ("primary_action", "transport_control")]

    # Build explicit Content Conservation Checklist (Section 5)
    checklist: List[Dict[str, Any]] = []
    for n in nodes:
        if n.required:
            checklist.append(
                {
                    "ir_id": n.id,
                    "semantic_role": n.semantic_role,
                    "content": n.content,
                    "data_binding": n.data_binding,
                    "keybind": n.meta.get("keybind"),
                    "source_provenance": n.source_provenance,
                }
            )

    return UIIR(
        screen_category=brief.screen_category,
        title=title,
        subtitle=subtitle,
        product_context=brief.product_context,
        nodes=nodes,
        groups=groups,
        focal_node_ids=focal_ids,
        primary_action_ids=primary_action_ids,
        conservation_checklist=checklist,
        provenance_summary={
            "source_ui": brief.source_ui,
            "total_nodes": len(nodes),
            "required_nodes": len(checklist),
            "categories_present": sorted({n.semantic_role for n in nodes}),
        },
    )


# ---------------------------------------------------------------------------
# Content Conservation Verification (Section 5 & Section 12.2)
# ---------------------------------------------------------------------------


def _extract_node_texts(node: Dict[str, Any]) -> List[str]:
    """Extract all visible textual payloads from a single UISpec v2/v3.1 node."""
    texts: List[str] = []
    for key in (
        "title", "subtitle", "label", "text", "badge", "badge_text",
        "level_badge", "power_text", "description", "value_text",
        "unit_text", "caption", "zone_label", "ping_text",
        "action_label", "name",
    ):
        v = node.get(key)
        if isinstance(v, str) and v.strip():
            texts.append(v.strip())
    if isinstance(node.get("tabs"), list):
        for t in node["tabs"]:
            if isinstance(t, str) and t.strip():
                texts.append(t.strip())
    if isinstance(node.get("spans"), list):
        for sp in node["spans"]:
            if isinstance(sp, dict) and isinstance(sp.get("text"), str) and sp["text"].strip():
                texts.append(sp["text"].strip())
    if isinstance(node.get("clips"), list):
        for cl in node["clips"]:
            if isinstance(cl, dict) and isinstance(cl.get("label"), str) and cl["label"].strip():
                texts.append(cl["label"].strip())
    return texts


def _iter_spec_children(node: Dict[str, Any]) -> List[Dict[str, Any]]:
    """Yield immediate child UINodes across ALL UISpec v2 container types."""
    out: List[Dict[str, Any]] = []
    if isinstance(node.get("children"), list):
        out.extend(c for c in node["children"] if isinstance(c, dict))
    if isinstance(node.get("items"), list):
        for item in node["items"]:
            if isinstance(item, dict) and isinstance(item.get("node"), dict):
                out.append(item["node"])
    if isinstance(node.get("panes"), list):
        for pane in node["panes"]:
            if isinstance(pane, dict) and isinstance(pane.get("node"), dict):
                out.append(pane["node"])
    return out


def _collect_subtree_text(node: Dict[str, Any]) -> str:
    parts = _extract_node_texts(node)
    for child in _iter_spec_children(node):
        parts.append(_collect_subtree_text(child))
    return " ".join(p for p in parts if p)


def _walk_spec_index(node: Dict[str, Any], index: Dict[str, List[Dict[str, Any]]]) -> None:
    if not isinstance(node, dict):
        return
    layout = node.get("layout") if isinstance(node.get("layout"), dict) else {}
    sem_id = layout.get("semantic_id")
    if isinstance(sem_id, str) and sem_id.strip():
        index.setdefault(sem_id.strip(), []).append(node)
    for child in _iter_spec_children(node):
        _walk_spec_index(child, index)


def _extract_numeric_tokens(text: str) -> Set[str]:
    return set(re.findall(r"\d+(?:[.,/:]\d+)*", text or ""))


def _is_verified_skill_orb_stamp(ir_node: UIIRNode, spec_node: Dict[str, Any]) -> bool:
    """Return True when an `icon_slot` honestly binds a custom `skill_*` orb PNG matching the IR skill."""
    if ir_node.semantic_role != "skill_slot" or spec_node.get("type") != "icon_slot":
        return False
    ir_stamp = ir_node.meta.get("stamp_key")
    spec_stamp = spec_node.get("stamp_key")
    if not (isinstance(ir_stamp, str) and isinstance(spec_stamp, str)):
        return False
    if not (spec_stamp.startswith("skill_") and spec_stamp == ir_stamp):
        return False
    expected_key = ir_node.meta.get("keybind")
    if isinstance(expected_key, str) and expected_key.strip():
        ek = expected_key.strip().upper()
        if f"_{ek.lower()}_" not in f"{spec_stamp.lower()}_":
            return False
        vis_badge = str(spec_node.get("badge") or "").strip().upper()
        if vis_badge and vis_badge != ek:
            return False
    return True


def verify_content_conservation(
    ui_ir: UIIR,
    ui_spec: Dict[str, Any],
    hard_constraints: Optional[Dict[str, Any]] = None,
) -> ConservationReport:
    """Verify 100% content conservation from UI-IR -> UISpec v2/v3.1 (Section 5 & 12.2)."""
    hc = hard_constraints or {}
    root = ui_spec.get("root", {})
    sem_index: Dict[str, List[Dict[str, Any]]] = {}
    _walk_spec_index(root, sem_index)
    full_spec_text = _collect_subtree_text(root)

    # Pre-collect all numeric tokens genuinely present across the UI-IR brief (for anti-fabrication checks)
    global_ir_nums: Set[str] = set()
    for n in ui_ir.nodes:
        global_ir_nums |= _extract_numeric_tokens(n.content)
        for mv in n.meta.values():
            if isinstance(mv, str):
                global_ir_nums |= _extract_numeric_tokens(mv)
            elif isinstance(mv, (int, float)) and not isinstance(mv, bool):
                global_ir_nums.add(str(int(mv)) if float(mv).is_integer() else str(mv))

    required_nodes = ui_ir.required_nodes()
    mapping: Dict[str, Dict[str, Any]] = {}
    missing_ids: List[str] = []
    forbidden_violations: List[str] = []
    verified_orb_tokens: Set[str] = set()
    preserved_count = 0

    for ir_node in required_nodes:
        matched = sem_index.get(ir_node.id, [])
        if not matched:
            missing_ids.append(ir_node.id)
            mapping[ir_node.id] = {
                "spec_node_id": None,
                "node_type": None,
                "preserved": False,
                "data_binding_ok": False,
                "keybind_ok": False,
                "content_ok": False,
                "issues": [f"Required UI-IR node '{ir_node.id}' ({ir_node.semantic_role}) missing from UISpec."],
            }
            continue

        # Evaluate matched spec node(s)
        primary = matched[0]
        issues: List[str] = []
        spec_texts = " ".join(_collect_subtree_text(m) for m in matched)
        spec_texts_low = spec_texts.lower()
        verified_orb = any(_is_verified_skill_orb_stamp(ir_node, m) for m in matched)

        # 1) Data binding check
        data_binding_ok = True
        if ir_node.data_binding:
            bindings = [
                (m.get("layout") or {}).get("data_binding")
                for m in matched
                if isinstance(m.get("layout"), dict)
            ]
            if ir_node.data_binding not in bindings:
                data_binding_ok = False
                issues.append(
                    f"data_binding mismatch for '{ir_node.id}': expected '{ir_node.data_binding}', got {bindings}"
                )

        # 2) Keybind preservation check
        keybind_ok = True
        expected_key = ir_node.meta.get("keybind")
        if isinstance(expected_key, str) and expected_key.strip():
            ek = expected_key.strip().upper()
            # Check badge/text contains the keybind token cleanly, or verified custom skill orb PNG embeds it
            key_present = (
                ek in spec_texts.upper()
                or any(str(m.get("badge", "")).strip().upper() == ek for m in matched)
                or verified_orb
            )
            if verified_orb:
                verified_orb_tokens.add(ek)
            if not key_present:
                keybind_ok = False
                issues.append(f"Keybind '{ek}' missing or mutated on '{ir_node.id}' (got '{spec_texts}')")
                if hc.get("preserve_keybinds"):
                    forbidden_violations.append(
                        f"Forbidden keybind mutation on '{ir_node.id}': required '{ek}', got '{spec_texts}'"
                    )

        # 3) Essential content / exact numbers preservation check
        content_ok = True
        ir_content = ir_node.content.strip()
        if ir_content and not verified_orb:
            # Check key numeric tokens from IR content (e.g. 500/500, 100/100, Lv.1)
            ir_nums = _extract_numeric_tokens(ir_content)
            for num in ir_nums:
                if num not in spec_texts:
                    content_ok = False
                    issues.append(f"Numeric token '{num}' from '{ir_node.id}' missing in '{spec_texts}'")
            # Check core textual presence (for TabBar / category_nav split by |)
            if ir_node.semantic_role == "category_nav" and isinstance(ir_node.meta.get("tabs"), list):
                for tab in ir_node.meta["tabs"]:
                    if str(tab).strip().lower() not in spec_texts_low:
                        content_ok = False
                        issues.append(f"Tab '{tab}' missing in '{ir_node.id}'")
            else:
                # At least the first meaningful chunk (up to 10 chars) must survive
                probe = ir_content[: min(10, len(ir_content))].lower()
                if probe not in spec_texts_low:
                    # Also allow matching if content split across keybind + title
                    words = [w for w in re.split(r"[\s·|/:]+", ir_content) if len(w) >= 2]
                    if words and not any(w.lower() in spec_texts_low for w in words):
                        content_ok = False
                        issues.append(
                            f"Content '{ir_content}' not reflected on spec node '{primary.get('id')}' (got '{spec_texts}')"
                        )

        # 4) Anti-fabrication number check (if forbidden)
        if hc.get("no_fabricated_numbers"):
            ir_all_nums = _extract_numeric_tokens(ir_content)
            for mv in ir_node.meta.values():
                if isinstance(mv, str):
                    ir_all_nums |= _extract_numeric_tokens(mv)
            spec_nums = _extract_numeric_tokens(spec_texts)
            ungrounded_nums = spec_nums - global_ir_nums
            if not ir_all_nums and ungrounded_nums and ir_node.semantic_role not in ("vital_meter", "inspector_param", "setting_slider"):
                forbidden_violations.append(
                    f"Potential fabricated numeric values {sorted(ungrounded_nums)} on '{ir_node.id}' where IR had none."
                )

        node_preserved = data_binding_ok and keybind_ok and content_ok
        if node_preserved:
            preserved_count += 1
        mapping[ir_node.id] = {
            "spec_node_id": primary.get("id"),
            "node_type": primary.get("type"),
            "preserved": node_preserved,
            "data_binding_ok": data_binding_ok,
            "keybind_ok": keybind_ok,
            "content_ok": content_ok,
            "issues": issues,
        }

    # Check global required text tokens from brief (e.g. [Enter], Q/W/E/R)
    for tok in hc.get("required_text_tokens", []):
        if tok.lower() not in full_spec_text.lower() and tok.upper() not in verified_orb_tokens:
            forbidden_violations.append(f"Required token '{tok}' from brief not found anywhere in UISpec.")

    total_req = len(required_nodes)
    pct = 100.0 if total_req == 0 else round(100.0 * preserved_count / total_req, 2)
    passed = (pct == 100.0) and (len(missing_ids) == 0) and (len(forbidden_violations) == 0)

    return ConservationReport(
        total_required=total_req,
        preserved_count=preserved_count,
        conservation_pct=pct,
        passed=passed,
        mapping=mapping,
        missing_required_ids=missing_ids,
        forbidden_violations=forbidden_violations,
    )
