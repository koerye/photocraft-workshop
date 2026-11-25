"""Core data models & JSON contracts for the AgentUI Adaptive Design Engine.

Implements the 8 canonical interfaces from the architecture specification:
1. NormalizedBrief (Section 3)
2. ReferenceEvidence (Section 4)
3. StyleDNAV3 wrapper (Section 4 & craft-ui-composer v3 contract)
4. UIIR & UIIRNode (Section 5)
5. LayoutCandidateSpec & VisualBudget (Section 6)
6. ConservationReport & QAReport (Sections 5 & 8)
7. DesignMemoryEntry, PairwisePreference, ProjectStyleProfile (Section 9)
"""

from __future__ import annotations

from dataclasses import asdict, dataclass, field
from typing import Any, Dict, List, Optional


# ---------------------------------------------------------------------------
# Valid enumerations matching the Shared JSON Contract with craft-ui-composer
# ---------------------------------------------------------------------------

VALID_TASKS = {
    "create_ui",
    "redesign_ui",
    "reference_transfer",
    "extract_elements",
    "partial_edit",
}

VALID_REFERENCE_ROLES = {"style", "layout", "component", "exact", "auto"}

VALID_SCREEN_CATEGORIES = {
    "hud",
    "modal",
    "inventory_skill",
    "quest_journal",
    "dashboard",
    "form_settings",
    "creative_workspace",
}

VALID_STROKE_GRAMMARS = {
    "default",
    "none",
    "hairline",
    "comic_wobble",
    "double_ink_halo",
    "ink_brush",
    "neon",
}

VALID_PANEL_STYLES = {
    "elevated",
    "recessed",
    "section_card",
    "hero_banner",
    "frameless",
    "hairline",
    "floating_pill",
    "speech_bubble",
    "toolbar_strip",
}

VALID_MACRO_ARCHETYPES = {
    "ModalDialog",
    "SplitInspector",
    "EdgeAnchoredHUD",
    "DockWorkspace",
    "ScrollForm",
    "CardDeck",
}

VALID_ANCHORS = {
    "top_left",
    "top_center",
    "top_right",
    "center_left",
    "center",
    "center_right",
    "bottom_left",
    "bottom_center",
    "bottom_right",
}


# ---------------------------------------------------------------------------
# 1. Input Normalizer Models (Section 3)
# ---------------------------------------------------------------------------


@dataclass
class SafeArea:
    top: float = 16.0
    right: float = 16.0
    bottom: float = 16.0
    left: float = 16.0

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, d: Dict[str, Any] | None) -> "SafeArea":
        if not d:
            return cls()
        return cls(
            top=float(d.get("top", 16.0)),
            right=float(d.get("right", 16.0)),
            bottom=float(d.get("bottom", 16.0)),
            left=float(d.get("left", 16.0)),
        )


@dataclass
class ViewportSpec:
    width: int = 1600
    height: int = 900
    scale: float = 1.0
    input_mode: str = "keyboard_mouse"  # keyboard_mouse | touch | gamepad
    safe_area: SafeArea = field(default_factory=SafeArea)

    @property
    def aspect_ratio(self) -> float:
        return self.width / max(1, self.height)

    @property
    def is_compact(self) -> bool:
        return self.width <= 1024 or self.height <= 740

    @property
    def min_hit_target(self) -> float:
        return 48.0 if self.input_mode == "touch" else 36.0

    def to_dict(self) -> Dict[str, Any]:
        return {
            "width": self.width,
            "height": self.height,
            "scale": self.scale,
            "input": self.input_mode,
            "safe_area": self.safe_area.to_dict(),
        }

    @classmethod
    def from_dict(cls, d: Dict[str, Any] | None) -> "ViewportSpec":
        if not d:
            return cls()
        return cls(
            width=int(d.get("width", 1600)),
            height=int(d.get("height", 900)),
            scale=float(d.get("scale", d.get("dpi_scale", 1.0))),
            input_mode=str(d.get("input", d.get("input_mode", "keyboard_mouse"))),
            safe_area=SafeArea.from_dict(d.get("safe_area")),
        )


@dataclass
class ReferenceInput:
    image: str
    role: str = "style"  # style | layout | component | exact
    weight: float = 1.0
    role_inferred: bool = False
    role_confidence: float = 1.0
    role_reasons: List[str] = field(default_factory=list)
    component_targets: List[str] = field(default_factory=list)
    note: str = ""

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, d: Dict[str, Any]) -> "ReferenceInput":
        return cls(
            image=str(d.get("image", "")),
            role=str(d.get("role", "auto")),
            weight=float(d.get("weight", 1.0)),
            role_inferred=bool(d.get("role_inferred", False)),
            role_confidence=float(d.get("role_confidence", 1.0)),
            role_reasons=list(d.get("role_reasons", [])),
            component_targets=list(d.get("component_targets", [])),
            note=str(d.get("note", "")),
        )


