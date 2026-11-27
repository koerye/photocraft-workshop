"""Comprehensive unit tests for the AgentUI Adaptive Design Engine."""

from __future__ import annotations

import copy
import json
import tempfile
import unittest
from pathlib import Path
from typing import Any, Dict

import numpy as np
from PIL import Image, ImageDraw

from design_engine import (
    DesignMemoryEntry,
    DesignMemoryStore,
    ViewportSpec,
    analyze_references,
    analyze_request,
    audit_candidate,
    build_blind_compare_boards,
    build_ui_ir,
    compile_style,
    compute_structural_distinctness,
    merge_blind_critic_votes,
    propose_layouts,
    repair_once,
    run_design_pipeline,
    style_dna_to_vector,
    verify_content_conservation,
)
from design_engine import cli
from design_engine.color_utils import contrast_ratio
from design_engine.quality_gate import compute_cv_preview_metrics


REPO_ROOT = Path(__file__).resolve().parent.parent
BENCHMARKS_V1 = REPO_ROOT / "benchmarks" / "agent_ui_v1"
REF_ISLAND = REPO_ROOT / "cases" / "001_tropical_island_ui" / "reference" / "ref_island_ui.jpg"
REF_COMIC = REPO_ROOT / "cases" / "003_comic_xianxia_hud" / "reference" / "ref_comic_xianxia_hud.jpg"
CASES_INDEX = REPO_ROOT / "cases" / "index.json"


def _make_synthetic_dark_daw_ref(path: Path) -> Path:
    """Create a realistic synthetic dark pro DAW reference image (dark neutral + 1px hairline + cyan accent)."""
    img = Image.new("RGB", (640, 360), (22, 25, 32))
    d = ImageDraw.Draw(img)
    # Top toolbar
    d.rectangle([0, 0, 640, 36], fill=(32, 36, 46))
    d.line([0, 36, 640, 36], fill=(56, 64, 80), width=1)
    # Left browser + right inspector hairline dividers
    d.rectangle([0, 37, 130, 360], fill=(26, 30, 38))
    d.line([130, 37, 130, 360], fill=(56, 64, 80), width=1)
    d.rectangle([500, 37, 640, 360], fill=(26, 30, 38))
    d.line([500, 37, 500, 360], fill=(56, 64, 80), width=1)
    # Timeline clips (cyan & amber accents)
    for y, col in [(60, (56, 189, 248)), (120, (245, 158, 11)), (180, (167, 139, 250))]:
        d.line([131, y + 48, 499, y + 48], fill=(42, 48, 60), width=1)
        d.rectangle([150, y, 310, y + 36], fill=col)
        d.rectangle([330, y, 470, y + 36], fill=col)
    img.save(path)
    return path


def _make_synthetic_minimal_flat_ref(path: Path) -> Path:
    """Create a clean minimalist flat light-theme settings reference (no heavy outlines, no ornaments)."""
    img = Image.new("RGB", (640, 360), (248, 250, 252))
    d = ImageDraw.Draw(img)
    # Soft white card with no dark borders
    d.rectangle([120, 40, 520, 320], fill=(255, 255, 255))
    # Subtle blue primary button & toggles
    d.rounded_rectangle([390, 265, 495, 298], radius=8, fill=(37, 99, 235))
    d.rounded_rectangle([440, 110, 488, 134], radius=12, fill=(37, 99, 235))
    d.rounded_rectangle([440, 165, 488, 189], radius=12, fill=(203, 213, 225))
    # Subtle gray text bars
    d.rectangle([155, 70, 310, 86], fill=(15, 23, 42))
    d.rectangle([155, 115, 340, 127], fill=(71, 85, 105))
    d.rectangle([155, 170, 320, 182], fill=(71, 85, 105))
    img.save(path)
    return path


def _sample_t1_skill_brief(ref_path: str | None = None, forbidden_extra: list[str] | None = None) -> Dict[str, Any]:
    forb = ["更换技能键位", "编造技能数值", "将可编辑文字烘焙进边框图片"]
    if forbidden_extra:
        forb.extend(forbidden_extra)
    return {
        "task": "redesign_ui",
        "product_context": "2D横版修仙游戏-技能配置弹窗",
        "project_id": "xianxia_proj",
        "title": "技能配置 1 · 剑猫",
        "viewport": {"width": 1600, "height": 900, "input": "keyboard_mouse"},
        "source_ui": "current_skill_config_screenshot.png",
        "references": ([{"image": ref_path, "role": "auto", "weight": 1.0}] if ref_path else []),
        "requirements": [
            "保留人物信息、三条状态值、8个技能槽、QWER/ASDF键位、交互提示和应用按钮",
            "第一眼看到当前人物和技能配置",
            "整体更有表情包沙雕漫画气质，层次鲜明但不能喧宾夺主",
        ],
        "forbidden": forb,
        "content_items": [
            {"id": "hero_wangye", "semantic_role": "hero_profile", "content": "王爷 · 剑猫", "data_binding": "player.profile", "subtitle": "仙霞剑宗", "level_badge": "练气一层", "stars": 4, "max_stars": 5, "stamp_key": "missing_avatar_key"},
            {"id": "loc_badge", "semantic_role": "status_badge", "content": "青云镇 · 安全据点", "data_binding": "player.location"},
            {"id": "hp_bar", "semantic_role": "vital_meter", "content": "气血 500/500", "data_binding": "player.hp", "value": 1.0, "fill_style": "health"},
            {"id": "mp_bar", "semantic_role": "vital_meter", "content": "灵力 100/100", "data_binding": "player.mp", "value": 1.0, "fill_style": "mana"},
            {"id": "xp_bar", "semantic_role": "vital_meter", "content": "修为 0/100", "data_binding": "player.xp", "value": 0.12, "fill_style": "xp"},
            {"id": "sk_q", "semantic_role": "skill_slot", "content": "焚天剑", "keybind": "Q", "data_binding": "skills.q", "rarity": "rare"},
            {"id": "sk_w", "semantic_role": "skill_slot", "content": "炎爆斩", "keybind": "W", "data_binding": "skills.w", "rarity": "rare"},
            {"id": "sk_e", "semantic_role": "skill_slot", "content": "挑飞诀", "keybind": "E", "data_binding": "skills.e", "rarity": "epic"},
            {"id": "sk_r", "semantic_role": "skill_slot", "content": "追风破", "keybind": "R", "data_binding": "skills.r", "rarity": "epic"},
            {"id": "sk_a", "semantic_role": "skill_slot", "content": "残影刺", "keybind": "A", "data_binding": "skills.a", "rarity": "rare"},
            {"id": "sk_s", "semantic_role": "skill_slot", "content": "回春术", "keybind": "S", "data_binding": "skills.s", "rarity": "rare"},
            {"id": "sk_d", "semantic_role": "skill_slot", "content": "静心诀", "keybind": "D", "data_binding": "skills.d", "rarity": "epic"},
            {"id": "sk_f", "semantic_role": "skill_slot", "content": "万剑归宗", "keybind": "F", "data_binding": "skills.f", "rarity": "legendary"},
            {"id": "hint_interact", "semantic_role": "interaction_hint", "content": "按 [Enter] 与虾仁交谈 · [X] 攻击 [C] 跳跃 [V] 后跳", "data_binding": "ui.hints"},
            {"id": "btn_equip2", "semantic_role": "secondary_action", "content": "装备 2", "data_binding": "action.preset2"},
            {"id": "btn_apply", "semantic_role": "primary_action", "content": "应用技能配置", "data_binding": "action.apply"},
        ],
    }


