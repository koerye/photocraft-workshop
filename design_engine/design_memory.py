"""Stage 7 / Section 9: Design Memory, Pairwise Preference Store & Anti-Drift Profiles.

JSON-backed Design Memory (`cases/design_memory.json`) integrated cleanly
(read-only) with `cases/index.json`:
- Stores `DesignMemoryEntry` records (`reference_image`, `generated_preview`,
  `screen_type`, `reference_role`, `style_dna`, `style_vector`, `layout_archetype`,
  `component_variants`, `user_feedback`, `hard_constraints_passed`).
- Stores `PairwisePreference` votes (`A`, `B`, `neither`) to gently bias layout
  archetype ranking within the matching `screen_type`.
- Stores per-project `ProjectStyleProfile` with strict **anti-drift isolation**
  (never contaminates project B with project A's style; single-task reference &
  explicit user constraints always override project defaults).
- `retrieve_similar(screen_type, style_vector, reference_role, project_id)` ranks
  cases by `screen_type + style_vector cosine similarity + role + feedback`.
"""

from __future__ import annotations

import datetime
import json
import math
import uuid
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from .color_utils import clamp, hex_to_rgb, relative_luminance, rgb_to_hsv_deg
from .models import DesignMemoryEntry, PairwisePreference, ProjectStyleProfile


DEFAULT_MEMORY_PATH = Path(r"e:\YYeGame\Github\PhotoCraft\cases\design_memory.json")
DEFAULT_CASES_INDEX_PATH = Path(r"e:\YYeGame\Github\PhotoCraft\cases\index.json")

_COMPATIBLE_SCREEN_FAMILIES: Dict[str, set] = {
    "inventory_skill": {"inventory_skill", "modal", "quest_journal"},
    "quest_journal": {"quest_journal", "modal", "inventory_skill"},
    "hud": {"hud"},
    "creative_workspace": {"creative_workspace", "dashboard"},
    "form_settings": {"form_settings", "modal"},
    "dashboard": {"dashboard", "creative_workspace"},
    "modal": {"modal", "inventory_skill", "quest_journal", "form_settings"},
}


def style_dna_to_vector(style_dna: Dict[str, Any]) -> List[float]:
    """Derive a normalized 8-D style feature vector directly from any StyleDNA dict."""
    pal = style_dna.get("palette", {})
    geom = style_dna.get("geometry", {})
    surf = style_dna.get("surface", {})
    hier = style_dna.get("hierarchy", {})
    vb = hier.get("visual_budget", {})

    bg_rgb = hex_to_rgb(str(pal.get("bg_primary", "#F5F5F5")))
    acc_rgb = hex_to_rgb(str(pal.get("accent_primary", "#3B82F6")))
    dark = 1.0 if relative_luminance(bg_rgb) < 0.35 else 0.0
    _, s_acc, _ = rgb_to_hsv_deg(acc_rgb)
    # Approximate warmth from R-B channel balance
    warmth = clamp((bg_rgb[0] - bg_rgb[2]) / 128.0, -1.0, 1.0)
    stroke_w = clamp(float(geom.get("ink_outline_width", 0.0)) / 5.0, 0.0, 1.2)
    rounded = clamp(float(geom.get("corner_radius", 12.0)) / 26.0, 0.0, 1.0)
    ws = 0.5 * (float(hier.get("target_whitespace_min", 0.16)) + float(hier.get("target_whitespace_max", 0.62)))
    orn = float(vb.get("ornament", 0.25 if geom.get("ornament", "none") != "none" else 0.0))
    grain = float(surf.get("grain_strength", 0.1))
    return [round(x, 4) for x in (dark, warmth, s_acc, stroke_w, rounded, ws, orn, grain)]


def _cosine_similarity(v1: List[float], v2: List[float]) -> float:
    if not v1 or not v2 or len(v1) != len(v2):
        return 0.0
    dot = sum(a * b for a, b in zip(v1, v2))
    n1 = math.sqrt(sum(a * a for a in v1))
    n2 = math.sqrt(sum(b * b for b in v2))
    if n1 < 1e-8 or n2 < 1e-8:
        return 0.0
    return clamp(dot / (n1 * n2), -1.0, 1.0)


def _now_iso() -> str:
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