@dataclass
class ConflictResolution:
    dimension: str
    source_a: str
    source_b: str
    winner: str
    priority_tier: int
    reason: str
    applied_override: Dict[str, Any] = field(default_factory=dict)

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)


@dataclass
class NormalizedBrief:
    task: str
    product_context: str
    screen_category: str
    viewport: ViewportSpec
    source_ui: Optional[str] = None
    references: List[ReferenceInput] = field(default_factory=list)
    requirements: List[str] = field(default_factory=list)
    forbidden: List[str] = field(default_factory=list)
    content_items: List[Dict[str, Any]] = field(default_factory=list)
    output: List[str] = field(
        default_factory=lambda: ["preview_png", "ui_tree_json", "layered_assets", "qa_report"]
    )
    project_id: str = "default_project"
    seed: int = 2026
    hard_constraints: Dict[str, Any] = field(default_factory=dict)
    soft_goals: List[str] = field(default_factory=list)
    conflicts: List[ConflictResolution] = field(default_factory=list)
    inferred_fields: List[str] = field(default_factory=list)
    asset_kit: Optional[Dict[str, Any]] = None
    title: Optional[str] = None
    subtitle: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "task": self.task,
            "product_context": self.product_context,
            "screen_category": self.screen_category,
            "title": self.title,
            "subtitle": self.subtitle,
            "viewport": self.viewport.to_dict(),
            "source_ui": self.source_ui,
            "references": [r.to_dict() for r in self.references],
            "requirements": list(self.requirements),
            "forbidden": list(self.forbidden),
            "content_items": list(self.content_items),
            "output": list(self.output),
            "project_id": self.project_id,
            "seed": self.seed,
            "hard_constraints": dict(self.hard_constraints),
            "soft_goals": list(self.soft_goals),
            "conflicts": [c.to_dict() for c in self.conflicts],
            "inferred_fields": list(self.inferred_fields),
            "asset_kit": self.asset_kit,
        }


# ---------------------------------------------------------------------------
# 2. Reference Interpreter & StyleDNA v3 Models (Section 4)
# ---------------------------------------------------------------------------


@dataclass
class EvidenceRegion:
    image: str
    bbox_norm: List[float]  # [x, y, w, h] in 0..1
    crop_path: Optional[str] = None
    description: str = ""

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)


@dataclass
class EvidenceDimension:
    dimension: str
    value: Any
    confidence: float
    evidence_regions: List[EvidenceRegion] = field(default_factory=list)
    inferred: bool = False
    source_role: str = "style"

    def to_dict(self) -> Dict[str, Any]:
        return {
            "dimension": self.dimension,
            "value": self.value,
            "confidence": round(float(self.confidence), 4),
            "evidence_regions": [r.to_dict() for r in self.evidence_regions],
            "inferred": self.inferred,
            "source_role": self.source_role,
        }


@dataclass
class ReferenceEvidence:
    references_analyzed: List[Dict[str, Any]] = field(default_factory=list)
    inferred: bool = False
    dimensions: Dict[str, EvidenceDimension] = field(default_factory=dict)
    raw_metrics: Dict[str, Any] = field(default_factory=dict)
    conflicts_applied: List[ConflictResolution] = field(default_factory=list)
    warnings: List[str] = field(default_factory=list)

    def style_vector(self) -> List[float]:
        """Fixed-length numeric feature vector for Design Memory similarity search."""
        m = self.raw_metrics
        return [
            1.0 if m.get("dark_polarity", False) else 0.0,
            float(m.get("warmth_index", 0.0)),
            float(m.get("saturation_spread", 0.3)),
            float(m.get("stroke_weight_ratio", 0.0)) * 50.0,
            float(m.get("corner_roundedness", 0.4)),
            float(m.get("whitespace_ratio", 0.4)),
            float(m.get("ornament_energy", 0.15)),
            float(m.get("grain_strength", 0.1)),
        ]

    def to_dict(self) -> Dict[str, Any]:
        return {
            "references_analyzed": self.references_analyzed,
            "inferred": self.inferred,
            "dimensions": {k: v.to_dict() for k, v in self.dimensions.items()},
            "raw_metrics": self.raw_metrics,
            "style_vector": [round(x, 4) for x in self.style_vector()],
            "conflicts_applied": [c.to_dict() for c in self.conflicts_applied],
            "warnings": self.warnings,
        }


