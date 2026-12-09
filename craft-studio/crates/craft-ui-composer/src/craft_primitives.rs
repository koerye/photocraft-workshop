//! Four genre-agnostic single-UI Craft Primitives for `craft-ui-composer`:
//!
//! 1. **Primitive 1 — [`ContourPolicy`]**: First-class silhouette geometry (`FixedRounded`,
//!    `FixedCircle`, `CustomPath`, and pure-Rust 2D Felzenszwalb-Huttenlocher exact EDT
//!    `ConstrainedDieCut` with wide-card `upper_min_width_ratio` pear-taper protection,
//!    hard invariant validation, deterministic fallback, telemetry, and thread-safe
//!    `fnv1a_64` LRU caching).
//! 2. **Primitive 2 — [`SurfaceEdgeSpec`]**: Unified light-direction 2.5D thick extrusion lip,
//!    top-left inner rim highlight, directional contact AO, outer ink stroke, and procedural
//!    paper grain.
//! 3. **Primitive 3 — [`SandwichDockSkin`]**: True `Back / Content / Front` layered dock/scroll
//!    skin with 3-slice stem-height-aligned stretchable rail (`natural_stem_ratio`) and
//!    first/last child-slot anchored end ornaments.
//! 4. **Primitive 4 — [`WidgetInteractionState`]**: Six interaction states (`Default`, `Hover`,
//!    `Pressed`, `Cooldown`, `Disabled`, `Focus`) applied consistently to surface offset,
//!    thick-lip compression, dim/desaturate veil, and contour rings without shifting hitboxes
//!    or label baselines.

use std::collections::HashMap;
use std::f32::consts::PI;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::asset_kit::SpriteStampSpec;
use crate::baker::{LayerBuffer, blend_over};
use crate::color::Color;
use crate::layout::Rect;
use crate::spec::InteractionState;
use crate::style_dna::StyleDNA;
use crate::svg_skin;

/// Default maximum cached entries in the process-wide [`DieCutCache`].
pub const DEFAULT_DIECUT_CACHE_MAX_ENTRIES: usize = 512;

const EDT_INF: f32 = 1.0e20;
const EDT_INF_GATE: f32 = 1.0e19;

// ---------------------------------------------------------------------------
// Primitive 1: ContourPolicy + DieCutConstraints + DieCutTelemetry + DieCutCache
// ---------------------------------------------------------------------------

const fn default_base_radius_px() -> f32 {
    22.0
}

const fn default_diecut_pad_px() -> f32 {
    9.8
}

const fn default_min_waist_ratio() -> f32 {
    0.72
}

const fn default_max_perimeter_ratio() -> f32 {
    1.26
}

const fn default_upper_min_width_ratio() -> f32 {
    0.74
}

const fn default_close_radius_px() -> f32 {
    8.4
}

const fn default_open_radius_px() -> f32 {
    2.8
}

const fn default_smooth_iters() -> u8 {
    2
}

const fn default_fallback_to_rounded() -> bool {
    true
}

const fn default_lower_base_ratio() -> f32 {
    0.54
}

const fn default_max_overflow_px() -> [f32; 2] {
    [1.8, 4.8]
}

const fn default_fillet_radius_px() -> f32 {
    7.0
}

/// First-class contour geometry policy for cards, slots, buttons, and panels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContourPolicy {
    /// Uniform rounded rectangle with explicit corner radius in logical pixels.
    FixedRounded {
        #[serde(default = "default_base_radius_px", alias = "corner_radius")]
        radius_px: f32,
    },
    /// Inscribed circle centered in the widget rect (ideal for skill orbs and medals).
    FixedCircle,
    /// Artist-authored raw SVG path `d` attribute string in widget-local coordinates.
    CustomPath(String),
    /// Pure-Rust two-zone 2D exact EDT die-cut contour with hard invariant gates & fallback.
    ConstrainedDieCut(DieCutConstraints),
}

impl Default for ContourPolicy {
    fn default() -> Self {
        Self::FixedRounded {
            radius_px: default_base_radius_px(),
        }
    }
}

/// Genre-agnostic numeric constraint tokens governing [`ContourPolicy::ConstrainedDieCut`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DieCutConstraints {
    /// Sticker expansion thickness outside the closed icon silhouette in logical px (default `9.8`).
    #[serde(default = "default_diecut_pad_px", alias = "expand_px")]
    pub pad_px: f32,
    /// Hard invariant: minimum waist width ratio (`waist_w / slot_w`) across `[0.42..0.80] * h` (default `0.72`).
    #[serde(default = "default_min_waist_ratio", alias = "min_waist_gate")]
    pub min_waist_ratio: f32,
    /// Hard invariant: maximum perimeter ratio vs base rounded rect to guard against jagged spikes (default `1.26`).
    #[serde(default = "default_max_perimeter_ratio", alias = "max_perim_ratio")]
    pub max_perimeter_ratio: f32,
    /// Wide-card / narrow-icon pear-taper guard: minimum upper shoulder width ratio (`upper_w / slot_w`, default `0.74`).
    #[serde(default = "default_upper_min_width_ratio")]
    pub upper_min_width_ratio: f32,
    /// Morphological closing radius (px) to bridge high-frequency crown teeth / spikes (default `8.4`).
    #[serde(default = "default_close_radius_px")]
    pub close_radius_px: f32,
    /// Morphological opening radius (px) to gently round razor-thin tips (default `2.8`).
    #[serde(default = "default_open_radius_px")]
    pub open_radius_px: f32,
    /// Number of closed Chaikin corner-cutting smoothing iterations (default `2`).
    #[serde(default = "default_smooth_iters")]
    pub smooth_iters: u8,
    /// Shared bottom corner radius (px) locking dock alignment and label safe zone (default `22.0`).
    #[serde(default = "default_base_radius_px", alias = "corner_radius")]
    pub base_radius_px: f32,
    /// When `true` (default), deterministically fall back to `FixedRounded` if any hard invariant fails.
    #[serde(default = "default_fallback_to_rounded")]
    pub fallback_to_rounded: bool,
    /// Vertical split fraction (`0.30..=0.80`) where the uniform lower rounded base begins (default `0.54`).
    #[serde(default = "default_lower_base_ratio")]
    pub lower_base_ratio: f32,
    /// Maximum allowed contour bleed `[horizontal_px, top_px]` outside the logical slot rect (default `[1.8, 4.8]`).
    #[serde(default = "default_max_overflow_px")]
    pub max_overflow_px: [f32; 2],
    /// Final morphological closing fillet radius (px) merging upper icon dome into lower base (default `7.0`).
    #[serde(default = "default_fillet_radius_px")]
    pub fillet_radius_px: f32,
    /// Optional separate structural silhouette mask PNG/SVG path (`visual != silhouette`).
    #[serde(default)]
    pub silhouette_override_path: Option<String>,
}

impl Default for DieCutConstraints {
    fn default() -> Self {
        Self {
            pad_px: default_diecut_pad_px(),
            min_waist_ratio: default_min_waist_ratio(),
            max_perimeter_ratio: default_max_perimeter_ratio(),
            upper_min_width_ratio: default_upper_min_width_ratio(),
            close_radius_px: default_close_radius_px(),
            open_radius_px: default_open_radius_px(),
            smooth_iters: default_smooth_iters(),
            base_radius_px: default_base_radius_px(),
            fallback_to_rounded: default_fallback_to_rounded(),
            lower_base_ratio: default_lower_base_ratio(),
            max_overflow_px: default_max_overflow_px(),
            fillet_radius_px: default_fillet_radius_px(),
            silhouette_override_path: None,
        }
    }
}

/// Quantitative geometric telemetry emitted for every solved [`ContourPolicy`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DieCutTelemetry {
    #[serde(default)]
    pub node_id: String,
    #[serde(default)]
    pub policy_kind: String,
    #[serde(default)]
    pub components: usize,
    #[serde(default)]
    pub min_waist_ratio: f32,
    #[serde(default)]
    pub upper_width_ratio: f32,
    #[serde(default)]
    pub label_safe_coverage: f32,
    /// Measured bleed outside logical slot bounds `[left_px, right_px, top_px]`.
    #[serde(default)]
    pub overflow_px: [f32; 3],
    #[serde(default)]
    pub perimeter_ratio: f32,
    #[serde(default)]
    pub vertex_count: usize,
    #[serde(default)]
    pub compute_ms: f32,
    #[serde(default)]
    pub cache_hit: bool,
    #[serde(default)]
    pub fallback_triggered: bool,
    #[serde(default)]
    pub fallback_reasons: Vec<String>,
}

/// Solved contour path in widget-local coordinates (`(0, 0)` = slot top-left) plus telemetry.
#[derive(Debug, Clone)]
pub struct ResolvedContour {
    /// SVG `<path d="...">` string expressed in widget-local coordinates (or translated by `(ox, oy)`).
    pub svg_path: String,
    /// Closed polygon control points in widget-local logical coordinates (`(0..slot_w, 0..slot_h)`).
    pub local_points: Vec<[f32; 2]>,
    /// Geometric invariant validation and timing telemetry.
    pub telemetry: DieCutTelemetry,
}

#[derive(Debug, Clone)]
struct CachedDieCutEntry {
    local_points: Vec<[f32; 2]>,
    used_rounded_fallback: bool,
    base_radius_px: f32,
    mask_w: u32,
    mask_h: u32,
    slot_w: f32,
    slot_h: f32,
    telemetry_template: DieCutTelemetry,
    last_used: u64,
}

/// Entry-bounded LRU cache for `ConstrainedDieCut` contours keyed by `fnv1a_64`.
#[derive(Debug)]
pub struct DieCutCache {
    max_entries: usize,
    tick: u64,
    hits: u64,
    misses: u64,
    entries: HashMap<u64, CachedDieCutEntry>,
}

impl DieCutCache {
    /// Construct a new LRU contour cache holding at most `max_entries` solved silhouettes.
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries,
            tick: 0,
            hits: 0,
            misses: 0,
            entries: HashMap::new(),
        }
    }

    fn get(
        &mut self,
        key: u64,
        mask_w: u32,
        mask_h: u32,
        slot_w: f32,
        slot_h: f32,
    ) -> Option<CachedDieCutEntry> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(entry) = self.entries.get_mut(&key)
            && entry.mask_w == mask_w
            && entry.mask_h == mask_h
            && (entry.slot_w - slot_w).abs() < 0.01
            && (entry.slot_h - slot_h).abs() < 0.01
        {
            entry.last_used = tick;
            self.hits = self.hits.wrapping_add(1);
            Some(entry.clone())
        } else {
            self.misses = self.misses.wrapping_add(1);
            None
        }
    }

    fn insert(&mut self, key: u64, mut entry: CachedDieCutEntry) {
        if self.max_entries == 0 {
            return;
        }
        if !self.entries.contains_key(&key) && self.entries.len() >= self.max_entries {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(&k, _)| k);
            if let Some(evict_k) = oldest {
                self.entries.remove(&evict_k);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        entry.last_used = self.tick;
        self.entries.insert(key, entry);
    }

    /// Number of currently cached die-cut silhouettes.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the cache holds zero entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Cumulative cache hits since creation or last clear.
    pub fn hits(&self) -> u64 {
        self.hits
    }

    /// Cumulative cache misses since creation or last clear.
    pub fn misses(&self) -> u64 {
        self.misses
    }

    /// Clear all cached entries and reset hit/miss counters.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.tick = 0;
        self.hits = 0;
        self.misses = 0;
    }
}

static GLOBAL_DIECUT_CACHE: OnceLock<Mutex<DieCutCache>> = OnceLock::new();

fn global_diecut_cache() -> &'static Mutex<DieCutCache> {
    GLOBAL_DIECUT_CACHE.get_or_init(|| Mutex::new(DieCutCache::new(DEFAULT_DIECUT_CACHE_MAX_ENTRIES)))
}

/// Inspect `(entry_count, hits, misses)` of the process-wide thread-safe [`DieCutCache`].
pub fn diecut_cache_stats() -> (usize, u64, u64) {
    if let Ok(guard) = global_diecut_cache().lock() {
        (guard.len(), guard.hits(), guard.misses())
    } else {
        (0, 0, 0)
    }
}

/// Clear the process-wide [`DieCutCache`] (useful in benchmarks and deterministic tests).
pub fn clear_global_diecut_cache() {
    if let Ok(mut guard) = global_diecut_cache().lock() {
        guard.clear();
    }
}

// ---------------------------------------------------------------------------
// Primitive 2: SurfaceEdgeSpec (Directional 2.5D Thick Edge + Inner Rim + Contact AO + Grain)
// ---------------------------------------------------------------------------

const fn default_light_dir_deg() -> f32 {
    260.0
}

const fn default_inner_rim_px() -> f32 {
    2.0
}

const fn default_inner_rim_opacity() -> f32 {
    0.85
}

const fn default_surface_stroke_px() -> f32 {
    2.5
}

/// How a 2.5D surface expresses extrusion thickness or depth relative to its outer contour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExtrusionRenderMode {
    /// Single unified outer envelope wrapping both top face and bottom dark shade band inside
    /// `<clipPath>`, with ZERO interior dark stroke cutting through the surface (v2/v3 default).
    #[default]
    UnifiedSingleContourBevel,
    /// Explicit comic-ink / pop-art solid dark drop silhouette shifted along `extrusion_offset`.
    HardDropSilhouette,
    /// Debossed / recessed well for slots, tracks, and troughs: muted thin single border + clipped
    /// top-edge inner shadow, zero outer extrusion or drop shadow.
    RecessedWell,
    /// Legacy translated dual-stroke path behavior retained strictly for backward-compatible
    /// deserialization of archived `color_policy_version < 2` themes.
    LegacyDualStroke,
}

/// Optional fold treatment along the transition between top face and bottom shade band in
/// [`ExtrusionRenderMode::UnifiedSingleContourBevel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum InnerCreaseMode {
    /// Pure cel-shaded value step with zero dividing line (Case 015 Scheme 1 default).
    #[default]
    None,
    /// Subtle bright rim catchlight (`~1.3px`) reserved for glaze/candy/enamel skins.
    BrightRimHighlight,
    /// Fine tinted structural crease (`0.35x` outer stroke width) reserved for book spines / chiseled stone.
    ThinTintedCrease,
}

/// Semantic UI surface role decoupling depth/thickness from ad-hoc per-widget decoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceRole {
    /// Static carrying panel, parchment board, chat box (`D0`: zero thickness, soft tinted cast shadow).
    #[default]
    StaticContainer,
    /// Recessed item slot, slider groove, toggle track (`D1`: inner top shadow, muted thin border, no drop shadow).
    RecessedWell,
    /// Floating decorative plaque or header badge (`D2`: 4–5px single-contour internal material shade band).
    FloatingPlaque,
    /// Secondary pressable button (`D3a`: 4–6px single-contour bevel).
    SecondaryButton,
    /// Primary focal CTA (`D3b`: 8–10px single-contour bevel — strongest tactile mass on screen).
    PrimaryCta,
    /// Compact read-only status pill or `< 32px` tag (`D0`: flat color fill + state feedback, zero thickness).
    FlatBadge,
    /// Direct interactive HUD entry / dock item owning its own hitbox without nested double framing.
    InteractiveEntry,
}

/// Per-role default logical thickness & minimum bevel height policy stored on `StyleDNA.hierarchy`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DepthRolePolicy {
    #[serde(default = "default_primary_cta_depth_px")]
    pub primary_cta_px: f32,
    #[serde(default = "default_secondary_button_depth_px")]
    pub secondary_button_px: f32,
    #[serde(default = "default_floating_plaque_depth_px")]
    pub floating_plaque_px: f32,
    #[serde(default)]
    pub static_container_px: f32,
    #[serde(default)]
    pub recessed_well_px: f32,
    #[serde(default)]
    pub flat_badge_px: f32,
    /// Minimum logical widget height (`32.0px`) required before rendering a bottom bevel band.
    #[serde(default = "default_min_bevel_height_px")]
    pub min_bevel_height_px: f32,
}

const fn default_primary_cta_depth_px() -> f32 {
    9.0
}

const fn default_secondary_button_depth_px() -> f32 {
    5.0
}

const fn default_floating_plaque_depth_px() -> f32 {
    5.0
}

const fn default_min_bevel_height_px() -> f32 {
    32.0
}

impl Default for DepthRolePolicy {
    fn default() -> Self {
        Self {
            primary_cta_px: default_primary_cta_depth_px(),
            secondary_button_px: default_secondary_button_depth_px(),
            floating_plaque_px: default_floating_plaque_depth_px(),
            static_container_px: 0.0,
            recessed_well_px: 0.0,
            flat_badge_px: 0.0,
            min_bevel_height_px: default_min_bevel_height_px(),
        }
    }
}

impl DepthRolePolicy {
    /// Return default 1× logical thickness band height for a semantic [`SurfaceRole`].
    #[inline]
    pub fn depth_for_role(&self, role: SurfaceRole) -> f32 {
        match role {
            SurfaceRole::PrimaryCta => self.primary_cta_px,
            SurfaceRole::SecondaryButton => self.secondary_button_px,
            SurfaceRole::FloatingPlaque => self.floating_plaque_px,
            SurfaceRole::StaticContainer
            | SurfaceRole::RecessedWell
            | SurfaceRole::FlatBadge
            | SurfaceRole::InteractiveEntry => 0.0,
        }
    }
}

/// Directional 2.5D surface & edge craft specification shared across genres.
///
/// `light_dir_deg` is the incoming screen-space light direction (`0° = +X right`, `90° = +Y down`,
/// `260° = upper-slightly-left` casting extrusion & contact AO down-right `[+0.174, +0.985]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceEdgeSpec {
    /// Directional 2.5D thick extrusion depth in logical pixels (`0.0` disables extrusion lip).
    #[serde(default)]
    pub thick_edge_px: f32,
    /// Incoming light direction angle in degrees (default `260.0` -> extrusion down-right).
    #[serde(default = "default_light_dir_deg")]
    pub light_dir_deg: f32,
    /// Fill color for the 2.5D thick extrusion lip (falls back to OKLCH/darkened shade if `None`).
    #[serde(default)]
    pub extrusion_color: Option<Color>,
    /// Optional stroke color for legacy dual-stroke mode (ignored by `UnifiedSingleContourBevel`).
    #[serde(default)]
    pub extrusion_stroke_color: Option<Color>,
    /// Optional top-left inner rim catch-light color (e.g. `#FFFFFF` or warm ivory).
    #[serde(default)]
    pub inner_rim_color: Option<Color>,
    /// Width of the clipped inner rim highlight in logical pixels (default `2.0`).
    #[serde(default = "default_inner_rim_px")]
    pub inner_rim_px: f32,
    /// Opacity of the inner rim highlight in `[0.0, 1.0]` (default `0.85`).
    #[serde(default = "default_inner_rim_opacity")]
    pub inner_rim_opacity: f32,
    /// Directional contact ambient occlusion spread / offset distance in logical pixels.
    #[serde(default)]
    pub contact_ao_px: f32,
    /// Contact AO opacity in `[0.0, 1.0]`.
    #[serde(default)]
    pub contact_ao_opacity: f32,
    /// Optional contact AO shadow color (defaults to `StyleDNA.palette.shadow_color`).
    #[serde(default)]
    pub contact_ao_color: Option<Color>,
    /// Procedural subtle paper/surface tactile grain opacity in `[0.0, 1.0]`.
    #[serde(default)]
    pub paper_grain_opacity: f32,
    /// Optional outer contour ink stroke color (defaults to `StyleDNA` ink outline color).
    #[serde(default)]
    pub stroke_color: Option<Color>,
    /// Outer contour ink stroke width in logical pixels (default `2.5`; `0.0` for zero-outline styles).
    #[serde(default = "default_surface_stroke_px")]
    pub stroke_px: f32,
    /// Optional top-to-bottom fill gradient `[top, bottom]` overriding the `StyleDNA` card surface.
    #[serde(default)]
    pub fill_gradient: Option<[Color; 2]>,
    /// Optional explicit extrusion rendering mode (`None` resolves from `StyleDNA` version/policy).
    #[serde(default)]
    pub render_mode: Option<ExtrusionRenderMode>,
    /// Optional fold crease treatment inside `UnifiedSingleContourBevel` (default `None`).
    #[serde(default)]
    pub inner_crease: Option<InnerCreaseMode>,
    /// Optional explicit SVG `d` path for the unstroked top face on irregular/notched shapes
    /// (prevents unintended shadow patches inside concave notches).
    #[serde(default)]
    pub top_face_path: Option<String>,
}

impl Default for SurfaceEdgeSpec {
    fn default() -> Self {
        Self {
            thick_edge_px: 0.0,
            light_dir_deg: default_light_dir_deg(),
            extrusion_color: None,
            extrusion_stroke_color: None,
            inner_rim_color: None,
            inner_rim_px: default_inner_rim_px(),
            inner_rim_opacity: default_inner_rim_opacity(),
            contact_ao_px: 0.0,
            contact_ao_opacity: 0.0,
            contact_ao_color: None,
            paper_grain_opacity: 0.0,
            stroke_color: None,
            stroke_px: default_surface_stroke_px(),
            fill_gradient: None,
            render_mode: None,
            inner_crease: None,
            top_face_path: None,
        }
    }
}

impl SurfaceEdgeSpec {
    /// Returns `true` if any surface-edge effect is configured.
    pub fn is_active(&self) -> bool {
        self.thick_edge_px > 0.01
            || self.inner_rim_color.is_some()
            || (self.contact_ao_px > 0.01 && self.contact_ao_opacity > 0.01)
            || self.paper_grain_opacity > 0.01
            || self.fill_gradient.is_some()
            || self.stroke_color.is_some()
            || self.render_mode.is_some()
    }

    /// Unit vector pointing opposite the incoming light direction (extrusion / shadow cast axis).
    #[inline]
    pub fn shadow_dir(&self) -> [f32; 2] {
        let rad = self.light_dir_deg.to_radians();
        [-rad.cos(), -rad.sin()]
    }

    /// Logical `[dx, dy]` offset for the 2.5D thick extrusion lip.
    #[inline]
    pub fn extrusion_offset(&self) -> [f32; 2] {
        let [dx, dy] = self.shadow_dir();
        let d = self.thick_edge_px.max(0.0);
        [dx * d, dy * d]
    }

