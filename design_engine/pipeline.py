"""End-to-End AgentUI Adaptive Design Decision Pipeline (Sections 2 & 10).

Orchestrates all 7 stages and writes the exact Section 10 standard output tree:
  <out_dir>/
    brief.normalized.json
    references/
      reference_evidence.json
      evidence_*.png
    design/
      style_dna.json
      ui_ir.json
      layout_candidates.json
      selected_ui.json
    assets/
      manifest.json
    preview/
      final.png
    qa/
      lint.json
      critic.json
      blind_compare_AB.png
      blind_compare_BA.png
      blind_mapping.json
      evidence.md
"""

from __future__ import annotations

import json
import os
import shutil
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple, Union

from .design_memory import DesignMemoryStore, style_dna_to_vector
from .input_normalizer import analyze_request
from .layout_search import compile_style, propose_layouts
from .models import DesignMemoryEntry, QAReport
from .quality_gate import (
    audit_candidate,
    build_blind_compare_boards,
    lint_and_compare,
    render_preview,
    repair_once,
)
from .reference_interpreter import analyze_references
from .ui_ir import build_ui_ir


def _write_json(path: Path, obj: Any) -> str:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, ensure_ascii=False, indent=2), encoding="utf-8")
    return str(path)


def _render_evidence_markdown(
    brief_dict: Dict[str, Any],
    ref_ev_dict: Dict[str, Any],
    style_dict: Dict[str, Any],
    ui_ir_dict: Dict[str, Any],
    qa_report: QAReport,
    final_preview: Optional[str],
    similar_cases: List[Dict[str, Any]],
) -> str:
    ref_mode_str = (
        "INFERRED (no reference image)"
        if ref_ev_dict["inferred"]
        else f"{len(ref_ev_dict['references_analyzed'])} reference(s) analyzed"
    )
    lines: List[str] = [
        f"# AgentUI Design Engine Evidence Report — {ui_ir_dict.get('title', 'UI Screen')}",
        "",
        "## 1. Task & Constraint Summary",
        f"- **Task**: `{brief_dict['task']}` | **Category**: `{brief_dict['screen_category']}` | **Project**: `{brief_dict['project_id']}`",
        f"- **Product Context**: {brief_dict['product_context']}",
        f"- **Viewport**: `{brief_dict['viewport']['width']}x{brief_dict['viewport']['height']}` (input: `{brief_dict['viewport']['input']}`)",
        f"- **Reference Mode**: `{ref_mode_str}`",
        f"- **Compiled Stroke Grammar**: `{style_dict['geometry']['stroke_grammar']}` | **Ornament**: `{style_dict['geometry']['ornament']}` | **Hero Crown**: `{style_dict['hierarchy']['hero_crown']}`",
        f"- **Visual Budget**: `{json.dumps(style_dict['hierarchy'].get('visual_budget', {}), ensure_ascii=False)}`",
        "",
    ]

    all_conflicts = list(brief_dict.get("conflicts", [])) + list(ref_ev_dict.get("conflicts_applied", []))
    if all_conflicts:
        lines.append("## 2. Resolved Priority Conflicts")
        for c in all_conflicts:
            lines.append(
                f"- **[Tier {c['priority_tier']}] `{c['dimension']}`**: {c['source_a']} vs {c['source_b']} -> **Winner**: `{c['winner']}` ({c['reason']})"
            )
        lines.append("")

    lines.extend([
        "## 3. Candidate Evaluation & Structural Distinctness",
        f"- **Selected Candidate**: `{qa_report.selected_candidate_id}` (variant #{qa_report.selected_variant_index}, degraded=`{qa_report.degraded}`)",
        f"- **Structural Distinctness Score**: `{qa_report.structural_distinctness_score:.3f}` (`structurally_distinct={qa_report.structurally_distinct}`)",
        f"- **Single-Shot Repair Performed**: `{qa_report.repair_performed}`",
        "",
        "| Candidate | Archetype | Hard Gates | Conservation | Geom Errs | WCAG Min | Weight Var | Open VP | Border Ink | Color EMD | Rank Score |",
        "|---|---|---|---|---|---|---|---|---|---|---|",
    ])
    for a in qa_report.candidate_audits:
        bi = f"{a.border_ink_ratio:.4f}" + (f" (Δ{a.border_ink_delta:.4f})" if a.border_ink_delta is not None else "")
        emd = f"{a.color_emd_to_reference:.4f}" if a.color_emd_to_reference is not None else "n/a"
        lines.append(
            f"| `{a.candidate_id}` | `{a.archetype}` | {'PASS' if a.passed_hard_gates else 'FAIL'} "
            f"| {a.content_conservation_pct:.1f}% | {a.hard_geometry_errors} | {a.wcag_min_ratio:.2f}:1 "
            f"| {a.visual_weight_variance:.3f} | {a.open_viewport_ratio:.2f} | {bi} | {emd} | {a.objective_rank_score:.1f} |"
        )
    lines.append("")

    if qa_report.repair_notes:
        lines.append("## 4. Repair Notes (Budget-Capped max_repairs=1)")
        for rn in qa_report.repair_notes:
            lines.append(f"- {rn}")
        lines.append("")

    lines.append("## 5. Visual Verification & Blind A/B Artifacts")
    lines.append(f"- **Final Preview PNG**: `{final_preview or 'NOT RENDERED (--no-render or craft-studio unavailable)'}`")
    if qa_report.blind_compare_artifacts.get("generated"):
        lines.append(f"- **Blind Compare AB**: `{qa_report.blind_compare_artifacts['blind_compare_AB']}`")
        lines.append(f"- **Blind Compare BA**: `{qa_report.blind_compare_artifacts['blind_compare_BA']}`")
        lines.append("- **Subjective Critic Status**: Awaiting independent Visual Critic 5-dimension evaluation (order-swap debiased).")
    else:
        lines.append(f"- **Blind Compare Boards**: Not generated ({qa_report.blind_compare_artifacts.get('reason', 'n/a')}).")
    lines.append("")

    if similar_cases:
        lines.append("## 6. Retrieved Design Memory Precedents")
        for sc in similar_cases:
            ent = sc["entry"]
            lines.append(f"- `{ent['entry_id']}` (score={sc['score']:.3f}, screen=`{ent['screen_type']}`, arch=`{ent['layout_archetype']}`)")
        lines.append("")

    lines.append("## 7. Honest Remaining Risks & Unverified Points")
    if qa_report.remaining_risks:
        for r in qa_report.remaining_risks:
            lines.append(f"- {r}")
    else:
        lines.append("- All Layer-1 deterministic and CV gates passed; subjective visual polish still benefits from independent Visual Critic / human A/B review.")

    return "\n".join(lines) + "\n"