@dataclass
class VisualBudget:
    emphasis: float = 0.65
    ornament: float = 0.25
    boundary: float = 0.35
    density: float = 0.55
    allow_borderless_subpanels: bool = True
    outer_halo_color: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "emphasis": round(float(self.emphasis), 3),
            "ornament": round(float(self.ornament), 3),
            "boundary": round(float(self.boundary), 3),
            "density": round(float(self.density), 3),
            "allow_borderless_subpanels": bool(self.allow_borderless_subpanels),
            "outer_halo_color": self.outer_halo_color,
        }

    @classmethod
    def from_dict(cls, d: Dict[str, Any] | None) -> "VisualBudget":
        if not d:
            return cls()
        return cls(
            emphasis=float(d.get("emphasis", 0.65)),
            ornament=float(d.get("ornament", 0.25)),
            boundary=float(d.get("boundary", 0.35)),
            density=float(d.get("density", 0.55)),
            allow_borderless_subpanels=bool(d.get("allow_borderless_subpanels", True)),
            outer_halo_color=d.get("outer_halo_color"),
        )


@dataclass
class StyleDNAV3:
    """Wrapper around the exact `craft-ui-composer` StyleDNA v3 JSON structure."""

    data: Dict[str, Any]

    def validate(self) -> List[str]:
        """Validate all invariants enforced by Rust `StyleDNA::validate()` + v3 contract."""
        errors: List[str] = []
        d = self.data
        if not str(d.get("name", "")).strip():
            errors.append("name must not be empty")
        geom = d.get("geometry", {})
        if float(geom.get("corner_radius", -1)) < 0:
            errors.append("geometry.corner_radius must be >= 0")
        if float(geom.get("outer_border_width", -1)) < 0:
            errors.append("geometry.outer_border_width must be >= 0")
        if float(geom.get("ink_outline_width", -1)) < 0:
            errors.append("geometry.ink_outline_width must be >= 0")
        sg = geom.get("stroke_grammar", "default")
        if sg not in VALID_STROKE_GRAMMARS:
            errors.append(f"geometry.stroke_grammar `{sg}` invalid")
        light = d.get("lighting", {})
        if float(light.get("bevel_width", -1)) < 0:
            errors.append("lighting.bevel_width must be >= 0")
        met = float(light.get("metallic", -1))
        if not (0.0 <= met <= 1.0):
            errors.append("lighting.metallic must be in [0.0, 1.0]")
        rgh = float(light.get("roughness", -1))
        if not (0.02 <= rgh <= 1.0):
            errors.append("lighting.roughness must be in [0.02, 1.0]")
        typo = d.get("typography", {})
        for k in ("title_size", "body_size", "label_size"):
            if float(typo.get(k, 0)) <= 4.0:
                errors.append(f"typography.{k} must be > 4.0")
        pal = d.get("palette", {})
        required_palette = (
            "bg_primary",
            "bg_secondary",
            "surface_elevated",
            "frame_outer",
            "frame_inner",
            "frame_highlight",
            "accent_primary",
            "accent_secondary",
            "accent_glow",
            "text_primary",
            "text_secondary",
            "text_disabled",
            "shadow_color",
            "danger",
            "success",
        )
        for pk in required_palette:
            if pk not in pal or not str(pal[pk]).startswith("#"):
                errors.append(f"palette.{pk} missing or invalid hex")
        return errors

    def to_dict(self) -> Dict[str, Any]:
        return self.data


# ---------------------------------------------------------------------------
# 3. Semantic UI-IR Models (Section 5)
# ---------------------------------------------------------------------------


@dataclass
class UIIRNode:
    id: str
    semantic_role: str
    content: str
    data_binding: Optional[str] = None
    required: bool = True
    importance: float = 0.5  # 0..1
    frequency: str = "medium"  # high | medium | low | passive
    state: str = "normal"  # normal | active | selected | disabled | warning | error | completed | locked
    interactions: List[str] = field(default_factory=list)
    preferred_group: str = "main"
    dependencies: List[str] = field(default_factory=list)
    minimum_size: List[float] = field(default_factory=lambda: [80.0, 32.0])
    flexibility: str = "flexible"  # fixed | flexible | collapsible | expandable
    source_provenance: str = "brief"
    style_overrides: Dict[str, Any] = field(default_factory=dict)
    meta: Dict[str, Any] = field(default_factory=dict)

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, d: Dict[str, Any]) -> "UIIRNode":
        return cls(
            id=str(d["id"]),
            semantic_role=str(d.get("semantic_role", "body_copy")),
            content=str(d.get("content", "")),
            data_binding=d.get("data_binding"),
            required=bool(d.get("required", True)),
            importance=float(d.get("importance", 0.5)),
            frequency=str(d.get("frequency", "medium")),
            state=str(d.get("state", "normal")),
            interactions=list(d.get("interactions", [])),
            preferred_group=str(d.get("preferred_group", "main")),
            dependencies=list(d.get("dependencies", [])),
            minimum_size=[float(x) for x in d.get("minimum_size", [80.0, 32.0])[:2]],
            flexibility=str(d.get("flexibility", "flexible")),
            source_provenance=str(d.get("source_provenance", "brief")),
            style_overrides=dict(d.get("style_overrides", {})),
            meta=dict(d.get("meta", {})),
        )