    /// Logical `[dx, dy]` offset for the directional contact AO cast beneath the widget.
    #[inline]
    pub fn ao_offset(&self) -> [f32; 2] {
        let [dx, dy] = self.shadow_dir();
        let d = (self.thick_edge_px + self.contact_ao_px * 0.45).max(self.contact_ao_px * 0.65);
        [dx * d, dy * d]
    }
}

// ---------------------------------------------------------------------------
// Primitive 3: SandwichDockSkin (Back / Content / Front + 3-Slice Stem-Aligned Rail)
// ---------------------------------------------------------------------------

const fn default_natural_stem_ratio() -> f32 {
    1.0
}

const fn default_anchor_x_frac() -> f32 {
    0.5
}

/// 3-slice stretchable back rail aligned to flanking endcaps via `natural_stem_ratio`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StretchRailSpec {
    /// Optional left endcap of the 3-slice rail (aspect-preserved).
    #[serde(default)]
    pub left_cap: Option<SpriteStampSpec>,
    /// Stretchable or horizontally tileable middle rail strip (e.g., wave stem or scroll body).
    #[serde(default)]
    pub mid_tile: Option<SpriteStampSpec>,
    /// Optional right endcap of the 3-slice rail (aspect-preserved).
    #[serde(default)]
    pub right_cap: Option<SpriteStampSpec>,
    /// Natural stem-height ratio (`stem_px / full_cap_px`, e.g. `0.526` wave, `0.655` scroll).
    #[serde(default = "default_natural_stem_ratio")]
    pub natural_stem_ratio: f32,
    /// Vertical offset in logical pixels relative to the shared bottom edge of the child slot row.
    #[serde(default)]
    pub y_offset_px: f32,
    /// Optional explicit target rail height in logical pixels (derived from slot height × `natural_stem_ratio` if `None`).
    #[serde(default)]
    pub height_px: Option<f32>,
    /// Optional horizontal outset `[left_px, right_px]` extending beyond first/last child slots.
    #[serde(default)]
    pub horizontal_outset_px: [f32; 2],
    /// When `true`, tile `mid_tile` horizontally; when `false` (default), stretch `mid_tile` smoothly across span.
    #[serde(default)]
    pub tile_mid: bool,
    /// Optional drop shadow color under the rail.
    #[serde(default)]
    pub shadow_color: Option<Color>,
    /// Rail drop shadow opacity in `[0.0, 1.0]`.
    #[serde(default)]
    pub shadow_opacity: f32,
}

impl Default for StretchRailSpec {
    fn default() -> Self {
        Self {
            left_cap: None,
            mid_tile: None,
            right_cap: None,
            natural_stem_ratio: default_natural_stem_ratio(),
            y_offset_px: 0.0,
            height_px: None,
            horizontal_outset_px: [0.0, 0.0],
            tile_mid: false,
            shadow_color: None,
            shadow_opacity: 0.0,
        }
    }
}

impl StretchRailSpec {
    /// Returns `true` if any rail slice (`left_cap`, `mid_tile`, `right_cap`) is configured.
    pub fn is_configured(&self) -> bool {
        self.left_cap.as_ref().is_some_and(SpriteStampSpec::is_configured)
            || self.mid_tile.as_ref().is_some_and(SpriteStampSpec::is_configured)
            || self.right_cap.as_ref().is_some_and(SpriteStampSpec::is_configured)
    }
}

/// Sprite ornament dynamically anchored to the first or last child slot of a [`SandwichDockSkin`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndAnchorSpec {
    /// Backing sprite (PNG path, SVG path, inline SVG, or runtime RGBA buffer).
    pub stamp: SpriteStampSpec,
    /// Optional explicit rendered height in logical pixels (defaults to anchor slot height × `stamp.scale`).
    #[serde(default)]
    pub height_px: Option<f32>,
    /// Horizontal anchor offset as a fraction of the sprite's rendered width from the outer slot edge.
    ///
    /// - On start/left anchors: `x = first_slot.x - sprite_w * anchor_x_frac + stamp.offset[0]`.
    /// - On end/right anchors: `x = last_slot.right() - sprite_w * anchor_x_frac + stamp.offset[0]`.
    #[serde(default = "default_anchor_x_frac")]
    pub anchor_x_frac: f32,
    /// Vertical offset of the sprite's bottom edge relative to the anchored slot's bottom edge.
    #[serde(default)]
    pub y_from_bot_px: f32,
    /// Optional clockwise rotation in degrees around the sprite's center.
    #[serde(default)]
    pub rotate_deg: f32,
}

impl EndAnchorSpec {
    /// Convenience constructor wrapping a [`SpriteStampSpec`] with default anchor settings.
    pub fn new(stamp: SpriteStampSpec) -> Self {
        Self {
            stamp,
            height_px: None,
            anchor_x_frac: default_anchor_x_frac(),
            y_from_bot_px: 0.0,
            rotate_deg: 0.0,
        }
    }

    /// Returns `true` if the backing sprite stamp is configured.
    pub fn is_configured(&self) -> bool {
        self.stamp.is_configured()
    }
}

/// True `Back / Content / Front` layered dock/scroll container skin anchored to first/last child slots.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SandwichDockSkin {
    /// 3-slice stem-height-aligned connecting rail composited behind all child slots.
    #[serde(default)]
    pub back_rail: Option<StretchRailSpec>,
    /// Back-layer ornament anchored to the first child slot (e.g., left palm tree or scroll spindle).
    #[serde(default)]
    pub start_back: Option<EndAnchorSpec>,
    /// Back-layer ornament anchored to the last child slot (e.g., right palm tree or spirit sword).
    #[serde(default)]
    pub end_back: Option<EndAnchorSpec>,
    /// Front-layer ornament anchored to the first child slot, composited strictly ABOVE child slots.
    #[serde(default)]
    pub start_front: Option<EndAnchorSpec>,
    /// Front-layer ornament anchored to the last child slot, composited strictly ABOVE child slots.
    #[serde(default)]
    pub end_front: Option<EndAnchorSpec>,
    /// Vertical overlap (in logical pixels) by which the back rail rises behind the bottom of child slots.
    #[serde(default)]
    pub slot_overlap_px: f32,
}

impl SandwichDockSkin {
    /// Returns `true` if any back rail or front/back end ornament is configured.
    pub fn is_configured(&self) -> bool {
        self.back_rail.as_ref().is_some_and(StretchRailSpec::is_configured)
            || self.start_back.as_ref().is_some_and(EndAnchorSpec::is_configured)
            || self.end_back.as_ref().is_some_and(EndAnchorSpec::is_configured)
            || self.start_front.as_ref().is_some_and(EndAnchorSpec::is_configured)
            || self.end_front.as_ref().is_some_and(EndAnchorSpec::is_configured)
    }
}

// ---------------------------------------------------------------------------
// Primitive 4: WidgetInteractionState (6 States, Stable Hitbox & Label Baseline)
// ---------------------------------------------------------------------------

/// Universal widget interaction state reusing the exact resolved contour with zero hitbox or baseline shift.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetInteractionState {
    #[default]
    Default,
    Hover,
    Pressed,
    Cooldown {
        #[serde(default)]
        remaining_sec: f32,
        #[serde(default)]
        ratio: f32,
    },
    Disabled,
    Focus,
}

/// Deterministic visual transform derived from [`WidgetInteractionState`].
#[derive(Debug, Clone)]
pub struct InteractionModifiers {
    /// Vertical visual shift of the card body / icon only (NEVER shifts hitbox or label baseline!).
    pub body_offset_y: f32,
    /// Multiplier applied to 2.5D thick extrusion depth.
    pub thick_scale: f32,
    /// Multiplier applied to contact AO offset.
    pub ao_scale: f32,
    /// Multiplier applied to contact AO opacity.
    pub ao_opacity_mul: f32,
    /// Brightness multiplier applied to card surface fill.
    pub brightness_mul: f32,
    /// Desaturation amount in `[0.0, 1.0]`.
    pub desaturate: f32,
    /// Optional contour-hugging outer ring (Hover golden aura or Focus cyan dashed ring).
    pub ring_color: Option<Color>,
    /// Stroke width of the contour ring in logical pixels.
    pub ring_width: f32,
    /// Whether the contour ring uses a dashed pattern (Keyboard Focus).
    pub ring_dashed: bool,
    /// Clipped translucent veil overlay opacity (`0.0` = none).
    pub veil_alpha: f32,
    /// Clipped translucent veil tint color.
    pub veil_color: Color,
    /// Remaining cooldown sweep ratio in `[0.0, 1.0]` (`> 0.0` for `Cooldown`).
    pub cooldown_ratio: f32,
    /// Optional centered countdown text (e.g. `"3.2s"`).
    pub cooldown_text: Option<String>,
}

impl WidgetInteractionState {
    /// Convert a legacy 4-state button [`InteractionState`] into a [`WidgetInteractionState`].
    #[inline]
    pub const fn from_legacy(state: InteractionState) -> Self {
        match state {
            InteractionState::Normal => Self::Default,
            InteractionState::Hover => Self::Hover,
            InteractionState::Pressed => Self::Pressed,
            InteractionState::Disabled => Self::Disabled,
        }
    }

    /// Map back to the closest legacy 4-state [`InteractionState`] for contrast & button fallbacks.
    #[inline]
    pub const fn to_legacy(self) -> InteractionState {
        match self {
            Self::Default | Self::Focus => InteractionState::Normal,
            Self::Hover => InteractionState::Hover,
            Self::Pressed => InteractionState::Pressed,
            Self::Cooldown { .. } | Self::Disabled => InteractionState::Disabled,
        }
    }

    /// Returns `true` for any state other than [`WidgetInteractionState::Default`].
    #[inline]
    pub const fn is_non_default(self) -> bool {
        !matches!(self, Self::Default)
    }

