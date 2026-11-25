"""CLI entry point for the AgentUI Adaptive Design Engine (`python -m design_engine`)."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import List, Optional

from .design_memory import DesignMemoryStore
from .input_normalizer import analyze_request
from .layout_search import compile_style, propose_layouts
from .models import LayoutCandidateSpec, ReferenceEvidence, UIIR, ViewportSpec, VisualBudget
from .pipeline import run_design_pipeline
from .quality_gate import (
    DEFAULT_CRAFT_STUDIO_BIN,
    audit_candidate,
    build_blind_compare_boards,
    compute_structural_distinctness,
)
from .reference_interpreter import analyze_references
from .ui_ir import build_ui_ir, verify_content_conservation


def _print_json(obj: object) -> None:
    print(json.dumps(obj, ensure_ascii=False, indent=2))


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        prog="python -m design_engine",
        description="AgentUI Adaptive Aesthetic & Reference-Driven Design Engine CLI",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    # 1) Full end-to-end pipeline
    p_run = sub.add_parser("run", help="Run full 7-stage adaptive design pipeline")
    p_run.add_argument("--brief", required=True, help="Path to raw brief JSON")
    p_run.add_argument("--out-dir", required=True, help="Output project directory")
    p_run.add_argument(
        "--craft-studio",
        default=str(DEFAULT_CRAFT_STUDIO_BIN),
        help="Path to craft-studio.exe binary",
    )
    p_run.add_argument("--memory", default=None, help="Path to design_memory.json")
    p_run.add_argument("--no-render", action="store_true", help="Skip calling craft-studio.exe")
    p_run.add_argument("--max-repairs", type=int, default=1, help="Max repair passes (default 1)")
    p_run.add_argument("--save-memory", action="store_true", help="Save run into design memory")

    # 2) Stage 1: analyze-brief
    p_brief = sub.add_parser("analyze-brief", help="Normalize request & classify reference roles")
    p_brief.add_argument("--brief", required=True, help="Path to raw brief JSON")
    p_brief.add_argument("--out", default=None, help="Optional output path")

    # 3) Stage 2: analyze-refs
    p_refs = sub.add_parser("analyze-refs", help="Extract StyleDNA v3 + ReferenceEvidence from references")
    p_refs.add_argument("--brief", required=True, help="Path to raw brief JSON")
    p_refs.add_argument("--out-dir", required=True, help="Output directory for style_dna.json & evidence crops")

    # 4) Stage 3-5: propose layouts
    p_prop = sub.add_parser("propose", help="Build UI-IR and propose 3 structurally distinct UISpec v2 candidates")
    p_prop.add_argument("--brief", required=True, help="Path to raw brief JSON")
    p_prop.add_argument("--out-dir", required=True, help="Output directory")

    # 5) Stage 6: audit single spec/preview
    p_aud = sub.add_parser("audit", help="Run Layer-1 deterministic & CV audit on a UISpec + optional preview PNG")
    p_aud.add_argument("--brief", required=True, help="Path to raw brief JSON")
    p_aud.add_argument("--ir", required=True, help="Path to ui_ir.json")
    p_aud.add_argument("--spec", required=True, help="Path to UISpec v2 JSON")
    p_aud.add_argument("--style", required=True, help="Path to StyleDNA v3 JSON")
    p_aud.add_argument("--preview", default=None, help="Optional rendered preview PNG")
    p_aud.add_argument("--bounds", default=None, help="Optional ui_bounds.json")
    p_aud.add_argument("--evidence", default=None, help="Optional reference_evidence.json")

    # 6) Blind A/B board builder
    p_cmp = sub.add_parser("compare-board", help="Generate anonymized Blind A/B and B/A comparison PNGs")
    p_cmp.add_argument("--cand-a", required=True, help="Path to Candidate A PNG")
    p_cmp.add_argument("--cand-b", required=True, help="Path to Candidate B PNG")
    p_cmp.add_argument("--id-a", default="candidate_a")
    p_cmp.add_argument("--id-b", default="candidate_b")
    p_cmp.add_argument("--ref", default=None, help="Optional reference PNG/JPG")
    p_cmp.add_argument("--out-dir", required=True, help="Output QA directory")

    # 7) Design Memory CLI
    p_msync = sub.add_parser("memory-sync", help="Sync existing game_ui cases from cases/index.json into Design Memory")
    p_msync.add_argument("--memory", default=None)
    p_msync.add_argument("--cases-index", default=None)

    p_mquery = sub.add_parser("memory-query", help="Retrieve similar cases from Design Memory")
    p_mquery.add_argument("--screen-type", required=True)
    p_mquery.add_argument("--role", default=None)
    p_mquery.add_argument("--project-id", default=None)
    p_mquery.add_argument("--top-k", type=int, default=3)
    p_mquery.add_argument("--memory", default=None)

    p_mpref = sub.add_parser("memory-pref", help="Record a pairwise A/B user preference")
    p_mpref.add_argument("--project-id", required=True)
    p_mpref.add_argument("--screen-type", required=True)
    p_mpref.add_argument("--arch-a", required=True)
    p_mpref.add_argument("--arch-b", required=True)
    p_mpref.add_argument("--choice", required=True, choices=["A", "B", "neither"])
    p_mpref.add_argument("--reason", default="")
    p_mpref.add_argument("--memory", default=None)

    args = parser.parse_args(argv)

    if args.command == "run":
        res = run_design_pipeline(
            args.brief,
            args.out_dir,
            craft_studio_bin=args.craft_studio,
            memory_path=args.memory,
            render=not args.no_render,
            max_repairs=args.max_repairs,
            save_to_memory=args.save_memory,
        )
        _print_json(res)
        return 0

    if args.command == "analyze-brief":
        nb = analyze_request(args.brief)
        payload = nb.to_dict()
        if args.out:
            Path(args.out).parent.mkdir(parents=True, exist_ok=True)
            Path(args.out).write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")
        _print_json(payload)
        return 0

    if args.command == "analyze-refs":
        nb = analyze_request(args.brief)
        out_p = Path(args.out_dir)
        out_p.mkdir(parents=True, exist_ok=True)
        style_v3, ev = analyze_references(nb, out_dir=out_p)
        (out_p / "style_dna.json").write_text(json.dumps(style_v3.to_dict(), ensure_ascii=False, indent=2), encoding="utf-8")
        (out_p / "reference_evidence.json").write_text(json.dumps(ev.to_dict(), ensure_ascii=False, indent=2), encoding="utf-8")
        _print_json({
            "style_dna_path": str(out_p / "style_dna.json"),
            "reference_evidence_path": str(out_p / "reference_evidence.json"),
            "inferred": ev.inferred,
            "stroke_grammar": style_v3.data["geometry"]["stroke_grammar"],
            "validation_errors": style_v3.validate(),
        })
        return 0

    if args.command == "propose":
        nb = analyze_request(args.brief)
        out_p = Path(args.out_dir)
        out_p.mkdir(parents=True, exist_ok=True)
        style_v3, _ = analyze_references(nb, out_dir=out_p)
        ir = build_ui_ir(nb)
        cands = propose_layouts(ir, style_v3, nb.viewport, hard_constraints=nb.hard_constraints)
        dist = compute_structural_distinctness(cands)
        (out_p / "ui_ir.json").write_text(json.dumps(ir.to_dict(), ensure_ascii=False, indent=2), encoding="utf-8")
        (out_p / "style_dna.json").write_text(json.dumps(style_v3.to_dict(), ensure_ascii=False, indent=2), encoding="utf-8")
        for idx, c in enumerate(cands):
            sp, st = compile_style(c, style_v3, component_library=nb.asset_kit)
            (out_p / f"candidate_{idx}_spec.json").write_text(json.dumps(sp, ensure_ascii=False, indent=2), encoding="utf-8")
            (out_p / f"candidate_{idx}_style.json").write_text(json.dumps(st, ensure_ascii=False, indent=2), encoding="utf-8")
        _print_json({
            "screen_category": ir.screen_category,
            "candidate_count": len(cands),
            "structural_distinctness": dist,
            "conservation": [
                {
                    "candidate_id": c.candidate_id,
                    "archetype": c.archetype,
                    "conservation_pct": c.conservation_report.conservation_pct if c.conservation_report else 0.0,
                }
                for c in cands
            ],
        })
        return 0

    if args.command == "audit":
        nb = analyze_request(args.brief)
        ir = UIIR.from_dict(json.loads(Path(args.ir).read_text(encoding="utf-8")))
        spec_d = json.loads(Path(args.spec).read_text(encoding="utf-8"))
        style_d = json.loads(Path(args.style).read_text(encoding="utf-8"))
        ref_ev = None
        if args.evidence and Path(args.evidence).is_file():
            ev_raw = json.loads(Path(args.evidence).read_text(encoding="utf-8"))
            ref_ev = ReferenceEvidence(inferred=bool(ev_raw.get("inferred", False)), raw_metrics=ev_raw.get("raw_metrics", {}))
        cand_stub = LayoutCandidateSpec(
            candidate_id="audit_target",
            variant_index=0,
            archetype="ModalDialog",
            strategy_name="audited",
            rationale="",
            macro_zones=[],
            focal_zone="",
            secondary_disclosure="",
            visual_budget=VisualBudget.from_dict(style_d.get("hierarchy", {}).get("visual_budget")),
            ui_spec=spec_d,
        )
        rres = {"preview_png": args.preview, "bounds_json": args.bounds, "lint_report": None}
        aud = audit_candidate(cand_stub, spec_d, style_d, ir, nb, ref_evidence=ref_ev, render_result=rres)
        _print_json(aud.to_dict())
        return 0

    if args.command == "compare-board":
        res = build_blind_compare_boards(
            args.id_a, args.cand_a, args.id_b, args.cand_b, Path(args.out_dir), reference_png=args.ref
        )
        _print_json(res)
        return 0

    if args.command == "memory-sync":
        mem = DesignMemoryStore(args.memory)
        n = mem.sync_from_cases_index(args.cases_index)
        _print_json({"synced_new_cases": n, "total_entries": len(mem.entries), "memory_path": str(mem.path)})
        return 0

    if args.command == "memory-query":
        mem = DesignMemoryStore(args.memory)
        hits = mem.retrieve_similar(
            screen_type=args.screen_type,
            reference_role=args.role,
            project_id=args.project_id,
            top_k=args.top_k,
        )
        _print_json({"hits": hits})
        return 0

    if args.command == "memory-pref":
        mem = DesignMemoryStore(args.memory)
        pref = mem.record_pairwise_preference(
            project_id=args.project_id,
            screen_type=args.screen_type,
            candidate_a_archetype=args.arch_a,
            candidate_b_archetype=args.arch_b,
            choice=args.choice,
            reason=args.reason,
        )
        _print_json(pref.to_dict())
        return 0

    return 1


if __name__ == "__main__":
    raise SystemExit(main())