@dataclass
class UIIR:
    screen_category: str
    title: str
    subtitle: Optional[str]
    product_context: str
    nodes: List[UIIRNode]
    groups: Dict[str, List[str]] = field(default_factory=dict)
    focal_node_ids: List[str] = field(default_factory=list)
    primary_action_ids: List[str] = field(default_factory=list)
    conservation_checklist: List[Dict[str, Any]] = field(default_factory=list)
    provenance_summary: Dict[str, Any] = field(default_factory=dict)

    def required_nodes(self) -> List[UIIRNode]:
        return [n for n in self.nodes if n.required]

    def nodes_by_role(self, *roles: str) -> List[UIIRNode]:
        role_set = set(roles)
        return [n for n in self.nodes if n.semantic_role in role_set]

    def to_dict(self) -> Dict[str, Any]:
        return {
            "screen_category": self.screen_category,
            "title": self.title,
            "subtitle": self.subtitle,
            "product_context": self.product_context,
            "nodes": [n.to_dict() for n in self.nodes],
            "groups": self.groups,
            "focal_node_ids": self.focal_node_ids,
            "primary_action_ids": self.primary_action_ids,
            "conservation_checklist": self.conservation_checklist,
            "provenance_summary": self.provenance_summary,
        }

    @classmethod
    def from_dict(cls, d: Dict[str, Any]) -> "UIIR":
        return cls(
            screen_category=str(d.get("screen_category", "modal")),
            title=str(d.get("title", "UI Screen")),
            subtitle=d.get("subtitle"),
            product_context=str(d.get("product_context", "")),
            nodes=[UIIRNode.from_dict(n) for n in d.get("nodes", [])],
            groups=dict(d.get("groups", {})),
            focal_node_ids=list(d.get("focal_node_ids", [])),
            primary_action_ids=list(d.get("primary_action_ids", [])),
            conservation_checklist=list(d.get("conservation_checklist", [])),
            provenance_summary=dict(d.get("provenance_summary", {})),
        )


# ---------------------------------------------------------------------------
# 4. Layout Candidate & Conservation Models (Sections 5 & 6)
# ---------------------------------------------------------------------------


@dataclass
class ConservationReport:
    total_required: int
    preserved_count: int
    conservation_pct: float
    passed: bool
    mapping: Dict[str, Dict[str, Any]] = field(default_factory=dict)
    missing_required_ids: List[str] = field(default_factory=list)
    forbidden_violations: List[str] = field(default_factory=list)

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)


@dataclass
class LayoutCandidateSpec:
    candidate_id: str
    variant_index: int
    archetype: str
    strategy_name: str
    rationale: str
    macro_zones: List[Dict[str, Any]]
    focal_zone: str
    secondary_disclosure: str
    visual_budget: VisualBudget
    ui_spec: Dict[str, Any]
    structural_signature: Dict[str, Any] = field(default_factory=dict)
    conservation_report: Optional[ConservationReport] = None
    style_dna_override: Optional[Dict[str, Any]] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "candidate_id": self.candidate_id,
            "variant_index": self.variant_index,
            "archetype": self.archetype,
            "strategy_name": self.strategy_name,
            "rationale": self.rationale,
            "macro_zones": self.macro_zones,
            "focal_zone": self.focal_zone,
            "secondary_disclosure": self.secondary_disclosure,
            "visual_budget": self.visual_budget.to_dict(),
            "structural_signature": self.structural_signature,
            "conservation_report": (
                self.conservation_report.to_dict() if self.conservation_report else None
            ),
            "ui_spec": self.ui_spec,
        }


# ---------------------------------------------------------------------------
# 5. Quality Gate & Critic Models (Section 8)
# ---------------------------------------------------------------------------