    /// Compute the deterministic visual modifiers for this interaction state.
    pub fn modifiers(self) -> InteractionModifiers {
        match self {
            Self::Default => InteractionModifiers {
                body_offset_y: 0.0,
                thick_scale: 1.0,
                ao_scale: 1.0,
                ao_opacity_mul: 1.0,
                brightness_mul: 1.0,
                desaturate: 0.0,
                ring_color: None,
                ring_width: 0.0,
                ring_dashed: false,
                veil_alpha: 0.0,
                veil_color: Color::BLACK,
                cooldown_ratio: 0.0,
                cooldown_text: None,
            },
            Self::Hover => InteractionModifiers {
                body_offset_y: -2.6,
                thick_scale: 1.18,
                ao_scale: 1.20,
                ao_opacity_mul: 1.15,
                brightness_mul: 1.07,
                desaturate: 0.0,
                ring_color: Some(Color::rgba(0xFF, 0xE8, 0x6A, 215)),
                ring_width: 4.6,
                ring_dashed: false,
                veil_alpha: 0.0,
                veil_color: Color::BLACK,
                cooldown_ratio: 0.0,
                cooldown_text: None,
            },
            Self::Pressed => InteractionModifiers {
                body_offset_y: 2.6,
                thick_scale: 0.40,
                ao_scale: 0.45,
                ao_opacity_mul: 0.60,
                brightness_mul: 0.91,
                desaturate: 0.0,
                ring_color: None,
                ring_width: 0.0,
                ring_dashed: false,
                veil_alpha: 0.08,
                veil_color: Color::rgb(0x16, 0x0C, 0x06),
                cooldown_ratio: 0.0,
                cooldown_text: None,
            },
            Self::Cooldown {
                remaining_sec,
                ratio,
            } => {
                let sec = if remaining_sec.is_finite() {
                    remaining_sec.max(0.0)
                } else {
                    0.0
                };
                let r = if ratio.is_finite() {
                    ratio.clamp(0.0, 1.0)
                } else {
                    0.5
                };
                let cd_txt = if sec >= 9.95 {
                    Some(format!("{}s", sec.round() as u32))
                } else if sec > 0.05 {
                    Some(format!("{sec:.1}s"))
                } else {
                    None
                };
                InteractionModifiers {
                    body_offset_y: 0.0,
                    thick_scale: 0.88,
                    ao_scale: 0.88,
                    ao_opacity_mul: 0.85,
                    brightness_mul: 0.86,
                    desaturate: 0.35,
                    ring_color: None,
                    ring_width: 0.0,
                    ring_dashed: false,
                    veil_alpha: 0.58,
                    veil_color: Color::rgb(0x05, 0x08, 0x10),
                    cooldown_ratio: r.max(0.15),
                    cooldown_text: cd_txt,
                }
            }
            Self::Disabled => InteractionModifiers {
                body_offset_y: 0.0,
                thick_scale: 0.68,
                ao_scale: 0.50,
                ao_opacity_mul: 0.45,
                brightness_mul: 0.82,
                desaturate: 0.78,
                ring_color: None,
                ring_width: 0.0,
                ring_dashed: false,
                veil_alpha: 0.30,
                veil_color: Color::rgb(0x18, 0x1C, 0x24),
                cooldown_ratio: 0.0,
                cooldown_text: None,
            },
            Self::Focus => InteractionModifiers {
                body_offset_y: 0.0,
                thick_scale: 1.05,
                ao_scale: 1.05,
                ao_opacity_mul: 1.05,
                brightness_mul: 1.03,
                desaturate: 0.0,
                ring_color: Some(Color::rgba(0x47, 0xF2, 0xFF, 244)),
                ring_width: 4.2,
                ring_dashed: true,
                veil_alpha: 0.0,
                veil_color: Color::BLACK,
                cooldown_ratio: 0.0,
                cooldown_text: None,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Pure-Rust O(W*H) Exact 2D Felzenszwalb-Huttenlocher Euclidean Distance Transform
// ---------------------------------------------------------------------------

/// Reusable scratch buffers for zero-allocation repeated 2D EDT passes on the same grid.
struct EdtScratch {
    buf_a: Vec<f32>,
    buf_b: Vec<f32>,
    f_line: Vec<f32>,
    d_line: Vec<f32>,
    v: Vec<usize>,
    z: Vec<f32>,
}

impl EdtScratch {
    fn new(width: usize, height: usize) -> Self {
        let len = width.saturating_mul(height);
        let max_dim = width.max(height).max(1);
        Self {
            buf_a: vec![0.0; len],
            buf_b: vec![0.0; len],
            f_line: vec![0.0; max_dim],
            d_line: vec![0.0; max_dim],
            v: vec![0; max_dim],
            z: vec![0.0; max_dim + 1],
        }
    }
}

/// Exact 1D squared Euclidean distance transform (Felzenszwalb & Huttenlocher 2012) in `O(n)`.
///
/// Evaluates `d[q] = min_{0 <= p < n} ((q - p)^2 + f[p])` using the parabolic lower envelope.
/// Caller supplies scratch slices `v` (`len >= n`) and `z` (`len >= n + 1`).
pub fn edt_1d_into(f: &[f32], d: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    if n == 0 || d.len() < n || v.len() < n || z.len() <= n {
        return;
    }

    let Some(first) = f.iter().position(|&val| val < EDT_INF_GATE) else {
        d[..n].fill(EDT_INF);
        return;
    };

    let mut k: usize = 0;
    v[0] = first;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;

    for (q, &fq) in f.iter().enumerate().skip(first + 1) {
        if fq >= EDT_INF_GATE {
            continue;
        }
        let qf = q as f64;
        let fq64 = f64::from(fq) + qf * qf;
        let mut s: f32;
        loop {
            let vk = v[k];
            let vkf = vk as f64;
            let fvk64 = f64::from(f[vk]) + vkf * vkf;
            s = ((fq64 - fvk64) / (2.0 * (qf - vkf))) as f32;
            if s <= z[k] && k > 0 {
                k -= 1;
            } else {
                break;
            }
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }

    let mut scan = 0usize;
    for (q, out) in d[..n].iter_mut().enumerate() {
        let qf = q as f32;
        while z[scan + 1] < qf {
            scan += 1;
        }
        let vk = v[scan];
        let diff = qf - vk as f32;
        *out = diff * diff + f[vk];
    }
}

/// Compute exact 2D squared Euclidean distance from every pixel `(x, y)` to the nearest `true`
/// pixel in `feature_mask` (`0.0` on `true` pixels; `EDT_INF` if `feature_mask` is all `false`).
fn edt_sq_2d_with_scratch(
    feature_mask: &[bool],
    width: usize,
    height: usize,
    scratch: &mut EdtScratch,
) {
    if width == 0 || height == 0 || feature_mask.len() < width.saturating_mul(height) {
        return;
    }

    // Pass 1: horizontal 1D squared EDT on every row.
    for y in 0..height {
        let row_off = y * width;
        for x in 0..width {
            scratch.f_line[x] = if feature_mask[row_off + x] {
                0.0
            } else {
                EDT_INF
            };
        }
        edt_1d_into(
            &scratch.f_line[..width],
            &mut scratch.buf_a[row_off..row_off + width],
            &mut scratch.v[..width],
            &mut scratch.z[..=width],
        );
    }

    // Pass 2: vertical 1D squared EDT on every column.
    for x in 0..width {
        for y in 0..height {
            scratch.f_line[y] = scratch.buf_a[y * width + x];
        }
        edt_1d_into(
            &scratch.f_line[..height],
            &mut scratch.d_line[..height],
            &mut scratch.v[..height],
            &mut scratch.z[..=height],
        );
        for y in 0..height {
            scratch.buf_b[y * width + x] = scratch.d_line[y];
        }
    }
}

/// Pure-Rust `O(W * H)` exact 2D squared Euclidean Distance Transform (Felzenszwalb-Huttenlocher).
///
/// For each pixel `(x, y)`, returns the exact squared Euclidean distance to the nearest `true`
/// cell in `feature_mask` (`0.0` on `true` cells; `f32::INFINITY` if no `true` cell exists).
pub fn edt_sq_2d(feature_mask: &[bool], width: usize, height: usize) -> Vec<f32> {
    let len = width.saturating_mul(height);
    if len == 0 || feature_mask.len() < len {
        return Vec::new();
    }
    let mut scratch = EdtScratch::new(width, height);
    edt_sq_2d_with_scratch(feature_mask, width, height, &mut scratch);
    scratch
        .buf_b
        .into_iter()
        .map(|v| if v >= EDT_INF_GATE { f32::INFINITY } else { v })
        .collect()
}

/// Pure-Rust `O(W * H)` exact 2D Euclidean Distance Transform (Felzenszwalb-Huttenlocher).
///
/// For each pixel `(x, y)`, returns the exact Euclidean distance to the nearest `true`
/// cell in `feature_mask` (`0.0` on `true` cells; `f32::INFINITY` if no `true` cell exists).
pub fn edt_2d(feature_mask: &[bool], width: usize, height: usize) -> Vec<f32> {
    edt_sq_2d(feature_mask, width, height)
        .into_iter()
        .map(|d2| if d2.is_finite() { d2.sqrt() } else { f32::INFINITY })
        .collect()
}

/// Exact Euclidean morphological dilation (`distance_to_true <= radius`).
fn morph_dilate_edt(
    src: &[bool],
    dst: &mut [bool],
    width: usize,
    height: usize,
    radius: f32,
    scratch: &mut EdtScratch,
) {
    if radius <= 1e-4 {
        dst.copy_from_slice(src);
        return;
    }
    edt_sq_2d_with_scratch(src, width, height, scratch);
    let r2 = radius * radius;
    for (out, &d2) in dst.iter_mut().zip(scratch.buf_b.iter()) {
        *out = d2 <= r2;
    }
}

/// Exact Euclidean morphological erosion (`distance_to_false > radius`).
fn morph_erode_edt(
    src: &[bool],
    inv_tmp: &mut [bool],
    dst: &mut [bool],
    width: usize,
    height: usize,
    radius: f32,
    scratch: &mut EdtScratch,
) {
    if radius <= 1e-4 {
        dst.copy_from_slice(src);
        return;
    }
    for (inv, &s) in inv_tmp.iter_mut().zip(src.iter()) {
        *inv = !s;
    }
    edt_sq_2d_with_scratch(inv_tmp, width, height, scratch);
    let r2 = radius * radius;
    for (out, &d2) in dst.iter_mut().zip(scratch.buf_b.iter()) {
        *out = d2 > r2;
    }
}

/// Fill all interior holes (4-connected `false` regions unreachable from the grid boundary).
fn binary_fill_holes(mask: &mut [bool], width: usize, height: usize) {
    let len = width.saturating_mul(height);
    if width < 3 || height < 3 || mask.len() < len {
        return;
    }
    let mut visited = vec![false; len];
    let mut stack = Vec::with_capacity(width * 2 + height * 2);

    let mut push_if_bg = |x: usize, y: usize| {
        let idx = y * width + x;
        if !mask[idx] && !visited[idx] {
            visited[idx] = true;
            stack.push(idx);
        }
    };

    for x in 0..width {
        push_if_bg(x, 0);
        push_if_bg(x, height - 1);
    }
    for y in 1..height.saturating_sub(1) {
        push_if_bg(0, y);
        push_if_bg(width - 1, y);
    }

    while let Some(idx) = stack.pop() {
        let x = idx % width;
        let y = idx / width;
        if x > 0 {
            let n = idx - 1;
            if !mask[n] && !visited[n] {
                visited[n] = true;
                stack.push(n);
            }
        }
        if x + 1 < width {
            let n = idx + 1;
            if !mask[n] && !visited[n] {
                visited[n] = true;
                stack.push(n);
            }
        }
        if y > 0 {
            let n = idx - width;
            if !mask[n] && !visited[n] {
                visited[n] = true;
                stack.push(n);
            }
        }
        if y + 1 < height {
            let n = idx + width;
            if !mask[n] && !visited[n] {
                visited[n] = true;
                stack.push(n);
            }
        }
    }

    for (m, &ext) in mask.iter_mut().zip(visited.iter()) {
        if !*m && !ext {
            *m = true;
        }
    }
}

/// Separable Gaussian blur of a boolean mask followed by threshold `>= threshold`.
/// Uses branch-free interior horizontal spans and row-major vertical accumulation for LLVM auto-vectorization.
fn gaussian_smooth_mask(
    src: &[bool],
    dst: &mut [bool],
    width: usize,
    height: usize,
    sigma: f32,
    threshold: f32,
    scratch: &mut EdtScratch,
) {
    let len = width.saturating_mul(height);
    if len == 0 || sigma <= 0.15 {
        dst.copy_from_slice(src);
        return;
    }
    let radius = (sigma * 2.5).ceil().clamp(1.0, 48.0) as usize;
    let klen = radius * 2 + 1;
    let mut kernel = vec![0.0_f32; klen];
    let inv_2s2 = 1.0 / (2.0 * sigma * sigma);
    let mut sum = 0.0_f32;
    for (i, kv) in kernel.iter_mut().enumerate() {
        let d = i as f32 - radius as f32;
        let w = (-d * d * inv_2s2).exp();
        *kv = w;
        sum += w;
    }
    let inv_sum = 1.0 / sum.max(1e-6);
    for kv in &mut kernel {
        *kv *= inv_sum;
    }

    // Horizontal pass into scratch.buf_a (contiguous f32 conversion + branch-free interior convolution).
    let r_i32 = radius as i32;
    let w_max = (width - 1) as i32;
    for y in 0..height {
        let row_off = y * width;
        let src_row = &src[row_off..row_off + width];
        let tmp_row = &mut scratch.f_line[..width];
        for (dst_f, &b) in tmp_row.iter_mut().zip(src_row.iter()) {
            *dst_f = if b { 1.0 } else { 0.0 };
        }
        let out_row = &mut scratch.buf_a[row_off..row_off + width];
        let left_end = radius.min(width);
        let right_start = width.saturating_sub(radius).max(left_end);

        for (x, out_val) in out_row.iter_mut().enumerate().take(left_end) {
            let xi = x as i32;
            let mut acc = 0.0_f32;
            for (ki, &kw) in kernel.iter().enumerate() {
                let sx = (xi + ki as i32 - r_i32).clamp(0, w_max) as usize;
                acc += tmp_row[sx] * kw;
            }
            *out_val = acc;
        }
        for x in left_end..right_start {
            let window = &tmp_row[x - radius..x + radius + 1];
            let mut acc = 0.0_f32;
            for (&sv, &kw) in window.iter().zip(kernel.iter()) {
                acc += sv * kw;
            }
            out_row[x] = acc;
        }
        for (x, out_val) in out_row.iter_mut().enumerate().skip(right_start) {
            let xi = x as i32;
            let mut acc = 0.0_f32;
            for (ki, &kw) in kernel.iter().enumerate() {
                let sx = (xi + ki as i32 - r_i32).clamp(0, w_max) as usize;
                acc += tmp_row[sx] * kw;
            }
            *out_val = acc;
        }
    }

    // Vertical pass: outer kernel loop, inner contiguous row loop -> auto-vectorized FMA!
    let h_max = (height - 1) as i32;
    for y in 0..height {
        let yi = y as i32;
        let acc_row = &mut scratch.d_line[..width];
        acc_row.fill(0.0);
        for (ki, &kw) in kernel.iter().enumerate() {
            let sy = (yi + ki as i32 - r_i32).clamp(0, h_max) as usize;
            let src_row = &scratch.buf_a[sy * width..(sy + 1) * width];
            for (acc, &sv) in acc_row.iter_mut().zip(src_row.iter()) {
                *acc += sv * kw;
            }
        }
        let dst_row = &mut dst[y * width..(y + 1) * width];
        for (out_b, &val) in dst_row.iter_mut().zip(acc_row.iter()) {
            *out_b = val >= threshold;
        }
    }
}

/// Count 4-connected foreground components (matches `scipy.ndimage.label` default structure).
fn count_components_4(mask: &[bool], width: usize, height: usize) -> usize {
    let len = width.saturating_mul(height);
    if len == 0 || mask.len() < len {
        return 0;
    }
    let mut visited = vec![false; len];
    let mut stack = Vec::new();
    let mut count = 0usize;

    for start in 0..len {
        if !mask[start] || visited[start] {
            continue;
        }
        count += 1;
        visited[start] = true;
        stack.push(start);
        while let Some(idx) = stack.pop() {
            let x = idx % width;
            let y = idx / width;
            if x > 0 {
                let n = idx - 1;
                if mask[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
                }
            }
            if x + 1 < width {
                let n = idx + 1;
                if mask[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
                }
            }
            if y > 0 {
                let n = idx - width;
                if mask[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
                }
            }
            if y + 1 < height {
                let n = idx + width;
                if mask[n] && !visited[n] {
                    visited[n] = true;
                    stack.push(n);
                }
            }
        }
    }
    count
}

/// Moore-Neighbor clockwise outer boundary tracer on a 1px zero-padded mask.
pub fn trace_outer_contour(mask: &[bool], width: usize, height: usize) -> Vec<[f32; 2]> {
    let len = width.saturating_mul(height);
    if width == 0 || height == 0 || mask.len() < len {
        return Vec::new();
    }
    let pw = width + 2;
    let ph = height + 2;
    let mut padded = vec![false; pw * ph];
    let mut start: Option<(usize, usize)> = None;
    for y in 0..height {
        let src_row = y * width;
        let dst_row = (y + 1) * pw + 1;
        for x in 0..width {
            if mask[src_row + x] {
                padded[dst_row + x] = true;
                if start.is_none() {
                    start = Some((x + 1, y + 1));
                }
            }
        }
    }
    let Some((sx, sy)) = start else {
        return Vec::new();
    };

    const DIRS: [(i32, i32); 8] = [
        (0, -1),
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
        (1, 0),
        (1, -1),
    ];

    let mut pts = Vec::with_capacity(width + height);
    pts.push([(sx - 1) as f32, (sy - 1) as f32]);
    let mut cx = sx as i32;
    let mut cy = sy as i32;
    let mut back_dir = 0usize;
    let max_steps = len.saturating_mul(2).max(16);

    for _ in 0..max_steps {
        let mut found = false;
        for k in 0..8 {
            let d = (back_dir + k) % 8;
            let nx = cx + DIRS[d].1;
            let ny = cy + DIRS[d].0;
            if nx >= 0
                && ny >= 0
                && (nx as usize) < pw
                && (ny as usize) < ph
                && padded[ny as usize * pw + nx as usize]
            {
                cx = nx;
                cy = ny;
                back_dir = (d + 5) % 8;
                if cx as usize == sx && cy as usize == sy {
                    return pts;
                }
                pts.push([(cx - 1) as f32, (cy - 1) as f32]);
                found = true;
                break;
            }
        }
        if !found {
            break;
        }
    }
    pts
}

fn rdp_open(seq: &[[f32; 2]], eps: f32) -> Vec<[f32; 2]> {
    if seq.len() <= 2 {
        return seq.to_vec();
    }
    let a = seq[0];
    let b = seq[seq.len() - 1];
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let den = dx.hypot(dy);
    let mut best_d = -1.0_f32;
    let mut best_i = 0usize;
    for (i, p) in seq.iter().enumerate().take(seq.len() - 1).skip(1) {
        let d = if den < 1e-6 {
            (p[0] - a[0]).hypot(p[1] - a[1])
        } else {
            (dy * p[0] - dx * p[1] + b[0] * a[1] - b[1] * a[0]).abs() / den
        };
        if d > best_d {
            best_d = d;
            best_i = i;
        }
    }
    if best_d > eps && best_i > 0 && best_i + 1 < seq.len() {
        let mut left = rdp_open(&seq[..=best_i], eps);
        let right = rdp_open(&seq[best_i..], eps);
        left.pop();
        left.extend_from_slice(&right);
        left
    } else {
        vec![a, b]
    }
}

/// Closed-loop Ramer-Douglas-Peucker simplification splitting at the diameter point from `pts[0]`.
pub fn rdp_closed(pts: &[[f32; 2]], eps: f32) -> Vec<[f32; 2]> {
    if pts.len() < 6 {
        return pts.to_vec();
    }
    let p0 = pts[0];
    let mut far = 1usize;
    let mut far_d2 = -1.0_f32;
    for (i, p) in pts.iter().enumerate().skip(1) {
        let dx = p[0] - p0[0];
        let dy = p[1] - p0[1];
        let d2 = dx * dx + dy * dy;
        if d2 > far_d2 {
            far_d2 = d2;
            far = i;
        }
    }
    let mut first_half = rdp_open(&pts[..=far], eps);
    first_half.pop();

    let mut second_in = Vec::with_capacity(pts.len() - far + 1);
    second_in.extend_from_slice(&pts[far..]);
    second_in.push(pts[0]);
    let mut second_half = rdp_open(&second_in, eps);
    second_half.pop();

    first_half.extend_from_slice(&second_half);
    first_half
}

/// Closed Chaikin corner-cutting polygon smoother.
pub fn chaikin_closed(pts: &[[f32; 2]], iters: u8) -> Vec<[f32; 2]> {
    if pts.len() < 3 || iters == 0 {
        return pts.to_vec();
    }
    let mut cur = pts.to_vec();
    for _ in 0..iters.min(4) {
        let n = cur.len();
        let mut nxt = Vec::with_capacity(n * 2);
        for i in 0..n {
            let p0 = cur[i];
            let p1 = cur[(i + 1) % n];
            nxt.push([0.75 * p0[0] + 0.25 * p1[0], 0.75 * p0[1] + 0.25 * p1[1]]);
            nxt.push([0.25 * p0[0] + 0.75 * p1[0], 0.25 * p0[1] + 0.75 * p1[1]]);
        }
        cur = nxt;
    }
    cur
}

/// Convert closed local control points into a smooth midpoint quadratic Bezier SVG path translated by `(ox, oy)`.
pub fn local_points_to_svg_path(pts: &[[f32; 2]], ox: f32, oy: f32) -> String {
    let n = pts.len();
    if n < 3 {
        return String::new();
    }
    let first = [ox + pts[0][0], oy + pts[0][1]];
    let last = [ox + pts[n - 1][0], oy + pts[n - 1][1]];
    let m0 = [(last[0] + first[0]) * 0.5, (last[1] + first[1]) * 0.5];
    let mut out = String::with_capacity(n * 26 + 24);
    use std::fmt::Write as _;
    let _ = write!(out, "M {:.2},{:.2}", m0[0], m0[1]);
    for i in 0..n {
        let p = [ox + pts[i][0], oy + pts[i][1]];
        let pn = [ox + pts[(i + 1) % n][0], oy + pts[(i + 1) % n][1]];
        let mid = [(p[0] + pn[0]) * 0.5, (p[1] + pn[1]) * 0.5];
        let _ = write!(out, " Q {:.2},{:.2} {:.2},{:.2}", p[0], p[1], mid[0], mid[1]);
    }
    out.push_str(" Z");
    out
}

/// Exact SVG rounded rectangle path for `(x, y, w, h, r)`.
pub fn rounded_rect_svg_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let r = r.clamp(0.0, (w * 0.5).min(h * 0.5));
    if r <= 0.1 {
        return format!(
            "M {x:.2},{y:.2} L {:.2},{y:.2} L {:.2},{:.2} L {x:.2},{:.2} Z",
            x + w,
            x + w,
            y + h,
            y + h
        );
    }
    format!(
        "M {:.2},{:.2} L {:.2},{:.2} A {r:.2},{r:.2} 0 0,1 {:.2},{:.2} L {:.2},{:.2} A {r:.2},{r:.2} 0 0,1 {:.2},{:.2} L {:.2},{:.2} A {r:.2},{r:.2} 0 0,1 {:.2},{:.2} L {:.2},{:.2} A {r:.2},{r:.2} 0 0,1 {:.2},{:.2} Z",
        x + r,
        y,
        x + w - r,
        y,
        x + w,
        y + r,
        x + w,
        y + h - r,
        x + w - r,
        y + h,
        x + r,
        y + h,
        x,
        y + h - r,
        x,
        y + r,
        x + r,
        y
    )
}

/// Exact SVG circle path centered at `(cx, cy)` with radius `r`.
pub fn circle_svg_path(cx: f32, cy: f32, r: f32) -> String {
    let r = r.max(1.0);
    format!(
        "M {:.2},{cy:.2} A {r:.2},{r:.2} 0 1,0 {:.2},{cy:.2} A {r:.2},{r:.2} 0 1,0 {:.2},{cy:.2} Z",
        cx - r,
        cx + r,
        cx - r
    )
}

/// Sample polygon approximation of a rounded rect in local coordinates `(0..w, 0..h)`.
fn rounded_rect_local_points(w: f32, h: f32, r: f32) -> Vec<[f32; 2]> {
    let r = r.clamp(0.0, (w * 0.5).min(h * 0.5));
    let mut pts = Vec::with_capacity(24);
    let corners = [
        (w - r, r, -PI * 0.5, 0.0),
        (w - r, h - r, 0.0, PI * 0.5),
        (r, h - r, PI * 0.5, PI),
        (r, r, PI, PI * 1.5),
    ];
    for (cx, cy, a0, a1) in corners {
        for s in 0..=4 {
            let t = s as f32 / 4.0;
            let a = a0 + (a1 - a0) * t;
            pts.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    pts
}

fn circle_local_points(w: f32, h: f32) -> Vec<[f32; 2]> {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let r = (w.min(h) * 0.48).max(1.0);
    (0..32)
        .map(|i| {
            let a = (i as f32 / 32.0) * 2.0 * PI;
            [cx + r * a.cos(), cy + r * a.sin()]
        })
        .collect()
}

/// Validate that an SVG `<path d="...">` string contains ONLY safe path command & numeric tokens
/// (`[MmLlHhVvCcSsQqTtAaZz0-9.,\s+-]`) so user-supplied paths can never inject XML attributes or tags.
#[inline]
fn is_safe_svg_path_data(d: &str) -> bool {
    !d.is_empty()
        && d.bytes().all(|b| {
            matches!(
                b,
                b'M' | b'm'
                    | b'L'
                    | b'l'
                    | b'H'
                    | b'h'
                    | b'V'
                    | b'v'
                    | b'C'
                    | b'c'
                    | b'S'
                    | b's'
                    | b'Q'
                    | b'q'
                    | b'T'
                    | b't'
                    | b'A'
                    | b'a'
                    | b'Z'
                    | b'z'
                    | b'0'..=b'9'
                    | b'.'
                    | b','
                    | b'+'
                    | b'-'
                    | b' '
                    | b'\t'
                    | b'\r'
                    | b'\n'
            )
        })
}

#[inline]
fn fnv1a_64_update(hash: &mut u64, bytes: &[u8]) {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(PRIME);
    }
}

#[allow(clippy::too_many_arguments)]
fn hash_diecut_key(
    constraints: &DieCutConstraints,
    alpha_mask: &[u8],
    mask_w: u32,
    mask_h: u32,
    slot_w: f32,
    slot_h: f32,
    rel_icon_rect: Rect,
    preview_scale: f32,
) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    let mut hash = OFFSET_BASIS;
    fnv1a_64_update(&mut hash, &mask_w.to_le_bytes());
    fnv1a_64_update(&mut hash, &mask_h.to_le_bytes());
    fnv1a_64_update(&mut hash, &((slot_w * 4.0).round() as i32).to_le_bytes());
    fnv1a_64_update(&mut hash, &((slot_h * 4.0).round() as i32).to_le_bytes());
    fnv1a_64_update(&mut hash, &((rel_icon_rect.x * 4.0).round() as i32).to_le_bytes());
    fnv1a_64_update(&mut hash, &((rel_icon_rect.y * 4.0).round() as i32).to_le_bytes());
    fnv1a_64_update(&mut hash, &((rel_icon_rect.width * 4.0).round() as i32).to_le_bytes());
    fnv1a_64_update(&mut hash, &((rel_icon_rect.height * 4.0).round() as i32).to_le_bytes());
    fnv1a_64_update(&mut hash, &((preview_scale * 100.0).round() as i32).to_le_bytes());
    for f in [
        constraints.pad_px,
        constraints.min_waist_ratio,
        constraints.max_perimeter_ratio,
        constraints.upper_min_width_ratio,
        constraints.close_radius_px,
        constraints.open_radius_px,
        constraints.base_radius_px,
        constraints.lower_base_ratio,
        constraints.max_overflow_px[0],
        constraints.max_overflow_px[1],
        constraints.fillet_radius_px,
    ] {
        fnv1a_64_update(&mut hash, &f.to_bits().to_le_bytes());
    }
    fnv1a_64_update(
        &mut hash,
        &[constraints.smooth_iters, u8::from(constraints.fallback_to_rounded)],
    );
    fnv1a_64_update(&mut hash, alpha_mask);
    hash
}

/// Bilinearly sample an 8-bit alpha buffer `(w, h)` at floating-point pixel coordinates `(sx, sy)`.
#[inline]
fn sample_alpha_bilinear(alpha: &[u8], w: u32, h: u32, sx: f32, sy: f32) -> f32 {
    let sx = sx.clamp(0.0, (w.saturating_sub(1)) as f32);
    let sy = sy.clamp(0.0, (h.saturating_sub(1)) as f32);
    let x0 = (sx.floor() as u32).min(w - 1);
    let y0 = (sy.floor() as u32).min(h - 1);
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = sx - x0 as f32;
    let fy = sy - y0 as f32;

    let a00 = f32::from(alpha[(y0 * w + x0) as usize]);
    let a10 = f32::from(alpha[(y0 * w + x1) as usize]);
    let a01 = f32::from(alpha[(y1 * w + x0) as usize]);
    let a11 = f32::from(alpha[(y1 * w + x1) as usize]);
    let top = a00 * (1.0 - fx) + a10 * fx;
    let bot = a01 * (1.0 - fx) + a11 * fx;
    top * (1.0 - fy) + bot * fy
}

/// Solve any [`ContourPolicy`] using the process-wide thread-safe `fnv1a_64` [`DieCutCache`] at `1.0×` scale.
///
/// Returned `svg_path` is positioned at `(slot_rect.x, slot_rect.y)`.
pub fn solve_contour_policy(
    policy: &ContourPolicy,
    alpha_mask: Option<(&[u8], u32, u32)>,
    slot_rect: Rect,
    icon_rect: Rect,
    node_id: &str,
) -> ResolvedContour {
    solve_contour_policy_scaled(policy, alpha_mask, slot_rect, icon_rect, node_id, 1.0)
}

/// HiDPI-aware [`solve_contour_policy`]: scales `FixedRounded` radii and `ConstrainedDieCut`
/// pixel paddings/safe-zone bounds by `preview_scale` (clamped `[0.25, 3.0]`), avoids 4× double-supersampling
/// inside the 2D EDT grid, and releases the global cache mutex before running expensive EDT solves.
pub fn solve_contour_policy_scaled(
    policy: &ContourPolicy,
    alpha_mask: Option<(&[u8], u32, u32)>,
    slot_rect: Rect,
    icon_rect: Rect,
    node_id: &str,
    preview_scale: f32,
) -> ResolvedContour {
    let ps = preview_scale.clamp(0.25, 3.0);
    match policy {
        ContourPolicy::ConstrainedDieCut(constraints) => {
            // Fast path: check global cache with a short-lived lock, then release the Mutex BEFORE
            // running the expensive 2D EDT + contour solve so concurrent renders never serialize.
            let slot_w = slot_rect.width.max(8.0);
            let slot_h = slot_rect.height.max(8.0);
            let rel_icon = Rect::new(
                icon_rect.x - slot_rect.x,
                icon_rect.y - slot_rect.y,
                icon_rect.width.max(2.0),
                icon_rect.height.max(2.0),
            );
            let cache_lookup_meta = alpha_mask.and_then(|(alpha, mask_w, mask_h)| {
                let expected_len = (mask_w as usize).saturating_mul(mask_h as usize);
                if mask_w < 2 || mask_h < 2 || alpha.len() < expected_len {
                    None
                } else {
                    let key = hash_diecut_key(
                        constraints,
                        &alpha[..expected_len],
                        mask_w,
                        mask_h,
                        slot_w,
                        slot_h,
                        rel_icon,
                        ps,
                    );
                    Some((key, mask_w, mask_h))
                }
            });

            if let Some((key, mask_w, mask_h)) = cache_lookup_meta {
                let t0 = Instant::now();
                let hit_opt = if let Ok(mut guard) = global_diecut_cache().lock() {
                    guard.get(key, mask_w, mask_h, slot_w, slot_h)
                } else {
                    None
                };
                if let Some(hit) = hit_opt {
                    let svg_path = if hit.used_rounded_fallback {
                        rounded_rect_svg_path(
                            slot_rect.x,
                            slot_rect.y,
                            hit.slot_w,
                            hit.slot_h,
                            hit.base_radius_px,
                        )
                    } else {
                        local_points_to_svg_path(&hit.local_points, slot_rect.x, slot_rect.y)
                    };
                    let mut tele = hit.telemetry_template;
                    tele.node_id = node_id.to_owned();
                    tele.cache_hit = true;
                    tele.compute_ms = t0.elapsed().as_secs_f32() * 1000.0;
                    return ResolvedContour {
                        svg_path,
                        local_points: hit.local_points,
                        telemetry: tele,
                    };
                }
            }

            // Cache miss (or invalid mask): compute completely outside the global mutex!
            let solved = solve_constrained_die_cut_with_cache_scaled(
                constraints,
                alpha_mask,
                slot_rect,
                icon_rect,
                node_id,
                None,
                ps,
            );

            // Re-acquire lock solely to insert the freshly solved silhouette entry.
            if let Some((key, mask_w, mask_h)) = cache_lookup_meta
                && let Some((alpha, _, _)) = alpha_mask
                && alpha
                    .iter()
                    .take((mask_w as usize).saturating_mul(mask_h as usize))
                    .any(|&a| a > 110)
            {
                let rb = (constraints.base_radius_px * ps)
                    .min(slot_w * 0.42)
                    .min(slot_h * 0.35)
                    .max(2.0 * ps);
                let entry = CachedDieCutEntry {
                    local_points: solved.local_points.clone(),
                    used_rounded_fallback: solved.telemetry.fallback_triggered,
                    base_radius_px: rb,
                    mask_w,
                    mask_h,
                    slot_w,
                    slot_h,
                    telemetry_template: solved.telemetry.clone(),
                    last_used: 0,
                };
                if let Ok(mut guard) = global_diecut_cache().lock() {
                    guard.insert(key, entry);
                }
            }

            solved
        }
        _ => solve_contour_policy_with_cache_scaled(
            policy,
            alpha_mask,
            slot_rect,
            icon_rect,
            node_id,
            None,
            ps,
        ),
    }
}

/// Solve any [`ContourPolicy`] with an optional caller-owned [`DieCutCache`] (ideal for isolated tests).
pub fn solve_contour_policy_with_cache(
    policy: &ContourPolicy,
    alpha_mask: Option<(&[u8], u32, u32)>,
    slot_rect: Rect,
    icon_rect: Rect,
    node_id: &str,
    cache: Option<&mut DieCutCache>,
) -> ResolvedContour {
    solve_contour_policy_with_cache_scaled(
        policy,
        alpha_mask,
        slot_rect,
        icon_rect,
        node_id,
        cache,
        1.0,
    )
}

/// HiDPI-aware [`solve_contour_policy_with_cache`].
pub fn solve_contour_policy_with_cache_scaled(
    policy: &ContourPolicy,
    alpha_mask: Option<(&[u8], u32, u32)>,
    slot_rect: Rect,
    icon_rect: Rect,
    node_id: &str,
    cache: Option<&mut DieCutCache>,
    preview_scale: f32,
) -> ResolvedContour {
    let ps = preview_scale.clamp(0.25, 3.0);
    match policy {
        ContourPolicy::FixedRounded { radius_px } => {
            let r = (radius_px * ps).clamp(0.0, (slot_rect.width * 0.5).min(slot_rect.height * 0.5));
            let local_points = rounded_rect_local_points(slot_rect.width, slot_rect.height, r);
            let vcount = local_points.len();
            ResolvedContour {
                svg_path: rounded_rect_svg_path(
                    slot_rect.x,
                    slot_rect.y,
                    slot_rect.width,
                    slot_rect.height,
                    r,
                ),
                local_points,
                telemetry: DieCutTelemetry {
                    node_id: node_id.to_owned(),
                    policy_kind: "fixed_rounded".to_owned(),
                    components: 1,
                    min_waist_ratio: 1.0,
                    upper_width_ratio: 1.0,
                    label_safe_coverage: 1.0,
                    overflow_px: [0.0, 0.0, 0.0],
                    perimeter_ratio: 1.0,
                    vertex_count: vcount,
                    compute_ms: 0.01,
                    cache_hit: false,
                    fallback_triggered: false,
                    fallback_reasons: Vec::new(),
                },
            }
        }
        ContourPolicy::FixedCircle => {
            let r = (slot_rect.width.min(slot_rect.height) * 0.48).max(1.0);
            let local_points = circle_local_points(slot_rect.width, slot_rect.height);
            let vcount = local_points.len();
            ResolvedContour {
                svg_path: circle_svg_path(slot_rect.center_x(), slot_rect.center_y(), r),
                local_points,
                telemetry: DieCutTelemetry {
                    node_id: node_id.to_owned(),
                    policy_kind: "fixed_circle".to_owned(),
                    components: 1,
                    min_waist_ratio: 1.0,
                    upper_width_ratio: 1.0,
                    label_safe_coverage: 1.0,
                    overflow_px: [0.0, 0.0, 0.0],
                    perimeter_ratio: 1.0,
                    vertex_count: vcount,
                    compute_ms: 0.01,
                    cache_hit: false,
                    fallback_triggered: false,
                    fallback_reasons: Vec::new(),
                },
            }
        }
        ContourPolicy::CustomPath(svg_d) => {
            let trimmed = svg_d.trim();
            let fb_r = default_base_radius_px() * ps;
            let (path, fallback, reasons) = if trimmed.is_empty() {
                (
                    rounded_rect_svg_path(
                        slot_rect.x,
                        slot_rect.y,
                        slot_rect.width,
                        slot_rect.height,
                        fb_r,
                    ),
                    true,
                    vec!["empty_custom_path".to_owned()],
                )
            } else if !is_safe_svg_path_data(trimmed) {
                (
                    rounded_rect_svg_path(
                        slot_rect.x,
                        slot_rect.y,
                        slot_rect.width,
                        slot_rect.height,
                        fb_r,
                    ),
                    true,
                    vec!["invalid_custom_path_chars".to_owned()],
                )
            } else {
                (trimmed.to_owned(), false, Vec::new())
            };
            ResolvedContour {
                svg_path: path,
                local_points: rounded_rect_local_points(slot_rect.width, slot_rect.height, fb_r),
                telemetry: DieCutTelemetry {
                    node_id: node_id.to_owned(),
                    policy_kind: "custom_path".to_owned(),
                    components: 1,
                    min_waist_ratio: 1.0,
                    upper_width_ratio: 1.0,
                    label_safe_coverage: 1.0,
                    overflow_px: [0.0, 0.0, 0.0],
                    perimeter_ratio: 1.0,
                    vertex_count: 20,
                    compute_ms: 0.01,
                    cache_hit: false,
                    fallback_triggered: fallback,
                    fallback_reasons: reasons,
                },
            }
        }
        ContourPolicy::ConstrainedDieCut(constraints) => solve_constrained_die_cut_with_cache_scaled(
            constraints,
            alpha_mask,
            slot_rect,
            icon_rect,
            node_id,
            cache,
            ps,
        ),
    }
}

/// Core Pure-Rust 2D FH-EDT `ConstrainedDieCut` solver with two-zone silhouette fusion,
/// `upper_min_width_ratio` pear-taper guard, hard invariant checks, deterministic fallback,
/// and `fnv1a_64` LRU caching.
pub fn solve_constrained_die_cut_with_cache(
    constraints: &DieCutConstraints,
    alpha_mask: Option<(&[u8], u32, u32)>,
    slot_rect: Rect,
    icon_rect: Rect,
    node_id: &str,
    cache: Option<&mut DieCutCache>,
) -> ResolvedContour {
    solve_constrained_die_cut_with_cache_scaled(
        constraints,
        alpha_mask,
        slot_rect,
        icon_rect,
        node_id,
        cache,
        1.0,
    )
}

/// HiDPI-aware [`solve_constrained_die_cut_with_cache`].
pub fn solve_constrained_die_cut_with_cache_scaled(
    constraints: &DieCutConstraints,
    alpha_mask: Option<(&[u8], u32, u32)>,
    slot_rect: Rect,
    icon_rect: Rect,
    node_id: &str,
    mut cache: Option<&mut DieCutCache>,
    preview_scale: f32,
) -> ResolvedContour {
    let t0 = Instant::now();
    let ps = preview_scale.clamp(0.25, 3.0);
    let slot_w = slot_rect.width.max(8.0);
    let slot_h = slot_rect.height.max(8.0);
    let rb = (constraints.base_radius_px * ps)
        .min(slot_w * 0.42)
        .min(slot_h * 0.35)
        .max(2.0 * ps);

    let make_fallback = |reasons: Vec<String>,
                         components: usize,
                         min_waist: f32,
                         upper_w: f32,
                         safe_cov: f32,
                         overflow: [f32; 3],
                         perim_ratio: f32,
                         elapsed_ms: f32|
     -> ResolvedContour {
        let local_points = rounded_rect_local_points(slot_w, slot_h, rb);
        let vcount = local_points.len();
        ResolvedContour {
            svg_path: rounded_rect_svg_path(slot_rect.x, slot_rect.y, slot_w, slot_h, rb),
            local_points,
            telemetry: DieCutTelemetry {
                node_id: node_id.to_owned(),
                policy_kind: "constrained_die_cut".to_owned(),
                components,
                min_waist_ratio: min_waist,
                upper_width_ratio: upper_w,
                label_safe_coverage: safe_cov,
                overflow_px: overflow,
                perimeter_ratio: perim_ratio,
                vertex_count: vcount,
                compute_ms: elapsed_ms,
                cache_hit: false,
                fallback_triggered: true,
                fallback_reasons: reasons,
            },
        }
    };

    // Guard against missing, empty, or corrupted alpha masks.
    let Some((alpha, mask_w, mask_h)) = alpha_mask else {
        return make_fallback(
            vec!["missing_alpha_mask".to_owned()],
            0,
            0.0,
            0.0,
            0.0,
            [0.0; 3],
            1.0,
            t0.elapsed().as_secs_f32() * 1000.0,
        );
    };
    let expected_len = (mask_w as usize).saturating_mul(mask_h as usize);
    if mask_w < 2 || mask_h < 2 || alpha.len() < expected_len {
        return make_fallback(
            vec!["invalid_alpha_dimensions".to_owned()],
            0,
            0.0,
            0.0,
            0.0,
            [0.0; 3],
            1.0,
            t0.elapsed().as_secs_f32() * 1000.0,
        );
    }
    let fg_alpha_count = alpha[..expected_len].iter().filter(|&&a| a > 110).count();
    if fg_alpha_count == 0 {
        return make_fallback(
            vec!["empty_alpha_mask".to_owned()],
            0,
            0.0,
            0.0,
            0.0,
            [0.0; 3],
            1.0,
            t0.elapsed().as_secs_f32() * 1000.0,
        );
    }

    let rel_icon = Rect::new(
        icon_rect.x - slot_rect.x,
        icon_rect.y - slot_rect.y,
        icon_rect.width.max(2.0),
        icon_rect.height.max(2.0),
    );
    let cache_key = hash_diecut_key(
        constraints,
        &alpha[..expected_len],
        mask_w,
        mask_h,
        slot_w,
        slot_h,
        rel_icon,
        ps,
    );

    if let Some(c) = cache.as_deref_mut()
        && let Some(hit) = c.get(cache_key, mask_w, mask_h, slot_w, slot_h)
    {
        let svg_path = if hit.used_rounded_fallback {
            rounded_rect_svg_path(slot_rect.x, slot_rect.y, hit.slot_w, hit.slot_h, hit.base_radius_px)
        } else {
            local_points_to_svg_path(&hit.local_points, slot_rect.x, slot_rect.y)
        };
        let mut tele = hit.telemetry_template;
        tele.node_id = node_id.to_owned();
        tele.cache_hit = true;
        tele.compute_ms = t0.elapsed().as_secs_f32() * 1000.0;
        return ResolvedContour {
            svg_path,
            local_points: hit.local_points,
            telemetry: tele,
        };
    }

    // Avoid 4x double-supersampling when `slot_rect` is already scaled for HiDPI/Retina (`ps >= 2.0`):
    // `s = (2.0 / ps).clamp(1.0, 2.0)` keeps exact 0.5-logical-px EDT precision at both 1x and 2x!
    let s = (2.0 / ps).clamp(1.0, 2.0);
    let eff_s = ps * s;
    let pad_l = 16.0_f32 * ps;
    let gw = ((slot_w + 2.0 * pad_l) * s).round().clamp(16.0, 1024.0) as usize;
    let gh = ((slot_h + 2.0 * pad_l) * s).round().clamp(16.0, 1024.0) as usize;
    let grid_len = gw * gh;

    let y_split = slot_h * constraints.lower_base_ratio.clamp(0.30, 0.80);
    let max_ox = constraints.max_overflow_px[0].max(0.0) * ps;
    let max_ot = constraints.max_overflow_px[1].max(0.0) * ps;

    let mut lower_base = vec![false; grid_len];
    let mut spatial_clamp = vec![false; grid_len];
    let mut waist_and_dome = vec![false; grid_len];

    // Precompute Zone C (cosine-tapered waist bridge + upper_min_width_ratio pear-taper guard).
    let cx_l = slot_w * 0.5;
    let y_top_b = (rel_icon.y + rel_icon.height * 0.28)
        .max(12.0 * ps)
        .min(y_split);
    let y_bot_b = (y_split + 8.0 * ps).min(slot_h);
    let icon_w_ratio = (rel_icon.width / slot_w).clamp(0.0, 1.0);
    let eff_upper_min = constraints.upper_min_width_ratio.clamp(0.35, 0.98);
    // Wide-card narrow-icon pear-taper protection: when icon_w / slot_w < 0.58,
    // softly lift the shoulder width floor toward a clean rounded silhouette.
    let narrow_excess = ((0.58 - icon_w_ratio) / 0.28).clamp(0.0, 1.0);
    let guarded_upper_ratio =
        (eff_upper_min + (0.86 - eff_upper_min).max(0.0) * narrow_excess * 0.45).clamp(0.35, 0.96);
    let top_hw = (rel_icon.width * 0.5 + 8.5 * ps)
        .max(slot_w * 0.5 * guarded_upper_ratio)
        .min(slot_w * 0.48);
    let min_dome_cy = y_top_b + 10.0 * ps;
    let min_dome_ry = ((min_dome_cy - rel_icon.y.max(5.0 * ps)) * 0.92).max(16.0 * ps);
    let rb2 = rb * rb;

    for gy in 0..gh {
        let ly = gy as f32 / s - pad_l;
        let row_off = gy * gw;
        let in_y_clamp = ly >= -max_ot && ly <= slot_h;
        let in_y_lower = ly >= y_split && ly <= slot_h;

        let t_y = ((ly - y_top_b) / (y_bot_b - y_top_b).max(1.0)).clamp(0.0, 1.0);
        let st = t_y * t_y * (3.0 - 2.0 * t_y);
        let cur_hw = top_hw * (1.0 - st) + (slot_w * 0.5) * st;
        let in_waist_y = ly >= y_top_b && ly <= y_bot_b;
        let in_dome_y = ly <= min_dome_cy + 2.0 * ps;
        let dome_dy_n = (ly - min_dome_cy).min(0.0) / min_dome_ry;
        let dome_y2 = dome_dy_n * dome_dy_n;

        for gx in 0..gw {
            let lx = gx as f32 / s - pad_l;
            let idx = row_off + gx;

            if in_y_clamp && lx >= -max_ox && lx <= slot_w + max_ox {
                spatial_clamp[idx] = true;
            }

            if in_y_lower && lx >= 0.0 && lx <= slot_w {
                let mut inside = true;
                if lx < rb && ly > slot_h - rb {
                    let dx = lx - rb;
                    let dy = ly - (slot_h - rb);
                    if dx * dx + dy * dy > rb2 {
                        inside = false;
                    }
                } else if lx > slot_w - rb && ly > slot_h - rb {
                    let dx = lx - (slot_w - rb);
                    let dy = ly - (slot_h - rb);
                    if dx * dx + dy * dy > rb2 {
                        inside = false;
                    }
                }
                lower_base[idx] = inside;
            }

            let dx_c = (lx - cx_l).abs();
            let in_waist = in_waist_y && dx_c <= cur_hw;
            let in_dome = if in_dome_y && top_hw > 1e-3 {
                let xn = dx_c / top_hw;
                xn * xn + dome_y2 <= 1.0
            } else {
                false
            };
            waist_and_dome[idx] = in_waist || in_dome;
        }
    }

    // Zone B: Rasterize alpha silhouette into working grid at exact icon rect.
    let mut icon_grid = vec![false; grid_len];
    let iw_px = (rel_icon.width * s).round().max(2.0) as i32;
    let ih_px = (rel_icon.height * s).round().max(2.0) as i32;
    let gx0 = ((rel_icon.x + pad_l) * s).round() as i32;
    let gy0 = ((rel_icon.y + pad_l) * s).round() as i32;
    let sx0 = gx0.max(0) as usize;
    let sy0 = gy0.max(0) as usize;
    let sx1 = (gx0 + iw_px).clamp(0, gw as i32) as usize;
    let sy1 = (gy0 + ih_px).clamp(0, gh as i32) as usize;

    let inv_iw = (mask_w.saturating_sub(1)) as f32 / (iw_px - 1).max(1) as f32;
    let inv_ih = (mask_h.saturating_sub(1)) as f32 / (ih_px - 1).max(1) as f32;
    for gy in sy0..sy1 {
        let src_y = (gy as i32 - gy0) as f32 * inv_ih;
        let row_off = gy * gw;
        for gx in sx0..sx1 {
            let src_x = (gx as i32 - gx0) as f32 * inv_iw;
            if sample_alpha_bilinear(alpha, mask_w, mask_h, src_x, src_y) > 110.0 {
                icon_grid[row_off + gx] = true;
            }
        }
    }

    let mut scratch = EdtScratch::new(gw, gh);
    let mut tmp_a = vec![false; grid_len];
    let mut tmp_b = vec![false; grid_len];
    let mut inv_buf = vec![false; grid_len];

    // Closing: bridge spikes/crown teeth.
    let rc = constraints.close_radius_px.max(0.0) * eff_s;
    morph_dilate_edt(&icon_grid, &mut tmp_a, gw, gh, rc, &mut scratch);
    morph_erode_edt(&tmp_a, &mut inv_buf, &mut tmp_b, gw, gh, rc, &mut scratch);
    for (u, &ig) in tmp_b.iter_mut().zip(icon_grid.iter()) {
        *u |= ig;
    }
    binary_fill_holes(&mut tmp_b, gw, gh);

    // Light opening: gently shave single thin needle spikes.
    if constraints.open_radius_px > 0.2 {
        let ro = constraints.open_radius_px * eff_s;
        morph_erode_edt(&tmp_b, &mut inv_buf, &mut tmp_a, gw, gh, ro, &mut scratch);
        if tmp_a.iter().any(|&v| v) {
            morph_dilate_edt(&tmp_a, &mut tmp_b, gw, gh, ro, &mut scratch);
            binary_fill_holes(&mut tmp_b, gw, gh);
        }
    }

    // Sticker pad expansion + Gaussian smoothing + spatial clamp.
    let r_exp = constraints.pad_px.max(0.0) * eff_s;
    morph_dilate_edt(&tmp_b, &mut tmp_a, gw, gh, r_exp, &mut scratch);
    gaussian_smooth_mask(&tmp_a, &mut tmp_b, gw, gh, 2.7 * eff_s, 0.48, &mut scratch);

    // Fuse Zone A (lower base) + Zone B (clamped upper envelope) + Zone C (waist bridge & dome).
    for i in 0..grid_len {
        let upper_clamped = tmp_b[i] && spatial_clamp[i];
        tmp_a[i] = lower_base[i] || upper_clamped || waist_and_dome[i];
    }

    // Final morphological closing fillet + Gaussian smooth + hole fill + bottom corner lock.
    let rf = constraints.fillet_radius_px.max(0.0) * eff_s;
    morph_dilate_edt(&tmp_a, &mut tmp_b, gw, gh, rf, &mut scratch);
    morph_erode_edt(&tmp_b, &mut inv_buf, &mut tmp_a, gw, gh, rf, &mut scratch);
    gaussian_smooth_mask(&tmp_a, &mut tmp_b, gw, gh, 1.6 * eff_s, 0.50, &mut scratch);
    for i in 0..grid_len {
        tmp_b[i] &= spatial_clamp[i];
    }
    binary_fill_holes(&mut tmp_b, gw, gh);

    let lock_y_start = slot_h - rb * 0.65;
    for gy in 0..gh {
        let ly = gy as f32 / s - pad_l;
        if ly >= lock_y_start {
            let row_off = gy * gw;
            tmp_b[row_off..row_off + gw].copy_from_slice(&lower_base[row_off..row_off + gw]);
        }
    }

    // --- Hard Invariant Validation ---
    let n_comp = count_components_4(&tmp_b, gw, gh);

    let measure_band_min_ratio = |y_start: f32, y_end: f32, samples: usize| -> f32 {
        let mut min_r = 1.0_f32;
        let mut any_row = false;
        for i in 0..samples {
            let frac = if samples <= 1 {
                0.5
            } else {
                i as f32 / (samples - 1) as f32
            };
            let yf = y_start + (y_end - y_start) * frac;
            let ry = ((yf * slot_h + pad_l) * s).round() as i32;
            if ry >= 0 && (ry as usize) < gh {
                any_row = true;
                let row = &tmp_b[ry as usize * gw..(ry as usize + 1) * gw];
                let first_x = row.iter().position(|&v| v);
                let last_x = row.iter().rposition(|&v| v);
                let ratio = match (first_x, last_x) {
                    (Some(x0), Some(x1)) if x1 > x0 => ((x1 - x0) as f32 / s) / slot_w,
                    _ => 0.0,
                };
                if ratio < min_r {
                    min_r = ratio;
                }
            }
        }
        if any_row { min_r } else { 0.0 }
    };

    let min_waist = measure_band_min_ratio(0.42, 0.80, 15);
    let upper_width_ratio = measure_band_min_ratio(0.30, 0.44, 7);

    // Label safe zone coverage near bottom of card (scaled proportionally with `ps`).
    let sz_x0 = (10.0_f32 * ps).min(slot_w * 0.2);
    let sz_x1 = (slot_w - 10.0 * ps).max(slot_w * 0.8);
    let sz_y0 = (slot_h - 26.0 * ps).max(y_split);
    let sz_y1 = (slot_h - 6.0 * ps).max(sz_y0 + 1.0);
    let mut safe_total = 0usize;
    let mut safe_hit = 0usize;
    let mut min_fx = gw;
    let mut max_fx = 0usize;
    let mut min_fy = gh;
    let mut any_fg = false;

    for gy in 0..gh {
        let ly = gy as f32 / s - pad_l;
        let in_sy = ly >= sz_y0 && ly <= sz_y1;
        let row_off = gy * gw;
        for gx in 0..gw {
            let fg = tmp_b[row_off + gx];
            if fg {
                any_fg = true;
                if gx < min_fx {
                    min_fx = gx;
                }
                if gx > max_fx {
                    max_fx = gx;
                }
                if gy < min_fy {
                    min_fy = gy;
                }
            }
            if in_sy {
                let lx = gx as f32 / s - pad_l;
                if lx >= sz_x0 && lx <= sz_x1 {
                    safe_total += 1;
                    if fg {
                        safe_hit += 1;
                    }
                }
            }
        }
    }

    let safe_cov = if safe_total > 0 {
        safe_hit as f32 / safe_total as f32
    } else {
        1.0
    };
    let (over_l, over_r, over_t) = if any_fg {
        (
            (-(min_fx as f32 / s - pad_l)).max(0.0),
            ((max_fx as f32 / s - pad_l) - slot_w).max(0.0),
            (-(min_fy as f32 / s - pad_l)).max(0.0),
        )
    } else {
        (0.0, 0.0, 0.0)
    };

    // Moore boundary tracing -> RDP -> Chaikin smoothing.
    let raw_pts = trace_outer_contour(&tmp_b, gw, gh);
    let simp_pts = rdp_closed(&raw_pts, 1.45 * eff_s);
    let smooth_grid_pts = chaikin_closed(&simp_pts, constraints.smooth_iters);
    let local_pts: Vec<[f32; 2]> = smooth_grid_pts
        .iter()
        .map(|p| [p[0] / s - pad_l, p[1] / s - pad_l])
        .collect();

    let mut perim = 0.0_f32;
    let n_pts = local_pts.len();
    for i in 0..n_pts {
        let a = local_pts[i];
        let b = local_pts[(i + 1) % n_pts];
        perim += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    let base_perim = (2.0 * (slot_w + slot_h) - (8.0 - 2.0 * PI) * rb).max(1.0);
    let perim_ratio = perim / base_perim;
    let all_finite = local_pts
        .iter()
        .all(|p| p[0].is_finite() && p[1].is_finite());

    let mut fails = Vec::new();
    if n_comp != 1 {
        fails.push(format!("components={n_comp}"));
    }
    if min_waist < constraints.min_waist_ratio {
        fails.push(format!("min_waist={min_waist:.2}"));
    }
    if safe_cov < 0.999 {
        fails.push(format!("label_safe_cov={safe_cov:.3}"));
    }
    if over_l.max(over_r) > max_ox + 0.75 * ps || over_t > max_ot + 0.75 * ps {
        fails.push(format!("overflow_lr={:.1},t={over_t:.1}", over_l.max(over_r)));
    }
    if perim_ratio > constraints.max_perimeter_ratio || n_pts < 8 || !all_finite {
        fails.push(format!("perim_ratio={perim_ratio:.2},verts={n_pts}"));
    }

    let must_fallback = n_pts < 8 || !all_finite;
    let triggered_fallback = must_fallback || (!fails.is_empty() && constraints.fallback_to_rounded);

    let (final_local_pts, svg_path) = if triggered_fallback {
        let fb_pts = rounded_rect_local_points(slot_w, slot_h, rb);
        let fb_svg = rounded_rect_svg_path(slot_rect.x, slot_rect.y, slot_w, slot_h, rb);
        (fb_pts, fb_svg)
    } else {
        let svg = local_points_to_svg_path(&local_pts, slot_rect.x, slot_rect.y);
        (local_pts, svg)
    };

    let elapsed_ms = t0.elapsed().as_secs_f32() * 1000.0;
    let telemetry = DieCutTelemetry {
        node_id: node_id.to_owned(),
        policy_kind: "constrained_die_cut".to_owned(),
        components: n_comp,
        min_waist_ratio: (min_waist * 1000.0).round() / 1000.0,
        upper_width_ratio: (upper_width_ratio * 1000.0).round() / 1000.0,
        label_safe_coverage: (safe_cov * 10000.0).round() / 10000.0,
        overflow_px: [
            (over_l / ps * 100.0).round() / 100.0,
            (over_r / ps * 100.0).round() / 100.0,
            (over_t / ps * 100.0).round() / 100.0,
        ],
        perimeter_ratio: (perim_ratio * 1000.0).round() / 1000.0,
        vertex_count: final_local_pts.len(),
        compute_ms: elapsed_ms,
        cache_hit: false,
        fallback_triggered: triggered_fallback,
        fallback_reasons: fails,
    };

    if let Some(c) = cache {
        c.insert(
            cache_key,
            CachedDieCutEntry {
                local_points: final_local_pts.clone(),
                used_rounded_fallback: triggered_fallback,
                base_radius_px: rb,
                mask_w,
                mask_h,
                slot_w,
                slot_h,
                telemetry_template: telemetry.clone(),
                last_used: 0,
            },
        );
    }

    ResolvedContour {
        svg_path,
        local_points: final_local_pts,
        telemetry,
    }
}

/// Load a separate structural silhouette alpha mask from disk (`.png` or `.svg`), returning `(alpha_bytes, w, h)`.
pub fn load_silhouette_override_alpha(path: &str) -> Option<(Vec<u8>, u32, u32)> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stamp = SpriteStampSpec::from_path(trimmed, crate::asset_kit::AssetAnchor::CenterFill);
    let img = stamp.resolve_image()?;
    let w = img.width();
    let h = img.height();
    let mut alpha = Vec::with_capacity((w as usize).saturating_mul(h as usize));
    for p in img.pixels() {
        alpha.push(p.0[3]);
    }
    Some((alpha, w, h))
}

/// Extract an 8-bit alpha mask `(alpha_bytes, w, h)` from any `RgbaImage`.
pub fn rgba_to_alpha_mask(img: &RgbaImage) -> (Vec<u8>, u32, u32) {
    let w = img.width();
    let h = img.height();
    let mut alpha = Vec::with_capacity((w as usize).saturating_mul(h as usize));
    for p in img.pixels() {
        alpha.push(p.0[3]);
    }
    (alpha, w, h)
}

// ---------------------------------------------------------------------------
// Pixel Rendering Helpers for Primitives 1, 2, 3 & 4
// ---------------------------------------------------------------------------

#[inline]
fn color_hex_rgb(c: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

#[inline]
fn stop_opacity_attr(c: Color) -> String {
    if c.a < 255 {
        format!(" stop-opacity=\"{:.4}\"", f32::from(c.a) / 255.0)
    } else {
        String::new()
    }
}

#[inline]
fn fill_opacity_attr(c: Color) -> String {
    if c.a < 255 {
        format!(" fill-opacity=\"{:.4}\"", f32::from(c.a) / 255.0)
    } else {
        String::new()
    }
}

#[inline]
fn stroke_opacity_attr(c: Color) -> String {
    if c.a < 255 {
        format!(" stroke-opacity=\"{:.4}\"", f32::from(c.a) / 255.0)
    } else {
        String::new()
    }
}

#[inline]
fn sample_rgba_bilinear(img: &RgbaImage, sx: f32, sy: f32) -> [f32; 4] {
    let sw = img.width();
    let sh = img.height();
    if sw == 0 || sh == 0 {
        return [0.0; 4];
    }
    let sx = sx.clamp(0.0, (sw - 1) as f32);
    let sy = sy.clamp(0.0, (sh - 1) as f32);
    let ix0 = (sx.floor() as u32).min(sw - 1);
    let iy0 = (sy.floor() as u32).min(sh - 1);
    let ix1 = (ix0 + 1).min(sw - 1);
    let iy1 = (iy0 + 1).min(sh - 1);
    let fx = sx - ix0 as f32;
    let fy = sy - iy0 as f32;

    let p00 = img.get_pixel(ix0, iy0).0;
    let p10 = img.get_pixel(ix1, iy0).0;
    let p01 = img.get_pixel(ix0, iy1).0;
    let p11 = img.get_pixel(ix1, iy1).0;

    let mut out = [0.0_f32; 4];
    for c in 0..4 {
        let top = f32::from(p00[c]) * (1.0 - fx) + f32::from(p10[c]) * fx;
        let bot = f32::from(p01[c]) * (1.0 - fx) + f32::from(p11[c]) * fx;
        out[c] = (top * (1.0 - fy) + bot * fy) / 255.0;
    }
    out
}

/// Blit an RGBA image into `dst` with optional rotation around center and bilinear filtering.
fn blit_rgba_rotated(
    target: &mut LayerBuffer,
    img: &RgbaImage,
    dst: Rect,
    rotate_deg: f32,
    opacity: f32,
) {
    let sw = img.width();
    let sh = img.height();
    if sw == 0 || sh == 0 || dst.width < 0.5 || dst.height < 0.5 || opacity <= 1e-4 {
        return;
    }

    let rad = rotate_deg.to_radians();
    let has_rot = rad.abs() > 1e-3;
    let cx = dst.center_x();
    let cy = dst.center_y();
    let (cos_a, sin_a) = if has_rot {
        (rad.cos(), rad.sin())
    } else {
        (1.0, 0.0)
    };

    let hw = dst.width * 0.5;
    let hh = dst.height * 0.5;
    let bound_hw = if has_rot {
        hw * cos_a.abs() + hh * sin_a.abs() + 1.0
    } else {
        hw
    };
    let bound_hh = if has_rot {
        hw * sin_a.abs() + hh * cos_a.abs() + 1.0
    } else {
        hh
    };

    let x0 = ((cx - bound_hw).floor() as i32).max(0) as u32;
    let y0 = ((cy - bound_hh).floor() as i32).max(0) as u32;
    let x1 = ((cx + bound_hw).ceil() as i32).clamp(0, target.width as i32) as u32;
    let y1 = ((cy + bound_hh).ceil() as i32).clamp(0, target.height as i32) as u32;

    for py in y0..y1 {
        let dy = (py as f32 + 0.5) - cy;
        let dst_row = (py * target.width) as usize;
        for px in x0..x1 {
            let dx = (px as f32 + 0.5) - cx;
            let (lx, ly) = if has_rot {
                // Inverse rotation from screen to sprite-local space
                (dx * cos_a + dy * sin_a, -dx * sin_a + dy * cos_a)
            } else {
                (dx, dy)
            };
            let u = (lx + hw) / dst.width;
            let v = (ly + hh) / dst.height;
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                continue;
            }
            let sx = u * (sw.saturating_sub(1)) as f32;
            let sy = v * (sh.saturating_sub(1)) as f32;
            let mut sample = sample_rgba_bilinear(img, sx, sy);
            sample[3] *= opacity;
            if sample[3] > 1e-4 {
                let idx = dst_row + px as usize;
                target.pixels[idx] = blend_over(sample, target.pixels[idx]);
            }
        }
    }
}

/// Blit an RGBA image tiled horizontally across `span` at natural aspect ratio matching `span.height`.
fn blit_rgba_tiled_x(target: &mut LayerBuffer, img: &RgbaImage, span: Rect, opacity: f32) {
    let sw = img.width();
    let sh = img.height();
    if sw == 0 || sh == 0 || span.width < 0.5 || span.height < 0.5 || opacity <= 1e-4 {
        return;
    }
    let tile_w = (span.height * (sw as f32 / sh as f32)).max(1.0);
    let x0 = (span.x.floor() as i32).max(0) as u32;
    let y0 = (span.y.floor() as i32).max(0) as u32;
    let x1 = (span.right().ceil() as i32).clamp(0, target.width as i32) as u32;
    let y1 = (span.bottom().ceil() as i32).clamp(0, target.height as i32) as u32;

    for py in y0..y1 {
        let v = ((py as f32 + 0.5 - span.y) / span.height).clamp(0.0, 1.0);
        let sy = v * (sh.saturating_sub(1)) as f32;
        let dst_row = (py * target.width) as usize;
        for px in x0..x1 {
            let local_x = (px as f32 + 0.5 - span.x).max(0.0);
            let u = (local_x % tile_w) / tile_w;
            let sx = u * (sw.saturating_sub(1)) as f32;
            let mut sample = sample_rgba_bilinear(img, sx, sy);
            sample[3] *= opacity;
            if sample[3] > 1e-4 {
                let idx = dst_row + px as usize;
                target.pixels[idx] = blend_over(sample, target.pixels[idx]);
            }
        }
    }
}

fn resolve_end_anchor_image(spec: &EndAnchorSpec, target_h: f32) -> Option<(RgbaImage, f32, f32)> {
    let img = spec.stamp.resolve_image()?;
    let nw = img.width().max(1) as f32;
    let nh = img.height().max(1) as f32;
    let aspect = nw / nh;
    let h = target_h.max(4.0);
    let w = (h * aspect).max(4.0);
    Some(((*img).clone(), w, h))
}

fn render_end_anchor(
    spec: &EndAnchorSpec,
    anchor_slot: Rect,
    is_start: bool,
    preview_scale: f32,
    target: &mut LayerBuffer,
) -> bool {
    if !spec.is_configured() {
        return false;
    }
    let ps = preview_scale.clamp(0.25, 3.0);
    let h = spec
        .height_px
        .map(|v| v * ps)
        .unwrap_or_else(|| anchor_slot.height * spec.stamp.scale.clamp(0.1, 4.0));
    let Some((img, ew, eh)) = resolve_end_anchor_image(spec, h) else {
        return false;
    };
    let ex = if is_start {
        anchor_slot.x - ew * spec.anchor_x_frac + spec.stamp.offset[0] * ps
    } else {
        anchor_slot.right() - ew * spec.anchor_x_frac + spec.stamp.offset[0] * ps
    };
    let ey = anchor_slot.bottom() + spec.y_from_bot_px * ps - eh + spec.stamp.offset[1] * ps;
    blit_rgba_rotated(
        target,
        &img,
        Rect::new(ex, ey, ew, eh),
        spec.rotate_deg,
        spec.stamp.opacity.clamp(0.0, 1.0),
    );
    true
}

/// Composite the **Back** pass of a [`SandwichDockSkin`] (`start_back`, `end_back`, and stem-aligned 3-slice `back_rail`).
pub fn render_sandwich_dock_back(
    dock: &SandwichDockSkin,
    first_slot: Rect,
    last_slot: Rect,
    preview_scale: f32,
    shadow_layer: &mut LayerBuffer,
    back_layer: &mut LayerBuffer,
) -> bool {
    let mut drew = false;
    let ps = preview_scale.clamp(0.25, 3.0);

    if let Some(ref sb) = dock.start_back {
        drew |= render_end_anchor(sb, first_slot, true, ps, back_layer);
    }
    if let Some(ref eb) = dock.end_back {
        drew |= render_end_anchor(eb, last_slot, false, ps, back_layer);
    }

    if let Some(ref rail) = dock.back_rail
        && rail.is_configured()
    {
        let stem_ratio = rail.natural_stem_ratio.clamp(0.1, 2.0);
        let shared_bot = first_slot.bottom().max(last_slot.bottom());
        let slot_h = first_slot.height.max(last_slot.height).max(12.0);
        let rail_h = rail
            .height_px
            .map(|h| h * ps)
            .unwrap_or_else(|| (slot_h * stem_ratio).max(8.0));
        let cap_h = (rail_h / stem_ratio).max(rail_h);

        let rx0 = first_slot.x - rail.horizontal_outset_px[0] * ps;
        let rx1 = last_slot.right() + rail.horizontal_outset_px[1] * ps;
        let total_w = (rx1 - rx0).max(16.0);

        let rail_y = if dock.slot_overlap_px > 0.0 {
            shared_bot - dock.slot_overlap_px * ps + rail.y_offset_px * ps
        } else {
            shared_bot + rail.y_offset_px * ps - rail_h
        };
        let rail_bot = rail_y + rail_h;

        // Soft ambient drop shadow behind the rail onto `01_drop_shadow`.
        if rail.shadow_opacity > 0.01 {
            let sh_col = rail
                .shadow_color
                .unwrap_or(Color::rgb(8, 12, 20))
                .to_rgb_f32();
            let sh_op = rail.shadow_opacity.clamp(0.0, 1.0);
            let pad_x = 4.0 * ps;
            let sy0 = ((rail_y + 2.0 * ps).floor() as i32).max(0) as u32;
            let sy1 = ((rail_bot + 7.0 * ps).ceil() as i32).clamp(0, shadow_layer.height as i32) as u32;
            let sx0 = ((rx0 - pad_x).floor() as i32).max(0) as u32;
            let sx1 = ((rx1 + pad_x).ceil() as i32).clamp(0, shadow_layer.width as i32) as u32;
            let cy_sh = rail_y + rail_h * 0.5 + 3.0 * ps;
            let hy_sh = (rail_h * 0.5 + 3.5 * ps).max(1.0);
            for py in sy0..sy1 {
                let dy = ((py as f32 + 0.5 - cy_sh).abs() / hy_sh).clamp(0.0, 1.0);
                let vy = (1.0 - dy * dy).max(0.0);
                for px in sx0..sx1 {
                    let xf = px as f32 + 0.5;
                    let edge_d = (rx0 - xf).max(xf - rx1).max(0.0);
                    let vx = (1.0 - edge_d / (pad_x.max(1.0))).clamp(0.0, 1.0);
                    let a = vy * vx * sh_op * 0.55;
                    if a > 0.004 {
                        shadow_layer.blend_over_px(px, py, [sh_col[0], sh_col[1], sh_col[2], a]);
                    }
                }
            }
        }

        let left_img = rail
            .left_cap
            .as_ref()
            .and_then(|st| st.resolve_image().map(|im| (st, im)));
        let right_img = rail
            .right_cap
            .as_ref()
            .and_then(|st| st.resolve_image().map(|im| (st, im)));
        let mid_img = rail
            .mid_tile
            .as_ref()
            .and_then(|st| st.resolve_image().map(|im| (st, im)));

        let mut left_w = left_img.as_ref().map_or(0.0, |(st, im)| {
            let asp = im.width().max(1) as f32 / im.height().max(1) as f32;
            cap_h * st.scale.clamp(0.1, 4.0) * asp
        });
        let mut right_w = right_img.as_ref().map_or(0.0, |(st, im)| {
            let asp = im.width().max(1) as f32 / im.height().max(1) as f32;
            cap_h * st.scale.clamp(0.1, 4.0) * asp
        });

        let mut eff_cap_h = cap_h;
        if left_w + right_w > total_w && (left_w + right_w) > 1e-4 {
            let shrink = total_w / (left_w + right_w);
            left_w *= shrink;
            right_w *= shrink;
            eff_cap_h *= shrink;
        }

        // 1. Mid tile spans strictly between left and right caps at exact stem height `rail_h`.
        if let Some((st, im)) = mid_img {
            let mid_x = rx0 + left_w;
            let mid_w = (total_w - left_w - right_w).max(0.0);
            if mid_w >= 0.5 {
                let span = Rect::new(
                    mid_x + st.offset[0] * ps,
                    rail_y + st.offset[1] * ps,
                    mid_w,
                    rail_h,
                );
                let op = st.opacity.clamp(0.0, 1.0);
                if rail.tile_mid {
                    blit_rgba_tiled_x(back_layer, &im, span, op);
                } else {
                    blit_rgba_rotated(back_layer, &im, span, 0.0, op);
                }
                drew = true;
            }
        }

        // 2. Left & right 3-slice caps bottom-aligned to `rail_bot` so stem meets seamlessly.
        if let Some((st, im)) = left_img {
            let ch = eff_cap_h * st.scale.clamp(0.1, 4.0);
            let dst = Rect::new(
                rx0 + st.offset[0] * ps,
                rail_bot - ch + st.offset[1] * ps,
                left_w,
                ch,
            );
            blit_rgba_rotated(back_layer, &im, dst, 0.0, st.opacity.clamp(0.0, 1.0));
            drew = true;
        }
        if let Some((st, im)) = right_img {
            let ch = eff_cap_h * st.scale.clamp(0.1, 4.0);
            let dst = Rect::new(
                rx1 - right_w + st.offset[0] * ps,
                rail_bot - ch + st.offset[1] * ps,
                right_w,
                ch,
            );
            blit_rgba_rotated(back_layer, &im, dst, 0.0, st.opacity.clamp(0.0, 1.0));
            drew = true;
        }
    }

    drew
}

/// Composite the **Front** pass of a [`SandwichDockSkin`] (`start_front`, `end_front`) strictly ABOVE child slots.
pub fn render_sandwich_dock_front(
    dock: &SandwichDockSkin,
    first_slot: Rect,
    last_slot: Rect,
    preview_scale: f32,
    front_layer: &mut LayerBuffer,
) -> bool {
    let mut drew = false;
    let ps = preview_scale.clamp(0.25, 3.0);
    if let Some(ref sf) = dock.start_front {
        drew |= render_end_anchor(sf, first_slot, true, ps, front_layer);
    }
    if let Some(ref ef) = dock.end_front {
        drew |= render_end_anchor(ef, last_slot, false, ps, front_layer);
    }
    drew
}

#[inline]
fn hash_noise_2d(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let v = (n ^ (n >> 16)) & 0xFFFF;
    (v as f32 / 65535.0) * 2.0 - 1.0
}

fn apply_surface_color_modifiers(c: Color, mods: &InteractionModifiers) -> Color {
    let mut out = if mods.desaturate > 0.01 {
        c.desaturate(mods.desaturate)
    } else {
        c
    };
    if (mods.brightness_mul - 1.0).abs() > 0.005 {
        let f = out.to_rgba_f32();
        out = Color::from_rgba_f32([
            (f[0] * mods.brightness_mul).clamp(0.0, 1.0),
            (f[1] * mods.brightness_mul).clamp(0.0, 1.0),
            (f[2] * mods.brightness_mul).clamp(0.0, 1.0),
            f[3],
        ]);
    }
    out
}

/// Rasterize and composite the card body for Primitives 1 (`ContourPolicy`), 2 (`SurfaceEdgeSpec`),
/// and 4 (`WidgetInteractionState` — ring, offset, thick-lip scale, AO, inner rim, paper grain).
///
/// `resolved` MUST be solved in widget-local coordinates (`Rect::new(0.0, 0.0, body_rect.width, body_rect.height)`),
/// so `CustomPath` works at any screen position and identical widgets share `SvgRasterCache` entries.
#[allow(clippy::too_many_arguments)]
pub fn render_craft_contour_surface(
    body_rect: Rect,
    resolved: &ResolvedContour,
    surface_edge: Option<&SurfaceEdgeSpec>,
    state: WidgetInteractionState,
    default_fill: [Color; 2],
    style: &StyleDNA,
    shadow_layer: &mut LayerBuffer,
    surface_layer: &mut LayerBuffer,
) -> bool {
    render_craft_contour_surface_scaled(
        body_rect,
        resolved,
        surface_edge,
        state,
        default_fill,
        style,
        1.0,
        shadow_layer,
        surface_layer,
    )
}

/// HiDPI-aware [`render_craft_contour_surface`]: scales `SurfaceEdgeSpec` widths/offsets and
/// `InteractionModifiers` ring widths proportionally by `preview_scale` (clamped `[0.25, 3.0]`),
/// preserves full RGBA alpha opacity on gradient stops/fills/strokes, and skips emitting a
/// gradient fill path when both stops are fully transparent (`a == 0`).
#[allow(clippy::too_many_arguments)]
pub fn render_craft_contour_surface_scaled(
    body_rect: Rect,
    resolved: &ResolvedContour,
    surface_edge: Option<&SurfaceEdgeSpec>,
    state: WidgetInteractionState,
    default_fill: [Color; 2],
    style: &StyleDNA,
    preview_scale: f32,
    shadow_layer: &mut LayerBuffer,
    surface_layer: &mut LayerBuffer,
) -> bool {
    if body_rect.width < 2.0
        || body_rect.height < 2.0
        || !is_safe_svg_path_data(&resolved.svg_path)
    {
        return false;
    }

    let ps = preview_scale.clamp(0.25, 3.0);
    let mods = state.modifiers();
    let default_edge = SurfaceEdgeSpec::default();
    let edge = surface_edge.unwrap_or(&default_edge);
    let render_mode = edge
        .render_mode
        .unwrap_or_else(|| style.effective_extrusion_mode());
    let crease_mode = edge
        .inner_crease
        .unwrap_or_else(|| style.effective_inner_crease());

    // Controls shorter than `min_bevel_height_px` (32px default) use flat color face + state
    // feedback in `UnifiedSingleContourBevel` so a dark band never crowds compact pills/badges.
    let logical_h = body_rect.height / ps;
    let min_bevel_h = style.hierarchy.depth_roles.min_bevel_height_px.max(0.0);
    let effective_thick_px = match render_mode {
        ExtrusionRenderMode::UnifiedSingleContourBevel if logical_h < min_bevel_h => 0.0,
        ExtrusionRenderMode::RecessedWell => 0.0,
        _ => edge.thick_edge_px.max(0.0),
    };

    let [raw_tdx, raw_tdy] = {
        let [dx, dy] = edge.shadow_dir();
        [dx * effective_thick_px, dy * effective_thick_px]
    };
    let tdx = raw_tdx * mods.thick_scale * ps;
    let tdy = raw_tdy * mods.thick_scale * ps;

    let [raw_adx, raw_ady] = edge.ao_offset();
    let adx = raw_adx * mods.ao_scale * ps;
    let ady = raw_ady * mods.ao_scale * ps;
    let ao_blur = (edge.contact_ao_px * 0.36 * ps).clamp(0.6 * ps, 8.0 * ps);
    let ao_op = (edge.contact_ao_opacity * mods.ao_opacity_mul).clamp(0.0, 1.0);

    let bleed = ((effective_thick_px.abs()
        + edge.contact_ao_px.abs()
        + mods.ring_width
        + edge.stroke_px
        + 14.0)
        * ps)
        .clamp(12.0 * ps, 48.0 * ps);
    let vx0 = -bleed;
    let vy0 = -bleed;
    let vw = body_rect.width + bleed * 2.0;
    let vh = body_rect.height + bleed * 2.0;
    let rw = (vw.round() as u32).clamp(4, 4096);
    let rh = (vh.round() as u32).clamp(4, 4096);
    let dst_rect = Rect::new(body_rect.x - bleed, body_rect.y - bleed, vw, vh);

    // 1. Contact AO onto `shadow_layer` (suppressed on RecessedWell slots/tracks).
    if !matches!(render_mode, ExtrusionRenderMode::RecessedWell)
        && edge.contact_ao_px > 0.05
        && ao_op > 0.005
    {
        let ao_col = edge.contact_ao_color.unwrap_or(style.palette.shadow_color);
        if ao_col.a > 0 {
            let ao_svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx0:.2} {vy0:.2} {vw:.2} {vh:.2}" width="{rw}" height="{rh}"><defs><filter id="cao" x="-25%" y="-25%" width="150%" height="150%"><feGaussianBlur stdDeviation="{ao_blur:.2}"/></filter></defs><path d="{d}" transform="translate({adx:.2} {ady:.2})" fill="{fill}" opacity="{op:.4}" filter="url(#cao)"/></svg>"#,
                d = resolved.svg_path,
                fill = color_hex_rgb(ao_col),
                op = ao_op * (f32::from(ao_col.a) / 255.0),
            );
            if let Ok(ao_img) = svg_skin::render_svg_to_rgba(&ao_svg, rw, rh) {
                blit_rgba_rotated(shadow_layer, &ao_img, dst_rect, 0.0, 1.0);
            }
        }
    }

    // 2. Main contour body: mode-dispatched unified single-contour bevel / recessed well /
    // hard drop silhouette / legacy dual stroke.
    let [top_raw, bot_raw] = edge.fill_gradient.unwrap_or(default_fill);
    let top_col = apply_surface_color_modifiers(top_raw, &mods);
    let bot_col = apply_surface_color_modifiers(bot_raw, &mods);
    let stroke_col = apply_surface_color_modifiers(
        edge.stroke_color
            .unwrap_or_else(|| style.effective_ink_outline_color()),
        &mods,
    );
    let stroke_w = (edge.stroke_px * ps).max(0.0);

    let ring_xml = if let Some(rc) = mods.ring_color
        && rc.a > 0
    {
        let dash = if mods.ring_dashed {
            format!(
                r#" stroke-dasharray="{:.2} {:.2}""#,
                7.0 * ps,
                4.0 * ps
            )
        } else {
            String::new()
        };
        format!(
            r#"<path d="{d}" fill="none" stroke="{col}" stroke-width="{w:.2}" stroke-linejoin="round"{dash} opacity="{op:.4}"/>"#,
            d = resolved.svg_path,
            col = color_hex_rgb(rc),
            w = mods.ring_width * ps,
            op = f32::from(rc.a) / 255.0,
        )
    } else {
        String::new()
    };

    let has_gradient_fill = top_col.a > 0 || bot_col.a > 0;
    let grad_def_xml = if has_gradient_fill {
        format!(
            r#"<linearGradient id="cg" x1="0" y1="0" x2="0.1" y2="1"><stop offset="0%" stop-color="{top}"{top_op}/><stop offset="100%" stop-color="{bot}"{bot_op}/></linearGradient>"#,
            top = color_hex_rgb(top_col),
            top_op = stop_opacity_attr(top_col),
            bot = color_hex_rgb(bot_col),
            bot_op = stop_opacity_attr(bot_col),
        )
    } else {
        String::new()
    };

    let default_ext_fill = || -> Color {
        if let Some(c) = edge.extrusion_color {
            c
        } else if style.uses_color_policy_v2() {
            let mat = style
                .hierarchy
                .shadow_material
                .unwrap_or(crate::color_intel::MaterialShadowProfile::CandyEnamel);
            crate::color_intel::shade_oklch(bot_raw, -0.17, mat, 0.35).0
        } else {
            bot_raw.darken(0.28)
        }
    };

    let inner_rim_xml = if let Some(rim_c) = edge.inner_rim_color
        && edge.inner_rim_px > 0.05
        && rim_c.a > 0
    {
        let [sdx, sdy] = edge.shadow_dir();
        let rim_w = edge.inner_rim_px * ps;
        let rim_dx = sdx * (rim_w * 0.9 + 0.6 * ps);
        let rim_dy = sdy * (rim_w * 0.9 + 0.6 * ps);
        let rim_op = (edge.inner_rim_opacity * (f32::from(rim_c.a) / 255.0)).clamp(0.0, 1.0);
        format!(
            r#"<g clip-path="url(#cclip)"><path d="{d}" transform="translate({rim_dx:.2} {rim_dy:.2})" fill="none" stroke="{c}" stroke-width="{rim_w:.2}" opacity="{rim_op:.4}"/></g>"#,
            d = resolved.svg_path,
            c = color_hex_rgb(rim_c),
        )
    } else {
        String::new()
    };

    let stroke_xml = if stroke_w > 0.05 && stroke_col.a > 0 {
        format!(
            r#"<path d="{d}" fill="none" stroke="{s}" stroke-width="{stroke_w:.2}" stroke-linejoin="round"{so}/>"#,
            d = resolved.svg_path,
            s = color_hex_rgb(stroke_col),
            so = stroke_opacity_attr(stroke_col),
        )
    } else {
        String::new()
    };

    let (extra_defs_xml, interior_xml) = match render_mode {
        ExtrusionRenderMode::UnifiedSingleContourBevel => {
            if !has_gradient_fill {
                (String::new(), String::new())
            } else if effective_thick_px > 0.05 && mods.thick_scale > 0.01 {
                let ext_fill = apply_surface_color_modifiers(default_ext_fill(), &mods);
                // Band thickness inside the single outer envelope, capped safely to preserve face height.
                let band_h = (effective_thick_px * mods.thick_scale * ps)
                    .min(body_rect.height * 0.34)
                    .max(0.0);
                // When Pressed, the bottom stays planted while the top edge sinks down by
                // `(full_band_h - band_h)` inside the fixed hitbox/layout envelope!
                let full_band_h = (effective_thick_px * ps).min(body_rect.height * 0.34);
                let press_sink_y = if matches!(state, WidgetInteractionState::Pressed) {
                    (full_band_h - band_h).max(0.0)
                } else {
                    0.0
                };

                let env_h = (body_rect.height - press_sink_y).max(4.0);
                let env_r = (style.geometry.corner_radius * ps)
                    .min(body_rect.width * 0.45)
                    .min(env_h * 0.48);
                let env_d = if press_sink_y > 0.05 && edge.top_face_path.is_none() {
                    rounded_rect_svg_path(0.0, press_sink_y, body_rect.width, env_h, env_r)
                } else {
                    resolved.svg_path.clone()
                };

                let top_face_d = if let Some(ref custom_top) = edge.top_face_path
                    && is_safe_svg_path_data(custom_top)
                {
                    custom_top.clone()
                } else {
                    let top_h = (env_h - band_h).max(2.0);
                    let r_top = (style.geometry.corner_radius * ps)
                        .min(body_rect.width * 0.45)
                        .min(top_h * 0.48);
                    rounded_rect_svg_path(0.0, press_sink_y, body_rect.width, top_h, r_top)
                };

                let crease_xml = match crease_mode {
                    InnerCreaseMode::None => String::new(),
                    InnerCreaseMode::BrightRimHighlight => {
                        let cw = (1.3 * ps).max(1.0);
                        let crease_col = top_col.brighten(0.32);
                        format!(
                            r#"<path d="{top_face_d}" fill="none" stroke="{c}" stroke-width="{cw:.2}" opacity="0.55"/>"#,
                            c = color_hex_rgb(crease_col),
                        )
                    }
                    InnerCreaseMode::ThinTintedCrease => {
                        let cw = (stroke_w * 0.35).clamp(0.8 * ps, 1.5 * ps);
                        let crease_col = ext_fill.darken(0.22);
                        format!(
                            r#"<path d="{top_face_d}" fill="none" stroke="{c}" stroke-width="{cw:.2}" opacity="0.72"/>"#,
                            c = color_hex_rgb(crease_col),
                        )
                    }
                };

                let env_stroke_xml = if stroke_w > 0.05 && stroke_col.a > 0 {
                    format!(
                        r#"<path d="{env_d}" fill="none" stroke="{s}" stroke-width="{stroke_w:.2}" stroke-linejoin="round"{so}/>"#,
                        s = color_hex_rgb(stroke_col),
                        so = stroke_opacity_attr(stroke_col),
                    )
                } else {
                    String::new()
                };

                // Envelope filled with bottom dark shade first; unstroked top face overlaid inside
                // `envclip` so outer corners taper seamlessly with ZERO interior black stroke!
                let clip_def = format!(r#"<clipPath id="envclip"><path d="{env_d}"/></clipPath>"#);
                let xml = format!(
                    r#"<g clip-path="url(#envclip)"><path d="{env_d}" fill="{ext}"{ext_op}/><path d="{top_face_d}" fill="url(#cg)"/>{crease_xml}</g>{env_stroke_xml}"#,
                    ext = color_hex_rgb(ext_fill),
                    ext_op = fill_opacity_attr(ext_fill),
                );
                (clip_def, xml)
            } else {
                let xml = format!(r#"<path d="{d}" fill="url(#cg)"/>"#, d = resolved.svg_path);
                (String::new(), xml)
            }
        }
        ExtrusionRenderMode::RecessedWell => {
            if !has_gradient_fill {
                (String::new(), String::new())
            } else {
                let inset_col = apply_surface_color_modifiers(
                    edge.extrusion_color
                        .unwrap_or_else(|| bot_raw.darken(0.18)),
                    &mods,
                );
                let sh_dy = (3.2 * ps).max(2.0);
                let sh_w = (4.0 * ps).max(2.5);
                let xml = format!(
                    r#"<g clip-path="url(#cclip)"><path d="{d}" fill="url(#cg)"/><path d="{d}" transform="translate(0 {sh_dy:.2})" fill="none" stroke="{sc}" stroke-width="{sh_w:.2}" opacity="0.28"/></g>"#,
                    d = resolved.svg_path,
                    sc = color_hex_rgb(inset_col),
                );
                (String::new(), xml)
            }
        }
        ExtrusionRenderMode::HardDropSilhouette => {
            let ext_xml = if effective_thick_px > 0.05 && mods.thick_scale > 0.01 {
                let ext_fill = apply_surface_color_modifiers(
                    edge.extrusion_color.unwrap_or(stroke_col),
                    &mods,
                );
                if ext_fill.a > 0 {
                    format!(
                        r#"<path d="{d}" transform="translate({tdx:.2} {tdy:.2})" fill="{f}"{fo}/>"#,
                        d = resolved.svg_path,
                        f = color_hex_rgb(ext_fill),
                        fo = fill_opacity_attr(ext_fill),
                    )
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            let fill_xml = if has_gradient_fill {
                format!(r#"<path d="{d}" fill="url(#cg)"/>"#, d = resolved.svg_path)
            } else {
                String::new()
            };
            (String::new(), format!("{ext_xml}{fill_xml}"))
        }
        ExtrusionRenderMode::LegacyDualStroke => {
            let thick_xml = if effective_thick_px > 0.05 && mods.thick_scale > 0.01 {
                let ext_fill = apply_surface_color_modifiers(default_ext_fill(), &mods);
                let ext_stroke = apply_surface_color_modifiers(
                    edge.extrusion_stroke_color.unwrap_or(stroke_col),
                    &mods,
                );
                let has_fill = ext_fill.a > 0;
                let has_stroke = stroke_w > 0.05 && ext_stroke.a > 0;
                if has_fill || has_stroke {
                    let fill_attr = if has_fill {
                        format!(
                            r#"fill="{}"{}"#,
                            color_hex_rgb(ext_fill),
                            fill_opacity_attr(ext_fill)
                        )
                    } else {
                        r#"fill="none""#.to_owned()
                    };
                    let stroke_attr = if has_stroke {
                        format!(
                            r#" stroke="{}" stroke-width="{stroke_w:.2}" stroke-linejoin="round"{}"#,
                            color_hex_rgb(ext_stroke),
                            stroke_opacity_attr(ext_stroke)
                        )
                    } else {
                        String::new()
                    };
                    format!(
                        r#"<path d="{d}" transform="translate({tdx:.2} {tdy:.2})" {fill_attr}{stroke_attr}/>"#,
                        d = resolved.svg_path,
                    )
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            let fill_xml = if has_gradient_fill {
                format!(r#"<path d="{d}" fill="url(#cg)"/>"#, d = resolved.svg_path)
            } else {
                String::new()
            };
            (String::new(), format!("{thick_xml}{fill_xml}"))
        }
    };

    let outer_stroke_xml = if !extra_defs_xml.is_empty() {
        String::new()
    } else {
        stroke_xml
    };

    if ring_xml.is_empty()
        && interior_xml.is_empty()
        && inner_rim_xml.is_empty()
        && outer_stroke_xml.is_empty()
    {
        return false;
    }

    let body_svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx0:.2} {vy0:.2} {vw:.2} {vh:.2}" width="{rw}" height="{rh}"><defs>{grad_def_xml}{extra_defs_xml}<clipPath id="cclip"><path d="{d}"/></clipPath></defs>{ring_xml}{interior_xml}{inner_rim_xml}{outer_stroke_xml}</svg>"#,
        d = resolved.svg_path,
    );

    let Ok(mut body_img) = svg_skin::render_svg_to_rgba(&body_svg, rw, rh).map(|arc| (*arc).clone()) else {
        return false;
    };

    // Optional deterministic tactile paper grain modulated inside opaque surface pixels.
    if edge.paper_grain_opacity > 0.005 {
        let amp = edge.paper_grain_opacity.clamp(0.0, 1.0) * 28.0;
        let iw = body_img.width();
        let ih = body_img.height();
        for py in 0..ih {
            for px in 0..iw {
                let p = body_img.get_pixel_mut(px, py);
                if p.0[3] > 200 {
                    let n = hash_noise_2d(px, py) * amp;
                    p.0[0] = (f32::from(p.0[0]) + n).clamp(0.0, 255.0) as u8;
                    p.0[1] = (f32::from(p.0[1]) + n * 0.94).clamp(0.0, 255.0) as u8;
                    p.0[2] = (f32::from(p.0[2]) + n * 0.86).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    blit_rgba_rotated(surface_layer, &body_img, dst_rect, 0.0, 1.0);
    true
}

/// Composite the clipped interaction state veil (`Cooldown` sweep / `Disabled` / `Pressed` dim)
/// strictly inside widget-local `resolved.svg_path` without bleeding outside the contour or shifting hitboxes.
pub fn render_interaction_state_veil(
    body_rect: Rect,
    resolved: &ResolvedContour,
    state: WidgetInteractionState,
    target_layer: &mut LayerBuffer,
) -> bool {
    render_interaction_state_veil_scaled(body_rect, resolved, state, 1.0, target_layer)
}

/// HiDPI-aware [`render_interaction_state_veil`].
pub fn render_interaction_state_veil_scaled(
    body_rect: Rect,
    resolved: &ResolvedContour,
    state: WidgetInteractionState,
    preview_scale: f32,
    target_layer: &mut LayerBuffer,
) -> bool {
    let mods = state.modifiers();
    if mods.veil_alpha <= 0.005 && mods.cooldown_ratio <= 0.005 {
        return false;
    }
    if body_rect.width < 2.0
        || body_rect.height < 2.0
        || !is_safe_svg_path_data(&resolved.svg_path)
    {
        return false;
    }
    let ps = preview_scale.clamp(0.25, 3.0);
    let bleed = 8.0_f32 * ps;
    let vx0 = -bleed;
    let vy0 = -bleed;
    let vw = body_rect.width + bleed * 2.0;
    let vh = body_rect.height + bleed * 2.0;
    let rw = (vw.round() as u32).clamp(4, 4096);
    let rh = (vh.round() as u32).clamp(4, 4096);
    let dst_rect = Rect::new(body_rect.x - bleed, body_rect.y - bleed, vw, vh);

    let sweep_xml = if mods.cooldown_ratio > 0.01 {
        let cd_h = body_rect.height * mods.cooldown_ratio.clamp(0.0, 1.0);
        let cd_y = body_rect.height - cd_h;
        format!(
            r##"<rect x="{vx0:.2}" y="{cd_y:.2}" width="{vw:.2}" height="{:.2}" fill="#071226" opacity="0.38"/>"##,
            cd_h + bleed,
        )
    } else {
        String::new()
    };

    let veil_svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx0:.2} {vy0:.2} {vw:.2} {vh:.2}" width="{rw}" height="{rh}"><defs><clipPath id="vclip"><path d="{d}"/></clipPath></defs><g clip-path="url(#vclip)"><rect x="{vx0:.2}" y="{vy0:.2}" width="{vw:.2}" height="{vh:.2}" fill="{col}" opacity="{op:.3}"/>{sweep_xml}</g></svg>"#,
        d = resolved.svg_path,
        col = color_hex_rgb(mods.veil_color),
        op = mods.veil_alpha.clamp(0.0, 1.0),
    );
    let Ok(img) = svg_skin::render_svg_to_rgba(&veil_svg, rw, rh) else {
        return false;
    };
    blit_rgba_rotated(target_layer, &img, dst_rect, 0.0, 1.0);
    true
}

/// Helper: check whether a path string points to an existing silhouette asset on disk.
pub fn silhouette_path_exists(path: Option<&str>) -> bool {
    path.map(str::trim)
        .filter(|p| !p.is_empty())
        .is_some_and(|p| Path::new(p).exists())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use super::*;
    use crate::asset_kit::{AssetAnchor, SpriteStampSpec};
    use crate::baker::compile_ui;
    use crate::error::Result;
    use crate::linter::{AestheticLintReport, LintSeverity, evaluate_aesthetics_with_telemetry};
    use crate::node_skin::NodeSkin;
    use crate::presets::{chibi_cartoon_pop, xianxia_chibi};
    use crate::spec::{
        Align, ButtonVariant, Edges, InteractionState, ItemRarity, Justify, LayoutProps,
        SizeSpec, SlotEmblem, SlotFrameStyle, UINode, UISpec,
    };

    fn brute_force_edt_1d(f: &[f32]) -> Vec<f32> {
        let n = f.len();
        let mut out = vec![EDT_INF; n];
        for (q, dst) in out.iter_mut().enumerate() {
            let mut best = EDT_INF;
            for (p, &fp) in f.iter().enumerate() {
                if fp < EDT_INF_GATE {
                    let d = (q as f32 - p as f32).powi(2) + fp;
                    if d < best {
                        best = d;
                    }
                }
            }
            *dst = best;
        }
        out
    }

    fn brute_force_edt_sq_2d(mask: &[bool], w: usize, h: usize) -> Vec<f32> {
        let mut features = Vec::new();
        for y in 0..h {
            for x in 0..w {
                if mask[y * w + x] {
                    features.push((x as f32, y as f32));
                }
            }
        }
        let mut out = vec![f32::INFINITY; w * h];
        if features.is_empty() {
            return out;
        }
        for y in 0..h {
            for x in 0..w {
                let mut best = f32::INFINITY;
                for &(fx, fy) in &features {
                    let dx = x as f32 - fx;
                    let dy = y as f32 - fy;
                    let d2 = dx * dx + dy * dy;
                    if d2 < best {
                        best = d2;
                    }
                }
                out[y * w + x] = best;
            }
        }
        out
    }

    /// Generate a synthetic 18-point jagged star/crown alpha mask (`dim x dim`).
    fn make_spiky_star_alpha(dim: u32, points: u32) -> Vec<u8> {
        let mut alpha = vec![0u8; (dim * dim) as usize];
        let c = dim as f32 * 0.5;
        let r_outer = dim as f32 * 0.44;
        let r_inner = dim as f32 * 0.24;
        for y in 0..dim {
            let dy = (y as f32 + 0.5) - c;
            for x in 0..dim {
                let dx = (x as f32 + 0.5) - c;
                let r = dx.hypot(dy);
                let ang = dy.atan2(dx);
                let wave = ((ang * points as f32).cos() * 0.5 + 0.5).clamp(0.0, 1.0);
                let edge_r = r_inner + (r_outer - r_inner) * wave;
                if r <= edge_r {
                    alpha[(y * dim + x) as usize] = 255;
                }
            }
        }
        alpha
    }

    /// Generate a synthetic diagonal thin sword blade + crossguard alpha mask (`dim x dim`).
    fn make_thin_blade_alpha(dim: u32) -> Vec<u8> {
        let mut alpha = vec![0u8; (dim * dim) as usize];
        let c = dim as f32 * 0.5;
        for y in 0..dim {
            let py = (y as f32 + 0.5 - c) / c;
            for x in 0..dim {
                let px = (x as f32 + 0.5 - c) / c;
                // Rotated 45 deg blade axis (u along blade, v perpendicular)
                let u = (px - py) * std::f32::consts::FRAC_1_SQRT_2;
                let v = (px + py) * std::f32::consts::FRAC_1_SQRT_2;
                let in_blade = (-0.82..=0.88).contains(&u) && v.abs() <= (0.11 - u.max(0.0) * 0.08);
                let in_guard = (-0.42..=-0.26).contains(&u) && v.abs() <= 0.34;
                if in_blade || in_guard {
                    alpha[(y * dim + x) as usize] = 255;
                }
            }
        }
        alpha
    }

    /// Generate a synthetic compound orb + protruding top-left keycap + bottom-right pill alpha mask (`dim x dim`).
    fn make_compound_orb_alpha(dim: u32) -> Vec<u8> {
        let mut alpha = vec![0u8; (dim * dim) as usize];
        let s = dim as f32;
        for y in 0..dim {
            let v = (y as f32 + 0.5) / s;
            for x in 0..dim {
                let u = (x as f32 + 0.5) / s;
                let in_orb = (u - 0.52).hypot(v - 0.52) <= 0.36;
                let in_keycap = (u - 0.22).hypot(v - 0.20) <= 0.16;
                let in_cost = (0.58..=0.92).contains(&u) && (0.70..=0.92).contains(&v);
                if in_orb || in_keycap || in_cost {
                    alpha[(y * dim + x) as usize] = 255;
                }
            }
        }
        alpha
    }

    #[test]
    fn fh_edt_1d_and_2d_exact_match_vs_brute_force() {
        // 1D exact tests across edge cases
        let cases_1d: Vec<Vec<f32>> = vec![
            vec![0.0],
            vec![EDT_INF, EDT_INF, EDT_INF, EDT_INF],
            vec![0.0, 0.0, 0.0, 0.0, 0.0],
            vec![EDT_INF, EDT_INF, 0.0, EDT_INF, EDT_INF, EDT_INF, 0.0, EDT_INF],
            vec![4.0, 100.0, 1.0, 50.0, 2.5, 0.0, 12.0, 3.0, EDT_INF, 0.5, 9.0],
            vec![0.0, EDT_INF, 100.0, 0.0, EDT_INF, EDT_INF, 2.0, 0.0, EDT_INF],
        ];
        for f in &cases_1d {
            let n = f.len();
            let mut d = vec![0.0_f32; n];
            let mut v = vec![0usize; n];
            let mut z = vec![0.0_f32; n + 1];
            edt_1d_into(f, &mut d, &mut v, &mut z);
            let brute = brute_force_edt_1d(f);
            for i in 0..n {
                assert!(
                    (d[i] - brute[i]).abs() < 1e-3,
                    "1D EDT mismatch at idx {i}: fh={} brute={} (case len={n})",
                    d[i],
                    brute[i]
                );
            }
        }

        // 2D exact tests: scattered asymmetric grid
        let (w, h) = (17usize, 13usize);
        let mut mask = vec![false; w * h];
        for &(x, y) in &[(0, 0), (16, 0), (5, 4), (6, 4), (11, 9), (3, 12), (16, 12)] {
            mask[y * w + x] = true;
        }
        let fh_sq = edt_sq_2d(&mask, w, h);
        let fh = edt_2d(&mask, w, h);
        let brute_sq = brute_force_edt_sq_2d(&mask, w, h);
        assert_eq!(fh_sq.len(), w * h);
        for i in 0..(w * h) {
            assert!(
                (fh_sq[i] - brute_sq[i]).abs() < 1e-4,
                "2D squared EDT mismatch at {i}: fh={} brute={}",
                fh_sq[i],
                brute_sq[i]
            );
            assert!(
                (fh[i] - brute_sq[i].sqrt()).abs() < 1e-4,
                "2D Euclidean EDT mismatch at {i}: fh={} brute={}",
                fh[i],
                brute_sq[i].sqrt()
            );
        }

        // 2D empty grid => all INFINITY
        let empty = vec![false; 9 * 7];
        let empty_edt = edt_2d(&empty, 9, 7);
        assert!(empty_edt.iter().all(|v| v.is_infinite()));

        // 2D full grid => all 0.0
        let full = vec![true; 9 * 7];
        let full_edt = edt_2d(&full, 9, 7);
        assert!(full_edt.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn constrained_die_cut_shapes_upper_guard_fallback_and_lru_cache() {
        let constraints = DieCutConstraints::default();
        let slot = Rect::new(20.0, 30.0, 96.0, 120.0);
        let icon = Rect::new(28.0, 36.0, 80.0, 74.0);

        let shapes: [(&str, Vec<u8>); 3] = [
            ("spiky_18_star", make_spiky_star_alpha(96, 18)),
            ("thin_blade", make_thin_blade_alpha(96)),
            ("compound_orb", make_compound_orb_alpha(96)),
        ];

        let mut cache = DieCutCache::new(16);
        for (name, mask) in &shapes {
            let res = solve_constrained_die_cut_with_cache(
                &constraints,
                Some((mask.as_slice(), 96, 96)),
                slot,
                icon,
                name,
                Some(&mut cache),
            );
            assert!(
                !res.svg_path.is_empty(),
                "{name} must produce non-empty SVG path"
            );
            assert!(
                res.local_points.len() >= 8
                    && res
                        .local_points
                        .iter()
                        .all(|p| p[0].is_finite() && p[1].is_finite()),
                "{name} must produce >=8 finite vertices without NaN"
            );
            assert!(
                !res.telemetry.fallback_triggered,
                "{name} should pass all hard invariants without fallback: {:?}",
                res.telemetry.fallback_reasons
            );
            assert_eq!(res.telemetry.components, 1);
            assert!(res.telemetry.min_waist_ratio >= constraints.min_waist_ratio);
            assert!(res.telemetry.perimeter_ratio <= constraints.max_perimeter_ratio);
            assert!(res.telemetry.label_safe_coverage >= 0.999);
            assert!(!res.telemetry.cache_hit);

            // Verify generated SVG path parses cleanly via `usvg` / `resvg`
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 180" width="160" height="180"><path d="{}" fill="#FFF"/></svg>"##,
                res.svg_path
            );
            assert!(
                svg_skin::render_svg_to_rgba(&svg, 64, 64).is_ok(),
                "{name} SVG path must rasterize cleanly in resvg"
            );
        }

        // Wide-card + narrow-icon `upper_min_width_ratio` pear-taper guard test
        let wide_slot = Rect::new(0.0, 0.0, 112.0, 118.0);
        let narrow_icon = Rect::new(40.0, 8.0, 32.0, 72.0);
        let blade = make_thin_blade_alpha(96);

        let low_guard = DieCutConstraints {
            upper_min_width_ratio: 0.45,
            ..DieCutConstraints::default()
        };
        let high_guard = DieCutConstraints {
            upper_min_width_ratio: 0.84,
            ..DieCutConstraints::default()
        };
        let res_low = solve_constrained_die_cut_with_cache(
            &low_guard,
            Some((&blade, 96, 96)),
            wide_slot,
            narrow_icon,
            "narrow_low",
            None,
        );
        let res_high = solve_constrained_die_cut_with_cache(
            &high_guard,
            Some((&blade, 96, 96)),
            wide_slot,
            narrow_icon,
            "narrow_high",
            None,
        );
        assert!(
            res_high.telemetry.upper_width_ratio > res_low.telemetry.upper_width_ratio,
            "higher upper_min_width_ratio must widen narrow-icon wide-card shoulders ({} vs {})",
            res_high.telemetry.upper_width_ratio,
            res_low.telemetry.upper_width_ratio
        );
        assert!(
            res_high.telemetry.upper_width_ratio >= 0.78,
            "guarded wide card shoulder ratio should stay >= 0.78, got {}",
            res_high.telemetry.upper_width_ratio
        );

        // Deterministic fallback on empty / broken / missing alpha & impossible constraint
        let empty_alpha = vec![0u8; 96 * 96];
        let fb_empty = solve_constrained_die_cut_with_cache(
            &constraints,
            Some((&empty_alpha, 96, 96)),
            slot,
            icon,
            "empty_alpha",
            None,
        );
        assert!(fb_empty.telemetry.fallback_triggered);
        assert!(
            fb_empty
                .telemetry
                .fallback_reasons
                .iter()
                .any(|r| r.contains("empty_alpha_mask"))
        );
        assert!(!fb_empty.svg_path.is_empty());

        let fb_none = solve_constrained_die_cut_with_cache(
            &constraints,
            None,
            slot,
            icon,
            "missing_alpha",
            None,
        );
        assert!(fb_none.telemetry.fallback_triggered);
        assert!(!fb_none.svg_path.is_empty());

        let impossible = DieCutConstraints {
            min_waist_ratio: 1.05,
            fallback_to_rounded: true,
            ..DieCutConstraints::default()
        };
        let fb_gate = solve_constrained_die_cut_with_cache(
            &impossible,
            Some((&shapes[0].1, 96, 96)),
            slot,
            icon,
            "impossible_gate",
            None,
        );
        assert!(fb_gate.telemetry.fallback_triggered);
        assert!(
            fb_gate
                .telemetry
                .fallback_reasons
                .iter()
                .any(|r| r.contains("min_waist"))
        );

        // LRU cache hit speedup (even when slot moves to a different screen coordinate!)
        let moved_slot = Rect::new(240.0, 500.0, 96.0, 120.0);
        let moved_icon = Rect::new(248.0, 506.0, 80.0, 74.0);
        let hit_res = solve_constrained_die_cut_with_cache(
            &constraints,
            Some((shapes[0].1.as_slice(), 96, 96)),
            moved_slot,
            moved_icon,
            "spiky_moved",
            Some(&mut cache),
        );
        assert!(hit_res.telemetry.cache_hit);
        assert_eq!(cache.hits(), 1);
        assert_eq!(cache.misses(), 3);
        assert!(
            hit_res.svg_path.contains("24") || hit_res.svg_path.contains("25"),
            "cached contour must translate cleanly to moved screen rect"
        );

        // Bounded LRU eviction check
        let mut tiny_cache = DieCutCache::new(2);
        for (name, mask) in &shapes {
            let _ = solve_constrained_die_cut_with_cache(
                &constraints,
                Some((mask.as_slice(), 96, 96)),
                slot,
                icon,
                name,
                Some(&mut tiny_cache),
            );
        }
        assert_eq!(tiny_cache.len(), 2, "LRU cache must never exceed max_entries");
    }

    #[test]
    fn bench_constrained_die_cut_96x120_timing() {
        let constraints = DieCutConstraints::default();
        let slot = Rect::new(0.0, 0.0, 96.0, 120.0);
        let icon = Rect::new(8.0, 6.0, 80.0, 74.0);
        let mask = make_compound_orb_alpha(96);

        // Measure 12 cold uncached solves
        let cold_iters = 12usize;
        let mut cold_total_ms = 0.0_f64;
        let mut cold_min_ms = f64::INFINITY;
        for i in 0..cold_iters {
            let t0 = Instant::now();
            let res = solve_constrained_die_cut_with_cache(
                &constraints,
                Some((&mask, 96, 96)),
                slot,
                icon,
                "bench_cold",
                None,
            );
            let dt = t0.elapsed().as_secs_f64() * 1000.0;
            assert!(!res.telemetry.fallback_triggered, "iter {i} triggered fallback");
            cold_total_ms += dt;
            if dt < cold_min_ms {
                cold_min_ms = dt;
            }
        }
        let cold_avg = cold_total_ms / cold_iters as f64;

        // Warm LRU cache timing across 100 hits
        let mut cache = DieCutCache::new(16);
        let _ = solve_constrained_die_cut_with_cache(
            &constraints,
            Some((&mask, 96, 96)),
            slot,
            icon,
            "bench_seed",
            Some(&mut cache),
        );
        let hit_iters = 100usize;
        let t_hit0 = Instant::now();
        for _ in 0..hit_iters {
            let hit = solve_constrained_die_cut_with_cache(
                &constraints,
                Some((&mask, 96, 96)),
                slot,
                icon,
                "bench_hit",
                Some(&mut cache),
            );
            assert!(hit.telemetry.cache_hit);
        }
        let hit_avg = (t_hit0.elapsed().as_secs_f64() * 1000.0) / hit_iters as f64;

        eprintln!(
            "[BENCH] Pure-Rust FH-EDT ConstrainedDieCut 96x120: cold_avg={cold_avg:.3} ms/card (min={cold_min_ms:.3} ms), lru_hit_avg={hit_avg:.4} ms/card (speedup={:.1}x)",
            cold_avg / hit_avg.max(1e-6)
        );
        assert!(cold_avg < 150.0, "cold EDT solve unexpectedly slow: {cold_avg:.2} ms");
        assert!(hit_avg < cold_avg * 0.25, "LRU cache hit must be substantially faster than cold EDT");
    }

    #[test]
    fn compile_ui_sandwich_dock_surface_edge_and_all_interaction_states() -> Result<()> {
        let mut style = chibi_cartoon_pop();
        let star_alpha = make_spiky_star_alpha(64, 14);
        let mut star_rgba = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let a = star_alpha[(y * 64 + x) as usize];
                star_rgba.put_pixel(x, y, image::Rgba([248, 178, 44, a]));
            }
        }
        style.asset_kit.icon_stamps.insert(
            "star_hero".to_owned(),
            SpriteStampSpec::from_rgba(Arc::new(star_rgba), AssetAnchor::CenterFill),
        );

        // Distinct colored sprites for SandwichDockSkin Back Rail + Back/Front End Anchors
        let rail_left = Arc::new(RgbaImage::from_pixel(24, 48, image::Rgba([40, 170, 215, 255])));
        let rail_mid = Arc::new(RgbaImage::from_pixel(24, 28, image::Rgba([30, 150, 200, 255])));
        let rail_right = Arc::new(RgbaImage::from_pixel(24, 48, image::Rgba([40, 170, 215, 255])));
        let palm_back = Arc::new(RgbaImage::from_pixel(32, 64, image::Rgba([46, 168, 72, 255])));
        let front_wave = Arc::new(RgbaImage::from_pixel(36, 42, image::Rgba([240, 62, 188, 255])));

        let dock = SandwichDockSkin {
            back_rail: Some(StretchRailSpec {
                left_cap: Some(SpriteStampSpec::from_rgba(rail_left, AssetAnchor::CenterFill)),
                mid_tile: Some(SpriteStampSpec::from_rgba(rail_mid, AssetAnchor::CenterFill)),
                right_cap: Some(SpriteStampSpec::from_rgba(rail_right, AssetAnchor::CenterFill)),
                natural_stem_ratio: 0.526,
                y_offset_px: 4.0,
                height_px: Some(36.0),
                horizontal_outset_px: [12.0, 12.0],
                tile_mid: false,
                shadow_color: Some(Color::rgb(12, 34, 48)),
                shadow_opacity: 0.40,
            }),
            start_back: Some(EndAnchorSpec {
                stamp: SpriteStampSpec::from_rgba(Arc::clone(&palm_back), AssetAnchor::CenterFill),
                height_px: Some(84.0),
                anchor_x_frac: 0.65,
                y_from_bot_px: 0.0,
                rotate_deg: -6.0,
            }),
            end_back: Some(EndAnchorSpec {
                stamp: SpriteStampSpec::from_rgba(palm_back, AssetAnchor::CenterFill),
                height_px: Some(84.0),
                anchor_x_frac: 0.35,
                y_from_bot_px: 0.0,
                rotate_deg: 6.0,
            }),
            start_front: Some(EndAnchorSpec {
                stamp: SpriteStampSpec::from_rgba(Arc::clone(&front_wave), AssetAnchor::CenterFill),
                height_px: Some(46.0),
                anchor_x_frac: 0.45,
                y_from_bot_px: 4.0,
                rotate_deg: 0.0,
            }),
            end_front: Some(EndAnchorSpec {
                stamp: SpriteStampSpec::from_rgba(front_wave, AssetAnchor::CenterFill),
                height_px: Some(46.0),
                anchor_x_frac: 0.55,
                y_from_bot_px: 4.0,
                rotate_deg: 0.0,
            }),
            slot_overlap_px: 22.0,
        };

        let edge = SurfaceEdgeSpec {
            thick_edge_px: 4.0,
            light_dir_deg: 258.0,
            extrusion_color: Some(Color::rgb(0xBA, 0x7D, 0x45)),
            inner_rim_color: Some(Color::WHITE),
            inner_rim_px: 2.2,
            contact_ao_px: 5.5,
            contact_ao_opacity: 0.36,
            paper_grain_opacity: 0.22,
            fill_gradient: Some([Color::rgb(0xFF, 0xFD, 0xF8), Color::rgb(0xE9, 0xC7, 0x9B)]),
            ..SurfaceEdgeSpec::default()
        };

        let make_slot = |id: &str,
                         lbl: &str,
                         contour: ContourPolicy,
                         interaction_state: WidgetInteractionState,
                         stamp_key: Option<&str>| UINode::IconSlot { skin: None,
            id: id.to_owned(),
            rarity: ItemRarity::Rare,
            badge: None,
            emblem: SlotEmblem::JadeSword,
            label: Some(lbl.to_owned()),
            stamp_key: stamp_key.map(str::to_owned),
            frame_style: SlotFrameStyle::ArchTab,
            alert_dot: false,
            contour: Some(contour),
            surface_edge: Some(edge.clone()),
            interaction_state,
            layout: LayoutProps {
                width: SizeSpec::Fixed(92.0),
                height: SizeSpec::Fixed(116.0),
                ..LayoutProps::default()
            },
        };

        let spec = UISpec {
            canvas_width: 720,
            canvas_height: 220,
            backdrop_color: Some(Color::rgb(26, 40, 56)),
            backdrop_vignette: false,
            root: UINode::Row {
                id: "craft_dock".to_owned(),
                skin: Some(NodeSkin {
                    sandwich_dock: Some(dock),
                    ..NodeSkin::default()
                }),
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::new(44.0, 52.0, 44.0, 52.0),
                    gap: 14.0,
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutProps::default()
                },
                children: vec![
                    make_slot(
                        "slot_diecut",
                        "星辉",
                        ContourPolicy::ConstrainedDieCut(DieCutConstraints::default()),
                        WidgetInteractionState::Default,
                        Some("star_hero"),
                    ),
                    make_slot(
                        "slot_hover",
                        "悬停",
                        ContourPolicy::FixedCircle,
                        WidgetInteractionState::Hover,
                        None,
                    ),
                    make_slot(
                        "slot_pressed",
                        "按下",
                        ContourPolicy::FixedRounded { radius_px: 18.0 },
                        WidgetInteractionState::Pressed,
                        None,
                    ),
                    make_slot(
                        "slot_cooldown",
                        "冷却",
                        ContourPolicy::CustomPath(
                            "M 14,0 L 78,0 L 92,24 L 92,100 Q 92,116 76,116 L 16,116 Q 0,116 0,100 L 0,24 Z"
                                .to_owned(),
                        ),
                        WidgetInteractionState::Cooldown {
                            remaining_sec: 3.2,
                            ratio: 0.62,
                        },
                        None,
                    ),
                    make_slot(
                        "slot_disabled",
                        "禁用",
                        ContourPolicy::ConstrainedDieCut(DieCutConstraints::default()),
                        WidgetInteractionState::Disabled,
                        None,
                    ),
                    make_slot(
                        "slot_focus",
                        "聚焦",
                        ContourPolicy::FixedRounded { radius_px: 20.0 },
                        WidgetInteractionState::Focus,
                        None,
                    ),
                ],
            },
        };

        let outcome = compile_ui(&spec, &style)?;
        assert!(outcome.layout.warnings.is_empty(), "{:?}", outcome.layout.warnings);
        assert_eq!(outcome.die_cut_telemetry.len(), 2);
        assert!(
            outcome
                .die_cut_telemetry
                .iter()
                .all(|t| !t.fallback_triggered),
            "die-cut slots should pass without fallback: {:?}",
            outcome.die_cut_telemetry
        );

        let lint = evaluate_aesthetics_with_telemetry(
            &spec,
            &style,
            &outcome.layout,
            &outcome.contrast,
            &outcome.die_cut_telemetry,
        );
        assert_eq!(lint.die_cut_total, 2);
        assert_eq!(lint.die_cut_fallbacks, 0);
        assert!(
            lint.issues
                .iter()
                .any(|i| i.code == "DIECUT_OK" && i.severity == LintSeverity::Pass)
        );

        // Verify Sandwich Back rail painted onto `02_base_surface` AND Front magenta ornament sits
        // strictly OVER the first slot's left edge in `composite`!
        let back_px = outcome
            .layers
            .base_surface
            .pixels()
            .filter(|p| p.0[3] > 100)
            .count();
        assert!(back_px > 500, "SandwichDockSkin back rail/anchors must populate 02_base_surface");

        if let Some(first_slot) = outcome.layout.find_by_id("slot_diecut") {
            let probe_x = (first_slot.rect.x + 6.0).round() as u32;
            let probe_y = (first_slot.rect.bottom() - 12.0).round() as u32;
            let px = outcome.composite.get_pixel(probe_x, probe_y).0;
            assert!(
                px[0] > 200 && px[2] > 150 && px[1] < 110,
                "start_front magenta ornament must composite strictly ABOVE slot[0] edge at ({probe_x},{probe_y}), got {px:?}"
            );
        }

        // Verify all 6 WidgetInteractionState variants produce distinct non-empty pixel buffers
        // while keeping bit-identical hitbox `LayoutNode.rect`!
        let states = [
            WidgetInteractionState::Default,
            WidgetInteractionState::Hover,
            WidgetInteractionState::Pressed,
            WidgetInteractionState::Cooldown {
                remaining_sec: 3.2,
                ratio: 0.62,
            },
            WidgetInteractionState::Disabled,
            WidgetInteractionState::Focus,
        ];
        let mut rendered_states: Vec<(Rect, Vec<u8>, Vec<u8>)> = Vec::with_capacity(states.len());
        for st in states {
            let single = UISpec {
                canvas_width: 160,
                canvas_height: 170,
                backdrop_color: Some(Color::rgb(20, 24, 34)),
                backdrop_vignette: false,
                root: UINode::Column {
                    id: "state_wrap".to_owned(),
                    layout: LayoutProps {
                        width: SizeSpec::Fill,
                        height: SizeSpec::Fill,
                        padding: Edges::all(24.0),
                        align: Align::Center,
                        justify: Justify::Center,
                        ..LayoutProps::default()
                    },
                    children: vec![make_slot(
                        "state_slot",
                        "技能",
                        ContourPolicy::FixedRounded { radius_px: 18.0 },
                        st,
                        None,
                    )],
                },
            };
            let out = compile_ui(&single, &style)?;
            let slot_rect = out
                .layout
                .find_by_id("state_slot")
                .map(|n| n.rect)
                .unwrap_or_default();
            rendered_states.push((
                slot_rect,
                out.composite.into_raw(),
                out.layers.typography.into_raw(),
            ));
        }

        let base_rect = rendered_states[0].0;
        // Hover (1), Pressed (2), Disabled (4), Focus (5) keep exact bit-identical label typography
        // pixels on `07_typography` (zero baseline jitter!), while Cooldown (3) adds the countdown text.
        for &idx in &[1usize, 2, 4, 5] {
            assert_eq!(
                rendered_states[idx].2, rendered_states[0].2,
                "interaction state index {idx} must NOT shift label baseline on 07_typography"
            );
        }
        for i in 0..rendered_states.len() {
            assert_eq!(
                rendered_states[i].0, base_rect,
                "state index {i} must NEVER shift widget hitbox rect"
            );
            for j in (i + 1)..rendered_states.len() {
                assert_ne!(
                    rendered_states[i].1, rendered_states[j].1,
                    "interaction states {i} and {j} must render visibly distinct pixels"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn backward_compatibility_legacy_json_and_primitives_serde_roundtrip() -> Result<()> {
        // 1. Legacy UISpec JSON omitting ALL new primitive fields must deserialize and compile cleanly.
        let legacy_spec_json = r##"{
            "canvas_width": 420,
            "canvas_height": 220,
            "backdrop_color": "#1A2230",
            "backdrop_vignette": false,
            "root": {
                "type": "row",
                "id": "legacy_row",
                "layout": { "width": "fill", "height": "fill", "padding": { "top": 16, "right": 16, "bottom": 16, "left": 16 }, "gap": 12 },
                "children": [
                    {
                        "type": "icon_slot",
                        "id": "legacy_slot",
                        "rarity": "epic",
                        "label": "宝剑",
                        "layout": { "width": { "fixed": 84 }, "height": { "fixed": 106 } }
                    },
                    {
                        "type": "button",
                        "id": "legacy_btn",
                        "label": "确认",
                        "variant": "primary",
                        "state": "normal",
                        "layout": { "width": { "fixed": 140 }, "height": { "fixed": 48 } }
                    }
                ]
            }
        }"##;
        let parsed = UISpec::from_json_str(legacy_spec_json)?;
        let style = xianxia_chibi();
        let outcome = compile_ui(&parsed, &style)?;
        assert!(outcome.die_cut_telemetry.is_empty());
        assert!(outcome.layout.warnings.is_empty());

        // 2. Legacy AestheticLintReport JSON without die_cut_* fields must deserialize cleanly.
        let legacy_lint_json = r##"{
            "overall_score": 100,
            "wcag_all_passed": true,
            "wcag_min_ratio": 9.2,
            "sibling_overlaps": 0,
            "primary_cta_count": 1,
            "whitespace_ratio": 0.42,
            "subpanel_weight_attenuated": true,
            "has_focal_point": true,
            "font_scale_spread": 1.8,
            "issues": []
        }"##;
        let report: AestheticLintReport = serde_json::from_str(legacy_lint_json)?;
        assert_eq!(report.die_cut_total, 0);
        assert_eq!(report.die_cut_fallbacks, 0);
        assert!(report.die_cut_telemetry.is_empty());

        // 3. Roundtrip every ContourPolicy & WidgetInteractionState variant via serde_json.
        let policies = [
            ContourPolicy::FixedRounded { radius_px: 20.0 },
            ContourPolicy::FixedCircle,
            ContourPolicy::CustomPath("M 0,0 L 80,0 L 80,80 L 0,80 Z".to_owned()),
            ContourPolicy::ConstrainedDieCut(DieCutConstraints::default()),
        ];
        for p in &policies {
            let s = serde_json::to_string(p)?;
            let back: ContourPolicy = serde_json::from_str(&s)?;
            assert_eq!(&back, p);
        }

        let states = [
            WidgetInteractionState::Default,
            WidgetInteractionState::Hover,
            WidgetInteractionState::Pressed,
            WidgetInteractionState::Cooldown {
                remaining_sec: 3.2,
                ratio: 0.62,
            },
            WidgetInteractionState::Disabled,
            WidgetInteractionState::Focus,
        ];
        for st in &states {
            let s = serde_json::to_string(st)?;
            let back: WidgetInteractionState = serde_json::from_str(&s)?;
            assert_eq!(&back, st);
        }

        // Verify Button with Primitive 4 `Cooldown` & `Focus` compiles cleanly too.
        let btn_spec = UISpec {
            canvas_width: 360,
            canvas_height: 110,
            backdrop_color: Some(Color::rgb(18, 22, 30)),
            backdrop_vignette: false,
            root: UINode::Row {
                id: "btn_row".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(18.0),
                    gap: 14.0,
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutProps::default()
                },
                children: vec![
                    UINode::Button { skin: None, visible_label: None,
                        id: "btn_cd".to_owned(),
                        label: "释放".to_owned(),
                        variant: ButtonVariant::Primary,
                        state: InteractionState::Normal,
                        widget_state: Some(WidgetInteractionState::Cooldown {
                            remaining_sec: 4.5,
                            ratio: 0.55,
                        }),
                        contour: Some(ContourPolicy::FixedRounded { radius_px: 14.0 }),
                        surface_edge: Some(SurfaceEdgeSpec {
                            thick_edge_px: 3.5,
                            contact_ao_px: 4.0,
                            contact_ao_opacity: 0.3,
                            ..SurfaceEdgeSpec::default()
                        }),
                        text_align: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(140.0),
                            height: SizeSpec::Fixed(48.0),
                            ..LayoutProps::default()
                        },
                    },
                    UINode::Button { skin: None, visible_label: None,
                        id: "btn_focus".to_owned(),
                        label: "确认".to_owned(),
                        variant: ButtonVariant::Secondary,
                        state: InteractionState::Normal,
                        widget_state: Some(WidgetInteractionState::Focus),
                        contour: None,
                        surface_edge: None,
                        text_align: None,
                        layout: LayoutProps {
                            width: SizeSpec::Fixed(140.0),
                            height: SizeSpec::Fixed(48.0),
                            ..LayoutProps::default()
                        },
                    },
                ],
            },
        };
        let btn_out = compile_ui(&btn_spec, &style)?;
        assert!(btn_out.layout.warnings.is_empty());
        Ok(())
    }

    #[test]
    fn hover_and_focus_button_without_contour_preserves_non_black_face_pixels() -> Result<()> {
        let style = chibi_cartoon_pop();
        let make_btn = |id: &str, ws: WidgetInteractionState| UINode::Button { skin: None, visible_label: None,
            id: id.to_owned(),
            label: "Play".to_owned(),
            variant: ButtonVariant::Primary,
            state: InteractionState::Normal,
            widget_state: Some(ws),
            contour: None,
            surface_edge: None,
            text_align: None,
            layout: LayoutProps {
                width: SizeSpec::Fixed(160.0),
                height: SizeSpec::Fixed(52.0),
                ..LayoutProps::default()
            },
        };
        let spec = UISpec {
            canvas_width: 560,
            canvas_height: 120,
            backdrop_color: Some(Color::rgb(245, 240, 232)),
            backdrop_vignette: false,
            root: UINode::Row {
                id: "row".to_owned(),
                skin: None,
                layout: LayoutProps {
                    width: SizeSpec::Fill,
                    height: SizeSpec::Fill,
                    padding: Edges::all(20.0),
                    gap: 16.0,
                    align: Align::Center,
                    justify: Justify::Center,
                    ..LayoutProps::default()
                },
                children: vec![
                    make_btn("btn_default", WidgetInteractionState::Default),
                    make_btn("btn_hover", WidgetInteractionState::Hover),
                    make_btn("btn_focus", WidgetInteractionState::Focus),
                ],
            },
        };

        let out = compile_ui(&spec, &style)?;
        let sample_face_rgb_sum = |node_id: &str| -> f32 {
            let Some(n) = out.layout.find_by_id(node_id) else {
                return 0.0;
            };
            // Sample interior upper-left of button face (clear of center text and border)
            let x0 = (n.rect.x + 14.0).round() as u32;
            let x1 = (n.rect.x + 34.0).round() as u32;
            let y0 = (n.rect.y + 14.0).round() as u32;
            let y1 = (n.rect.y + 34.0).round() as u32;
            let mut sum = 0.0_f32;
            let mut count = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let px = out.composite.get_pixel(x, y).0;
                    sum += f32::from(px[0]) + f32::from(px[1]) + f32::from(px[2]);
                    count += 1;
                }
            }
            if count == 0 { 0.0 } else { sum / count as f32 }
        };

        let def_sum = sample_face_rgb_sum("btn_default");
        let hov_sum = sample_face_rgb_sum("btn_hover");
        let foc_sum = sample_face_rgb_sum("btn_focus");
        assert!(
            def_sum > 180.0,
            "baseline primary button face should be bright non-black, got RGB sum {def_sum:.1}"
        );
        assert!(
            hov_sum > def_sum * 0.75 && hov_sum > 180.0,
            "Hover button without contour/surface_edge must NOT be overwritten with opaque black (default={def_sum:.1}, hover={hov_sum:.1})"
        );
        assert!(
            foc_sum > def_sum * 0.75 && foc_sum > 180.0,
            "Focus button without contour/surface_edge must NOT be overwritten with opaque black (default={def_sum:.1}, focus={foc_sum:.1})"
        );
        Ok(())
    }

    #[test]
    fn custom_path_rejects_xml_injection_and_falls_back_cleanly() {
        let slot = Rect::new(0.0, 0.0, 120.0, 48.0);
        let malicious = ContourPolicy::CustomPath(
            r#"M 0 0"/><script>alert(1)</script><path d="M 10 10 Z"#.to_owned(),
        );
        let resolved = solve_contour_policy(&malicious, None, slot, slot, "evil_btn");
        assert!(resolved.telemetry.fallback_triggered);
        assert!(
            resolved
                .telemetry
                .fallback_reasons
                .iter()
                .any(|r| r == "invalid_custom_path_chars"),
            "expected invalid_custom_path_chars, got {:?}",
            resolved.telemetry.fallback_reasons
        );
        assert!(!resolved.svg_path.contains('<'));
        assert!(!resolved.svg_path.contains('>'));
        assert!(!resolved.svg_path.contains('"'));
        assert!(is_safe_svg_path_data(&resolved.svg_path));
    }

    #[test]
    fn diecut_cache_concurrent_solves_and_dimension_collision_guard() {
        clear_global_diecut_cache();
        let mask = Arc::new(make_compound_orb_alpha(96));
        let constraints = DieCutConstraints::default();
        let slot = Rect::new(0.0, 0.0, 96.0, 120.0);
        let icon = Rect::new(8.0, 6.0, 80.0, 74.0);

        let handles: Vec<_> = (0..4)
            .map(|tid| {
                let m = Arc::clone(&mask);
                let c = constraints.clone();
                std::thread::spawn(move || {
                    let pol = ContourPolicy::ConstrainedDieCut(c);
                    let res = solve_contour_policy(
                        &pol,
                        Some((m.as_slice(), 96, 96)),
                        slot,
                        icon,
                        &format!("thread_{tid}"),
                    );
                    assert!(!res.telemetry.fallback_triggered);
                    res.svg_path
                })
            })
            .collect();

        let mut paths = Vec::new();
        for h in handles {
            let joined = h.join();
            assert!(joined.is_ok(), "worker thread panicked");
            if let Ok(p) = joined {
                paths.push(p);
            }
        }
        assert_eq!(paths.len(), 4);
        for p in &paths[1..] {
            assert_eq!(p, &paths[0], "concurrent solves must produce identical contour");
        }

        // Verify 2x scaled contour solve avoids 4x grid blowup and succeeds cleanly.
        let slot_2x = Rect::new(0.0, 0.0, 192.0, 240.0);
        let icon_2x = Rect::new(16.0, 12.0, 160.0, 148.0);
        let res_2x = solve_contour_policy_scaled(
            &ContourPolicy::ConstrainedDieCut(constraints),
            Some((mask.as_slice(), 96, 96)),
            slot_2x,
            icon_2x,
            "slot_2x",
            2.0,
        );
        assert!(
            !res_2x.telemetry.fallback_triggered,
            "2x die-cut solve should succeed cleanly: {:?}",
            res_2x.telemetry.fallback_reasons
        );

        // Verify DieCutCache dimension guard rejects hash collision with mismatched dimensions.
        let mut cache = DieCutCache::new(4);
        let entry = CachedDieCutEntry {
            local_points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]],
            used_rounded_fallback: false,
            base_radius_px: 12.0,
            mask_w: 96,
            mask_h: 96,
            slot_w: 96.0,
            slot_h: 120.0,
            telemetry_template: DieCutTelemetry::default(),
            last_used: 0,
        };
        cache.insert(42, entry);
        assert!(cache.get(42, 96, 96, 96.0, 120.0).is_some());
        assert!(cache.get(42, 64, 64, 96.0, 120.0).is_none());
        assert!(cache.get(42, 96, 96, 192.0, 240.0).is_none());
    }

    #[test]
    fn unified_single_contour_bevel_and_role_linter_gates_work() -> Result<()> {
        let mut style_v2 = crate::presets::chibi_cartoon_pop();
        style_v2.hierarchy.color_policy_version = 2;
        assert_eq!(
            style_v2.effective_extrusion_mode(),
            ExtrusionRenderMode::UnifiedSingleContourBevel
        );

        let style_v0 = crate::presets::xianxia_chibi();
        assert_eq!(
            style_v0.effective_extrusion_mode(),
            ExtrusionRenderMode::LegacyDualStroke
        );

        // Render UnifiedSingleContourBevel Default vs Pressed on a fixed 180x56 envelope:
        // verify zero interior black stroke slicing across the middle and valid pixel changes on Pressed.
        let rect = Rect::new(20.0, 20.0, 180.0, 56.0);
        let local = Rect::new(0.0, 0.0, rect.width, rect.height);
        let resolved = solve_contour_policy_scaled(
            &ContourPolicy::FixedRounded { radius_px: 18.0 },
            None,
            local,
            local,
            "cta_test",
            1.0,
        );
        let edge = SurfaceEdgeSpec {
            thick_edge_px: 9.0,
            extrusion_color: Some(Color::rgb(0x47, 0x96, 0x00)),
            fill_gradient: Some([Color::rgb(0xB4, 0xED, 0x50), Color::rgb(0x8B, 0xCE, 0x2C)]),
            stroke_color: Some(Color::rgb(0x4E, 0x2A, 0x1A)),
            stroke_px: 3.0,
            contact_ao_px: 4.0,
            contact_ao_opacity: 0.25,
            render_mode: Some(ExtrusionRenderMode::UnifiedSingleContourBevel),
            ..SurfaceEdgeSpec::default()
        };

        let mut sh_def = LayerBuffer::new(220, 100)?;
        let mut sf_def = LayerBuffer::new(220, 100)?;
        assert!(render_craft_contour_surface_scaled(
            rect,
            &resolved,
            Some(&edge),
            WidgetInteractionState::Default,
            [Color::rgb(0xB4, 0xED, 0x50), Color::rgb(0x8B, 0xCE, 0x2C)],
            &style_v2,
            1.0,
            &mut sh_def,
            &mut sf_def,
        ));
        // Scan vertical centerline inside the button (y=26..70): there must be ZERO dark brown
        // stroke pixels slicing across the interior transition between top face and bottom band!
        for y in 26usize..70usize {
            let px = sf_def.pixels[y * 220 + 110];
            assert!(
                px[1] > px[0] || px[1] > 0.43,
                "unexpected dark interior stroke pixel at y={y}: {px:?}"
            );
        }

        let mut sh_prs = LayerBuffer::new(220, 100)?;
        let mut sf_prs = LayerBuffer::new(220, 100)?;
        assert!(render_craft_contour_surface_scaled(
            rect,
            &resolved,
            Some(&edge),
            WidgetInteractionState::Pressed,
            [Color::rgb(0xB4, 0xED, 0x50), Color::rgb(0x8B, 0xCE, 0x2C)],
            &style_v2,
            1.0,
            &mut sh_prs,
            &mut sf_prs,
        ));
        // At y=69 (7px above bottom), Default is dark-lime shade band while Pressed shrinks band to 0.4x!
        let def_p = sf_def.pixels[69 * 220 + 110];
        let prs_p = sf_prs.pixels[69 * 220 + 110];
        assert_ne!(def_p, prs_p, "Pressed state must visually compress bottom bevel band");

        // RecessedWell suppresses outer shadow completely
        let mut sh_well = LayerBuffer::new(220, 100)?;
        let mut sf_well = LayerBuffer::new(220, 100)?;
        let well_edge = SurfaceEdgeSpec {
            render_mode: Some(ExtrusionRenderMode::RecessedWell),
            contact_ao_px: 5.0,
            contact_ao_opacity: 0.4,
            ..edge.clone()
        };
        assert!(render_craft_contour_surface_scaled(
            rect,
            &resolved,
            Some(&well_edge),
            WidgetInteractionState::Default,
            [Color::rgb(0xF6, 0xEE, 0xC4), Color::rgb(0xEE, 0xE3, 0xB0)],
            &style_v2,
            1.0,
            &mut sh_well,
            &mut sf_well,
        ));
        assert!(
            sh_well.pixels.iter().all(|p| p[3] <= 1e-4),
            "RecessedWell must not emit outer drop shadow"
        );

        // Verify role depth misuse & border density diagnostics in linter.rs
        let bad_spec = UISpec {
            canvas_width: 400,
            canvas_height: 240,
            backdrop_color: Some(Color::rgb(0xFB, 0xF9, 0xCE)),
            backdrop_vignette: false,
            root: UINode::AnchorOverlay {
                id: "root".to_owned(),
                layout: LayoutProps::default(),
                items: vec![
                    crate::spec::AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: crate::spec::AnchorPoint::TopLeft,
                        offset_x: 10.0,
                        offset_y: 10.0,
                        width: SizeSpec::Fixed(300.0),
                        height: SizeSpec::Fixed(180.0),
                        node: Box::new(UINode::Panel {
                            id: "outer_static".to_owned(),
                            title: None,
                            panel_style: crate::spec::PanelStyle::Elevated,
                            nine_slice: false,
                            close_button: Some(false),
                            skin: Some(NodeSkin {
                                surface_role: Some(SurfaceRole::StaticContainer),
                                surface_edge: Some(SurfaceEdgeSpec {
                                    thick_edge_px: 6.0,
                                    ..SurfaceEdgeSpec::default()
                                }),
                                ..NodeSkin::default()
                            }),
                            bubble_tail: crate::spec::BubbleTail::None,
                            layout: LayoutProps::default(),
                            children: vec![],
                        }),
                    },
                    crate::spec::AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: crate::spec::AnchorPoint::TopLeft,
                        offset_x: 16.0,
                        offset_y: 16.0,
                        width: SizeSpec::Fixed(288.0),
                        height: SizeSpec::Fixed(168.0),
                        node: Box::new(UINode::Panel {
                            id: "mid_box".to_owned(),
                            title: None,
                            panel_style: crate::spec::PanelStyle::Elevated,
                            nine_slice: false,
                            close_button: Some(false),
                            skin: Some(NodeSkin {
                                surface_role: Some(SurfaceRole::StaticContainer),
                                ..NodeSkin::default()
                            }),
                            bubble_tail: crate::spec::BubbleTail::None,
                            layout: LayoutProps::default(),
                            children: vec![],
                        }),
                    },
                    crate::spec::AnchorItem { rotation_deg: 0.0, overlap_group: None,
                        anchor: crate::spec::AnchorPoint::TopLeft,
                        offset_x: 22.0,
                        offset_y: 22.0,
                        width: SizeSpec::Fixed(276.0),
                        height: SizeSpec::Fixed(156.0),
                        node: Box::new(UINode::Panel {
                            id: "inner_box".to_owned(),
                            title: None,
                            panel_style: crate::spec::PanelStyle::Elevated,
                            nine_slice: false,
                            close_button: Some(false),
                            skin: Some(NodeSkin {
                                surface_role: Some(SurfaceRole::StaticContainer),
                                ..NodeSkin::default()
                            }),
                            bubble_tail: crate::spec::BubbleTail::None,
                            layout: LayoutProps::default(),
                            children: vec![],
                        }),
                    },
                ],
            },
        };
        let fonts = crate::text::FontEngine::from_typography(&style_v2.typography, &style_v2.name);
        let layout = crate::layout::solve_layout(&bad_spec, &style_v2, &fonts);
        let contrast = crate::layout::evaluate_contrast(&bad_spec, &style_v2);
        let lint = crate::linter::evaluate_aesthetics(&bad_spec, &style_v2, &layout, &contrast);
        assert!(
            lint.issues.iter().any(|i| i.code == "ROLE_DEPTH_MISUSE"),
            "expected ROLE_DEPTH_MISUSE on StaticContainer with thick_edge_px, got: {:?}",
            lint.issues
        );
        assert!(
            lint.issues.iter().any(|i| i.code == "BORDER_DENSITY_WARN"),
            "expected BORDER_DENSITY_WARN for 3 borders within 16px, got: {:?}",
            lint.issues
        );
        Ok(())
    }
}