class TestInputNormalizer(unittest.TestCase):
    def test_three_signal_role_classifier_blocks_auto_exact_with_source_ui(self) -> None:
        raw = _sample_t1_skill_brief(str(REF_COMIC) if REF_COMIC.is_file() else None)
        raw["requirements"].append("照着原样做这张参考图")
        if not raw["references"]:
            raw["references"] = [{"image": "dummy_ref.png", "role": "auto"}]

        nb = analyze_request(raw)
        self.assertEqual(nb.screen_category, "inventory_skill")
        self.assertEqual(nb.references[0].role, "style")
        self.assertTrue(nb.references[0].role_inferred)
        self.assertTrue(any("source_ui" in c.source_a for c in nb.conflicts))

    def test_forbidden_no_stroke_overrides_comic_reference(self) -> None:
        raw = _sample_t1_skill_brief(
            str(REF_COMIC) if REF_COMIC.is_file() else None,
            forbidden_extra=["无描边"],
        )
        nb = analyze_request(raw)
        self.assertTrue(nb.hard_constraints["no_stroke"])
        self.assertTrue(any(c.dimension == "geometry.stroke_grammar" for c in nb.conflicts))

        style_v3, ev = analyze_references(nb)
        self.assertEqual(style_v3.data["geometry"]["stroke_grammar"], "none")
        self.assertEqual(style_v3.data["geometry"]["ink_outline_width"], 0.0)
        self.assertEqual(style_v3.validate(), [])