@dataclass
class CandidateAudit:
    candidate_id: str
    variant_index: int
    archetype: str
    passed_hard_gates: bool
    content_conservation_pct: float
    hard_geometry_errors: int
    geometry_issues: List[str] = field(default_factory=list)
    wcag_min_ratio: float = 0.0
    wcag_all_passed: bool = True
    visual_weight_variance: float = 0.0
    office_form_warning: bool = False
    border_ink_ratio: float = 0.0
    reference_border_ink_ratio: Optional[float] = None
    border_ink_delta: Optional[float] = None
    color_emd_to_reference: Optional[float] = None
    open_viewport_ratio: float = 0.0
    rust_lint_score: Optional[int] = None
    rust_lint_report: Optional[Dict[str, Any]] = None
    preview_png: Optional[str] = None
    bounds_json: Optional[str] = None
    objective_rank_score: float = 0.0
    severe_localized_issues: List[Dict[str, Any]] = field(default_factory=list)
    conservation_report: Optional[Dict[str, Any]] = None

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)


@dataclass
class QAReport:
    selected_candidate_id: str
    selected_variant_index: int
    degraded: bool
    repair_performed: bool
    repair_notes: List[str]
    structural_distinctness_score: float
    structurally_distinct: bool
    pairwise_distinctness: List[Dict[str, Any]]
    candidate_audits: List[CandidateAudit]
    blind_compare_artifacts: Dict[str, Any] = field(default_factory=dict)
    critic_evaluation: Dict[str, Any] = field(default_factory=dict)
    remaining_risks: List[str] = field(default_factory=list)

    def to_dict(self) -> Dict[str, Any]:
        return {
            "selected_candidate_id": self.selected_candidate_id,
            "selected_variant_index": self.selected_variant_index,
            "degraded": self.degraded,
            "repair_performed": self.repair_performed,
            "repair_notes": self.repair_notes,
            "structural_distinctness_score": round(self.structural_distinctness_score, 4),
            "structurally_distinct": self.structurally_distinct,
            "pairwise_distinctness": self.pairwise_distinctness,
            "candidate_audits": [c.to_dict() for c in self.candidate_audits],
            "blind_compare_artifacts": self.blind_compare_artifacts,
            "critic_evaluation": self.critic_evaluation,
            "remaining_risks": self.remaining_risks,
        }


# ---------------------------------------------------------------------------
# 6. Design Memory Models (Section 9)
# ---------------------------------------------------------------------------


@dataclass
class DesignMemoryEntry:
    entry_id: str
    project_id: str
    screen_type: str
    reference_role: str
    reference_image: Optional[str]
    generated_preview: Optional[str]
    design_brief_summary: str
    style_dna: Dict[str, Any]
    style_vector: List[float]
    layout_archetype: str
    component_variants: List[str] = field(default_factory=list)
    user_feedback: Optional[Dict[str, Any]] = None
    hard_constraints_passed: bool = True
    exported_asset_version: str = "v1"
    created_at: str = ""

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, d: Dict[str, Any]) -> "DesignMemoryEntry":
        return cls(
            entry_id=str(d["entry_id"]),
            project_id=str(d.get("project_id", "default_project")),
            screen_type=str(d.get("screen_type", "modal")),
            reference_role=str(d.get("reference_role", "style")),
            reference_image=d.get("reference_image"),
            generated_preview=d.get("generated_preview"),
            design_brief_summary=str(d.get("design_brief_summary", "")),
            style_dna=dict(d.get("style_dna", {})),
            style_vector=[float(x) for x in d.get("style_vector", [])],
            layout_archetype=str(d.get("layout_archetype", "ModalDialog")),
            component_variants=list(d.get("component_variants", [])),
            user_feedback=d.get("user_feedback"),
            hard_constraints_passed=bool(d.get("hard_constraints_passed", True)),
            exported_asset_version=str(d.get("exported_asset_version", "v1")),
            created_at=str(d.get("created_at", "")),
        )


@dataclass
class PairwisePreference:
    pref_id: str
    project_id: str
    screen_type: str
    candidate_a_archetype: str
    candidate_b_archetype: str
    choice: str  # "A" | "B" | "neither"
    reason: str = ""
    dimension_notes: Dict[str, str] = field(default_factory=dict)
    created_at: str = ""

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)


@dataclass
class ProjectStyleProfile:
    project_id: str
    style_dna: Dict[str, Any]
    preferred_archetypes: Dict[str, str] = field(default_factory=dict)
    preferred_visual_budget: Dict[str, Any] = field(default_factory=dict)
    locked_palette_tokens: Dict[str, str] = field(default_factory=dict)
    updated_at: str = ""

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)