class DesignMemoryStore:
    """Persistent JSON Design Memory with pairwise preference learning & project isolation."""

    def __init__(self, path: Optional[str | Path] = None) -> None:
        self.path = Path(path) if path else DEFAULT_MEMORY_PATH
        self.entries: List[DesignMemoryEntry] = []
        self.pairwise_preferences: List[PairwisePreference] = []
        self.project_profiles: Dict[str, ProjectStyleProfile] = {}
        self._load()

    def _load(self) -> None:
        if not self.path.is_file():
            return
        try:
            raw = json.loads(self.path.read_text(encoding="utf-8"))
        except Exception:
            return
        self.entries = [DesignMemoryEntry.from_dict(e) for e in raw.get("entries", [])]
        self.pairwise_preferences = [
            PairwisePreference(**p) for p in raw.get("pairwise_preferences", [])
        ]
        self.project_profiles = {
            pid: ProjectStyleProfile(**prof)
            for pid, prof in raw.get("project_profiles", {}).items()
        }

    def save(self) -> None:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        payload = {
            "schema_version": 1,
            "updated_at": _now_iso(),
            "entries": [e.to_dict() for e in self.entries],
            "pairwise_preferences": [p.to_dict() for p in self.pairwise_preferences],
            "project_profiles": {pid: prof.to_dict() for pid, prof in self.project_profiles.items()},
        }
        self.path.write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding="utf-8")

    def sync_from_cases_index(self, cases_index_path: Optional[str | Path] = None) -> int:
        """Read-only import of existing `game_ui` cases from `cases/index.json` into Design Memory."""
        idx_path = Path(cases_index_path) if cases_index_path else DEFAULT_CASES_INDEX_PATH
        if not idx_path.is_file():
            return 0
        try:
            data = json.loads(idx_path.read_text(encoding="utf-8"))
        except Exception:
            return 0

        root_dir = Path(data.get("root_dir", idx_path.parent))
        existing_ids = {e.entry_id for e in self.entries}
        added = 0

        for case in data.get("cases", []):
            if case.get("category") != "game_ui":
                continue
            cid = f"case_{case['id']}"
            if cid in existing_ids:
                continue

            # Locate StyleDNA JSON among editable_sources
            style_dna: Dict[str, Any] = {}
            for src in case.get("editable_sources", []):
                if "style.json" in str(src).lower():
                    cand_p = root_dir.parent / src if not Path(src).is_absolute() else Path(src)
                    if cand_p.is_file():
                        try:
                            style_dna = json.loads(cand_p.read_text(encoding="utf-8"))
                            break
                        except Exception:
                            pass

            title_low = str(case.get("title", "")).lower()
            screen_type = "hud" if "hud" in title_low else "modal"
            arch = "EdgeAnchoredHUD" if screen_type == "hud" else "ModalDialog"
            ref_rel = case.get("reference")
            prev_rel = case.get("primary_preview")
            ref_abs = str(root_dir.parent / ref_rel) if ref_rel else None
            prev_abs = str(root_dir.parent / prev_rel) if prev_rel else None

            entry = DesignMemoryEntry(
                entry_id=cid,
                project_id=str(case["id"]),
                screen_type=screen_type,
                reference_role="style",
                reference_image=ref_abs,
                generated_preview=prev_abs,
                design_brief_summary=str(case.get("title", cid)),
                style_dna=style_dna,
                style_vector=style_dna_to_vector(style_dna) if style_dna else [0.0] * 8,
                layout_archetype=arch,
                component_variants=["panel", "button", "icon_slot", "hero_stage"],
                user_feedback={"liked": True, "reason": "Verified archived case from cases/index.json"},
                hard_constraints_passed=bool(case.get("metrics", {}).get("wcag_all_passed", True)),
                exported_asset_version="archived_v1",
                created_at=str(case.get("created_at", _now_iso())),
            )
            self.entries.append(entry)
            existing_ids.add(cid)
            added += 1

        if added > 0:
            self.save()
        return added

    def add_entry(self, entry: DesignMemoryEntry, persist: bool = True) -> DesignMemoryEntry:
        if not entry.entry_id:
            entry.entry_id = f"mem_{uuid.uuid4().hex[:10]}"
        if not entry.created_at:
            entry.created_at = _now_iso()
        if not entry.style_vector and entry.style_dna:
            entry.style_vector = style_dna_to_vector(entry.style_dna)
        self.entries = [e for e in self.entries if e.entry_id != entry.entry_id]
        self.entries.append(entry)
        if persist:
            self.save()
        return entry

    def upsert_project_profile(
        self,
        project_id: str,
        style_dna: Dict[str, Any],
        preferred_archetype: Optional[Tuple[str, str]] = None,
        persist: bool = True,
    ) -> ProjectStyleProfile:
        """Update the isolated style profile for `project_id` (anti-drift scoped)."""
        prof = self.project_profiles.get(project_id)
        if prof is None:
            prof = ProjectStyleProfile(
                project_id=project_id,
                style_dna=style_dna,
                preferred_archetypes={},
                preferred_visual_budget=dict(style_dna.get("hierarchy", {}).get("visual_budget", {})),
                locked_palette_tokens={
                    k: style_dna.get("palette", {}).get(k, "")
                    for k in ("bg_primary", "accent_primary", "accent_secondary", "text_primary")
                    if k in style_dna.get("palette", {})
                },
                updated_at=_now_iso(),
            )
        else:
            prof.style_dna = style_dna
            prof.preferred_visual_budget = dict(style_dna.get("hierarchy", {}).get("visual_budget", {}))
            prof.updated_at = _now_iso()
        if preferred_archetype:
            screen_type, arch = preferred_archetype
            prof.preferred_archetypes[screen_type] = arch
        self.project_profiles[project_id] = prof
        if persist:
            self.save()
        return prof

    def get_project_profile(
        self,
        project_id: str,
        *,
        has_explicit_reference: bool = False,
    ) -> Optional[Dict[str, Any]]:
        """Strict anti-drift lookup: ONLY returns profile for exact `project_id`."""
        prof = self.project_profiles.get(project_id)
        if prof is None:
            return None
        d = prof.to_dict()
        d["overridden_by_task_reference"] = bool(has_explicit_reference)
        return d

    def record_pairwise_preference(
        self,
        project_id: str,
        screen_type: str,
        candidate_a_archetype: str,
        candidate_b_archetype: str,
        choice: str,
        reason: str = "",
        dimension_notes: Optional[Dict[str, str]] = None,
        persist: bool = True,
    ) -> PairwisePreference:
        c = choice.strip().upper()
        if c not in ("A", "B"):
            c = "neither"
        pref = PairwisePreference(
            pref_id=f"pref_{uuid.uuid4().hex[:10]}",
            project_id=project_id,
            screen_type=screen_type,
            candidate_a_archetype=candidate_a_archetype,
            candidate_b_archetype=candidate_b_archetype,
            choice=c,
            reason=reason,
            dimension_notes=dict(dimension_notes or {}),
            created_at=_now_iso(),
        )
        self.pairwise_preferences.append(pref)
        if persist:
            self.save()
        return pref

    def get_archetype_preference_bias(
        self,
        screen_type: str,
        project_id: Optional[str] = None,
    ) -> Dict[str, float]:
        """Compute normalized win-rate preference bias in [-1, 1] per layout archetype."""
        wins: Dict[str, float] = {}
        totals: Dict[str, float] = {}
        for p in self.pairwise_preferences:
            if p.screen_type != screen_type:
                continue
            if p.choice == "neither":
                continue
            w = 1.5 if (project_id and p.project_id == project_id) else 0.7
            winner = p.candidate_a_archetype if p.choice == "A" else p.candidate_b_archetype
            loser = p.candidate_b_archetype if p.choice == "A" else p.candidate_a_archetype
            wins[winner] = wins.get(winner, 0.0) + w
            totals[winner] = totals.get(winner, 0.0) + w
            totals[loser] = totals.get(loser, 0.0) + w

        bias: Dict[str, float] = {}
        for arch, tot in totals.items():
            if tot > 0:
                rate = wins.get(arch, 0.0) / tot  # 0..1
                bias[arch] = round((rate - 0.5) * 2.0, 3)  # -1..1
        return bias

    def retrieve_similar(
        self,
        screen_type: str,
        style_vector: Optional[List[float]] = None,
        reference_role: Optional[str] = None,
        project_id: Optional[str] = None,
        top_k: int = 3,
    ) -> List[Dict[str, Any]]:
        """Retrieve top-K similar cases by `screen_type + style_vector + role` (Section 9.1)."""
        compat = _COMPATIBLE_SCREEN_FAMILIES.get(screen_type, {screen_type})
        scored: List[Tuple[float, DesignMemoryEntry, Dict[str, float]]] = []

        for entry in self.entries:
            # 1) Screen type similarity (0.40)
            if entry.screen_type == screen_type:
                s_screen = 1.0
            elif entry.screen_type in compat:
                s_screen = 0.40
            else:
                s_screen = 0.0

            # 2) Style vector cosine similarity (0.35)
            if style_vector and entry.style_vector and len(style_vector) == len(entry.style_vector):
                cos = _cosine_similarity(style_vector, entry.style_vector)
                s_style = 0.5 * (cos + 1.0)
            else:
                s_style = 0.5

            # 3) Reference role match (0.10)
            s_role = 1.0 if (not reference_role or entry.reference_role == reference_role) else 0.3

            # 4) Project affinity (0.10) — gentle boost without leaking unrelated projects when score is low
            s_proj = 1.0 if (project_id and entry.project_id == project_id) else 0.0

            # 5) Quality & user feedback signal (0.05)
            liked = isinstance(entry.user_feedback, dict) and entry.user_feedback.get("liked") is True
            disliked = isinstance(entry.user_feedback, dict) and entry.user_feedback.get("liked") is False
            s_fb = 0.0 if disliked else (1.0 if (liked and entry.hard_constraints_passed) else 0.5)

            total = 0.40 * s_screen + 0.35 * s_style + 0.10 * s_role + 0.10 * s_proj + 0.05 * s_fb
            if disliked:
                total *= 0.4
            scored.append((
                round(total, 4),
                entry,
                {
                    "screen_match": round(s_screen, 3),
                    "style_cosine": round(s_style, 3),
                    "role_match": round(s_role, 3),
                    "project_match": round(s_proj, 3),
                },
            ))

        scored.sort(key=lambda t: t[0], reverse=True)
        return [
            {
                "score": sc,
                "breakdown": bd,
                "entry": ent.to_dict(),
            }
            for sc, ent, bd in scored[: max(1, top_k)]
        ]