class TestReferenceInterpreter(unittest.TestCase):
    def test_real_case_images_produce_valid_styledna_and_crops(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            out_dir = Path(td)
            for label, ref_path in [("island", REF_ISLAND), ("comic", REF_COMIC)]:
                if not ref_path.is_file():
                    continue
                sub = out_dir / label
                raw = {
                    "task": "reference_transfer",
                    "product_context": "游戏界面",
                    "references": [{"image": str(ref_path), "role": "style", "weight": 1.0}],
                    "viewport": {"width": 1280, "height": 720},
                }
                nb = analyze_request(raw)
                style_v3, ev = analyze_references(nb, out_dir=sub)
                self.assertEqual(style_v3.validate(), [], f"{label} StyleDNA validation failed")
                self.assertFalse(ev.inferred)
                self.assertEqual(len(ev.dimensions), 11)
                # Verify WCAG readability on compiled palette
                pal = style_v3.data["palette"]
                self.assertGreaterEqual(contrast_ratio(pal["text_primary"], pal["bg_primary"]), 4.5)
                # Verify evidence crops actually saved on disk
                crops = list((sub / "references").glob("evidence_*.png"))
                self.assertGreaterEqual(len(crops), 4)
                # Verify visual_budget & stroke_grammar present
                self.assertIn("stroke_grammar", style_v3.data["geometry"])
                self.assertIn("visual_budget", style_v3.data["hierarchy"])

    def test_divergent_styles_dark_daw_vs_minimal_flat(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            daw_ref = _make_synthetic_dark_daw_ref(td_p / "daw_ref.png")
            flat_ref = _make_synthetic_minimal_flat_ref(td_p / "flat_ref.png")

            nb_daw = analyze_request({
                "task": "create_ui",
                "product_context": "AI 音乐编曲编辑器 DAW",
                "references": [{"image": str(daw_ref), "role": "style"}],
            })
            st_daw, ev_daw = analyze_references(nb_daw, out_dir=td_p / "daw_out")
            self.assertTrue(ev_daw.raw_metrics["dark_polarity"])
            self.assertIn(st_daw.data["geometry"]["stroke_grammar"], ("hairline", "none", "default"))
            self.assertEqual(st_daw.data["geometry"]["ornament"], "none")

            nb_flat = analyze_request({
                "task": "create_ui",
                "product_context": "极简扁平设置表单",
                "references": [{"image": str(flat_ref), "role": "style"}],
                "forbidden": ["不要装饰", "无描边"],
            })
            st_flat, ev_flat = analyze_references(nb_flat, out_dir=td_p / "flat_out")
            self.assertFalse(ev_flat.raw_metrics["dark_polarity"])
            self.assertEqual(st_flat.data["geometry"]["stroke_grammar"], "none")
            self.assertEqual(st_flat.data["hierarchy"]["hero_crown"], "none")
            self.assertEqual(st_flat.data["hierarchy"]["visual_budget"]["ornament"], 0.0)
            self.assertNotEqual(st_daw.data["palette"]["bg_primary"], st_flat.data["palette"]["bg_primary"])

    def test_zero_reference_inferred_flag(self) -> None:
        nb = analyze_request({
            "task": "create_ui",
            "product_context": "战斗 HUD",
            "references": [],
        })
        st, ev = analyze_references(nb)
        self.assertTrue(ev.inferred)
        self.assertEqual(st.validate(), [])


class TestUIIRAndContentConservation(unittest.TestCase):
    def test_conservation_catches_dropped_node_and_mutated_keybind(self) -> None:
        nb = analyze_request(_sample_t1_skill_brief())
        ir = build_ui_ir(nb)
        st, _ = analyze_references(nb)
        cands = propose_layouts(ir, st, nb.viewport, hard_constraints=nb.hard_constraints)
        spec_ok = cands[0].ui_spec

        # 1) Baseline must be 100% conserved
        rep_ok = verify_content_conservation(ir, spec_ok, hard_constraints=nb.hard_constraints)
        self.assertTrue(rep_ok.passed, f"Expected 100% conservation, got: {rep_ok.to_dict()}")
        self.assertEqual(rep_ok.conservation_pct, 100.0)

        # 2) Deliberately drop required node `sk_f` & mutate `sk_q` keybind Q -> Z!
        broken = copy.deepcopy(spec_ok)

        def _sabotage(node: Dict[str, Any]) -> None:
            if isinstance(node.get("children"), list):
                node["children"] = [
                    c for c in node["children"]
                    if (c.get("layout") or {}).get("semantic_id") != "sk_f"
                ]
                for c in node["children"]:
                    if (c.get("layout") or {}).get("semantic_id") == "sk_q":
                        c["badge"] = "Z"
                    _sabotage(c)

        _sabotage(broken["root"])
        rep_bad = verify_content_conservation(ir, broken, hard_constraints=nb.hard_constraints)
        self.assertFalse(rep_bad.passed)
        self.assertIn("sk_f", rep_bad.missing_required_ids)
        self.assertLess(rep_bad.conservation_pct, 100.0)
        self.assertTrue(any("sk_q" in v for v in rep_bad.forbidden_violations))


class TestLayoutSearchAllSixCategories(unittest.TestCase):
    def test_all_six_types_across_two_aspect_ratios(self) -> None:
        scenarios = [
            ("T1_skill", _sample_t1_skill_brief()),
            ("T2_backpack", {"task": "create_ui", "product_context": "清爽 Q 版背包装备界面", "requirements": ["物品网格、选中态、装备按钮"]}),
            ("T3_quest", {"task": "create_ui", "product_context": "温暖手绘任务手账", "requirements": ["长文本层级、当前与已完成状态、奖励"]}),
            ("T4_hud", {"task": "create_ui", "product_context": "简洁竞技战斗 HUD", "requirements": ["低遮挡、边缘锚定、快速阅读"]}),
            ("T5_daw", {"task": "create_ui", "product_context": "现代深色专业 AI 音乐编曲编辑器 DAW", "requirements": ["工作区优先、多轨道时间轴、AI 伴奏、混音属性"]}),
            ("T6_settings", {"task": "create_ui", "product_context": "极简扁平设置表单", "requirements": ["反装饰、开关滑块、校验错误态"], "forbidden": ["无描边", "无装饰"]}),
        ]
        viewports = [
            {"width": 1600, "height": 900, "input": "keyboard_mouse"},
            {"width": 960, "height": 720, "input": "keyboard_mouse"},
        ]

        for name, base_raw in scenarios:
            for vp in viewports:
                raw = copy.deepcopy(base_raw)
                raw["viewport"] = vp
                nb = analyze_request(raw)
                st, _ = analyze_references(nb)
                ir = build_ui_ir(nb)
                cands = propose_layouts(ir, st, nb.viewport, hard_constraints=nb.hard_constraints)
                self.assertEqual(len(cands), 3, f"{name}@{vp['width']}x{vp['height']} must emit 3 candidates")

                dist = compute_structural_distinctness(cands)
                self.assertTrue(
                    dist["structurally_distinct"],
                    f"{name}@{vp['width']}x{vp['height']} candidates not structurally distinct: {dist}",
                )

                for c in cands:
                    sp, compiled_st = compile_style(c, st)
                    rep = verify_content_conservation(ir, sp, hard_constraints=nb.hard_constraints)
                    self.assertTrue(rep.passed, f"{name}/{c.candidate_id} failed conservation: {rep.missing_required_ids}")
                    # Strict anti-duplication invariant: no semantic_id may appear twice in a UISpec tree!
                    seen_sems: list[str] = []

                    def _collect_sems(nd: Dict[str, Any]) -> None:
                        sid = (nd.get("layout") or {}).get("semantic_id")
                        if sid:
                            seen_sems.append(sid)
                        for ch in nd.get("children", []):
                            _collect_sems(ch)
                        for it in nd.get("items", []):
                            if isinstance(it, dict) and isinstance(it.get("node"), dict):
                                _collect_sems(it["node"])
                        for pn in nd.get("panes", []):
                            if isinstance(pn, dict) and isinstance(pn.get("node"), dict):
                                _collect_sems(pn["node"])

                    _collect_sems(sp["root"])
                    self.assertEqual(
                        len(seen_sems),
                        len(set(seen_sems)),
                        f"{name}/{c.candidate_id} emitted duplicate semantic_ids: {seen_sems}",
                    )
                    self.assertEqual(compiled_st["geometry"]["stroke_grammar"] in ("default", "none", "hairline", "comic_wobble", "double_ink_halo", "ink_brush", "neon"), True)

                    if name == "T4_hud":
                        self.assertEqual(sp["root"]["type"], "anchor_overlay")
                        aud = audit_candidate(c, sp, compiled_st, ir, nb)
                        self.assertGreaterEqual(aud.open_viewport_ratio, 0.60, f"HUD occlusion too high on {c.candidate_id}")
                    elif name == "T5_daw":
                        self.assertTrue(c.structural_signature["uses_dock_split"])
                        self.assertTrue(c.structural_signature["uses_timeline_track"])
                    elif name == "T6_settings":
                        self.assertEqual(compiled_st["geometry"]["stroke_grammar"], "none")
                        self.assertEqual(compiled_st["hierarchy"]["hero_crown"], "none")
                        self.assertEqual(compiled_st["hierarchy"]["visual_budget"]["ornament"], 0.0)

    def test_stress_state_long_chinese_missing_icon_and_huge_numbers(self) -> None:
        raw = _sample_t1_skill_brief()
        raw["viewport"] = {"width": 900, "height": 720, "input": "keyboard_mouse"}
        raw["content_items"].append({
            "id": "stress_long_cn",
            "semantic_role": "body_copy",
            "content": "这是一段用于极限压力测试的超长中文技能说明文本，用来验证在紧凑分辨率下依然能够自动计算足够行高且不会发生静默丢项或溢出。",
            "data_binding": "stress.long_desc",
        })
        raw["content_items"].append({
            "id": "stress_big_num",
            "semantic_role": "status_badge",
            "content": "战力 99,999,999",
            "data_binding": "stress.power",
        })
        nb = analyze_request(raw)
        ir = build_ui_ir(nb)
        st, _ = analyze_references(nb)
        cands = propose_layouts(ir, st, nb.viewport, hard_constraints=nb.hard_constraints)
        sp, cst = compile_style(cands[0], st)
        rep = verify_content_conservation(ir, sp, hard_constraints=nb.hard_constraints)
        self.assertTrue(rep.passed)

        # Verify missing `stamp_key` ("missing_avatar_key") fell back cleanly to None + valid emblem
        def _find_by_sem(node: Dict[str, Any], sem: str):
            if (node.get("layout") or {}).get("semantic_id") == sem:
                return node
            for ch in node.get("children", []):
                found = _find_by_sem(ch, sem)
                if found:
                    return found
            return None

        hero_w = _find_by_sem(sp["root"], "hero_wangye")
        self.assertIsNotNone(hero_w)
        self.assertIsNone(hero_w["stamp_key"])
        self.assertNotEqual(hero_w["emblem"], "none")

    def test_color_swap_only_is_rejected_by_distinctness(self) -> None:
        nb = analyze_request(_sample_t1_skill_brief())
        ir = build_ui_ir(nb)
        st, _ = analyze_references(nb)
        cands = propose_layouts(ir, st, nb.viewport)
        twin = copy.deepcopy(cands[0])
        twin.candidate_id = "cand_fake_color_swap"
        dist = compute_structural_distinctness([cands[0], twin])
        self.assertFalse(dist["structurally_distinct"])
        self.assertEqual(dist["overall_score"], 0.0)


class TestQualityGateAndBlindCompare(unittest.TestCase):
    def test_cv_metrics_blind_boards_debiasing_and_repair_budget(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            img_a = _make_synthetic_dark_daw_ref(td_p / "cand_a.png")
            img_b = _make_synthetic_minimal_flat_ref(td_p / "cand_b.png")

            # CV metrics check
            cv_m = compute_cv_preview_metrics(str(img_a), backdrop_hex="#161920")
            self.assertTrue(cv_m["available"])
            self.assertGreaterEqual(cv_m["visual_weight_variance"], 0.0)

            # Blind comparison AB & BA board generation
            mapping = build_blind_compare_boards(
                "cand_0", str(img_a), "cand_1", str(img_b), td_p / "qa", reference_png=str(img_a)
            )
            self.assertTrue(mapping["generated"])
            self.assertTrue(Path(mapping["blind_compare_AB"]).is_file())
            self.assertTrue(Path(mapping["blind_compare_BA"]).is_file())

            # Consistent order-swap vote -> cand_0 wins
            res_ok = merge_blind_critic_votes(
                {"winner": "A", "scores_a": {"hierarchy": 4.5}, "scores_b": {"hierarchy": 3.5}},
                {"winner": "B", "scores_a": {"hierarchy": 3.6}, "scores_b": {"hierarchy": 4.4}},
                mapping,
            )
            self.assertEqual(res_ok["consensus_winner"], "cand_0")
            self.assertFalse(res_ok["position_bias_detected"])

            # Position-biased vote (picks OPTION A in both AB and BA) -> detects bias & ties
            res_bias = merge_blind_critic_votes(
                {"winner": "A", "scores_a": {"hierarchy": 4.5}, "scores_b": {"hierarchy": 3.5}},
                {"winner": "A", "scores_a": {"hierarchy": 4.5}, "scores_b": {"hierarchy": 3.5}},
                mapping,
            )
            self.assertTrue(res_bias["position_bias_detected"])
            self.assertEqual(res_bias["consensus_winner"], "tie")

            # Single-shot repair_once respects max_repairs=1 cap & fixes contrast
            nb = analyze_request(_sample_t1_skill_brief())
            ir = build_ui_ir(nb)
            st, _ = analyze_references(nb)
            cands = propose_layouts(ir, st, nb.viewport)
            sp, cst = compile_style(cands[0], st)
            cst["palette"]["text_primary"] = cst["palette"]["bg_primary"]  # Deliberately terrible 1:1 contrast
            aud = audit_candidate(cands[0], sp, cst, ir, nb)
            self.assertFalse(aud.wcag_all_passed)

            rep_sp, rep_st, notes = repair_once(sp, cst, aud, nb, repair_count=0, max_repairs=1)
            self.assertTrue(len(notes) >= 1)
            self.assertGreaterEqual(contrast_ratio(rep_st["palette"]["text_primary"], rep_st["palette"]["bg_primary"]), 4.5)

            # Second repair call must be refused!
            _, _, notes2 = repair_once(rep_sp, rep_st, aud, nb, repair_count=1, max_repairs=1)
            self.assertIn("exhausted", notes2[0].lower())


class TestDesignMemoryAndPipeline(unittest.TestCase):
    def test_memory_sync_retrieval_isolation_and_preferences(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            mem_path = Path(td) / "design_memory.json"
            store = DesignMemoryStore(mem_path)
            if CASES_INDEX.is_file():
                n_synced = store.sync_from_cases_index(CASES_INDEX)
                self.assertGreaterEqual(n_synced, 2)

            # Upsert profile for project A only
            nb_a = analyze_request({"product_context": "AI 音乐 DAW", "project_id": "proj_alpha"})
            st_a, ev_a = analyze_references(nb_a)
            store.upsert_project_profile("proj_alpha", st_a.to_dict(), preferred_archetype=("creative_workspace", "DockWorkspace"))

            # Anti-drift isolation: proj_beta MUST NOT see proj_alpha's profile!
            self.assertIsNotNone(store.get_project_profile("proj_alpha"))
            self.assertIsNone(store.get_project_profile("proj_beta"))

            # Add entry & test retrieval
            store.add_entry(DesignMemoryEntry(
                entry_id="daw_test_1",
                project_id="proj_alpha",
                screen_type="creative_workspace",
                reference_role="style",
                reference_image=None,
                generated_preview=None,
                design_brief_summary="Dark Pro DAW",
                style_dna=st_a.to_dict(),
                style_vector=style_dna_to_vector(st_a.to_dict()),
                layout_archetype="DockWorkspace",
                user_feedback={"liked": True},
            ))
            hits = store.retrieve_similar("creative_workspace", style_vector=ev_a.style_vector(), reference_role="style", project_id="proj_alpha", top_k=2)
            self.assertEqual(hits[0]["entry"]["entry_id"], "daw_test_1")

            # Pairwise preferences -> archetype bias
            store.record_pairwise_preference("proj_alpha", "inventory_skill", "SplitInspector", "ModalDialog", "A", reason="Better focus")
            bias = store.get_archetype_preference_bias("inventory_skill", project_id="proj_alpha")
            self.assertGreater(bias["SplitInspector"], 0.0)
            self.assertLess(bias["ModalDialog"], 0.0)

    def test_end_to_end_pipeline_and_cli_no_render(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            raw = _sample_t1_skill_brief(str(REF_COMIC) if REF_COMIC.is_file() else None)
            out_dir = td_p / "e2e_out"
            res = run_design_pipeline(
                raw,
                out_dir,
                memory_path=td_p / "mem.json",
                render=False,
                save_to_memory=True,
            )
            self.assertEqual(res["style_validation_errors"], [])
            self.assertTrue(res["structurally_distinct"])
            self.assertFalse(res["degraded"])
            for key in ("brief_normalized", "reference_evidence", "style_dna", "ui_ir", "layout_candidates", "selected_ui", "assets_manifest", "qa_lint", "qa_critic", "qa_evidence_md"):
                self.assertTrue(Path(res["artifacts"][key]).is_file(), f"Missing Section 10 artifact: {key}")

            # Smoke-test CLI subcommand
            brief_file = td_p / "brief.json"
            brief_file.write_text(json.dumps(raw, ensure_ascii=False), encoding="utf-8")
            rc = cli.main(["propose", "--brief", str(brief_file), "--out-dir", str(td_p / "cli_prop")])
            self.assertEqual(rc, 0)
            self.assertTrue((td_p / "cli_prop" / "candidate_2_spec.json").is_file())

    def test_role_aliases_asset_kit_shorthand_and_transport_readout(self) -> None:
        # 1) Role aliases + AssetKit shorthand (`stamps` + `corners`)
        t1_req = BENCHMARKS_V1 / "t1_skill_config" / "request.json"
        if t1_req.is_file():
            nb = analyze_request(t1_req)
            ir = build_ui_ir(nb)
            st, _ = analyze_references(nb)
            cands = propose_layouts(ir, st, nb.viewport, hard_constraints=nb.hard_constraints)
            sp, cst = compile_style(cands[0], st, component_library=nb.asset_kit)
            self.assertEqual(verify_content_conservation(ir, sp, hard_constraints=nb.hard_constraints).conservation_pct, 100.0)
            # hero_avatar (hero_identity) must compile to hero_stage with wangye_avatar stamp
            def _find(node: Dict[str, Any], sem: str):
                if (node.get("layout") or {}).get("semantic_id") == sem:
                    return node
                for ch in node.get("children", []):
                    r = _find(ch, sem)
                    if r:
                        return r
                return None

            h_node = _find(sp["root"], "hero_avatar")
            self.assertIsNotNone(h_node)
            self.assertEqual(h_node["type"], "hero_stage")
            self.assertEqual(h_node["stamp_key"], "wangye_avatar")
            self.assertIn("wangye_avatar", cst["asset_kit"]["icon_stamps"])
            self.assertIsNotNone(cst["asset_kit"]["corner_tl"])

        # 2) Minimalist T6 gates corner ornaments off even if shorthand corners were supplied
        t6_nb = analyze_request({
            "task": "create_ui",
            "product_context": "极简扁平设置表单",
            "forbidden": ["无描边", "无装饰"],
            "asset_kit": {"corners": {"tl": str(REF_COMIC)}},
            "content_items": [
                {"id": "n1", "semantic_role": "nav_item", "content": "常规"},
                {"id": "n2", "semantic_role": "nav_item", "content": "显示"},
                {"id": "seg1", "semantic_role": "setting_segmented", "content": "主题 · 浅色 / 深色", "meta": {"options": ["浅色", "深色"], "selected": "浅色"}},
                {"id": "btn_save", "semantic_role": "primary_action", "content": "保存"},
            ],
        })
        t6_ir = build_ui_ir(t6_nb)
        t6_st, _ = analyze_references(t6_nb)
        t6_cands = propose_layouts(t6_ir, t6_st, t6_nb.viewport)
        t6_sp, t6_cst = compile_style(t6_cands[0], t6_st, component_library=t6_nb.asset_kit)
        self.assertIsNone(t6_cst["asset_kit"]["corner_tl"])
        self.assertEqual(verify_content_conservation(t6_ir, t6_sp).conservation_pct, 100.0)

        # 3) T5 transport_readout renders as crisp badge (not narrow button) + hairline dark DAW ref
        t5_req = BENCHMARKS_V1 / "t5_ai_music_daw" / "request.json"
        if t5_req.is_file():
            nb5 = analyze_request(t5_req)
            ir5 = build_ui_ir(nb5)
            st5, _ = analyze_references(nb5)
            self.assertEqual(st5.data["geometry"]["stroke_grammar"], "hairline")
            cands5 = propose_layouts(ir5, st5, nb5.viewport, hard_constraints=nb5.hard_constraints)
            sp5, _ = compile_style(cands5[0], st5)
            self.assertEqual(verify_content_conservation(ir5, sp5, hard_constraints=nb5.hard_constraints).conservation_pct, 100.0)

    def test_round2_aesthetic_and_ia_improvements(self) -> None:
        import colorsys
        from design_engine.color_utils import hex_to_rgb, relative_luminance
        from design_engine.quality_gate import lint_and_compare

        def _walk_nodes(node: Dict[str, Any]):
            if not isinstance(node, dict):
                return
            yield node
            for ch in node.get("children", []):
                yield from _walk_nodes(ch)
            for it in node.get("items", []):
                if isinstance(it, dict) and isinstance(it.get("node"), dict):
                    yield from _walk_nodes(it["node"])
            for pn in node.get("panes", []):
                if isinstance(pn, dict) and isinstance(pn.get("node"), dict):
                    yield from _walk_nodes(pn["node"])

        def _cta_separated(pal: Dict[str, str]) -> bool:
            p_rgb = hex_to_rgb(pal["accent_primary"])
            s_rgb = hex_to_rgb(pal["surface_elevated"])
            hp = colorsys.rgb_to_hsv(p_rgb[0] / 255.0, p_rgb[1] / 255.0, p_rgb[2] / 255.0)[0] * 360.0
            hs = colorsys.rgb_to_hsv(s_rgb[0] / 255.0, s_rgb[1] / 255.0, s_rgb[2] / 255.0)[0] * 360.0
            hdist = min(abs(hp - hs), 360.0 - abs(hp - hs))
            ldiff = abs(relative_luminance(p_rgb) - relative_luminance(s_rgb))
            return hdist >= 38.0 or ldiff >= 0.25

        # 1) T1: comic_wobble + CTA separation + SplitInspector selected
        t1_req = BENCHMARKS_V1 / "t1_skill_config" / "request.json"
        if t1_req.is_file():
            nb1 = analyze_request(t1_req)
            ir1 = build_ui_ir(nb1)
            st1, _ = analyze_references(nb1)
            self.assertEqual(st1.data["geometry"]["stroke_grammar"], "comic_wobble")
            self.assertTrue(_cta_separated(st1.data["palette"]), f"T1 CTA separation failed: {st1.data['palette']}")
            cands1 = propose_layouts(ir1, st1, nb1.viewport, hard_constraints=nb1.hard_constraints)
            compiled1 = [compile_style(c, st1, component_library=nb1.asset_kit) for c in cands1]
            res1 = lint_and_compare(cands1, compiled1, [None] * len(cands1), ir1, nb1)
            self.assertEqual(res1.selected_candidate_id, "cand_0_split_workbench")

        # 2) T2: soft warm-brown default outlines + weapon HeroStage + CTA separation + SplitInspector selected
        t2_req = BENCHMARKS_V1 / "t2_inventory_chibi" / "request.json"
        if t2_req.is_file():
            nb2 = analyze_request(t2_req)
            ir2 = build_ui_ir(nb2)
            st2, _ = analyze_references(nb2)
            self.assertEqual(st2.data["geometry"]["stroke_grammar"], "default")
            self.assertNotEqual(st2.data["geometry"]["ink_outline_color"].upper(), "#111114")
            self.assertLessEqual(st2.data["geometry"]["ink_outline_width"], 2.4)
            self.assertTrue(_cta_separated(st2.data["palette"]), f"T2 CTA separation failed: {st2.data['palette']}")
            cands2 = propose_layouts(ir2, st2, nb2.viewport, hard_constraints=nb2.hard_constraints)
            compiled2 = [compile_style(c, st2, component_library=nb2.asset_kit) for c in cands2]
            res2 = lint_and_compare(cands2, compiled2, [None] * len(cands2), ir2, nb2)
            self.assertEqual(res2.selected_candidate_id, "cand_0_split_workbench")
            hero_nodes2 = [n for n in _walk_nodes(compiled2[0][0]["root"]) if n.get("type") == "hero_stage"]
            self.assertGreaterEqual(len(hero_nodes2), 1)
            self.assertEqual((hero_nodes2[0].get("layout") or {}).get("semantic_id"), "detail_header")

        # 3) T3: editorial list_item milestones (ZERO toggle_switch!) + SplitInspector selected
        t3_req = BENCHMARKS_V1 / "t3_quest_journal" / "request.json"
        if t3_req.is_file():
            nb3 = analyze_request(t3_req)
            ir3 = build_ui_ir(nb3)
            st3, _ = analyze_references(nb3)
            cands3 = propose_layouts(ir3, st3, nb3.viewport, hard_constraints=nb3.hard_constraints)
            compiled3 = [compile_style(c, st3, component_library=nb3.asset_kit) for c in cands3]
            for sp3, _ in compiled3:
                toggles3 = [n for n in _walk_nodes(sp3["root"]) if n.get("type") == "toggle_switch"]
                self.assertEqual(toggles3, [], "Quest milestones must NEVER render as modern toggle switches!")
            res3 = lint_and_compare(cands3, compiled3, [None] * len(cands3), ir3, nb3)
            self.assertEqual(res3.selected_candidate_id, "cand_0_quest_split")
            # Long Chinese narrative must wrap cleanly into >=2 readable body lines (no microscopic single-line squish!)
            narr_nodes = [n for n in _walk_nodes(compiled3[0][0]["root"]) if (n.get("layout") or {}).get("semantic_id") == "detail_narrative"]
            self.assertEqual(len(narr_nodes), 1)
            self.assertGreaterEqual(len(narr_nodes[0].get("children", [])), 2)

        # 4) T5: bar-normalized multi-clip waveforms + distinct track colors + cohesive studio toggle accent
        t5_req = BENCHMARKS_V1 / "t5_ai_music_daw" / "request.json"
        if t5_req.is_file():
            nb5 = analyze_request(t5_req)
            ir5 = build_ui_ir(nb5)
            st5, _ = analyze_references(nb5)
            cands5 = propose_layouts(ir5, st5, nb5.viewport, hard_constraints=nb5.hard_constraints)
            sp5, cst5 = compile_style(cands5[0], st5)
            tracks5 = [n for n in _walk_nodes(sp5["root"]) if n.get("type") == "timeline_track"]
            self.assertEqual(len(tracks5), 5)
            max_clip_end = max(cl["start"] + cl["duration"] for t in tracks5 for cl in t["clips"])
            self.assertGreater(max_clip_end, 0.75, "DAW clips must span normalized arrangement bars!")
            self.assertGreaterEqual(len({t["accent"] for t in tracks5}), 4, "Each DAW track should preserve its semantic color!")
            self.assertEqual(cst5["palette"]["success"].upper(), cst5["palette"]["accent_primary"].upper())

        # 5) T6: pure-white surface + cohesive indigo toggle + bordered error input + ScrollForm sidebar selected
        t6_req = BENCHMARKS_V1 / "t6_minimal_settings" / "request.json"
        if t6_req.is_file():
            nb6 = analyze_request(t6_req)
            ir6 = build_ui_ir(nb6)
            st6, _ = analyze_references(nb6)
            self.assertEqual(st6.data["palette"]["bg_primary"].upper(), "#FFFFFF")
            self.assertEqual(st6.data["palette"]["success"].upper(), st6.data["palette"]["accent_primary"].upper())
            cands6 = propose_layouts(ir6, st6, nb6.viewport, hard_constraints=nb6.hard_constraints)
            compiled6 = [compile_style(c, st6, component_library=nb6.asset_kit) for c in cands6]
            res6 = lint_and_compare(cands6, compiled6, [None] * len(cands6), ir6, nb6)
            self.assertEqual(res6.selected_candidate_id, "cand_0_settings_sidebar")
            input_boxes = [n for n in _walk_nodes(compiled6[0][0]["root"]) if n.get("id") == "w_setting_cache_dir_box"]
            self.assertEqual(len(input_boxes), 1)
            self.assertEqual(input_boxes[0]["panel_style"], "hairline")
            self.assertEqual(input_boxes[0]["skin"]["border_override"], compiled6[0][1]["palette"]["danger"])

    def test_v31_domain_micro_widgets_and_craft_upgrades(self) -> None:
        from design_engine.color_utils import hex_to_rgb, rgb_to_hsv_deg
        from design_engine.quality_gate import lint_and_compare

        def _walk_nodes(node: Dict[str, Any]):
            if not isinstance(node, dict):
                return
            yield node
            for ch in node.get("children", []):
                yield from _walk_nodes(ch)
            for it in node.get("items", []):
                if isinstance(it, dict) and isinstance(it.get("node"), dict):
                    yield from _walk_nodes(it["node"])
            for pn in node.get("panes", []):
                if isinstance(pn, dict) and isinstance(pn.get("node"), dict):
                    yield from _walk_nodes(pn["node"])

        # 1) T1: high-saturation comic colors + charcoal trough + clean skill orbs + stress preserves text
        t1_req = BENCHMARKS_V1 / "t1_skill_config" / "request.json"
        t1_stress = BENCHMARKS_V1 / "t1_skill_config" / "stress_request.json"
        if t1_req.is_file() and t1_stress.is_file():
            nb1 = analyze_request(t1_req)
            ir1 = build_ui_ir(nb1)
            st1, _ = analyze_references(nb1)
            pal1 = st1.data["palette"]
            _, s_acc, v_acc = rgb_to_hsv_deg(hex_to_rgb(pal1["accent_primary"]))
            _, s_elev, v_elev = rgb_to_hsv_deg(hex_to_rgb(pal1["surface_elevated"]))
            self.assertGreaterEqual(s_acc, 0.74)
            self.assertGreaterEqual(v_acc, 0.78)
            self.assertGreaterEqual(s_elev, 0.74)
            self.assertGreaterEqual(v_elev, 0.78)
            self.assertGreaterEqual(contrast_ratio(pal1["surface_elevated"], "#FFFDF5"), 5.0)
            self.assertEqual(pal1["bg_primary"].upper(), "#FFF6E2")
            self.assertEqual(st1.data["hierarchy"]["warm_trough_color"].upper(), "#3A3540")
            self.assertEqual(st1.data["geometry"]["ink_outline_color"].upper(), "#111114")
            self.assertAlmostEqual(st1.data["geometry"]["ink_outline_width"], 4.4, places=1)
            self.assertEqual(st1.data["typography"]["label_size"], 14.0)

            cands1 = propose_layouts(ir1, st1, nb1.viewport, hard_constraints=nb1.hard_constraints)
            sp1, _ = compile_style(cands1[0], st1, component_library=nb1.asset_kit)
            rep1 = verify_content_conservation(ir1, sp1, hard_constraints=nb1.hard_constraints)
            self.assertTrue(rep1.passed, f"T1 clean orb conservation failed: {rep1.to_dict()}")
            orbs1 = [n for n in _walk_nodes(sp1["root"]) if n.get("type") == "icon_slot"]
            self.assertEqual(len(orbs1), 8)
            for orb in orbs1:
                self.assertTrue(str(orb.get("stamp_key", "")).startswith("skill_"))
                self.assertIsNone(orb["label"])
                self.assertIsNone(orb["badge"])

            # Honest conservation check: mutating a skill orb stamp_key MUST fail conservation!
            sp1_bad = copy.deepcopy(sp1)
            for n in _walk_nodes(sp1_bad["root"]):
                if (n.get("layout") or {}).get("semantic_id") == "slot_q":
                    n["stamp_key"] = "skill_z_wrong"
            self.assertFalse(verify_content_conservation(ir1, sp1_bad, hard_constraints=nb1.hard_constraints).passed)

            # HeroStage power_text + stars + chunky 196x48 CTAs + hints divider
            hero1 = next(n for n in _walk_nodes(sp1["root"]) if n.get("type") == "hero_stage")
            self.assertEqual(hero1["power_text"], "可用点: 1")
            self.assertEqual((hero1["stars"], hero1["max_stars"]), (4, 5))
            self.assertEqual(hero1["layout"]["height"], {"fixed": 252.0})
            hint_divs = [n for n in _walk_nodes(sp1["root"]) if n.get("id") == "hints_heading_div"]
            self.assertEqual(len(hint_divs), 1)
            ctas1 = [n for n in _walk_nodes(sp1["root"]) if n.get("type") == "button"]
            for btn in ctas1:
                self.assertGreaterEqual(btn["layout"]["width"]["fixed"], 196.0)
                self.assertGreaterEqual(btn["layout"]["height"]["fixed"], 48.0)

            # Stress test (stamp_key=None) MUST keep full labels and badges!
            nb1s = analyze_request(t1_stress)
            ir1s = build_ui_ir(nb1s)
            st1s, _ = analyze_references(nb1s)
            cands1s = propose_layouts(ir1s, st1s, nb1s.viewport, hard_constraints=nb1s.hard_constraints)
            sp1s, _ = compile_style(cands1s[0], st1s, component_library=nb1s.asset_kit)
            self.assertTrue(verify_content_conservation(ir1s, sp1s, hard_constraints=nb1s.hard_constraints).passed)
            orbs1s = [n for n in _walk_nodes(sp1s["root"]) if n.get("type") == "icon_slot"]
            for orb in orbs1s:
                self.assertIsNone(orb["stamp_key"])
                self.assertTrue(bool(orb["label"]))
                self.assertTrue(bool(orb["badge"]))

        # 2) T2: 12-distinct-emblem diversity + golden weapon spotlight + warm Q-version currency pills
        t2_req = BENCHMARKS_V1 / "t2_inventory_chibi" / "request.json"
        if t2_req.is_file():
            nb2 = analyze_request(t2_req)
            ir2 = build_ui_ir(nb2)
            st2, _ = analyze_references(nb2)
            cands2 = propose_layouts(ir2, st2, nb2.viewport, hard_constraints=nb2.hard_constraints)
            sp2, _ = compile_style(cands2[0], st2, component_library=nb2.asset_kit)
            self.assertTrue(verify_content_conservation(ir2, sp2, hard_constraints=nb2.hard_constraints).passed)
            slots2 = [n for n in _walk_nodes(sp2["root"]) if n.get("type") == "icon_slot"]
            self.assertEqual(len(slots2), 12)
            emblems2 = [s["emblem"] for s in slots2]
            self.assertEqual(len(set(emblems2)), 12, f"Expected 12 distinct emblems on T2, got: {emblems2}")
            inv01 = next(s for s in slots2 if (s.get("layout") or {}).get("semantic_id") == "inv_01")
            self.assertEqual(inv01["emblem"], "sword")
            self.assertIsNone(inv01["stamp_key"])
            hero2 = next(n for n in _walk_nodes(sp2["root"]) if n.get("type") == "hero_stage")
            self.assertEqual(hero2["emblem"], "sword")
            self.assertIsNone(hero2["stamp_key"])
            currency_bdgs = [n for n in _walk_nodes(sp2["root"]) if n.get("type") == "badge"]
            self.assertEqual({b["accent"] for b in currency_bdgs}, {"#FFE49E", "#BDE8FF", "#F5D5B8"})
            for b in currency_bdgs:
                self.assertIsInstance(b["layout"]["width"], dict)
                self.assertIn("fixed", b["layout"]["width"])

        # 3) T4: chamfer esports HUD + mini_radar + hero_stat + segmented progress_bar + 4 tactical emblems
        t4_req = BENCHMARKS_V1 / "t4_combat_hud" / "request.json"
        if t4_req.is_file():
            nb4 = analyze_request(t4_req)
            ir4 = build_ui_ir(nb4)
            st4, _ = analyze_references(nb4)
            self.assertEqual(st4.data["geometry"]["corner_style"], "chamfer")
            cands4 = propose_layouts(ir4, st4, nb4.viewport, hard_constraints=nb4.hard_constraints)
            compiled4 = [compile_style(c, st4) for c in cands4]
            res4 = lint_and_compare(cands4, compiled4, [None] * len(cands4), ir4, nb4)
            self.assertEqual(res4.selected_candidate_id, "cand_0_hud_corner_esports")
            sp4 = compiled4[0][0]
            self.assertTrue(verify_content_conservation(ir4, sp4, hard_constraints=nb4.hard_constraints).passed)
            nodes4 = list(_walk_nodes(sp4["root"]))
            radars4 = [n for n in nodes4 if n.get("type") == "mini_radar"]
            self.assertEqual(len(radars4), 1)
            self.assertEqual(radars4[0]["zone_label"], "SECTOR B · MID")
            self.assertEqual(radars4[0]["ping_text"], "24ms")
            hstats4 = [n for n in nodes4 if n.get("type") == "hero_stat"]
            self.assertGreaterEqual(len(hstats4), 3)
            self.assertTrue(any(h["value_text"] == "11 : 09" and h["unit_text"] == "01:42" for h in hstats4))
            self.assertTrue(any(h["value_text"] == "82" and h["unit_text"] == "/ 100" for h in hstats4))
            self.assertTrue(any(h["value_text"] == "28" and h["unit_text"] == "/ 90" for h in hstats4))
            pbars4 = [n for n in nodes4 if n.get("type") == "progress_bar"]
            self.assertEqual(len(pbars4), 3)
            for pb in pbars4:
                self.assertEqual(pb["segments"], 10)
            skills4 = [n for n in nodes4 if n.get("type") == "icon_slot"]
            self.assertEqual({s["emblem"] for s in skills4}, {"dash_arrow", "bolt", "shield", "crosshair"})

        # 4) T5: timeline_track show_ruler/playhead/clip_style + eq_curve + deduplicated slider labels
        t5_req = BENCHMARKS_V1 / "t5_ai_music_daw" / "request.json"
        if t5_req.is_file():
            nb5 = analyze_request(t5_req)
            ir5 = build_ui_ir(nb5)
            st5, _ = analyze_references(nb5)
            cands5 = propose_layouts(ir5, st5, nb5.viewport, hard_constraints=nb5.hard_constraints)
            sp5, _ = compile_style(cands5[0], st5)
            self.assertTrue(verify_content_conservation(ir5, sp5, hard_constraints=nb5.hard_constraints).passed)
            nodes5 = list(_walk_nodes(sp5["root"]))
            tracks5 = [n for n in nodes5 if n.get("type") == "timeline_track"]
            self.assertEqual(len(tracks5), 5)
            self.assertTrue(tracks5[0]["show_ruler"])
            self.assertTrue(all(not t["show_ruler"] for t in tracks5[1:]))
            self.assertTrue(all(t.get("playhead") == 0.36 for t in tracks5))
            self.assertEqual(
                [t["clip_style"] for t in tracks5],
                ["midi_notes", "waveform", "midi_notes", "percussion", "waveform"],
            )
            eqs5 = [n for n in nodes5 if n.get("type") == "eq_curve"]
            self.assertEqual(len(eqs5), 1)
            self.assertEqual(eqs5[0]["layout"]["height"], {"fixed": 118.0})
            self.assertEqual(len(eqs5[0]["points"]), 5)
            sliders5 = [n for n in nodes5 if n.get("type") == "slider"]
            gain_s = next(s for s in sliders5 if (s.get("layout") or {}).get("semantic_id") == "fx_gain")
            self.assertEqual(gain_s["label"], "输出增益")
            self.assertEqual(gain_s["value_text"], "+1.4 dB")

        # 5) T6: vertical sidebar nav Button.text_align == "left" + crisp section header above validation alert
        t6_req = BENCHMARKS_V1 / "t6_minimal_settings" / "request.json"
        if t6_req.is_file():
            nb6 = analyze_request(t6_req)
            ir6 = build_ui_ir(nb6)
            st6, _ = analyze_references(nb6)
            cands6 = propose_layouts(ir6, st6, nb6.viewport, hard_constraints=nb6.hard_constraints)
            sp6, _ = compile_style(cands6[0], st6)
            self.assertTrue(verify_content_conservation(ir6, sp6, hard_constraints=nb6.hard_constraints).passed)
            nodes6 = list(_walk_nodes(sp6["root"]))
            nav_btns6 = [
                n for n in nodes6
                if n.get("type") == "button" and str((n.get("layout") or {}).get("semantic_id", "")).startswith("nav_")
            ]
            self.assertEqual(len(nav_btns6), 4)
            for nb_btn in nav_btns6:
                self.assertEqual(nb_btn.get("text_align"), "left")
            sec_title = next(n for n in nodes6 if n.get("id") == "settings_section_title")
            sec_sub = next(n for n in nodes6 if n.get("id") == "settings_section_subtitle")
            self.assertEqual(sec_title["text"], "显示与性能")
            self.assertEqual(sec_title["role"], "title")
            self.assertEqual(sec_sub["role"], "caption")


class TestSvgPipelineV4(unittest.TestCase):
    def test_svg_pipeline_modular_compose_validate_and_harvest(self) -> None:
        import shutil
        import xml.etree.ElementTree as ET
        from design_engine.models import StyleDNAV3
        from design_engine.svg_pipeline import (
            compose_modular_svg,
            compute_image_ssim,
            harvest_svg_kit_to_styledna,
            run_craft_svg_render,
            run_craft_svg_split,
            run_craft_svg_validate,
            substitute_svg_template,
            validate_svg_file,
            validate_svg_safe_subset,
        )

        # 1) Static Safe Subset validator catches forbidden constructs & approves valid SVGs
        good_svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="g1"><stop offset="0%" stop-color="#FFF8EA"/></linearGradient></defs><rect x="2" y="2" width="60" height="60" fill="url(#g1)"/></svg>'
        rep_ok = validate_svg_safe_subset(good_svg)
        self.assertTrue(rep_ok["valid"], f"Valid SVG failed: {rep_ok}")

        param_svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}"><rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="{{h/2}}" fill="{{bg}}" stroke="{{ink}}"/></svg>'
        self.assertFalse(validate_svg_safe_subset(param_svg, allow_placeholders=False)["valid"])
        rep_param = validate_svg_safe_subset(param_svg, allow_placeholders=True)
        self.assertTrue(rep_param["valid"], f"Parametric SVG failed: {rep_param}")
        inst = substitute_svg_template(param_svg, {"w": 200, "h": 50, "bg": "#FFF8EA", "ink": "#5C3820"})
        self.assertIn('width="196"', inst)
        self.assertIn('rx="25"', inst)

        # Forbidden checks: foreignObject, calc(), external URL, onclick, dangling url(#id), >16KB
        for label, bad_svg in [
            ("foreignObject", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><foreignObject width="10" height="10"/></svg>'),
            ("calc", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="calc(100% - 4px)" height="10"/></svg>'),
            ("ext_url", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><image href="https://evil.example/a.png"/></svg>'),
            ("onclick", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect onclick="alert(1)" width="5" height="5"/></svg>'),
            ("dangling_ref", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect fill="url(#missing_grad)" width="5" height="5"/></svg>'),
            ("oversized", '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">' + ("<rect width='1' height='1'/>" * 800) + "</svg>"),
        ]:
            r_bad = validate_svg_safe_subset(bad_svg)
            self.assertFalse(r_bad["valid"], f"Expected `{label}` to fail Safe Subset validation")

        # 2) Validate all modular SVGs + master ref in Case 004 svg_kit
        case_dir = REPO_ROOT / "cases" / "004_cozy_island_life_ui"
        svg_kit = case_dir / "svg_kit"
        self.assertTrue((svg_kit / "island_hud_master_ref.svg").is_file())
        mode1_svgs = sorted((svg_kit / "mode1_parts").glob("*.svg"))
        skin_svgs = sorted((svg_kit / "skins").glob("*.svg"))
        orn_svgs = sorted((svg_kit / "ornaments").glob("*.svg"))
        icon_svgs = sorted((svg_kit / "icons").glob("*.svg"))
        self.assertEqual(len(mode1_svgs), 5)
        self.assertGreaterEqual(len(skin_svgs), 4)
        self.assertEqual(len(orn_svgs), 10)
        self.assertEqual(len(icon_svgs), 22)

        for p in mode1_svgs + orn_svgs + icon_svgs:
            r = validate_svg_file(p, allow_placeholders=False)
            self.assertTrue(r["valid"], f"{p.name} failed Safe Subset: {r['errors']}")
        for p in skin_svgs:
            r = validate_svg_file(p, allow_placeholders=True)
            self.assertTrue(r["valid"], f"Skin {p.name} failed Safe Subset: {r['errors']}")

        # 3) Modular 5-part composition with deduplicated <defs> + single-part edit test
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            composed_path = compose_modular_svg(
                svg_kit / "mode1_parts" / "mode1_manifest.json",
                td_p / "composed_hud.svg",
            )
            self.assertTrue(composed_path.is_file())
            comp_rep = validate_svg_file(composed_path, max_bytes=128_000)
            self.assertTrue(comp_rep["valid"], f"Composed SVG invalid: {comp_rep['errors']}")
            self.assertEqual(comp_rep["warnings"], [], f"Duplicate IDs in composed SVG: {comp_rep['warnings']}")
            comp_root = ET.fromstring(composed_path.read_text(encoding="utf-8"))
            all_ids = {el.attrib.get("id") for el in comp_root.iter() if el.attrib.get("id")}
            for expected_layer in (
                "layer-top-left-status",
                "layer-top-right-menu",
                "layer-quest-tracker",
                "layer-action-prompt",
                "layer-bottom-hotbar",
            ):
                self.assertIn(expected_layer, all_ids)

            # Edit only 1 part in a temp copy and verify composed output reflects the change
            tmp_m1 = td_p / "mode1_copy"
            shutil.copytree(svg_kit / "mode1_parts", tmp_m1)
            tl_p = tmp_m1 / "01_top_left_status.svg"
            tl_p.write_text(tl_p.read_text(encoding="utf-8").replace("14:35", "09:15"), encoding="utf-8")
            edited_path = compose_modular_svg(tmp_m1 / "mode1_manifest.json", td_p / "edited_hud.svg")
            edited_txt = edited_path.read_text(encoding="utf-8")
            self.assertIn("09:15", edited_txt)
            self.assertNotIn("14:35", edited_txt)

            # 4) SSIM + MAE visual self-check metrics
            img_a = _make_synthetic_dark_daw_ref(td_p / "a.png")
            img_b = _make_synthetic_minimal_flat_ref(td_p / "b.png")
            m_same = compute_image_ssim(img_a, img_a)
            self.assertAlmostEqual(m_same["ssim"], 1.0, places=5)
            self.assertAlmostEqual(m_same["mae"], 0.0, places=5)
            self.assertFalse(m_same["resized"])

            m_diff = compute_image_ssim(img_a, img_b)
            self.assertLess(m_diff["ssim"], 0.95)
            self.assertGreater(m_diff["mae"], 10.0)

            small_img = Image.open(img_b).resize((320, 180))
            small_path = td_p / "b_small.png"
            small_img.save(small_path)
            m_res = compute_image_ssim(img_a, small_path)
            self.assertTrue(m_res["resized"])
            self.assertGreaterEqual(m_res["ssim"], -1.0)
            self.assertLessEqual(m_res["ssim"], 1.0)

            # 5) Mode 1 -> Mode 2 StyleDNA v4 harvesting + Case 004 spec integrity
            style_path = case_dir / "cozy_island_life_style.json"
            style_dict = json.loads(style_path.read_text(encoding="utf-8"))
            self.assertEqual(StyleDNAV3(style_dict).validate(), [])
            self.assertEqual(style_dict["palette"]["frame_outer"].upper(), "#E8C79A")
            self.assertEqual(style_dict["geometry"]["ink_outline_color"].upper(), "#5C3820")
            self.assertEqual(style_dict["lighting"]["outer_glow_strength"], 0.0)

            harvested = harvest_svg_kit_to_styledna(
                svg_kit,
                style_dict,
                hybrid_portrait_png=case_dir / "asset_kit" / "avatar_island_girl.png",
            )
            self.assertEqual(StyleDNAV3(harvested).validate(), [])
            stamps = harvested["asset_kit"]["icon_stamps"]
            self.assertTrue(stamps["avatar_island_girl"]["path"].endswith("avatar_island_girl.png"))
            self.assertTrue(stamps["avatar_island_girl_vector"]["path"].endswith("avatar_island_girl_vector.svg"))
            self.assertTrue(stamps["icon_sun"]["path"].endswith("icon_sun.svg"))
            self.assertTrue(stamps["item_seed_sack"]["path"].endswith("item_seed_sack.svg"))
            self.assertIsNotNone(harvested["asset_kit"]["corner_tl"])

            # Verify Case 004 HUD spec integrity & every referenced asset path exists on disk
            hud_spec = json.loads((case_dir / "screens" / "01_cozy_island_hud" / "spec.json").read_text(encoding="utf-8"))
            self.assertEqual((hud_spec["canvas_width"], hud_spec["canvas_height"]), (1280, 720))

            def _walk_spec(nd: Dict[str, Any]):
                yield nd
                for ch in nd.get("children", []):
                    yield from _walk_spec(ch)
                for it in nd.get("items", []):
                    if isinstance(it, dict) and isinstance(it.get("node"), dict):
                        yield from _walk_spec(it["node"])

            hud_nodes = list(_walk_spec(hud_spec["root"]))
            self.assertTrue(
                any(n.get("type") == "anchor_overlay" for n in hud_nodes),
                f"Expected an anchor_overlay in Case 004 HUD spec, root was {hud_spec['root'].get('type')}",
            )
            for nd in hud_nodes:
                skin = nd.get("skin")
                if isinstance(skin, dict):
                    if skin.get("svg_template_path"):
                        self.assertTrue(Path(skin["svg_template_path"]).is_file(), f"Missing skin: {skin['svg_template_path']}")
                    for orn in skin.get("ornaments", []):
                        self.assertTrue(Path(orn["path"]).is_file(), f"Missing ornament: {orn['path']}")
                sk = nd.get("stamp_key")
                if sk:
                    self.assertIn(sk, stamps, f"Missing stamp_key `{sk}` in StyleDNA asset_kit")
                    self.assertTrue(Path(stamps[sk]["path"]).is_file(), f"Missing stamp file for `{sk}`")

            # Check core HUD landmarks remain intact
            prompt_nodes = [n for n in hud_nodes if n.get("id") == "hud_interact_prompt"]
            self.assertEqual(len(prompt_nodes), 1)

            dock_slots = [n for n in hud_nodes if str(n.get("id", "")).startswith("dock_")]
            self.assertEqual(len(dock_slots), 6)

            hb_slots = [n for n in hud_nodes if str(n.get("id", "")).startswith("hb_")]
            self.assertEqual(len(hb_slots), 9)

            quests = [
                n for n in hud_nodes
                if n.get("type") == "list_item" or str(n.get("id", "")).startswith("hud_quest_")
            ]
            self.assertGreaterEqual(len(quests), 2)

            # 6) CLI wrapper graceful error check (without executing craft-studio.exe)
            missing_bin = td_p / "nonexistent_craft_studio.exe"
            self.assertFalse(run_craft_svg_validate(icon_svgs[0], craft_studio_bin=missing_bin)["ok"])
            self.assertFalse(run_craft_svg_render(icon_svgs[0], td_p / "out.png", craft_studio_bin=missing_bin)["ok"])
            self.assertFalse(run_craft_svg_split(icon_svgs[0], td_p / "split", craft_studio_bin=missing_bin)["ok"])

    def test_craft_svg_cli_validate_live_contract(self) -> None:
        from design_engine.svg_pipeline import run_craft_svg_render, run_craft_svg_validate

        craft_bin = REPO_ROOT / "craft-studio" / "target" / "release" / "craft-studio.exe"
        if not craft_bin.is_file():
            craft_bin = REPO_ROOT / "craft-studio" / "target" / "debug" / "craft-studio.exe"
        if not craft_bin.is_file():
            self.skipTest("craft-studio.exe binary not built; skipping live CLI contract check")

        icon_svg = REPO_ROOT / "cases" / "004_cozy_island_life_ui" / "svg_kit" / "icons" / "icon_sun.svg"
        self.assertTrue(icon_svg.is_file(), f"Missing Case 004 test icon: {icon_svg}")

        # 1) Valid SVG passes `craft-studio svg validate --in <svg>` with zero errors
        res_ok = run_craft_svg_validate(icon_svg, craft_studio_bin=craft_bin)
        self.assertTrue(res_ok["ok"], f"craft-studio svg validate failed: {res_ok}")
        self.assertEqual(res_ok["returncode"], 0)
        self.assertIn("--in", res_ok["cmd"])
        self.assertNotIn("--max-bytes", res_ok["cmd"])
        self.assertIsInstance(res_ok["data"], dict)
        self.assertTrue(res_ok["data"]["valid"], f"Expected valid SVG report: {res_ok['data']}")

        # 2) Invalid SVG with <foreignObject> is flagged by Rust Safe Subset validator
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            bad_svg = td_p / "bad_foreign.svg"
            bad_svg.write_text(
                '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><foreignObject width="16" height="16"/></svg>',
                encoding="utf-8",
            )
            res_bad = run_craft_svg_validate(bad_svg, craft_studio_bin=craft_bin)
            self.assertEqual(
                res_bad["returncode"],
                1,
                f"Expected non-zero exit code for invalid SVG: {res_bad}",
            )
            self.assertIsInstance(res_bad["data"], dict)
            self.assertFalse(res_bad["data"]["valid"])
            issue_codes = {i.get("code") for i in res_bad["data"].get("issues", [])}
            self.assertIn("FORBIDDEN_FOREIGN_OBJECT", issue_codes)

            # 3) Verify `craft-studio svg render --in <svg> --out <png>` flag contract too
            out_png = td_p / "icon_sun.png"
            res_render = run_craft_svg_render(icon_svg, out_png, width=44, height=44, craft_studio_bin=craft_bin)
            self.assertTrue(res_render["ok"], f"craft-studio svg render failed: {res_render}")
            self.assertIn("--in", res_render["cmd"])
            self.assertTrue(out_png.is_file())
            with Image.open(out_png) as rendered:
                self.assertEqual(rendered.size, (44, 44))


if __name__ == "__main__":
    unittest.main()