def run_design_pipeline(
    request_data: Union[Dict[str, Any], str, Path],
    out_dir: Union[str, Path],
    *,
    craft_studio_bin: Optional[Union[str, Path]] = None,
    memory_path: Optional[Union[str, Path]] = None,
    render: bool = True,
    max_repairs: int = 1,
    save_to_memory: bool = False,
) -> Dict[str, Any]:
    """Execute the full 7-stage AgentUI Adaptive Design Engine pipeline."""
    out_path = Path(out_dir)
    ref_dir = out_path / "references"
    design_dir = out_path / "design"
    assets_dir = out_path / "assets"
    preview_dir = out_path / "preview"
    qa_dir = out_path / "qa"
    for d in (ref_dir, design_dir, assets_dir, preview_dir, qa_dir):
        d.mkdir(parents=True, exist_ok=True)

    # ------------------------------------------------------------------
    # Stage 1: Input Normalizer & 3-Signal Reference Classifier
    # ------------------------------------------------------------------
    brief = analyze_request(request_data)
    brief_path = _write_json(out_path / "brief.normalized.json", brief.to_dict())

    # Design Memory lookup (anti-drift isolated project profile + preference bias)
    memory = DesignMemoryStore(memory_path) if memory_path else DesignMemoryStore()
    proj_profile = memory.get_project_profile(
        brief.project_id,
        has_explicit_reference=bool(brief.references),
    )
    # Only use project profile as fallback when 0 explicit references are provided
    fallback_profile = proj_profile if (proj_profile and not brief.references) else None

    # ------------------------------------------------------------------
    # Stage 2: Reference Interpreter -> StyleDNA v3 + ReferenceEvidence
    # ------------------------------------------------------------------
    style_dna_v3, ref_evidence = analyze_references(
        brief,
        out_dir=out_path,
        project_profile=fallback_profile,
    )
    style_validation_errors = style_dna_v3.validate()
    ref_ev_path = _write_json(ref_dir / "reference_evidence.json", ref_evidence.to_dict())
    style_path = _write_json(design_dir / "style_dna.json", style_dna_v3.to_dict())

    similar_cases = memory.retrieve_similar(
        screen_type=brief.screen_category,
        style_vector=ref_evidence.style_vector(),
        reference_role=brief.references[0].role if brief.references else None,
        project_id=brief.project_id,
        top_k=3,
    )
    archetype_bias = memory.get_archetype_preference_bias(brief.screen_category, project_id=brief.project_id)

    # ------------------------------------------------------------------
    # Stage 3: Semantic UI-IR Builder
    # ------------------------------------------------------------------
    ui_ir = build_ui_ir(brief)
    ui_ir_path = _write_json(design_dir / "ui_ir.json", ui_ir.to_dict())

    # ------------------------------------------------------------------
    # Stage 4 & 5: Macro Layout Search (3 Distinct Candidates) & Style Compile
    # ------------------------------------------------------------------
    candidates = propose_layouts(
        ui_ir,
        style_dna_v3,
        brief.viewport,
        hard_constraints=brief.hard_constraints,
    )
    compiled_pairs: List[Tuple[Dict[str, Any], Dict[str, Any]]] = [
        compile_style(cand, style_dna_v3, component_library=brief.asset_kit)
        for cand in candidates
    ]

    # ------------------------------------------------------------------
    # Stage 6: Render Preview + Layer-1 Deterministic & CV Audit
    # ------------------------------------------------------------------
    render_results: List[Optional[Dict[str, Any]]] = []
    for idx, cand in enumerate(candidates):
        spec_d, style_d = compiled_pairs[idx]
        if render:
            cand_dir = preview_dir / f"candidate_{idx}"
            rres = render_preview(
                spec_d,
                style_d,
                cand_dir,
                stem=cand.candidate_id,
                craft_studio_bin=craft_studio_bin,
            )
            if rres.get("ok") and rres.get("preview_png"):
                shutil.copy2(rres["preview_png"], preview_dir / f"candidate_{idx}.png")
            render_results.append(rres)
        else:
            render_results.append(None)

    qa_report = lint_and_compare(
        candidates=candidates,
        compiled_pairs=compiled_pairs,
        render_results=render_results,
        ui_ir=ui_ir,
        brief=brief,
        ref_evidence=ref_evidence,
        qa_dir=qa_dir,
        archetype_bias=archetype_bias,
    )

    # Check if winning candidate has a localized severe issue -> single-shot repair_once!
    sel_idx = qa_report.selected_variant_index
    sel_cand = candidates[sel_idx]
    sel_spec, sel_style = compiled_pairs[sel_idx]
    sel_audit = next(a for a in qa_report.candidate_audits if a.variant_index == sel_idx)
    sel_render = render_results[sel_idx]

    has_severe = any(
        isinstance(iss, dict) and iss.get("severity") in ("hard", "severe")
        for iss in sel_audit.severe_localized_issues
    ) or (not sel_audit.wcag_all_passed) or sel_audit.office_form_warning

    if has_severe and max_repairs > 0:
        rep_spec, rep_style, rep_notes = repair_once(
            sel_spec,
            sel_style,
            sel_audit,
            brief,
            repair_count=0,
            max_repairs=max_repairs,
        )
        if rep_notes:
            qa_report.repair_performed = True
            qa_report.repair_notes = rep_notes
            sel_spec, sel_style = rep_spec, rep_style
            if render:
                rep_dir = preview_dir / f"candidate_{sel_idx}_repaired"
                sel_render = render_preview(
                    sel_spec,
                    sel_style,
                    rep_dir,
                    stem=f"{sel_cand.candidate_id}_repaired",
                    craft_studio_bin=craft_studio_bin,
                )
            re_audit = audit_candidate(
                sel_cand, sel_spec, sel_style, ui_ir, brief,
                ref_evidence=ref_evidence, render_result=sel_render,
            )
            qa_report.candidate_audits = [
                re_audit if a.variant_index == sel_idx else a
                for a in qa_report.candidate_audits
            ]
            qa_report.degraded = not re_audit.passed_hard_gates

    # ------------------------------------------------------------------
    # Stage 7: Export Section 10 Standard Artifacts
    # ------------------------------------------------------------------
    candidates_payload = {
        "selected_candidate_id": qa_report.selected_candidate_id,
        "selected_variant_index": qa_report.selected_variant_index,
        "structural_distinctness_score": qa_report.structural_distinctness_score,
        "structurally_distinct": qa_report.structurally_distinct,
        "pairwise_distinctness": qa_report.pairwise_distinctness,
        "candidates": [c.to_dict() for c in candidates],
    }
    candidates_path = _write_json(design_dir / "layout_candidates.json", candidates_payload)
    selected_ui_path = _write_json(design_dir / "selected_ui.json", sel_spec)
    # Also update final style_dna.json if repair refined it
    style_path = _write_json(design_dir / "style_dna.json", sel_style)

    final_preview_path: Optional[str] = None
    final_manifest_assets: Dict[str, Any] = {
        "editable_ui_spec": selected_ui_path,
        "style_dna": style_path,
        "ui_ir": ui_ir_path,
        "text_baked_into_images": False,
        "render_layers": [],
        "ui_bounds_json": None,
        "style_validation_errors": style_validation_errors,
    }
    if sel_render and sel_render.get("ok") and sel_render.get("preview_png"):
        dst_final = preview_dir / "final.png"
        shutil.copy2(sel_render["preview_png"], dst_final)
        final_preview_path = str(dst_final)
        if isinstance(sel_render.get("manifest"), dict):
            final_manifest_assets["render_layers"] = sel_render["manifest"].get("layer_pngs", [])
            final_manifest_assets["nine_slice_json"] = sel_render["manifest"].get("nine_slice_json")
            final_manifest_assets["photocraft_recipe_json"] = sel_render["manifest"].get("photocraft_recipe_json")
        final_manifest_assets["ui_bounds_json"] = sel_render.get("bounds_json")

    assets_manifest_path = _write_json(assets_dir / "manifest.json", final_manifest_assets)
    lint_path = _write_json(qa_dir / "lint.json", qa_report.to_dict())
    critic_path = _write_json(qa_dir / "critic.json", qa_report.critic_evaluation)

    evidence_md = _render_evidence_markdown(
        brief.to_dict(),
        ref_evidence.to_dict(),
        sel_style,
        ui_ir.to_dict(),
        qa_report,
        final_preview_path,
        similar_cases,
    )
    evidence_md_path = qa_dir / "evidence.md"
    evidence_md_path.write_text(evidence_md, encoding="utf-8")

    # Optional Design Memory persistence
    if save_to_memory:
        sel_audit_final = next(a for a in qa_report.candidate_audits if a.variant_index == sel_idx)
        entry = DesignMemoryEntry(
            entry_id="",
            project_id=brief.project_id,
            screen_type=brief.screen_category,
            reference_role=brief.references[0].role if brief.references else "inferred",
            reference_image=brief.references[0].image if brief.references else None,
            generated_preview=final_preview_path,
            design_brief_summary=f"{brief.product_context} ({ui_ir.title})",
            style_dna=sel_style,
            style_vector=style_dna_to_vector(sel_style),
            layout_archetype=sel_cand.archetype,
            component_variants=sorted(sel_cand.structural_signature.get("node_type_counts", {}).keys()),
            user_feedback=None,
            hard_constraints_passed=sel_audit_final.passed_hard_gates,
            exported_asset_version="v3",
        )
        memory.add_entry(entry, persist=True)

    return {
        "out_dir": str(out_path),
        "selected_candidate_id": qa_report.selected_candidate_id,
        "selected_archetype": sel_cand.archetype,
        "degraded": qa_report.degraded,
        "repair_performed": qa_report.repair_performed,
        "structural_distinctness_score": qa_report.structural_distinctness_score,
        "structurally_distinct": qa_report.structurally_distinct,
        "style_validation_errors": style_validation_errors,
        "artifacts": {
            "brief_normalized": brief_path,
            "reference_evidence": ref_ev_path,
            "style_dna": style_path,
            "ui_ir": ui_ir_path,
            "layout_candidates": candidates_path,
            "selected_ui": selected_ui_path,
            "assets_manifest": assets_manifest_path,
            "final_preview": final_preview_path,
            "qa_lint": lint_path,
            "qa_critic": critic_path,
            "qa_evidence_md": str(evidence_md_path),
            "blind_compare": qa_report.blind_compare_artifacts,
        },
    }
